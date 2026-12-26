use std::{path::PathBuf, process::Command};

#[derive(serde::Serialize)]
pub struct Package {
    name: &'static str,
    description: &'static str,
    license: &'static str,
    version: Option<String>,
    planned: bool,
    installable: bool,
}

const PACKAGES: [(&str, &str, &str, &str); 9] = [
    (
        "yt-dlp",
        "Video and audio from YouTube and other supported sites.",
        "GPLv3+ executable",
        "yt-dlp/yt-dlp",
    ),
    (
        "gallery-dl",
        "Image galleries, social media and account collections.",
        "GPL-2.0",
        "mikf/gallery-dl",
    ),
    (
        "FFmpeg",
        "Media conversion, audio extraction and stream merging.",
        "GPL build",
        "FFmpeg/FFmpeg",
    ),
    (
        "Patreon-DL",
        "Accessible Patreon creator posts and media.",
        "MIT",
        "patrickkfkan/patreon-dl",
    ),
    (
        "aria2",
        "Multi-connection transfers and direct downloads.",
        "GPL-2.0",
        "aria2/aria2",
    ),
    (
        "N_m3u8DL-RE",
        "HLS and DASH stream downloads.",
        "MIT",
        "nilaoda/N_m3u8DL-RE",
    ),
    (
        "TwitchDownloaderCLI",
        "Twitch VODs, clips and chat rendering.",
        "MIT",
        "lay295/TwitchDownloader",
    ),
    (
        "Instaloader",
        "Instagram posts, stories, highlights and metadata.",
        "MIT",
        "instaloader/instaloader",
    ),
    (
        "spotDL",
        "Spotify playlist metadata and matching audio discovery.",
        "MIT",
        "spotDL/spotify-downloader",
    ),
];

pub fn repository(name: &str) -> Option<String> {
    PACKAGES
        .iter()
        .find(|p| p.0 == name)
        .map(|p| format!("https://github.com/{}", p.3))
}

pub fn registry() -> Vec<Package> {
    PACKAGES
        .iter()
        .enumerate()
        .map(|(index, &(name, description, license, _))| {
            let planned = index == 3 || index >= 6;
            Package {
                name,
                description,
                license,
                planned,
                version: if planned {
                    None
                } else {
                    version(match name {
                        "aria2" => "aria2c",
                        "FFmpeg" => "ffmpeg",
                        _ => name,
                    })
                },
                installable: !planned && cfg!(all(windows, target_arch = "x86_64")),
            }
        })
        .collect()
}

#[test]
fn only_known_repositories_open() {
    assert!(repository("https://example.org").is_none());
    assert_eq!(
        repository("FFmpeg").unwrap(),
        "https://github.com/FFmpeg/FFmpeg"
    );
}

pub fn binary(name: &str) -> PathBuf {
    #[cfg(windows)]
    if let Some(dir) = std::env::var_os("LOCALAPPDATA") {
        let path = PathBuf::from(dir)
            .join("Myriad-DL/tools")
            .join(format!("{name}.exe"));
        if path.is_file() {
            return path;
        }
    }
    PathBuf::from(name)
}

pub fn version(name: &str) -> Option<String> {
    let mut cmd = Command::new(binary(name));
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    let out = cmd
        .arg(if name == "ffmpeg" {
            "-version"
        } else {
            "--version"
        })
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let line = String::from_utf8_lossy(&out.stdout);
    Some(
        line.lines()
            .next()?
            .trim_start_matches("aria2 version ")
            .trim_start_matches("ffmpeg version ")
            .split_whitespace()
            .next()?
            .to_owned(),
    )
}

#[cfg(all(windows, target_arch = "x86_64"))]
pub fn install(name: &str) -> Result<(), String> {
    use serde_json::Value;
    use sha2::{Digest, Sha256};
    use std::{
        io::{Read, Write},
        time::Duration,
    };
    let name = match name {
        "aria2" => "aria2c",
        "n_m3u8dl-re" => "N_m3u8DL-RE",
        name => name,
    };
    let (repo, asset) = match name {
        "aria2c" => ("aria2/aria2", "aria2-1.37.0-win-64bit-build1.zip"),
        "N_m3u8DL-RE" => (
            "nilaoda/N_m3u8DL-RE",
            "N_m3u8DL-RE_v0.6.0-beta_win-x64_20260629.zip",
        ),
        "yt-dlp" => ("yt-dlp/yt-dlp", "yt-dlp.exe"),
        "gallery-dl" => ("gdl-org/builds", "gallery-dl_windows.exe"),
        "ffmpeg" => ("yt-dlp/FFmpeg-Builds", "ffmpeg-master-latest-win64-gpl.zip"),
        _ => return Err("Unknown package.".into()),
    };
    static INSTALLING: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _guard = INSTALLING
        .try_lock()
        .map_err(|_| "Another installation is running.")?;
    let dir =
        PathBuf::from(std::env::var_os("LOCALAPPDATA").ok_or("Missing application data folder.")?)
            .join("Myriad-DL/tools");
    std::fs::create_dir_all(&dir).map_err(|_| "Could not create the tools folder.")?;
    let client = reqwest::blocking::Client::builder()
        .user_agent("Myriad-DL/0.1.0")
        .https_only(true)
        .timeout(Duration::from_secs(300))
        .build()
        .map_err(|_| "Network initialization failed.")?;
    let release: Value = client
        .get(format!(
            "https://api.github.com/repos/{repo}/releases/{}",
            if name == "N_m3u8DL-RE" {
                "tags/v0.6.0-beta"
            } else {
                "latest"
            }
        ))
        .send()
        .and_then(|r| r.error_for_status())
        .and_then(|r| r.json())
        .map_err(|_| "Could not retrieve the upstream release.")?;
    let file = release["assets"]
        .as_array()
        .and_then(|items| items.iter().find(|f| f["name"] == asset))
        .ok_or("Missing release asset.")?;
    let digest = if name == "aria2c" {
        // Microsoft WinGet manifest for aria2.aria2 1.37.0, x64.
        "sha256:67d015301eef0b612191212d564c5bb0a14b5b9c4796b76454276a4d28d9b288"
    } else {
        file["digest"].as_str().ok_or("Missing release checksum.")?
    };
    let url = file["browser_download_url"]
        .as_str()
        .filter(|url| url.starts_with(&format!("https://github.com/{repo}/releases/download/")))
        .ok_or("Unexpected download location.")?;
    let mut response = client
        .get(url)
        .send()
        .and_then(|r| r.error_for_status())
        .map_err(|_| "Download failed.")?;
    let mut temp =
        tempfile::NamedTempFile::new_in(&dir).map_err(|_| "Cannot create temporary file.")?;
    let mut hash = Sha256::new();
    let mut buffer = [0; 65536];
    loop {
        let n = response
            .read(&mut buffer)
            .map_err(|_| "Download interrupted.")?;
        if n == 0 {
            break;
        }
        hash.update(&buffer[..n]);
        temp.write_all(&buffer[..n])
            .map_err(|_| "Could not save package.")?;
    }
    if digest != format!("sha256:{:x}", hash.finalize()) {
        return Err("Package checksum mismatch.".into());
    }
    if asset.ends_with(".zip") {
        let mut zip = zip::ZipArchive::new(temp.reopen().map_err(|_| "Could not reopen archive.")?)
            .map_err(|_| "Invalid FFmpeg archive.")?;
        let executables = match name {
            "ffmpeg" => &["ffprobe.exe", "ffmpeg.exe"][..],
            "aria2c" => &["aria2c.exe"][..],
            _ => &["N_m3u8DL-RE.exe"][..],
        };
        for exe in executables {
            let index = zip
                .file_names()
                .position(|f| f.is_ok_and(|name| name.rsplit('/').next() == Some(*exe)))
                .ok_or("Missing archive component.")?;
            let mut input = zip.by_index(index).map_err(|_| "Could not read archive.")?;
            let mut output = tempfile::NamedTempFile::new_in(&dir)
                .map_err(|_| "Could not prepare installation.")?;
            std::io::copy(&mut input, &mut output).map_err(|_| "Could not extract FFmpeg.")?;
            output
                .persist(dir.join(exe))
                .map_err(|_| "Close active downloads before updating.")?;
        }
    } else {
        temp.persist(dir.join(format!("{name}.exe")))
            .map_err(|_| "Close active downloads before updating.")?;
    }
    version(name).ok_or("The installed tool did not start.")?;
    Ok(())
}

#[cfg(not(all(windows, target_arch = "x86_64")))]
pub fn install(_: &str) -> Result<(), String> {
    Err("Install this tool through your system package manager.".into())
}
