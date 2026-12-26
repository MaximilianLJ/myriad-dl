use crate::packages::binary;
use rusqlite::{params, Connection};
use std::{
    path::{Path, PathBuf},
    process::Command,
};

pub fn data_dir() -> Result<PathBuf, String> {
    let path = if cfg!(windows) {
        std::env::var_os("LOCALAPPDATA").map(PathBuf::from)
    } else {
        std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .or_else(|| {
                std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/share"))
            })
    }
    .ok_or("Missing application data folder.")?
    .join("Myriad-DL");
    std::fs::create_dir_all(&path).map_err(|_| "Cannot create data directory.")?;
    Ok(path)
}

pub fn database() -> Result<Connection, String> {
    let db =
        Connection::open(data_dir()?.join("myriad.sqlite")).map_err(|_| "Cannot open database.")?;
    db.execute_batch("CREATE TABLE IF NOT EXISTS history (
        id INTEGER PRIMARY KEY, path TEXT UNIQUE, title TEXT, account TEXT, size INTEGER, duration REAL, saved INTEGER
    );
    CREATE TABLE IF NOT EXISTS settings (key TEXT PRIMARY KEY, value TEXT NOT NULL);
    CREATE TABLE IF NOT EXISTS queue (
      id INTEGER PRIMARY KEY AUTOINCREMENT, title TEXT NOT NULL, status TEXT NOT NULL, total INTEGER,
      completed INTEGER DEFAULT 0, file TEXT DEFAULT '', transfer REAL, heartbeat INTEGER DEFAULT (unixepoch())
    );")
        .map_err(|_| "Cannot initialize database.")?;
    Ok(db)
}

#[derive(serde::Serialize)]
pub struct Entry {
    pub id: i64,
    pub path: String,
    pub title: String,
    pub account: Option<String>,
    pub size: i64,
    pub duration: Option<f64>,
    pub saved: i64,
}

pub fn list() -> Result<Vec<Entry>, String> {
    let db = database()?;
    let mut statement = db.prepare("SELECT id, path, title, account, size, duration, saved FROM history ORDER BY saved DESC,id DESC")
        .map_err(|_| "Cannot read history.")?;
    let rows = statement
        .query_map([], |r| {
            Ok(Entry {
                id: r.get(0)?,
                path: r.get(1)?,
                title: r.get(2)?,
                account: r.get(3)?,
                size: r.get(4)?,
                duration: r.get(5)?,
                saved: r.get(6)?,
            })
        })
        .map_err(|_| "Cannot read history.")?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|_| "Invalid history record.".into())
}

pub fn path(id: i64) -> Result<String, String> {
    database()?
        .query_row("SELECT path FROM history WHERE id = ?", [id], |r| r.get(0))
        .map_err(|_| "Missing history entry.".into())
}

pub fn setting(key: &str) -> String {
    database()
        .ok()
        .and_then(|db| {
            db.query_row("SELECT value FROM settings WHERE key=?", [key], |r| {
                r.get(0)
            })
            .ok()
        })
        .unwrap_or_default()
}

pub fn save_setting(key: &str, value: &str) -> Result<(), String> {
    database()?
        .execute(
            "INSERT OR REPLACE INTO settings VALUES (?,?)",
            params![key, value],
        )
        .map_err(|_| "Cannot save setting.")?;
    Ok(())
}

fn tool(name: &str) -> Command {
    let mut cmd = Command::new(binary(name));
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    cmd
}

pub fn record(path: &str, source: &crate::Source) -> Result<(), String> {
    let file = Path::new(path);
    let size = i64::try_from(file.metadata().map_err(|_| "Missing saved file.")?.len())
        .map_err(|_| "File too large.")?;
    let ext = file
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    let duration = if matches!(crate::kind(&ext), "Audio" | "Videos") {
        tool("ffprobe")
            .args([
                "-v",
                "error",
                "-protocol_whitelist",
                "file",
                "-show_entries",
                "format=duration",
                "-of",
                "csv=p=0",
            ])
            .arg(file)
            .output()
            .ok()
            .and_then(|result| {
                String::from_utf8_lossy(&result.stdout)
                    .trim()
                    .parse::<f64>()
                    .ok()
            })
    } else {
        None
    };
    database()?.execute("INSERT INTO history(path,title,account,size,duration,saved) VALUES (?,?,?,?,?,unixepoch())
         ON CONFLICT(path) DO UPDATE SET title=excluded.title,account=excluded.account,size=excluded.size,duration=excluded.duration,saved=excluded.saved",
        params![path,source.title,source.account,size,duration]).map_err(|_|"Cannot record history.")?;
    Ok(())
}

pub fn preview(id: i64) -> Option<Vec<u8>> {
    let file = PathBuf::from(path(id).ok()?);
    let ext = file.extension()?.to_str()?.to_ascii_lowercase();
    if !matches!(crate::kind(&ext), "Videos" | "Photos") {
        return None;
    }
    let output = tool("ffmpeg")
        .args(["-v", "error", "-protocol_whitelist", "file", "-i"])
        .arg(&file)
        .args([
            "-frames:v",
            "1",
            "-vf",
            "scale=160:-2",
            "-f",
            "image2pipe",
            "-vcodec",
            "mjpeg",
            "pipe:1",
        ])
        .output()
        .ok();
    if let Some(result) = output.filter(|r| r.status.success()) {
        return Some(result.stdout);
    }
    if matches!(ext.as_str(), "png" | "jpeg" | "jpg" | "webp")
        && file.metadata().ok()?.len() < 4_000_000
    {
        return std::fs::read(file).ok();
    }
    None
}

pub fn players() -> Vec<String> {
    let mut found = Vec::new();
    #[cfg(windows)]
    let programs = [
        "vlc.exe",
        "mpv.exe",
        "mpvnet.exe",
        "mpc-hc64.exe",
        "mpc-hc.exe",
        "PotPlayerMini64.exe",
        "PotPlayerMini.exe",
        "Screenbox.exe",
    ];
    #[cfg(not(windows))]
    let programs = ["vlc", "mpv", "mpv.net", "mpc-hc", "potplayer", "screenbox"];
    for program in programs {
        let mut paths: Vec<_> =
            std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default())
                .map(|p| p.join(program))
                .collect();
        #[cfg(windows)]
        {
            for root in ["ProgramFiles", "ProgramFiles(x86)", "LOCALAPPDATA"] {
                if let Some(root) = std::env::var_os(root) {
                    for folder in [
                        "VideoLAN/VLC",
                        "mpv",
                        "mpv.net",
                        "MPC-HC",
                        "DAUM/PotPlayer",
                        "Programs/mpv.net",
                        "Microsoft/WindowsApps",
                    ] {
                        paths.push(PathBuf::from(&root).join(folder).join(program));
                    }
                }
            }
            for hive in ["HKCU", "HKLM"] {
                let key = format!(
                    r"{hive}\Software\Microsoft\Windows\CurrentVersion\App Paths\{program}"
                );
                if let Ok(result) = tool("reg").args(["query", &key, "/ve"]).output() {
                    if let Some(value) = String::from_utf8_lossy(&result.stdout)
                        .split("REG_SZ")
                        .nth(1)
                    {
                        paths.push(PathBuf::from(value.trim().trim_matches('"')));
                    }
                }
            }
        }
        #[cfg(not(windows))]
        for folder in [
            "/usr/share/applications",
            "/usr/local/share/applications",
            "/var/lib/flatpak/exports/share/applications",
        ] {
            let desktop = Path::new(folder).join(format!("{program}.desktop"));
            if desktop.is_file() {
                paths.push(desktop);
            }
        }
        if let Some(path) = paths.into_iter().find(|p| p.is_file()) {
            found.push(path.to_string_lossy().into_owned());
        }
    }
    found
}
