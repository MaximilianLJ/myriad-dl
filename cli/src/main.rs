use myriad_core::{analyze, packages, Queue, Request};
use serde_json::{json, Value};
use std::{path::PathBuf, process::ExitCode, time::Duration};

fn run(args: &[String]) -> Result<Value, String> {
    let queue = Queue::default();
    let words: Vec<_> = args.iter().map(String::as_str).collect();
    match words.as_slice() {
        ["--version"] => Ok(json!({"version":env!("CARGO_PKG_VERSION")})),
        ["analyze", url] => Ok(json!(analyze(url)?)),
        ["plan", url] => {
            let source = analyze(url)?;
            if !source.collection || !matches!(source.engine, myriad_core::Engine::GalleryDl | myriad_core::Engine::YtDlp) {
                return Ok(json!({"total":source.total,"previews":source.previews,"types":source.types}));
            }
            let request = Request {source, directory:PathBuf::new(), subfolder:false, source_folder:false, playlist_folder:false, planned:false,
                types:vec![],format:String::new(),height:None,after:String::new(),before:String::new()};
            Ok(json!(myriad_core::planner::Planner::default().scan(1,request, |_| {})?))
        }
        ["tools","list"] => Ok(json!(packages::registry())),
        ["tools","install", name] => {
            packages::install(&name.to_lowercase())?;
            Ok(json!({"installed":name}))
        }
        ["queue","list"] => Ok(json!(queue.list()?)),
        ["queue","status",id] => {
            let id = id.parse::<i64>().map_err(|_|"Invalid job ID.")?;
            let job = queue.list()?.into_iter().find(|job|job.id == id).ok_or("Unknown job.")?;
            Ok(json!(job))
        }
        ["queue","cancel",id] => {
            let id = id.parse::<i64>().map_err(|_|"Invalid job ID.")?;
            queue.cancel(id)?;
            Ok(json!({"id":id,"status":"Cancelled"}))
        }
        ["download",url,"--output",directory] | ["download",url,"--output",directory,"--type",_] => {
            let directory = std::path::absolute(PathBuf::from(directory)).map_err(|_|"Invalid output directory.")?;
            let id = queue.enqueue(Request {
                planned:false, source_folder:false, playlist_folder:false, source:analyze(url)?, directory, subfolder:false, types:words.get(5).map(|t|vec![t.to_string()]).unwrap_or_default(), format:String::new(),
                height:None,after:String::new(),before:String::new(),
            })?;
            let mut previous = String::new();
            loop {
                let job = queue.list()?.into_iter().find(|job|job.id == id).ok_or("Job disappeared.")?;
                let state = json!(job).to_string();
                if previous != state {eprintln!("{state}"); previous = state;}
                match job.status.as_str() {
                    "Complete" => return Ok(json!(job)),
                    "Queued" | "Downloading" => std::thread::sleep(Duration::from_millis(250)),
                    _ => return Err(job.status),
                }
            }
        }
        _ => Err("Usage: myriad-dl analyze URL | plan URL | download URL --output PATH | queue list | queue status ID | queue cancel ID | tools list | tools install NAME".into()),
    }
}

fn main() -> ExitCode {
    let mut args: Vec<_> = std::env::args().skip(1).collect();
    if args.last().is_some_and(|s| s == "--json") {
        args.pop();
    }
    match run(&args) {
        Ok(value) => {
            println!("{value}");
            ExitCode::SUCCESS
        }
        Err(error) => {
            println!("{}", json!({"error":error}));
            ExitCode::from(if error.starts_with("Usage:") { 2 } else { 1 })
        }
    }
}
