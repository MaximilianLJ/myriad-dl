use super::{available, folder, packages, Engine, Request, Source};
use std::{
    path::{Path, PathBuf},
    process::Command,
};
use url::Url;

pub fn supported(engine: Engine) -> bool {
    matches!(
        engine,
        Engine::PatreonDl | Engine::Instaloader | Engine::TwitchDownloaderCli | Engine::Spotdl
    )
}

fn route(url: &str) -> Option<Source> {
    let parsed = Url::parse(url).ok()?;
    let host = parsed.host_str()?;
    let segments: Vec<_> = parsed.path_segments()?.filter(|s| !s.is_empty()).collect();
    if segments.iter().any(|s| {
        !s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_-.".contains(&b))
    }) {
        return None;
    }
    let (engine, name, account, kinds) = match (host, segments.as_slice()) {
        ("patreon.com" | "www.patreon.com", ["posts" | "collection", id]) => (
            Engine::PatreonDl,
            *id,
            None,
            vec!["Photos", "Videos", "Audio", "Other attachments"],
        ),
        (
            "patreon.com" | "www.patreon.com",
            [creator, "posts"] | ["c" | "cw", creator, "posts"],
        ) => (
            Engine::PatreonDl,
            *creator,
            Some(*creator),
            vec!["Photos", "Videos", "Audio", "Other attachments"],
        ),
        ("instagram.com" | "www.instagram.com", ["p" | "reel" | "tv", id]) => (
            Engine::Instaloader,
            *id,
            None,
            vec!["Photos", "Videos", "Metadata"],
        ),
        ("instagram.com" | "www.instagram.com", [user])
            if !matches!(
                *user,
                "accounts" | "explore" | "reels" | "stories" | "direct" | "about"
            ) =>
        {
            (
                Engine::Instaloader,
                *user,
                Some(*user),
                vec!["Photos", "Videos", "Metadata"],
            )
        }
        ("twitch.tv" | "www.twitch.tv", ["videos", id])
            if id.bytes().all(|b| b.is_ascii_digit()) =>
        {
            (
                Engine::TwitchDownloaderCli,
                *id,
                None,
                vec!["Videos", "Chat", "Chat render"],
            )
        }
        ("twitch.tv" | "www.twitch.tv", [user, "clip", id]) => (
            Engine::TwitchDownloaderCli,
            *id,
            Some(*user),
            vec!["Videos", "Chat", "Chat render"],
        ),
        ("clips.twitch.tv", [id]) => (
            Engine::TwitchDownloaderCli,
            *id,
            None,
            vec!["Videos", "Chat", "Chat render"],
        ),
        ("open.spotify.com", ["playlist" | "track" | "album", id])
            if id.len() == 22 && id.bytes().all(|b| b.is_ascii_alphanumeric()) =>
        {
            (Engine::Spotdl, *id, None, vec!["Metadata"])
        }
        _ => return None,
    };
    if name.starts_with('-')
        || name.len() > 120
        || url.contains(',')
        || parsed.port().is_some()
        || parsed.scheme() != "https"
    {
        return None;
    }
    let mut clean = parsed.clone();
    clean.set_fragment(None);
    clean.set_query(None);
    Some(Source {
        engine,
        url: clean.to_string(),
        site: host.to_string(),
        platform: super::platform(host).into(),
        title: folder(name),
        account: account.map(str::to_owned),
        types: kinds.into_iter().map(str::to_owned).collect(),
        total: if engine == Engine::Spotdl {
            Some(1)
        } else {
            None
        },
        heights: vec![],
        dated: false,
        collection: matches!(
            segments.first(),
            Some(&("playlist" | "album" | "collection"))
        ) || account.is_some() && engine != Engine::TwitchDownloaderCli,
        playlist: super::playlist(url),
        previews: vec![],
    })
}

pub fn analyze(url: &str, site: &str) -> Result<Option<Source>, String> {
    let Some(mut source) = route(url) else {
        return Ok(None);
    };
    if !available(source.engine.name()) {
        if source.engine == Engine::Spotdl {
            return Err("Install spotDL in Settings to save Spotify metadata.".into());
        }
        return Ok(None);
    }
    source.site = site.into();
    if source.engine == Engine::TwitchDownloaderCli {
        let output = source
            .engine
            .command()
            .args([
                "info",
                "--format",
                "Raw",
                "--banner",
                "false",
                "--log-level",
                "None",
                "--id",
            ])
            .arg(&source.url)
            .output()
            .map_err(|_| "Could not start TwitchDownloaderCLI.")?;
        if !output.status.success() || output.stdout.is_empty() {
            return Err("Twitch could not retrieve this VOD or clip.".into());
        }
        let data = String::from_utf8_lossy(&output.stdout)
            .lines()
            .find_map(|line| {
                serde_json::from_str::<serde_json::Value>(line)
                    .ok()
                    .filter(|v| v.get("data").is_some())
            })
            .ok_or("Invalid Twitch metadata.")?;
        let media = data["data"]
            .get("video")
            .or_else(|| data["data"].get("clip"))
            .filter(|v| v.is_object())
            .ok_or("Twitch VOD or clip unavailable.")?;
        if let Some(title) = super::field(media, &["title"]) {
            source.title = title;
        }
        source.account = super::field(&media["owner"], &["login", "displayName"])
            .or_else(|| super::field(&media["broadcaster"], &["login", "displayName"]))
            .or(source.account);
        if !available("ffmpeg") {
            source.types.retain(|kind| kind == "Chat");
        }
    }
    if source.engine == Engine::Instaloader
        && source.account.is_some()
        && crate::session::instagram().is_some()
    {
        source.types.extend(["Stories".into(), "Highlights".into()]);
    }
    Ok(Some(source))
}

fn files(dir: &Path, output: &mut Vec<PathBuf>) -> Result<(), String> {
    for entry in dir
        .read_dir()
        .map_err(|_| "Cannot read optional package output.")?
    {
        let entry = entry.map_err(|_| "Cannot inspect output file.")?;
        let kind = entry
            .file_type()
            .map_err(|_| "Cannot inspect output file.")?;
        let path = entry.path();
        if entry.file_name().to_string_lossy().starts_with('.')
            || entry.file_name() == "status-cache.json"
        {
            continue;
        }
        if kind.is_dir() {
            files(&path, output)?;
        } else if kind.is_file()
            && !matches!(
                path.extension().and_then(|s| s.to_str()),
                Some("part" | "tmp" | "log" | "sqlite" | "db")
            )
        {
            output.push(path);
        }
    }
    Ok(())
}

pub fn download(
    request: &Request,
    directory: &Path,
    mut run: impl FnMut(Command) -> Result<(), String>,
    mut record: impl FnMut(&Path) -> Result<(), String>,
) -> Result<Vec<PathBuf>, String> {
    let mut source = route(&request.source.url)
        .filter(|s| s.engine == request.source.engine)
        .ok_or("Unsupported source for this integration.")?;
    if source.engine == Engine::Instaloader
        && source.account.is_some()
        && crate::session::instagram().is_some()
    {
        source.types.extend(["Stories".into(), "Highlights".into()]);
    }
    if request
        .types
        .iter()
        .any(|kind| !source.types.contains(kind))
    {
        return Err("Unsupported optional media selection.".into());
    }
    let selected = |kind: &str| request.types.iter().any(|t| t == kind);
    let all = request.types.is_empty();
    let mut cmd = source.engine.command();
    let mut output = Vec::new();
    let name = &source.title;
    match source.engine {
        Engine::Spotdl => {
            let path = directory.join(format!("{name}.spotdl"));
            if path.exists() {
                return Err("File already exists. Choose another destination.".into());
            }
            cmd.args([
                "save",
                &source.url,
                "--preload",
                "--audio",
                "youtube",
                "--save-file",
            ])
            .arg(&path);
            run(cmd)?;
            if !path.is_file() {
                return Err("spotDL did not produce a metadata manifest.".into());
            }
            output.push(path);
        }
        Engine::TwitchDownloaderCli => {
            let chat = directory.join(format!("{name}.chat.json"));
            let render = selected("Chat render");
            if render && !available("ffmpeg") {
                return Err("Install FFmpeg to render chat.".into());
            }
            if selected("Videos") || all && request.source.types.iter().any(|t| t == "Videos") {
                let video = directory.join(format!("{name}.mp4"));
                if video.exists() {
                    return Err("File already exists. Choose another destination.".into());
                }
                let action = if source.url.contains("/videos/") {
                    "videodownload"
                } else {
                    "clipdownload"
                };
                if !available("ffmpeg") {
                    return Err("Install FFmpeg for Twitch videos.".into());
                }
                cmd.args([
                    action,
                    "--id",
                    &source.url,
                    "--collision",
                    "Exit",
                    "--output",
                ])
                .arg(&video)
                .arg("--ffmpeg-path")
                .arg(packages::binary("ffmpeg"));
                run(cmd)?;
                output.push(video);
            }
            if selected("Chat") || render || all && request.source.types.len() == 1 {
                if chat.exists() && !render {
                    return Err("File already exists. Choose another destination.".into());
                }
                if !chat.exists() {
                    let mut command = source.engine.command();
                    command
                        .args([
                            "chatdownload",
                            "--id",
                            &source.url,
                            "--collision",
                            "Exit",
                            "--output",
                        ])
                        .arg(&chat);
                    run(command)?;
                }
                output.push(chat.clone());
            }
            if render {
                let video = directory.join(format!("{name}.chat.mp4"));
                if video.exists() {
                    return Err("File already exists. Choose another destination.".into());
                }
                let mut render = source.engine.command();
                render
                    .args(["chatrender", "--offline", "--collision", "Exit", "--input"])
                    .arg(&chat)
                    .arg("--output")
                    .arg(&video)
                    .arg("--ffmpeg-path")
                    .arg(packages::binary("ffmpeg"));
                run(render)?;
                output.push(video);
            }
        }
        Engine::Instaloader => {
            let dest = directory.join("Instagram").join(name);
            std::fs::create_dir_all(&dest).map_err(|_| "Cannot create Instagram folder.")?;
            cmd.args([
                "--quiet",
                "--sanitize-paths",
                "--no-profile-pic",
                "--no-video-thumbnails",
                "--no-compress-json",
                "--no-resume",
                "--dirname-pattern",
            ])
            .arg(dest.to_string_lossy().replace('{', "{{").replace('}', "}}"));
            let stories = selected("Stories") || selected("Highlights");
            if let Some((username, file)) = crate::session::instagram() {
                cmd.args(["--login", &username, "--sessionfile", &file]);
            }
            if selected("Stories") {
                cmd.arg("--stories");
            }
            if selected("Highlights") {
                cmd.arg("--highlights");
            }
            if stories && !selected("Videos") && !selected("Photos") && !selected("Metadata") {
                cmd.arg("--no-posts");
            }
            if !all && !stories && !selected("Videos") {
                cmd.arg("--no-videos");
            }
            if !all && !stories && !selected("Photos") {
                cmd.arg("--no-pictures");
            }
            if !all && !stories && !selected("Metadata") {
                cmd.args(["--no-metadata-json", "--no-captions"]);
            }
            if source.account.is_some() {
                cmd.arg(name);
            } else {
                cmd.arg("--").arg(format!("-{name}"));
            }
            run(cmd)?;
            files(&dest, &mut output)?;
            output.retain(|path| {
                let ext = path
                    .extension()
                    .and_then(|s| s.to_str())
                    .unwrap_or_default()
                    .to_ascii_lowercase();
                let kind = if matches!(ext.as_str(), "json" | "txt") {
                    "Metadata"
                } else {
                    super::kind(&ext)
                };
                all || stories || selected(kind)
            });
        }
        Engine::PatreonDl => {
            let dest = directory.join("Patreon").join(name);
            std::fs::create_dir_all(&dest).map_err(|_| "Cannot create Patreon folder.")?;
            let config = patreon_config(request)?;
            cmd.args(["--no-prompt", "--log-level", "info", "--config-file"])
                .arg(config.path())
                .arg("--out-dir")
                .arg(&dest);
            if available("ffmpeg") {
                cmd.arg("--ffmpeg").arg(packages::binary("ffmpeg"));
            }
            cmd.arg(&source.url);
            run(cmd)?;
            files(&dest, &mut output)?;
        }
        _ => return Err("Unsupported optional engine.".into()),
    }
    for path in &output {
        if !path.is_file() {
            return Err("The integration did not produce the expected file.".into());
        }
        record(path)?;
    }
    Ok(output)
}

fn patreon_config(request: &Request) -> Result<tempfile::NamedTempFile, String> {
    use std::io::Write;
    let mut temp =
        tempfile::NamedTempFile::new().map_err(|_| "Cannot prepare Patreon settings.")?;
    let mut types = Vec::new();
    for (name, kind) in [
        ("Photos", "image"),
        ("Videos", "video"),
        ("Audio", "audio"),
        ("Other attachments", "attachment"),
    ] {
        if request.types.is_empty() || request.types.iter().any(|t| t == name) {
            types.push(kind);
        }
    }
    write!(temp,"[include]\nlocked.content=false\nprotected.media=false\npreview.media=false\ncontent.media={}\ncampaign.info=false\ncontent.info=false\ncomments=false\n[output]\ncontent.file.exists.action=skip\n",types.join(","))
        .map_err(|_|"Cannot write Patreon settings.")?;
    Ok(temp)
}

#[test]
fn routes_only_known_hosts_and_targets() {
    for (url, engine) in [
        ("https://www.patreon.com/c/example/posts", Engine::PatreonDl),
        ("https://www.instagram.com/p/ABC_123/", Engine::Instaloader),
        (
            "https://www.twitch.tv/videos/123",
            Engine::TwitchDownloaderCli,
        ),
        (
            "https://open.spotify.com/playlist/abcdefghijklmnopqrstuv",
            Engine::Spotdl,
        ),
    ] {
        assert!(route(url).is_some_and(|s| s.engine == engine));
    }
    assert!(route("https://www.instagram.com.example.org/p/abc").is_none());
    assert!(route("https://www.instagram.com/--login").is_none());
    assert!(route("https://www.patreon.com/posts/123,https://example.org").is_none());
}

#[test]
fn metadata_and_chat_use_the_requested_output() {
    let dir = tempfile::tempdir().unwrap();
    for (url, selection, operation, expected) in [
        (
            "https://open.spotify.com/playlist/abcdefghijklmnopqrstuv",
            "Metadata",
            "save",
            "abcdefghijklmnopqrstuv.spotdl",
        ),
        (
            "https://www.twitch.tv/videos/123",
            "Chat",
            "chatdownload",
            "123.chat.json",
        ),
    ] {
        let request = Request {
            source_folder: false,
            playlist_folder: false,
            planned: false,
            source: route(url).unwrap(),
            directory: dir.path().to_owned(),
            subfolder: false,
            types: vec![selection.into()],
            format: String::new(),
            height: None,
            after: String::new(),
            before: String::new(),
        };
        let files = download(
            &request,
            dir.path(),
            |cmd| {
                let args: Vec<_> = cmd.get_args().collect();
                assert_eq!(args[0], operation);
                assert_eq!(
                    Path::new(args.last().unwrap()).file_name().unwrap(),
                    expected
                );
                std::fs::write(dir.path().join(expected), b"[]").unwrap();
                Ok(())
            },
            |path| {
                assert!(path.is_file());
                Ok(())
            },
        )
        .unwrap();
        assert_eq!(files, [dir.path().join(expected)]);
        assert!(download(
            &request,
            dir.path(),
            |_| panic!("Unexpected overwrite"),
            |_| Ok(())
        )
        .is_err());
    }
}
