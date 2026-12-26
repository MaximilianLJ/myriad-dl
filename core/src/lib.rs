//! Shared media operations for desktop and command-line clients.
pub mod history;
pub mod packages;
mod queue;
pub mod session;
pub mod theme;
pub use queue::{Job, Queue, Request};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::process::{Command, Stdio};
use url::Url;

#[derive(Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Engine {
    YtDlp,
    GalleryDl,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Source {
    pub url: String,
    pub engine: Engine,
    pub site: String,
    pub title: String,
    pub account: Option<String>,
    pub total: Option<usize>,
    pub types: Vec<String>,
    pub heights: Vec<u64>,
    pub dated: bool,
}

impl Engine {
    pub fn name(self) -> &'static str {
        match self {
            Self::YtDlp => "yt-dlp",
            Self::GalleryDl => "gallery-dl",
        }
    }

    fn command(self) -> Command {
        let mut cmd = match self {
            Engine::YtDlp => {
                let mut cmd = Command::new(packages::binary(self.name()));
                cmd.args([
                    "--ignore-config",
                    "--no-cache-dir",
                    "--socket-timeout",
                    "12",
                    "--retries",
                    "1",
                ]);
                cmd
            }
            Engine::GalleryDl => {
                let mut cmd = Command::new(packages::binary(self.name()));
                cmd.args([
                    "--config-ignore",
                    "--no-input",
                    "--no-colors",
                    "--http-timeout",
                    "12",
                    "--retries",
                    "1",
                ]);
                cmd
            }
        };
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x08000000);
        }
        session::apply(&mut cmd);
        cmd.stdin(Stdio::null())
            .stderr(Stdio::null())
            .env("PYTHONUTF8", "1");
        cmd
    }

    fn probe(self, url: &str, site: &str) -> Result<Option<Source>, std::io::Error> {
        let mut cmd = self.command();
        match self {
            Self::YtDlp => cmd.args([
                "--dump-single-json",
                "--flat-playlist",
                "--playlist-end",
                "101",
            ]),
            Self::GalleryDl => cmd.args(["--dump-json", "--range", "1-101"]),
        };
        let result = cmd.arg("--").arg(url).output()?;
        if !result.status.success() {
            return Ok(None);
        }
        Ok(serde_json::from_slice(&result.stdout)
            .ok()
            .and_then(|data| parse(self, url, site, &data)))
    }
}

fn host(url: &str) -> Result<String, String> {
    let parsed = Url::parse(url).map_err(|_| "Enter a valid website address.")?;
    if !matches!(parsed.scheme(), "http" | "https")
        || !parsed.username().is_empty()
        || parsed.password().is_some()
    {
        return Err("Use an HTTP or HTTPS address without embedded credentials.".into());
    }
    parsed
        .host_str()
        .map(str::to_owned)
        .ok_or_else(|| "Missing website address.".into())
}

const TYPES: [(&str, &[&str]); 3] = [
    (
        "Photos",
        &[
            "png", "jpg", "jpeg", "webp", "gif", "avif", "bmp", "heic", "tiff",
        ],
    ),
    (
        "Videos",
        &["mp4", "webm", "mkv", "mov", "avi", "m4v", "flv", "ts"],
    ),
    (
        "Audio",
        &["mp3", "m4a", "ogg", "opus", "flac", "wav", "aac", "wma"],
    ),
];

fn kind(ext: &str) -> &'static str {
    TYPES
        .iter()
        .find(|(_, extensions)| extensions.contains(&ext))
        .map_or("Other attachments", |(name, _)| *name)
}

fn field(value: &Value, keys: &[&str]) -> Option<String> {
    keys.iter().find_map(|key| {
        value[*key]
            .as_str()
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
    })
}

fn parse(engine: Engine, url: &str, site: &str, data: &Value) -> Option<Source> {
    let mut source = Source {
        url: url.into(),
        engine,
        site: site.into(),
        title: site.into(),
        account: None,
        total: None,
        types: vec![],
        heights: vec![],
        dated: false,
    };
    match engine {
        Engine::YtDlp => {
            if let Some(entries) = data["entries"].as_array() {
                if entries.is_empty() {
                    return None;
                }
                source.total = data["playlist_count"].as_u64().map(|n| n as usize);
            } else {
                if data["url"].is_null() && data["formats"].as_array().is_none_or(Vec::is_empty) {
                    return None;
                }
                source.total = Some(1);
            }
            source.title = field(data, &["title", "id"])?;
            source.account = field(data, &["channel", "uploader", "creator"]);
            source.dated = data["upload_date"].is_string() || data["entries"].is_array();
            if let Some(formats) = data["formats"].as_array() {
                source.heights = formats
                    .iter()
                    .filter_map(|f| f["height"].as_u64())
                    .filter(|h| *h > 0)
                    .collect();
                source.heights.sort_unstable_by(|a, b| b.cmp(a));
                source.heights.dedup();
            }
            let audio_only = data["vcodec"] == "none"
                || kind(data["ext"].as_str().unwrap_or_default()) == "Audio";
            if !audio_only {
                source.types.push("Videos".into());
            }
            if audio_only
                || data["acodec"].is_null()
                    && data["vcodec"].is_null()
                    && kind(data["ext"].as_str().unwrap_or_default()) == "Videos"
                || data["acodec"].is_string() && data["acodec"] != "none"
                || data["entries"].is_array()
                || data["formats"].as_array().is_some_and(|formats| {
                    formats
                        .iter()
                        .any(|f| f["acodec"].is_string() && f["acodec"] != "none")
                })
            {
                source.types.push("Audio".into());
            }
        }
        Engine::GalleryDl => {
            let messages = data.as_array()?;
            if messages.iter().any(|m| m[0] == -1) {
                return None;
            }
            let items: Vec<_> = messages
                .iter()
                .filter(|m| m[0] == 3)
                .map(|m| &m[2])
                .collect();
            let first = *items.first()?;
            source.account = field(first, &["username", "author", "artist", "account"])
                .or_else(|| field(&first["author"], &["name", "username"]))
                .or_else(|| field(&first["user"], &["name", "username"]));
            source.title =
                field(first, &["title", "album", "filename"]).unwrap_or_else(|| site.into());
            if items.len() <= 100 && !messages.iter().any(|m| m[0] == 6) {
                source.total = Some(items.len());
            }
            for item in items {
                let name = kind(
                    &item["extension"]
                        .as_str()
                        .unwrap_or_default()
                        .to_ascii_lowercase(),
                );
                if !source.types.iter().any(|t| t == name) {
                    source.types.push(name.into());
                }
            }
        }
    }
    Some(source)
}

pub fn analyze(url: &str) -> Result<Source, String> {
    let site = host(url)?;
    let gallery_first = [
        "instagram.com",
        "flickr.com",
        "pixiv.net",
        "deviantart.com",
        "imgur.com",
        "x.com",
    ]
    .iter()
    .any(|domain| site == *domain || site.ends_with(&format!(".{domain}")))
        || kind(
            url.split(['?', '#'])
                .next()
                .unwrap_or_default()
                .rsplit('.')
                .next()
                .unwrap_or_default(),
        ) == "Photos";
    let mut engines = [Engine::YtDlp, Engine::GalleryDl];
    if gallery_first {
        engines.reverse();
    }
    let mut missing = vec![];
    for engine in engines {
        match engine.probe(url, &site) {
            Ok(Some(source)) => return Ok(source),
            Ok(None) => continue,
            Err(_) => missing.push(engine.name()),
        }
    }
    if !missing.is_empty() {
        return Err(format!(
            "No media found. Install {} and try again.",
            missing.join(" and ")
        ));
    }
    Err("No accessible media found. Check the URL and source permissions.".into())
}

fn folder(name: &str) -> String {
    let safe: String = name
        .chars()
        .take(80)
        .map(|c| {
            if c.is_control() || r#"<>:"/\|?*"#.contains(c) {
                '_'
            } else {
                c
            }
        })
        .collect();
    let safe = safe.trim_matches([' ', '.']);
    let stem = safe
        .split('.')
        .next()
        .unwrap_or_default()
        .to_ascii_uppercase();
    if safe.is_empty()
        || matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || stem.starts_with("COM") && stem.len() == 4
        || stem.starts_with("LPT") && stem.len() == 4
    {
        format!("_{safe}")
    } else {
        safe.into()
    }
}

pub fn available(name: &str) -> bool {
    packages::version(name).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_unsafe_inputs() {
        assert!(host("file:///C:/test").is_err());
        assert!(host("https://user:pass@example.org").is_err());
        assert_eq!(folder("../a:b"), "_a_b");
        assert_eq!(folder("CON.txt"), "_CON.txt");
        assert_eq!(folder(".."), "_");
    }
    #[test]
    fn extracts_gallery_types() {
        let data = serde_json::json!([[2,{}],[3,"url",{"extension":"jpg","author":{"name":"Ada"}}],[3,"url",{"extension":"pdf"}]]);
        let source = parse(
            Engine::GalleryDl,
            "https://example.org",
            "example.org",
            &data,
        )
        .unwrap();
        assert_eq!(source.types, ["Photos", "Other attachments"]);
        assert_eq!(source.total, Some(2));
        assert_eq!(source.account.as_deref(), Some("Ada"));
    }
}
