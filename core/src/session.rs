use std::{path::PathBuf, sync::Mutex};

static SESSION: Mutex<Option<(String, String)>> = Mutex::new(None);
static BROWSER: Mutex<Option<String>> = Mutex::new(None);
static AUTHORIZED: Mutex<Vec<(String, String)>> = Mutex::new(Vec::new());
static INSTAGRAM: Mutex<Option<(String, String)>> = Mutex::new(None);

pub(crate) fn instagram() -> Option<(String, String)> {
    INSTAGRAM.lock().unwrap().clone()
}

pub fn profiles() -> Vec<String> {
    let dir = if cfg!(windows) {
        std::env::var_os("APPDATA").map(|p| PathBuf::from(p).join("Mozilla/Firefox/Profiles"))
    } else {
        std::env::var_os("HOME").map(|p| PathBuf::from(p).join(".mozilla/firefox"))
    };
    let Some(entries) = dir.and_then(|p| p.read_dir().ok()) else {
        return vec![];
    };
    entries
        .flatten()
        .filter(|e| e.path().join("cookies.sqlite").is_file())
        .map(|e| e.path().to_string_lossy().into_owned())
        .collect()
}

pub fn select(mode: &str, path: &str) -> Result<(), String> {
    if mode == "instagram" {
        let file = std::path::Path::new(path);
        let username = file
            .file_name()
            .and_then(|s| s.to_str())
            .and_then(|s| s.strip_prefix("session-"))
            .filter(|s| {
                !s.is_empty()
                    && s.len() <= 30
                    && s.bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b"_.".contains(&b))
            })
            .ok_or("Choose your own Instaloader session-USERNAME file.")?;
        if !file.is_absolute() || !file.is_file() {
            return Err("Session file unavailable.".into());
        }
        *INSTAGRAM.lock().unwrap() = Some((username.to_owned(), path.to_owned()));
        return Ok(());
    }
    if mode == "none" {
        *INSTAGRAM.lock().unwrap() = None;
    }
    let browser = if mode == "firefox" && profiles().iter().any(|p| p == path) {
        Some(format!("firefox:{path}"))
    } else {
        None
    };
    let session = match mode {
        "none" => None,
        "auto" | "chrome" => None,
        "firefox" if browser.is_some() => None,
        "file"
            if std::path::Path::new(path).is_absolute() && std::path::Path::new(path).is_file() =>
        {
            use std::io::Read;
            let mut reader = std::fs::File::open(path).map_err(|_| "Cannot open cookie file.")?;
            let mut header = [0; 64];
            let n = reader
                .read(&mut header)
                .map_err(|_| "Cannot read cookie file.")?;
            if !header[..n].starts_with(b"# Netscape HTTP Cookie File")
                && !header[..n].starts_with(b"# HTTP Cookie File")
            {
                return Err("Choose a Netscape-format cookie file.".into());
            }
            Some(("--cookies".into(), path.into()))
        }
        _ => return Err("Choose a valid profile or cookie file.".into()),
    };
    *BROWSER.lock().unwrap() = match mode {
        "auto" | "chrome" => Some(mode.into()),
        _ => browser,
    };
    AUTHORIZED.lock().unwrap().clear();
    *SESSION.lock().unwrap() = session;
    Ok(())
}

pub(crate) fn apply(cmd: &mut std::process::Command) {
    if let Some((flag, value)) = &*SESSION.lock().unwrap() {
        cmd.arg(flag).arg(value);
    }
}

fn browser(cmd: &mut std::process::Command, engine: crate::Engine, site: &str, profile: &str) {
    let value = if engine == crate::Engine::GalleryDl {
        let (name, path) = profile.split_once(':').unwrap_or((profile, ""));
        let domain = if crate::platform(site) == "X" {
            "x.com"
        } else {
            site
        };
        if path.is_empty() {
            format!("{name}/{domain}")
        } else {
            format!("{name}/{domain}:{path}")
        }
    } else {
        profile.into()
    };
    cmd.args(["--cookies-from-browser", &value]);
}

pub(crate) fn retries(engine: crate::Engine, site: &str, error: &[u8]) -> Vec<String> {
    let Some(profile) = BROWSER.lock().unwrap().clone() else {
        return vec![];
    };
    if crate::platform(site) == "X" && engine == crate::Engine::GalleryDl {
        if profile == "auto" {
            let mut candidates: Vec<_> = profiles()
                .into_iter()
                .map(|p| format!("firefox:{p}"))
                .collect();
            candidates.push("chrome".into());
            return candidates;
        }
        return vec![profile];
    }
    let message = String::from_utf8_lossy(error).to_ascii_lowercase();
    if profile != "auto"
        && [
            "login",
            "log in",
            "sign in",
            "authentication",
            "cookies",
            "authorization",
            "requires an account",
            "403 forbidden",
            "401 unauthorized",
        ]
        .iter()
        .any(|s| message.contains(s))
    {
        vec![profile]
    } else {
        vec![]
    }
}

pub(crate) fn retry(
    cmd: &mut std::process::Command,
    engine: crate::Engine,
    site: &str,
    profile: &str,
) {
    browser(cmd, engine, site, profile);
}

pub(crate) fn authorize(site: &str, profile: String) {
    let mut sites = AUTHORIZED.lock().unwrap();
    sites.retain(|(s, _)| s != site);
    sites.push((site.into(), profile));
}

pub(crate) fn for_site(cmd: &mut std::process::Command, engine: crate::Engine, url: &str) {
    if let Ok(site) = crate::host(url) {
        if let Some((_, profile)) = AUTHORIZED.lock().unwrap().iter().find(|(s, _)| s == &site) {
            browser(cmd, engine, &site, profile);
        }
    }
}

#[test]
fn rejects_unknown_session() {
    assert!(select("invalid", "").is_err());
    assert!(select("file", "not-a-path").is_err());
    assert!(select("none", "").is_ok());
}
