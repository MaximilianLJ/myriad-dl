use crate::{host, kind, session, Engine, Request, TYPES};
use serde::Serialize;
use serde_json::Value;
use std::{
    collections::HashMap,
    io::{BufRead, BufReader},
    process::{Child, Command, Stdio},
    sync::Mutex,
    time::{Duration, Instant},
};

impl Request {
    pub(crate) fn validate_filters(&self) -> Result<(), String> {
        if self.types.iter().any(|t| !self.source.types.contains(t))
            || [&self.after, &self.before].iter().any(|d| {
                !d.is_empty()
                    && (!self.source.dated
                        || d.len() != 10
                        || !d.bytes().enumerate().all(|(i, b)| {
                            if i == 4 || i == 7 {
                                b == b'-'
                            } else {
                                b.is_ascii_digit()
                            }
                        }))
            })
            || !self.before.is_empty() && self.before < self.after
        {
            return Err("Check the selected media and date range.".into());
        }
        Ok(())
    }

    pub(crate) fn filters(&self, cmd: &mut Command) -> Result<(), String> {
        self.validate_filters()?;
        if self.source.engine == Engine::YtDlp {
            for (flag, date) in [("--dateafter", &self.after), ("--datebefore", &self.before)] {
                if !date.is_empty() {
                    cmd.args([flag, &date.replace('-', "")]);
                }
            }
        } else if self.source.engine == Engine::GalleryDl {
            for (flag, date) in [
                ("--date-after", &self.after),
                ("--date-before", &self.before),
            ] {
                if !date.is_empty() {
                    cmd.args([flag, date]);
                }
            }
            if !self.types.is_empty() {
                let mut filters = vec![];
                for (name, extensions) in TYPES {
                    if self.types.iter().any(|t| t == name) {
                        filters.push(format!("extension.lower() in {extensions:?}"));
                    }
                }
                if self.types.iter().any(|t| t == "Other attachments") {
                    let known: Vec<_> = TYPES.iter().flat_map(|(_, ext)| ext.iter()).collect();
                    filters.push(format!("extension.lower() not in {known:?}"));
                }
                if filters.is_empty() {
                    return Err("Unsupported media selection.".into());
                }
                cmd.args(["--filter", &filters.join(" or ")]);
            }
        }
        Ok(())
    }
}

pub(crate) fn thumbnail(data: &Value) -> Option<String> {
    let url = data["thumbnail"]
        .as_str()
        .or_else(|| data["thumbnails"].as_array()?.last()?["url"].as_str())?;
    url.strip_prefix("https://i.ytimg.com/")?;
    Some(url.to_string())
}

pub(crate) fn photo(url: &Value, item: &Value) -> Option<String> {
    let url = url.as_str()?;
    if !url.starts_with("https://pbs.twimg.com/media/")
        || kind(item["extension"].as_str()?) != "Photos"
    {
        return None;
    }
    Some(format!("{}?name=small", url.split('?').next()?))
}

#[derive(Default, Serialize, Clone)]
pub struct Plan {
    pub count: usize,
    pub previews: Vec<String>,
    pub types: Vec<String>,
    pub total: Option<usize>,
}

impl Plan {
    fn item(&mut self, engine: Engine, value: &Value) {
        let (kind, preview) = if engine == Engine::GalleryDl {
            if value[0] != 3 {
                return;
            }
            let item = &value[2];
            (
                kind(
                    &item["extension"]
                        .as_str()
                        .unwrap_or_default()
                        .to_lowercase(),
                ),
                photo(&value[1], item),
            )
        } else {
            if value["id"].is_null() {
                return;
            }
            ("Videos", thumbnail(value))
        };
        self.count += 1;
        if !self.types.iter().any(|t| t == kind) {
            self.types.push(kind.into());
        }
        if self.previews.len() < 5 {
            self.previews.extend(preview);
        }
    }
}

#[derive(Default)]
pub struct Planner(Mutex<HashMap<u32, Child>>);

impl Planner {
    pub fn cancel(&self, id: u32) {
        if let Some(child) = self.0.lock().unwrap().get_mut(&id) {
            let _ = child.kill();
        }
    }

    pub fn scan(&self, id: u32, request: Request, report: impl Fn(Plan)) -> Result<Plan, String> {
        let source = &request.source;
        let engine = source.engine;
        host(&source.url)?;
        let mut cmd = engine.command();
        match engine {
            Engine::GalleryDl => cmd.args(["--resolve-json", "-o", "output.jsonl=true"]),
            Engine::YtDlp => {
                if request.after.is_empty() && request.before.is_empty() {
                    cmd.args(["--flat-playlist", "--lazy-playlist"]);
                }
                cmd.args(["--dump-json"])
            }
            _ => return Err("Unsupported source for planning.".into()),
        };
        request.filters(&mut cmd)?;
        session::for_site(&mut cmd, engine, &source.url);
        let mut children = self.0.lock().unwrap();
        if children.contains_key(&id) {
            return Err("Already scanning.".into());
        }
        let mut child = cmd
            .arg("--")
            .arg(&source.url)
            .env("PYTHONUNBUFFERED", "1")
            .stdout(Stdio::piped())
            .spawn()
            .map_err(|_| "Cannot start discovery.")?;
        let output = child.stdout.take().unwrap();
        children.insert(id, child);
        drop(children);
        let mut plan = Plan::default();
        let mut last = Instant::now();
        for line in BufReader::new(output).lines().map_while(Result::ok) {
            if let Ok(value) = serde_json::from_str::<Value>(&line) {
                let previews = plan.previews.len();
                plan.item(engine, &value);
                if plan.previews.len() > previews || last.elapsed() > Duration::from_millis(250) {
                    report(plan.clone());
                    last = Instant::now();
                }
            }
        }
        let mut child = self.0.lock().unwrap().remove(&id).unwrap();
        if !child.wait().is_ok_and(|s| s.success()) {
            return Err("Discovery interrupted. Check access and try again.".into());
        }
        plan.total = Some(plan.count);
        Ok(plan)
    }
}

#[test]
fn counts_only_gallery_files_and_caps_previews() {
    let mut plan = Plan::default();
    plan.item(Engine::GalleryDl, &serde_json::json!([2, {}]));
    for _ in 0..8 {
        plan.item(
            Engine::GalleryDl,
            &serde_json::json!([3,"https://pbs.twimg.com/media/test.jpg",{"extension":"jpg"}]),
        );
    }
    assert_eq!(plan.count, 8);
    assert_eq!(plan.previews.len(), 5);
    assert!(thumbnail(
        &serde_json::json!({"thumbnail":"https://i.ytimg.com.example.org/test.jpg"})
    )
    .is_none());
}
