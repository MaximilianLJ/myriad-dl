use super::{available, folder, host, Engine, Source, TYPES};
use serde::{Deserialize, Serialize};
use std::{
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

#[derive(Clone, Serialize)]
pub struct Job {
    #[serde(skip)]
    request: Option<Request>,
    #[serde(skip)]
    process: Option<Arc<Mutex<std::process::Child>>>,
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
        self.0
            .lock()
            .unwrap()
            .iter()
            .filter(|j| j.status != "Cleared")
            .cloned()
            .collect()
    }

    pub fn clear(&self) {
        for job in self.0.lock().unwrap().iter_mut() {
            if job.status == "Complete" {
                job.status = "Cleared".into();
                job.request = None;
            }
        }
    }

    pub fn cancel(&self, id: usize) -> Result<(), String> {
        let mut jobs = self.0.lock().unwrap();
        let job = jobs.get_mut(id).ok_or("Unknown job.")?;
        if !matches!(job.status.as_str(), "Queued" | "Downloading") {
            return Err("Job is no longer active.".into());
        }
        if let Some(process) = &job.process {
            process
                .lock()
                .unwrap()
                .kill()
                .map_err(|_| "Could not stop the download.")?;
        }
        job.status = "Cancelled".into();
        Ok(())
    }

    pub fn retry(&self, id: usize) -> Result<(), String> {
        let request = self
            .0
            .lock()
            .unwrap()
            .get(id)
            .filter(|j| !matches!(j.status.as_str(), "Complete" | "Queued" | "Downloading"))
            .and_then(|j| j.request.clone())
            .ok_or("Job cannot be retried.")?;
        self.enqueue(request)
    }

    pub fn enqueue(&self, request: Request) -> Result<(), String> {
        host(&request.source.url)?;
        if !matches!(request.format.as_str(), "" | "MP3" | "M4A" | "MP4" | "WebM")
            || request
                .height
                .is_some_and(|h| !request.source.heights.contains(&h))
            || [&request.after, &request.before].iter().any(|d| {
                !d.is_empty()
                    && (!request.source.dated
                        || d.len() != 10
                        || !d.bytes().all(|b| b.is_ascii_digit() || b == b'-'))
            })
            || request.source.engine != Engine::YtDlp && !request.format.is_empty()
        {
            return Err("Unsupported download option.".into());
        }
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
            request: Some(request.clone()),
            process: None,
            id,
            title: request.source.title.clone(),
            status: "Queued".into(),
            total: if request.after.is_empty()
                && request.before.is_empty()
                && (request.types.is_empty() || request.source.types.len() == 1)
            {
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
                if jobs[id].status == "Cancelled" {
                    return;
                }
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
            let result = download(request, &queue, id);
            let mut jobs = queue.0.lock().unwrap();
            let job = &mut jobs[id];
            job.process = None;
            if job.status == "Cancelled" {
                return;
            }
            job.status = match result {
                Ok(()) if job.completed > 0 => {
                    job.request = None;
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

fn download(request: Request, queue: &Queue, id: usize) -> Result<(), String> {
    let source = &request.source;
    let mut path = request.directory.clone();
    if request.subfolder {
        if let Some(name) = &source.account {
            path.push(folder(name));
        }
    }
    std::fs::create_dir_all(&path).map_err(|_| "Cannot create destination folder.")?;
    let mut cmd = source.engine.download_command(&request, &path)?;
    let direct = match source.engine {
        Engine::Aria2 => Some(path.join(folder(&source.title))),
        Engine::Stream => Some(path.join(folder(&source.title)).with_extension("mp4")),
        _ => None,
    };
    let mut jobs = queue.0.lock().unwrap();
    if jobs[id].status == "Cancelled" {
        return Ok(());
    }
    if let Some(file) = &direct {
        jobs[id].file = file
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        if file.is_file() {
            jobs[id].completed = 1;
            return Ok(());
        }
    }
    let mut child = cmd
        .args(if source.engine == Engine::Stream {
            &[][..]
        } else {
            &["--"][..]
        })
        .arg(&source.url)
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|_| "Cannot start downloader.")?;
    let output = child.stdout.take().unwrap();
    let child = Arc::new(Mutex::new(child));
    jobs[id].process = Some(child.clone());
    drop(jobs);
    let mut history_error = None;
    for line in BufReader::new(output).lines().map_while(Result::ok) {
        queue.0.lock().unwrap()[id].progress(&line);
        if let Some(saved) = line.strip_prefix("saved:") {
            if let Err(error) = crate::history::record(saved, source) {
                history_error = Some(error);
            }
        }
    }
    if child.lock().unwrap().wait().is_ok_and(|s| s.success()) {
        if let Some(file) = direct {
            if !file.is_file() {
                return Err("Expected output file was not created.".into());
            }
            queue.0.lock().unwrap()[id].completed = 1;
            crate::history::record(&file.to_string_lossy(), source)?;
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
                if !request.after.is_empty() {
                    cmd.args(["--dateafter", &request.after.replace('-', "")]);
                }
                if !request.before.is_empty() {
                    cmd.args(["--datebefore", &request.before.replace('-', "")]);
                }
                if let Some(height) = request.height {
                    cmd.args(["-S", &format!("res:{height}")]);
                }
                if types == &["Audio"]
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
                    cmd.args(["--remux-video", &request.format.to_lowercase()]);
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
            request: None,
            process: None,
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
