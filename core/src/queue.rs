use super::{available, folder, host, Engine, Source, TYPES};
use serde::{Deserialize, Serialize};
use std::{
    io::{BufRead, BufReader},
    path::PathBuf,
    process::Stdio,
    sync::{Arc, Mutex},
    thread,
};

#[derive(Deserialize)]
pub struct Request {
    pub source: Source,
    pub directory: PathBuf,
    pub subfolder: bool,
    pub types: Vec<String>,
}

#[derive(Clone, Serialize)]
pub struct Job {
    id: usize,
    title: String,
    status: String,
    total: Option<usize>,
    completed: usize,
    file: String,
    transfer: Option<f64>,
}

#[derive(Clone, Default)]
pub struct Queue(Arc<Mutex<Vec<Job>>>);

impl Queue {
    pub fn list(&self) -> Vec<Job> {
        self.0.lock().unwrap().clone()
    }

    pub fn enqueue(&self, request: Request) -> Result<(), String> {
        host(&request.source.url)?;
        if !request.directory.is_absolute() {
            return Err("Choose an absolute destination folder.".into());
        }
        if request
            .types
            .iter()
            .any(|t| !request.source.types.contains(t))
        {
            return Err("Unsupported media selection.".into());
        }
        let mut jobs = self.0.lock().unwrap();
        let id = jobs.len();
        jobs.push(Job {
            id,
            title: request.source.title.clone(),
            status: "Queued".into(),
            total: if request.types.is_empty() || request.source.types.len() == 1 {
                request.source.total
            } else {
                None
            },
            completed: 0,
            file: String::new(),
            transfer: None,
        });
        let queue = self.clone();
        thread::spawn(move || {
            loop {
                let mut jobs = queue.0.lock().unwrap();
                if jobs.iter().filter(|j| j.status == "Downloading").count() < 2
                    && jobs
                        .iter()
                        .find(|j| j.status == "Queued")
                        .is_some_and(|j| j.id == id)
                {
                    jobs[id].status = "Downloading".into();
                    break;
                }
                drop(jobs);
                thread::sleep(std::time::Duration::from_millis(150));
            }
            let result = download(request, |line| queue.0.lock().unwrap()[id].progress(line));
            let mut jobs = queue.0.lock().unwrap();
            let job = &mut jobs[id];
            job.status = match result {
                Ok(()) if job.completed > 0 => {
                    job.total = Some(job.completed);
                    "Complete".into()
                }
                Ok(()) => "No matching files".into(),
                Err(error) => error,
            };
        });
        Ok(())
    }
}

impl Job {
    fn progress(&mut self, line: &str) {
        let Some((event, value)) = line.split_once(':') else {
            return;
        };
        match event {
            "current" | "saved" | "skip" => {
                self.file = std::path::Path::new(value)
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned();
                self.transfer = None;
                if event != "current" {
                    self.completed += 1;
                    if self.total.is_some_and(|n| n < self.completed) {
                        self.total = None;
                    }
                }
            }
            "transfer" => {
                self.transfer = value.split_once('/').and_then(|(bytes, total)| {
                    let bytes = bytes.parse::<u64>().ok()?;
                    let total = total.parse::<u64>().ok()?;
                    (total > 0 && bytes <= total).then_some(bytes as f64 / total as f64)
                });
            }
            _ => {}
        }
    }
}

fn download(request: Request, mut progress: impl FnMut(&str)) -> Result<(), String> {
    let source = request.source;
    let mut path = request.directory;
    if request.subfolder {
        if let Some(name) = &source.account {
            path.push(folder(name));
        }
    }
    std::fs::create_dir_all(&path).map_err(|_| "Cannot create destination folder.")?;
    let mut cmd = source
        .engine
        .download_command(&source, &request.types, &path)?;
    let mut child = cmd
        .arg("--")
        .arg(source.url)
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|_| "Cannot start downloader.")?;
    for line in BufReader::new(child.stdout.take().unwrap())
        .lines()
        .map_while(Result::ok)
    {
        progress(&line);
    }
    if child.wait().is_ok_and(|s| s.success()) {
        Ok(())
    } else {
        Err("Download failed. Check access and installed tools.".into())
    }
}

impl Engine {
    fn download_command(
        self,
        source: &Source,
        types: &[String],
        path: &std::path::Path,
    ) -> Result<std::process::Command, String> {
        let mut cmd = self.command();
        match self {
            Engine::YtDlp => {
                cmd.args([
                    "--windows-filenames",
                    "--no-overwrites",
                    "--newline",
                    "--progress",
                    "--progress-template",
                    "download:transfer:%(progress.downloaded_bytes)s/%(progress.total_bytes)s",
                    "--print",
                    "before_dl:current:%(filename)s",
                    "--print",
                    "after_move:saved:%(filepath)s",
                    "-o",
                    "%(title).120B [%(id)s].%(ext)s",
                    "-P",
                ])
                .arg(path);
                let ffmpeg = available("ffmpeg");
                if ffmpeg {
                    cmd.arg("--ffmpeg-location")
                        .arg(super::packages::binary("ffmpeg"));
                }
                if types == ["Audio"] && source.types.contains(&"Videos".to_string()) {
                    if !ffmpeg {
                        return Err("Audio extraction requires FFmpeg.".into());
                    }
                    cmd.args(["-x", "--audio-format", "best"]);
                } else if !ffmpeg {
                    cmd.args(["-f", "best"]);
                }
            }
            Engine::GalleryDl => {
                cmd.args(["--windows-filenames","-D"]).arg(path).args(["-o",r#"output.mode={"start":"current:{}\n","success":"saved:{}\n","skip":"skip:{}\n","progress":"","progress-total":""}"#]);
                if !types.is_empty() {
                    let mut filters = vec![];
                    for (name, extensions) in TYPES {
                        if types.iter().any(|t| t == name) {
                            filters.push(format!("extension.lower() in {extensions:?}"));
                        }
                    }
                    if types.iter().any(|t| t == "Other attachments") {
                        let known: Vec<_> = TYPES.iter().flat_map(|(_, ext)| ext.iter()).collect();
                        filters.push(format!("extension.lower() not in {known:?}"));
                    }
                    if filters.is_empty() {
                        return Err("Unsupported media selection.".into());
                    }
                    cmd.args(["--filter", &filters.join(" or ")]);
                }
            }
        }
        Ok(cmd)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn progress_requires_known_total() {
        let mut job = Job {
            id: 0,
            title: String::new(),
            status: String::new(),
            total: None,
            completed: 0,
            file: String::new(),
            transfer: None,
        };
        job.progress("transfer:128/NA");
        assert_eq!(job.transfer, None);
        job.progress("transfer:128/256");
        assert_eq!(job.transfer, Some(0.5));
        job.progress("saved:photo.jpg");
        assert_eq!(job.completed, 1);
        assert_eq!(job.transfer, None);
    }
}
