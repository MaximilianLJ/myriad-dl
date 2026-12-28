use std::{path::PathBuf, process::Command};

#[derive(serde::Serialize)]
pub struct Package {
    name: &'static str,
    description: &'static str,
    license: &'static str,
    pub version: Option<String>,
    pub location: String,
    pub name_key: String,
    managed: bool,
    update: Option<String>,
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
        "Accessible Patreon creator posts and media. Requires Node.js and npm.",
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
        "Spotify metadata and candidate YouTube links in a .spotdl file.",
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
    std::thread::scope(|scope| {
        PACKAGES
            .iter()
            .enumerate()
            .map(|(index, &(name, description, license, _))| {
                scope.spawn(move || {
                    let planned = index >= 3 && !cfg!(all(windows, target_arch = "x86_64"));
                    let executable = match name {
                        "aria2" => "aria2c",
                        "FFmpeg" => "ffmpeg",
                        "Patreon-DL" => "patreon-dl",
                        "Instaloader" => "instaloader",
                        "spotDL" => "spotdl",
                        _ => name,
                    };
                    let version = if planned { None } else { version(executable) };
                    let location = binary(executable).display().to_string();
                    Package {
                        name,
                        description,
                        license,
                        planned,
                        managed: binary(executable).starts_with(
                            crate::history::data_dir().unwrap_or_default().join("tools"),
                        ) || executable == "patreon-dl" && !binary(executable).is_file(),
                        location,
                        name_key: name.to_ascii_lowercase(),
                        update: None,
                        version,
                        installable: !planned && cfg!(all(windows, target_arch = "x86_64")),
                    }
                })
            })
            .collect::<Vec<_>>()
            .into_iter()
            .map(|task| task.join().unwrap())
            .collect()
    })
}

#[cfg(all(windows, target_arch = "x86_64"))]
pub fn check_updates(mut packages: Vec<Package>) -> Vec<Package> {
    std::thread::scope(|scope| {
        for package in &mut packages {
            let Some(current) = package.version.clone() else {
                continue;
            };
            let repo = match package.name {
                "yt-dlp" => "yt-dlp/yt-dlp",
                "gallery-dl" => "mikf/gallery-dl",
                _ => continue,
            };
            scope.spawn(move || {
                let latest = reqwest::blocking::Client::builder()
                    .user_agent("Myriad-DL")
                    .timeout(std::time::Duration::from_secs(8))
                    .build()
                    .ok()
                    .and_then(|client| {
                        client
                            .get(format!(
                                "https://api.github.com/repos/{repo}/releases/latest"
                            ))
                            .send()
                            .ok()
                    })
                    .and_then(|r| r.json::<serde_json::Value>().ok())
                    .and_then(|v| {
                        v["tag_name"]
                            .as_str()
                            .map(|s| s.trim_start_matches('v').to_owned())
                    });
                if let Some(latest) = latest {
                    if newer(&latest, &current) {
                        package.update = Some(latest);
                    }
                }
            });
        }
    });
    packages
}

#[cfg(not(all(windows, target_arch = "x86_64")))]
pub fn check_updates(packages: Vec<Package>) -> Vec<Package> {
    packages
}

#[cfg(any(test, all(windows, target_arch = "x86_64")))]
fn newer(latest: &str, current: &str) -> bool {
    let parts = |v: &str| {
        v.split('.')
            .map(|s| s.parse::<u32>())
            .collect::<Result<Vec<_>, _>>()
            .ok()
    };
    matches!((parts(latest),parts(current)),(Some(a),Some(b)) if a>b)
}

#[cfg(any(test, all(windows, target_arch = "x86_64")))]
fn app_release(releases: &serde_json::Value, current: &str) -> Option<(Vec<u32>, String, String)> {
    let parse = |tag: &str| {
        let mut parts = tag
            .trim_start_matches('v')
            .split('.')
            .map(|s| s.parse::<u32>())
            .collect::<Result<Vec<_>, _>>()
            .ok()?;
        if !(2..=3).contains(&parts.len()) {
            return None;
        }
        parts.resize(3, 0);
        Some(parts)
    };
    let current = parse(current)?;
    releases
        .as_array()?
        .iter()
        .filter_map(|release| {
            let tag = release["tag_name"].as_str()?;
            let parts = parse(tag)?;
            if parts <= current || release["draft"] != false || !tag.starts_with('v') {
                return None;
            }
            let name = format!(
                "Myriad-DL_{}.{}.{}_x64-setup.exe",
                parts[0], parts[1], parts[2]
            );
            release["assets"].as_array()?.iter().find(|asset| {
                asset["name"] == name
                    && asset["digest"]
                        .as_str()
                        .is_some_and(|s| s.starts_with("sha256:"))
            })?;
            Some((parts, tag.into(), name))
        })
        .max_by(|a, b| a.0.cmp(&b.0))
}

#[cfg(all(windows, target_arch = "x86_64"))]
pub fn app_update(install: Option<String>) -> Result<Option<String>, String> {
    let exe = std::env::current_exe().map_err(|_| "Cannot locate the installation.")?;
    if !exe.with_file_name("uninstall.exe").is_file() {
        return Err("Use the release page for portable builds.".into());
    }
    let repo = "MaximilianLJ/myriad-dl";
    let releases = reqwest::blocking::Client::builder()
        .user_agent("Myriad-DL")
        .https_only(true)
        .timeout(std::time::Duration::from_secs(12))
        .build()
        .and_then(|client| {
            client
                .get(format!("https://api.github.com/repos/{repo}/releases"))
                .send()
        })
        .and_then(|r| r.error_for_status())
        .and_then(|r| r.json())
        .map_err(|_| "Could not check GitHub for updates.")?;
    let Some((_, tag, asset)) = app_release(&releases, env!("CARGO_PKG_VERSION")) else {
        return Ok(None);
    };
    if let Some(expected) = install {
        if expected != tag {
            return Err("Release changed. Check for updates again.".into());
        }
        let dir = crate::history::data_dir()?.join("updates");
        std::fs::create_dir_all(&dir).map_err(|_| "Cannot prepare the installer.")?;
        let installer = fetch_asset(&dir, repo, &format!("tags/{tag}"), &asset)?;
        let path = dir.join(asset);
        installer
            .persist(&path)
            .map_err(|_| "Cannot save the verified installer.")?;
        Command::new(path)
            .args(["/S", "/UPDATE", "/R"])
            .spawn()
            .map_err(|_| "Cannot start the installer.")?;
    }
    Ok(Some(tag))
}

#[test]
fn selects_newest_valid_installer_including_short_tags() {
    let releases = serde_json::json!([
        {"tag_name":"v0.2","draft":false,"assets":[{"name":"Myriad-DL_0.2.0_x64-setup.exe","digest":"sha256:abc"}]},
        {"tag_name":"v0.3","draft":true,"assets":[{"name":"Myriad-DL_0.3.0_x64-setup.exe","digest":"sha256:abc"}]},
        {"tag_name":"v0.9","draft":false,"assets":[]}
    ]);
    assert_eq!(app_release(&releases, "0.1.5").unwrap().1, "v0.2");
    assert!(app_release(&releases, "0.2.0").is_none());
}

#[test]
fn compares_versions_numerically() {
    assert!(newer("2026.10.1", "2026.9.4"));
    assert!(!newer("1.2.3", "1.2.3"));
    assert!(!newer("1.2.3", "unknown"));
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
    let file = if cfg!(windows) {
        format!("{name}.exe")
    } else {
        name.into()
    };
    let mut dirs: Vec<_> = std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default())
        .filter(|p| p.is_absolute())
        .collect();
    #[cfg(windows)]
    {
        for (env, folder) in [
            ("LOCALAPPDATA", "Microsoft/WinGet/Links"),
            ("USERPROFILE", "scoop/shims"),
            ("USERPROFILE", ".local/bin"),
            ("ProgramData", "chocolatey/bin"),
            ("ProgramFiles", "ffmpeg/bin"),
            ("LOCALAPPDATA", "Myriad-DL/tools"),
        ] {
            if let Some(root) = std::env::var_os(env) {
                dirs.push(PathBuf::from(root).join(folder));
            }
        }
        for (env, folder) in [("APPDATA", "Python"), ("LOCALAPPDATA", "Programs/Python")] {
            if let Some(root) = std::env::var_os(env) {
                if let Ok(versions) = PathBuf::from(root).join(folder).read_dir() {
                    dirs.extend(
                        versions
                            .flatten()
                            .filter(|e| e.file_name().to_string_lossy().starts_with("Python"))
                            .map(|e| e.path().join("Scripts")),
                    );
                }
            }
        }
    }
    #[cfg(not(windows))]
    if let Some(root) = std::env::var_os("HOME") {
        dirs.push(PathBuf::from(root).join(".local/bin"));
    }
    dirs.into_iter()
        .map(|p| p.join(&file))
        .find(|p| p.is_file())
        .unwrap_or_else(|| PathBuf::from(name))
}

pub(crate) fn command(name: &str) -> Command {
    let mut cmd = if name == "patreon-dl" && !binary(name).is_file() {
        let mut node = Command::new("node");
        let root = crate::history::data_dir()
            .unwrap_or_default()
            .join("tools/patreon");
        let managed = root.join("node_modules/patreon-dl/bin/patreon-dl.js");
        let external = std::env::var_os("APPDATA")
            .map(|p| PathBuf::from(p).join("npm/node_modules/patreon-dl/bin/patreon-dl.js"));
        node.arg(external.filter(|p| p.is_file()).unwrap_or(managed));
        node
    } else {
        Command::new(binary(name))
    };
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    cmd
}

pub fn version(name: &str) -> Option<String> {
    let mut cmd = command(name);
    if name != "patreon-dl" && !std::path::Path::new(cmd.get_program()).is_file() {
        return None;
    }
    let out = cmd
        .arg(match name {
            "ffmpeg" => "-version",
            "patreon-dl" => "--help",
            _ => "--version",
        })
        .output()
        .ok()?;
    let line = String::from_utf8_lossy(if name == "TwitchDownloaderCLI" && out.stdout.is_empty() {
        &out.stderr
    } else {
        &out.stdout
    });
    if !out.status.success()
        && !(name == "TwitchDownloaderCLI" && line.starts_with("TwitchDownloaderCLI "))
    {
        return None;
    }
    Some(
        line.lines()
            .find(|l| !l.trim().is_empty())?
            .trim_start_matches("patreon-dl v")
            .trim_start_matches("TwitchDownloaderCLI ")
            .trim_start_matches("aria2 version ")
            .trim_start_matches("ffmpeg version ")
            .split_whitespace()
            .next()?
            .split('+')
            .next()?
            .to_owned(),
    )
}

#[cfg(all(windows, target_arch = "x86_64"))]
pub fn install(name: &str) -> Result<(), String> {
    let name = match name {
        "twitchdownloadercli" => "TwitchDownloaderCLI",
        "aria2" => "aria2c",
        "n_m3u8dl-re" => "N_m3u8DL-RE",
        name => name,
    };
    static INSTALLING: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _guard = INSTALLING
        .try_lock()
        .map_err(|_| "Another installation is running.")?;
    let dir = crate::history::data_dir()?.join("tools");
    if version(name).is_some() && !binary(name).starts_with(&dir) && name != "patreon-dl" {
        return Err("Update this installation through its package manager.".into());
    }
    std::fs::create_dir_all(&dir).map_err(|_| "Could not create the tools folder.")?;
    if name == "patreon-dl" {
        return install_patreon(&dir);
    }
    let (repo, asset) = match name {
        "TwitchDownloaderCLI" => (
            "lay295/TwitchDownloader",
            "TwitchDownloaderCLI-1.56.7-Windows-x64.zip",
        ),
        "instaloader" => (
            "instaloader/instaloader",
            "instaloader-v4.16.1-windows-standalone.zip",
        ),
        "spotdl" => ("spotDL/spotify-downloader", "spotdl-4.6.0-win32.exe"),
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
    let tag = match name {
        "N_m3u8DL-RE" => "tags/v0.6.0-beta",
        "TwitchDownloaderCLI" => "tags/1.56.7",
        "instaloader" => "tags/v4.16.1",
        "spotdl" => "tags/v4.6.0",
        _ => "latest",
    };
    let temp = fetch_asset(&dir, repo, tag, asset)?;
    if asset.ends_with(".zip") {
        let mut zip = zip::ZipArchive::new(temp.reopen().map_err(|_| "Could not reopen archive.")?)
            .map_err(|_| "Invalid package archive.")?;
        let executables = match name {
            "ffmpeg" => &["ffprobe.exe", "ffmpeg.exe"][..],
            "aria2c" => &["aria2c.exe"][..],
            "TwitchDownloaderCLI" => &["TwitchDownloaderCLI.exe"][..],
            "instaloader" => &["instaloader.exe"][..],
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
            std::io::copy(&mut input, &mut output).map_err(|_| "Could not extract package.")?;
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

#[cfg(all(windows, target_arch = "x86_64"))]
fn fetch_asset(
    dir: &std::path::Path,
    repo: &str,
    tag: &str,
    asset: &str,
) -> Result<tempfile::NamedTempFile, String> {
    use serde_json::Value;
    use sha2::{Digest, Sha256};
    use std::{
        io::{Read, Write},
        time::Duration,
    };
    let client = reqwest::blocking::Client::builder()
        .user_agent(concat!("Myriad-DL/", env!("CARGO_PKG_VERSION")))
        .https_only(true)
        .timeout(Duration::from_secs(300))
        .build()
        .map_err(|_| "Network initialization failed.")?;
    let release: Value = client
        .get(format!(
            "https://api.github.com/repos/{repo}/releases/{tag}"
        ))
        .send()
        .and_then(|r| r.error_for_status())
        .and_then(|r| r.json())
        .map_err(|_| "Could not retrieve the upstream release.")?;
    let file = release["assets"]
        .as_array()
        .and_then(|items| items.iter().find(|f| f["name"] == asset))
        .ok_or("Missing release asset.")?;
    let digest = if repo == "aria2/aria2" {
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
        tempfile::NamedTempFile::new_in(dir).map_err(|_| "Cannot create temporary file.")?;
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
    Ok(temp)
}

#[cfg(all(windows, target_arch = "x86_64"))]
fn install_patreon(dir: &std::path::Path) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    let temp = tempfile::tempdir_in(dir).map_err(|_| "Cannot prepare Patreon-DL.")?;
    let root = temp.path().join("install");
    std::fs::create_dir(&root).map_err(|_| "Cannot create Patreon-DL directory.")?;
    std::fs::write(
        root.join("package.json"),
        include_str!("../patreon/package.json"),
    )
    .map_err(|_| "Cannot prepare npm manifest.")?;
    std::fs::write(
        root.join("package-lock.json"),
        include_str!("../patreon/package-lock.json"),
    )
    .map_err(|_| "Cannot prepare npm lockfile.")?;
    let status = Command::new("npm.cmd")
        .creation_flags(0x08000000)
        .current_dir(&root)
        .args([
            "ci",
            "--ignore-scripts",
            "--no-audit",
            "--no-fund",
            "--registry=https://registry.npmjs.org/",
        ])
        .output()
        .map_err(|_| "Patreon-DL requires Node.js and npm on PATH.")?;
    if !status.status.success() {
        return Err("Patreon-DL installation failed. Check npm access and Node.js version.".into());
    }
    // domutils 4 removed this re-export, which cheerio-select 2 still uses.
    let adapter = root.join("node_modules/domutils/dist/index.js");
    let mut exports =
        std::fs::read_to_string(&adapter).map_err(|_| "Missing Patreon DOM adapter.")?;
    exports.push_str("\nexport { isTag } from \"domhandler\";\n");
    std::fs::write(&adapter, exports).map_err(|_| "Cannot prepare the Patreon DOM adapter.")?;
    let abi = Command::new("node")
        .creation_flags(0x08000000)
        .args(["-p", "process.versions.modules"])
        .output()
        .map_err(|_| "Node.js is required.")?;
    let abi = String::from_utf8_lossy(&abi.stdout);
    let abi = abi.trim();
    if !matches!(abi, "127" | "137" | "141" | "147") {
        return Err("Use Node.js 22, 24, 25 or 26 x64 for Patreon-DL.".into());
    }
    let archive = fetch_asset(
        &root,
        "WiseLibs/better-sqlite3",
        "tags/v12.11.1",
        &format!("better-sqlite3-v12.11.1-node-v{abi}-win32-x64.tar.gz"),
    )?;
    let sqlite = root.join("node_modules/better-sqlite3");
    let extract = Command::new("tar.exe")
        .creation_flags(0x08000000)
        .current_dir(&sqlite)
        .arg("-xf")
        .arg(archive.path())
        .arg("build/Release/better_sqlite3.node")
        .output()
        .map_err(|_| "Cannot start Windows tar.")?;
    if !extract.status.success() {
        return Err("Cannot extract the SQLite binding.".into());
    }
    drop(archive);
    let binding = Command::new("node")
        .creation_flags(0x08000000)
        .current_dir(&root)
        .args(["-e", "new (require('better-sqlite3'))(':memory:').close(); if (require('cheerio').load('<p>ok</p>')('p').text() !== 'ok') process.exit(1)"])
        .output()
        .map_err(|_| "Cannot test the SQLite binding.")?;
    if !binding.status.success() {
        return Err("Patreon-DL requires a compatible Node.js x64 installation.".into());
    }
    let check = Command::new("node")
        .creation_flags(0x08000000)
        .arg(root.join("node_modules/patreon-dl/bin/patreon-dl.js"))
        .arg("--help")
        .output()
        .map_err(|_| "Cannot start Node.js.")?;
    if !check.status.success() {
        return Err("Patreon-DL failed its startup check.".into());
    }
    let target = dir.join("patreon");
    let backup = temp.path().join("previous");
    if target.exists() {
        std::fs::rename(&target, &backup)
            .map_err(|_| "Close active Patreon downloads before updating.")?;
    }
    if std::fs::rename(&root, &target).is_err() {
        if backup.exists() && std::fs::rename(&backup, &target).is_err() {
            let saved = temp.keep();
            return Err(format!(
                "Previous installation preserved in {}.",
                saved.display()
            ));
        }
        return Err("Cannot install Patreon-DL.".into());
    }
    Ok(())
}

#[cfg(not(all(windows, target_arch = "x86_64")))]
pub fn install(_: &str) -> Result<(), String> {
    Err("Install this tool through your system package manager.".into())
}
