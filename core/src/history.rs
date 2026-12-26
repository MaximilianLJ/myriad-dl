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
    if db
        .query_row("PRAGMA user_version", [], |row| row.get::<_, u32>(0))
        .unwrap_or_default()
        >= 1
    {
        return Ok(db);
    }
    db.execute_batch("BEGIN IMMEDIATE;
    CREATE TABLE IF NOT EXISTS history (
        id INTEGER PRIMARY KEY, path TEXT UNIQUE, title TEXT, account TEXT, size INTEGER, duration REAL, saved INTEGER, site TEXT
    );
    CREATE TABLE IF NOT EXISTS settings (key TEXT PRIMARY KEY, value TEXT NOT NULL);
    CREATE TABLE IF NOT EXISTS queue (
      id INTEGER PRIMARY KEY AUTOINCREMENT, title TEXT NOT NULL, status TEXT NOT NULL, total INTEGER,
      completed INTEGER DEFAULT 0, file TEXT DEFAULT '', transfer REAL, heartbeat INTEGER DEFAULT (unixepoch())
    );")
        .map_err(|_| "Cannot initialize database.")?;
    if db.prepare("SELECT site FROM history LIMIT 0").is_err() {
        db.execute("ALTER TABLE history ADD COLUMN site TEXT", [])
            .map_err(|_| "Cannot migrate history.")?;
    }
    db.execute_batch("PRAGMA user_version=1; COMMIT")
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
    pub site: Option<String>,
    pub category: &'static str,
}

pub fn list() -> Result<Vec<Entry>, String> {
    let db = database()?;
    let mut statement = db.prepare("SELECT id, path, title, account, size, duration, saved, site FROM history ORDER BY saved DESC,id DESC")
        .map_err(|_| "Cannot read history.")?;
    let rows = statement
        .query_map([], |r| {
            let path: String = r.get(1)?;
            let category = crate::kind(
                &Path::new(&path)
                    .extension()
                    .and_then(|s| s.to_str())
                    .unwrap_or_default()
                    .to_lowercase(),
            );
            Ok(Entry {
                id: r.get(0)?,
                path,
                category,
                site: r.get(7)?,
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

pub fn remove(id: Option<i64>, file: Option<String>) -> Result<(), String> {
    let mut db = database()?;
    let tx = db
        .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
        .map_err(|_| "History is busy.")?;
    if let Some(id) = id {
        if let Some(expected) = file {
            let path: String = tx
                .query_row("SELECT path FROM history WHERE id=?", [id], |r| r.get(0))
                .map_err(|_| "Missing history entry.")?;
            if path != expected || !Path::new(&path).is_absolute() || !Path::new(&path).is_file() {
                return Err("File unavailable or changed.".into());
            }
            std::fs::remove_file(path).map_err(|_| "Could not delete the file.")?;
        }
        tx.execute("DELETE FROM history WHERE id=?", [id])
            .map_err(|_| "Cannot remove entry.")?;
    } else if file.is_none() {
        tx.execute("DELETE FROM history", [])
            .map_err(|_| "Cannot clear history.")?;
    } else {
        return Err("Select one file.".into());
    }
    tx.commit().map_err(|_| "Cannot save history.".into())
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
    record_in(&database()?, path, source)
}

pub(crate) fn record_in(db: &Connection, path: &str, source: &crate::Source) -> Result<(), String> {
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
    db.execute("INSERT INTO history(path,title,account,size,duration,saved,site) VALUES (?,?,?,?,?,unixepoch(),?)
         ON CONFLICT(path) DO UPDATE SET title=excluded.title,account=excluded.account,size=excluded.size,duration=excluded.duration,saved=excluded.saved,site=excluded.site",
        params![path,source.title,source.account,size,duration,crate::platform(&source.site)]).map_err(|_|"Cannot record history.")?;
    Ok(())
}

pub fn preview(id: i64) -> Option<Vec<u8>> {
    let file = PathBuf::from(path(id).ok()?);
    let ext = file.extension()?.to_str()?.to_ascii_lowercase();
    if !matches!(crate::kind(&ext), "Videos" | "Photos") {
        return None;
    }
    if matches!(ext.as_str(), "png" | "jpeg" | "jpg" | "webp")
        && file.metadata().ok()?.len() < 1_000_000
    {
        return std::fs::read(file).ok();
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

#[cfg(windows)]
pub fn screenbox() -> Option<String> {
    let result = tool("powershell.exe")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            "(Get-StartApps | Where-Object Name -eq 'Screenbox' | Select-Object -First 1).AppID",
        ])
        .output()
        .ok()?;
    store_id(&String::from_utf8_lossy(&result.stdout))
}

#[cfg(any(test, windows))]
fn store_id(id: &str) -> Option<String> {
    let id = id.trim();
    if id.contains('!')
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_.-!".contains(&b))
    {
        Some(format!("shell:AppsFolder\\{id}"))
    } else {
        None
    }
}

#[test]
fn accepts_registered_store_ids_only() {
    assert_eq!(
        store_id("Screenbox_123!App\r\n").as_deref(),
        Some("shell:AppsFolder\\Screenbox_123!App")
    );
    assert!(store_id("bad!id /arg").is_none());
    assert!(store_id("").is_none());
}

pub fn players() -> Vec<String> {
    let mut found = Vec::new();
    #[cfg(windows)]
    if let Some(id) = screenbox() {
        found.push(id);
    }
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
