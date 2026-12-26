use super::{available, folder, host, Engine, Source};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    io::{BufRead, BufReader},
    path::PathBuf,
    process::Stdio,
    sync::{Arc, Mutex},
    thread,
};

#[derive(Clone, Deserialize)]
pub struct Request {
    pub source: Source,
    pub directory: PathBuf,
    pub subfolder: bool,
    #[serde(default)]
    pub source_folder: bool,
    #[serde(default)]
    pub playlist_folder: bool,
    #[serde(default)]
    pub planned: bool,
    pub types: Vec<String>,
    #[serde(default)]
    pub format: String,
    #[serde(default)]
    pub height: Option<u64>,
    #[serde(default)]
    pub after: String,
    #[serde(default)]
    pub before: String,
}

impl Request {
    fn use_app_folder(&mut self) {
        if !self
            .directory
            .file_name()
            .is_some_and(|name| name.eq_ignore_ascii_case("Myriad-DL"))
        {
            self.directory.push("Myriad-DL");
        }
    }

    fn destination(&self) -> Result<PathBuf, String> {
        let mut path = self.directory.clone();
        if self.source_folder {
            path.push(folder(super::platform(&host(&self.source.url)?)));
        }
        if self.playlist_folder {
            if self.subfolder || !self.source.playlist || self.source.title.trim().is_empty() {
                return Err("Choose a playlist and only one folder grouping.".into());
            }
            path.push(folder(&self.source.title));
        } else if self.subfolder {
            if let Some(name) = &self.source.account {
                path.push(folder(name));
            }
        }
        Ok(path)
    }
}

#[derive(Clone, Serialize)]
pub struct Job {
    pub id: i64,
    title: String,
    pub status: String,
    retryable: bool,
    total: Option<i64>,
    completed: i64,
    file: String,
    transfer: Option<f64>,
}

#[derive(Clone, Default)]
pub struct Queue(
    Arc<Mutex<HashMap<i64, Request>>>,
    Arc<Mutex<HashMap<i64, std::process::Child>>>,
);

impl Queue {
    pub fn shutdown(&self) {
        let ids: Vec<_> = self.0.lock().unwrap().keys().copied().collect();
        for id in ids {
            let _ = self.cancel(id);
        }
        for (_, mut child) in self.1.lock().unwrap().drain() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }

    pub fn list(&self) -> Result<Vec<Job>, String> {
        let db = crate::history::database()?;
        db.execute("UPDATE queue SET status='Interrupted' WHERE status IN ('Queued','Downloading') AND heartbeat < unixepoch()-60",[]).map_err(|_|"Cannot check queue.")?;
        let mut stmt = db
            .prepare("SELECT id,title,status,total,completed,file,transfer FROM queue ORDER BY id")
            .map_err(|_| "Cannot read queue.")?;
        let requests = self.0.lock().unwrap();
        let rows = stmt
            .query_map([], |r| {
                Ok(Job {
                    id: r.get(0)?,
                    retryable: requests.contains_key(&r.get(0)?),
                    title: r.get(1)?,
                    status: r.get(2)?,
                    total: r.get(3)?,
                    completed: r.get(4)?,
                    file: r.get(5)?,
                    transfer: r.get(6)?,
                })
            })
            .map_err(|_| "Cannot read queue.")?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|_| "Invalid queue record.".into())
    }

    pub fn plan_total(id: i64, total: usize) -> Result<(), String> {
        crate::history::database()?.execute("UPDATE queue SET total=? WHERE id=? AND status IN ('Queued','Downloading') AND completed <= ?",rusqlite::params![total as i64,id,total as i64]).map_err(|_|"Could not update total.")?;
        Ok(())
    }

    pub fn remove(&self, id: i64) -> Result<(), String> {
        let db = crate::history::database()?;
        db.execute("DELETE FROM queue WHERE id=? OR ?=0", [id, id])
            .map_err(|_| "Cannot clear queue.")?;
        let mut requests = self.0.lock().unwrap();
        if id == 0 {
            requests.clear();
        } else {
            requests.remove(&id);
        }
        for (&key, child) in self.1.lock().unwrap().iter_mut() {
            if id == 0 || id == key {
                let _ = child.kill();
            }
        }
        Ok(())
    }

    pub fn clear(&self) -> Result<(), String> {
        crate::history::database()?
            .execute("DELETE FROM queue WHERE status='Complete'", [])
            .map_err(|_| "Cannot clear queue.")?;
        Ok(())
    }

    pub fn cancel(&self, id: i64) -> Result<(), String> {
        let changed = crate::history::database()?.execute("UPDATE queue SET status='Cancelled' WHERE id=? AND status IN ('Queued','Downloading')",[id]).map_err(|_|"Cannot cancel job.")?;
        if changed == 0 {
            return Err("Job is no longer active.".into());
        }
        Ok(())
    }

    pub fn retry(&self, id: i64) -> Result<(), String> {
        let request = self
            .0
            .lock()
            .unwrap()
            .get(&id)
            .cloned()
            .ok_or("Retry is available in the original session.")?;
        if self.list()?.iter().any(|j| {
            j.id == id && matches!(j.status.as_str(), "Queued" | "Downloading" | "Complete")
        }) {
            return Err("Job cannot be retried.".into());
        }
        self.enqueue(request).map(|_| ())
    }

    pub fn enqueue(&self, mut request: Request) -> Result<i64, String> {
        host(&request.source.url)?;
        request.validate_filters()?;
        if crate::history::setting("app_folder") == "on" {
            request.use_app_folder();
        }
        let path = request.destination()?;
        if !matches!(
            request.format.as_str(),
            "" | "MP3" | "M4A" | "MP4" | "WebM" | "MKV" | "FLAC" | "WAV" | "Opus"
        ) || request
            .height
            .is_some_and(|h| request.source.engine != Engine::YtDlp || !(1..=16384).contains(&h))
            || request.source.engine != Engine::YtDlp && !request.format.is_empty()
        {
            return Err("Unsupported download option.".into());
        }
        if !path.is_absolute() {
            return Err("Choose an absolute destination folder.".into());
        }
        let total = if request.planned
            || request.after.is_empty()
                && request.before.is_empty()
                && (request.types.is_empty() || request.source.types.len() == 1)
        {
            request
                .source
                .total
                .and_then(|total| i64::try_from(total).ok())
        } else {
            None
        };
        let db = crate::history::database()?;
        db.execute(
            "INSERT INTO queue(title,status,total) VALUES (?,'Queued',?)",
            rusqlite::params![request.source.title, total],
        )
        .map_err(|_| "Cannot queue download.")?;
        let id = db.last_insert_rowid();
        self.0.lock().unwrap().insert(id, request.clone());
        let queue = self.clone();
        thread::spawn(move || {
            loop {
                let active = db.execute(
                    "UPDATE queue SET heartbeat=unixepoch() WHERE id=? AND status='Queued'",
                    [id],
                );
                if !matches!(active, Ok(1)) {
                    return;
                }
                let claimed = db.execute("UPDATE queue SET status='Downloading' WHERE id=? AND status='Queued' AND
                    (SELECT count(*) FROM queue WHERE status='Downloading') < 2 AND id=(SELECT min(id) FROM queue WHERE status='Queued')",[id]);
                if matches!(claimed, Ok(1)) {
                    break;
                }
                thread::sleep(std::time::Duration::from_millis(150));
            }
            let mut job = Job {
                id,
                retryable: true,
                title: request.source.title.clone(),
                status: "Downloading".into(),
                total,
                completed: 0,
                file: String::new(),
                transfer: None,
            };
            let result = download(request, &db, &mut job, &queue);
            job.status = match result {
                Ok(()) if job.completed > 0 => {
                    queue.0.lock().unwrap().remove(&id);
                    job.total = Some(job.completed);
                    "Complete".into()
                }
                Ok(()) => "No matching files".into(),
                Err(error) => error,
            };
            let _ = job.publish(&db);
        });
        Ok(id)
    }
}

impl Job {
    fn publish(&self, db: &rusqlite::Connection) -> Result<(), String> {
        let updated = db.execute("UPDATE queue SET status=?, total=coalesce(?,total), completed=?, file=?, transfer=?, heartbeat=unixepoch() WHERE id=? AND status='Downloading'",
            rusqlite::params![self.status,self.total,self.completed,self.file,self.transfer,self.id]).map_err(|_|"Cannot update queue.")?;
        if updated == 0 {
            return Err("Job cancelled.".into());
        }
        Ok(())
    }

    fn progress(&mut self, line: &str) {
        if let Some((_, name)) = line
            .split_once("PostDownloader: Download begin (")
            .and_then(|(_, part)| part.split_once(" -> "))
        {
            self.file = std::path::Path::new(name)
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned();
            return;
        }
        if let Some(status) = line.strip_prefix("[STATUS] - ") {
            self.transfer = status
                .split_whitespace()
                .find_map(|part| part.strip_suffix('%').and_then(|s| s.parse::<f64>().ok()))
                .filter(|value| (0.0..=100.0).contains(value))
                .map(|n| n / 100.0);
            return;
        }
        let Some((event, value)) = line.split_once(':') else {
            return;
        };
        match event {
            "current" | "saved" => {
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

fn download(
    request: Request,
    db: &rusqlite::Connection,
    job: &mut Job,
    queue: &Queue,
) -> Result<(), String> {
    let source = &request.source;
    let path = request.destination()?;
    std::fs::create_dir_all(&path).map_err(|_| "Cannot create destination folder.")?;
    if super::optional::supported(source.engine) {
        return super::optional::download(
            &request,
            &path,
            |cmd| run_child(cmd, db, job, queue, source),
            |saved| crate::history::record(&saved.to_string_lossy(), source),
        )
        .map(|files| {
            job.completed = files.len() as i64;
            job.file = files
                .last()
                .and_then(|f| f.file_name())
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned();
        });
    }
    let mut cmd = source.engine.download_command(&request, &path)?;
    let direct = match source.engine {
        Engine::Aria2 => Some(path.join(folder(&source.title))),
        Engine::Stream => Some(path.join(folder(&source.title)).with_extension("mp4")),
        _ => None,
    };
    job.publish(db)?;
    if let Some(file) = &direct {
        job.file = file
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        if file.is_file() && !file.with_file_name(format!("{}.aria2", job.file)).is_file() {
            return Err("File already exists. Choose another destination.".into());
        }
    }
    cmd.args(if source.engine == Engine::Stream {
        &[][..]
    } else {
        &["--"][..]
    })
    .arg(&source.url);
    run_child(cmd, db, job, queue, source)?;
    if let Some(file) = direct {
        if !file.is_file() {
            return Err("Expected output file was not created.".into());
        }
        job.completed = 1;
        crate::history::record(&file.to_string_lossy(), source)?;
    }
    Ok(())
}

fn run_child(
    mut cmd: std::process::Command,
    db: &rusqlite::Connection,
    job: &mut Job,
    queue: &Queue,
    source: &Source,
) -> Result<(), String> {
    let mut processes = queue.1.lock().unwrap();
    job.publish(db)?;
    let mut child = cmd
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|_| "Cannot start downloader.")?;
    let output = child.stdout.take().unwrap();
    processes.insert(job.id, child);
    drop(processes);
    let (sender, receiver) = std::sync::mpsc::channel();
    thread::spawn(move || {
        for line in BufReader::new(output).lines().map_while(Result::ok) {
            if sender.send(line).is_err() {
                break;
            }
        }
    });
    let mut history_error = None;
    let mut skipped = false;
    let mut transferred = false;
    let mut last = std::time::Instant::now();
    loop {
        if last.elapsed() >= std::time::Duration::from_millis(200) {
            last = std::time::Instant::now();
            if let Err(error) = job.publish(db) {
                if let Some(mut child) = queue.1.lock().unwrap().remove(&job.id) {
                    let _ = child.kill();
                    let _ = child.wait();
                }
                return Err(error);
            }
        }
        let line = match receiver.recv_timeout(std::time::Duration::from_millis(300)) {
            Ok(line) => line,
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => continue,
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
        };
        if line.starts_with("current:") {
            transferred = false;
        }
        if line.starts_with("transfer:") && !line.starts_with("transfer:NA/") {
            transferred = true;
        }
        if line.starts_with("skip:")
            || source.engine == Engine::YtDlp && line.starts_with("saved:") && !transferred
        {
            skipped = true;
            job.transfer = None;
            continue;
        }
        if matches!(
            source.engine,
            Engine::TwitchDownloaderCli | Engine::PatreonDl
        ) || !super::optional::supported(source.engine)
        {
            job.progress(&line);
        }
        if let Some(saved) = line
            .strip_prefix("saved:")
            .filter(|_| matches!(source.engine, Engine::YtDlp | Engine::GalleryDl))
        {
            if let Err(error) = crate::history::record_in(db, saved, source) {
                history_error = Some(error);
            }
        }
    }
    let mut child = queue
        .1
        .lock()
        .unwrap()
        .remove(&job.id)
        .ok_or("Download interrupted.")?;
    if child.wait().is_ok_and(|s| s.success()) {
        if skipped && job.completed == 0 {
            return Err("File already exists. Choose another destination.".into());
        }
        history_error.map_or(Ok(()), Err)
    } else {
        Err("Download failed. Check access and installed tools.".into())
    }
}

impl Engine {
    fn download_command(
        self,
        request: &Request,
        path: &std::path::Path,
    ) -> Result<std::process::Command, String> {
        let mut cmd = self.command();
        if matches!(self, Engine::YtDlp | Engine::GalleryDl) {
            super::session::for_site(&mut cmd, self, &request.source.url);
        }
        let speed = crate::history::setting("speed")
            .parse::<u32>()
            .unwrap_or_default();
        if speed > 0 {
            match self {
                Engine::YtDlp | Engine::GalleryDl => {
                    cmd.args(["--limit-rate", &format!("{speed}K")]);
                }
                Engine::Aria2 => {
                    cmd.arg(format!("--max-download-limit={speed}K"));
                }
                Engine::Stream => {
                    cmd.args(["--max-speed", &format!("{}K", speed * 8)]);
                }
                _ => {}
            }
        }
        let types = &request.types;
        let source = &request.source;
        match self {
            Engine::Aria2 => {
                cmd.args([
                    "--no-conf",
                    "--summary-interval=1",
                    "--console-log-level=warn",
                    "--auto-file-renaming=false",
                    "--allow-overwrite=false",
                    "--continue=true",
                    "--max-connection-per-server=4",
                    "--split=4",
                    "--dir",
                ])
                .arg(path)
                .arg("--out")
                .arg(folder(&source.title));
            }
            Engine::Stream => {
                if !available("ffmpeg") {
                    return Err("Stream merging requires FFmpeg.".into());
                }
                let name = PathBuf::from(folder(&source.title));
                cmd.args([
                    "--auto-select",
                    "--mux-after-done",
                    "format=mp4",
                    "--no-log",
                    "--write-meta-json",
                    "false",
                    "--no-ansi-color",
                    "--save-dir",
                ])
                .arg(path)
                .arg("--tmp-dir")
                .arg(path)
                .arg("--save-name")
                .arg(name.file_stem().unwrap_or_default())
                .arg("--ffmpeg-binary-path")
                .arg(super::packages::binary("ffmpeg"));
            }
            Engine::YtDlp => {
                cmd.args([
                    "--windows-filenames",
                    "--no-overwrites",
                    "--newline",
                    "--progress-delta",
                    "0.25",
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
                request.filters(&mut cmd)?;
                if let Some(height) = request.height {
                    cmd.args(["-S", &format!("res:{height}")]);
                }
                if matches!(
                    request.format.as_str(),
                    "MP3" | "M4A" | "FLAC" | "WAV" | "Opus"
                ) || types == &["Audio"]
                    && (source.types.contains(&"Videos".to_string()) || !request.format.is_empty())
                {
                    if !ffmpeg {
                        return Err("Audio extraction requires FFmpeg.".into());
                    }
                    let audio = if request.format.is_empty() {
                        "best".into()
                    } else {
                        request.format.to_lowercase()
                    };
                    cmd.args(["-x", "--audio-format", &audio]);
                } else if !request.format.is_empty() {
                    if !ffmpeg {
                        return Err("Changing container requires FFmpeg.".into());
                    }
                    cmd.args(["--recode-video", &request.format.to_lowercase()]);
                } else if !ffmpeg {
                    cmd.args(["-f", "best"]);
                }
            }
            Engine::GalleryDl => {
                cmd.args(["--windows-filenames", "-D"]).arg(path).args([
                    "--Print",
                    "prepare:current:{_filename}",
                    "--Print",
                    "after:saved:{_path}",
                    "--Print",
                    "skip:skip:{_path}",
                ]);
                request.filters(&mut cmd)?;
            }
            _ => return Err("Unsupported download engine.".into()),
        }
        Ok(cmd)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn groups_source_before_account_and_checks_filter_dates() {
        let request: Request = serde_json::from_value(serde_json::json!({
            "source": {"url":"https://youtu.be/example","engine":"yt-dlp","site":"youtu.be","title":"Test","account":"Test/Channel","types":["Videos"],"heights":[],"dated":true},
            "source_folder":true,"subfolder":true,"directory":"downloads","types":["Videos"],"after":"2026-01-15","before":"2026-01-07"
        })).unwrap();
        assert_eq!(
            request.destination().unwrap(),
            PathBuf::from("downloads")
                .join("YouTube")
                .join("Test_Channel")
        );
        assert!(request.validate_filters().is_err());
    }
    #[test]
    fn playlist_folder_is_exclusive_and_sanitized() {
        let mut request: Request = serde_json::from_value(serde_json::json!({
            "source": {"url":"https://www.youtube.com/playlist?list=test","engine":"yt-dlp","site":"youtube.com","title":"Mix / 2026","account":"Creator","types":["Videos"],"heights":[],"dated":true,"playlist":true},
            "source_folder":true,"playlist_folder":true,"subfolder":false,"directory":"downloads","types":[]
        })).unwrap();
        assert_eq!(
            request.destination().unwrap(),
            PathBuf::from("downloads")
                .join("YouTube")
                .join("Mix _ 2026")
        );
        request.use_app_folder();
        request.use_app_folder();
        assert_eq!(
            request.destination().unwrap(),
            PathBuf::from("downloads")
                .join("Myriad-DL")
                .join("YouTube")
                .join("Mix _ 2026")
        );
        request.directory = PathBuf::from("downloads");
        request.source_folder = false;
        assert_eq!(
            request.destination().unwrap(),
            PathBuf::from("downloads").join("Mix _ 2026")
        );
        request.subfolder = true;
        assert!(request.destination().is_err());
        request.subfolder = false;
        request.source.playlist = false;
        assert!(request.destination().is_err());
    }
    #[test]
    fn cancellation_cannot_be_overwritten_by_progress() {
        let db = rusqlite::Connection::open_in_memory().unwrap();
        db.execute_batch("CREATE TABLE queue (id INTEGER, status TEXT, total INTEGER, completed INTEGER, file TEXT, transfer REAL, heartbeat INTEGER);
            INSERT INTO queue(id,status) VALUES (1,'Cancelled');").unwrap();
        let job = Job {
            id: 1,
            retryable: false,
            title: "test".into(),
            status: "Downloading".into(),
            total: None,
            completed: 0,
            file: String::new(),
            transfer: None,
        };
        assert!(job.publish(&db).is_err());
    }
    #[test]
    fn progress_requires_known_total() {
        let mut job = Job {
            id: 0,
            retryable: false,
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
        job.progress("[STATUS] - Rendering Video 65% (0h0m0s Elapsed)");
        assert_eq!(job.transfer, Some(0.65));
        job.progress("skip:existing.jpg");
        assert_eq!(job.completed, 0);
        job.progress("saved:photo.jpg");
        assert_eq!(job.completed, 1);
        assert_eq!(job.transfer, None);
    }
}
