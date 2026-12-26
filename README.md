# Myriad-DL

A desktop interface for downloading media you have permission to save. Windows 11 x64 is the primary target.

## Updating

In an installed Windows copy, go to Settings and select Check for app updates. Myriad-DL checks GitHub releases including prereleases. Select Update to verify the installer against GitHub’s SHA-256 digest and open it. For portable copies, download a new archive from [Releases](https://github.com/MaximilianLJ/myriad-dl/releases).

## Downloading

Choose **Default format** in Settings for yt-dlp downloads. Select Original, MP3, M4A, FLAC, WAV, Opus, MP4, WebM or MKV. Audio formats extract the audio track. Conversion requires FFmpeg. Set Preferred video quality to choose a target resolution for yt-dlp. The engine selects the best resolution at or below the target or the lowest available if none qualify. Use Format on the Download page to override the default for a source or batch.

Myriad-DL checks PATH, common Windows installation folders and its own tools directory. Open Settings to review detected versions and install missing tools. Check for updates compares yt-dlp and gallery-dl with upstream releases on Windows. Use the original package manager for system installations. The interactive Windows installer offers unchecked options for missing integrations. Myriad-DL checks the upstream release digest and stores installed tools under `%LOCALAPPDATA%\Myriad-DL\tools`. Audio extraction requires FFmpeg.

Paste one or more HTTP or HTTPS links. Click a platform heading to collapse the group. Playlists have their own group and inclusion checkboxes. Select a preview to customize a source. YouTube and X previews use public thumbnail URLs when available.

Myriad-DL scans up to two collections at a time. The first results appear while discovery continues. Date and media filters affect the plan. A plus sign marks a partial count. Click Download to start up to two transfers while discovery continues. Settings lets you disable collection warnings.

In Settings, enable Create Myriad-DL folder to put new downloads inside a Myriad-DL folder at the selected destination. The app creates it when a download starts and reuses an existing Myriad-DL destination. Enable Create source folder and Create account folder for `Destination/Platform/Account`. For playlists, choose Create playlist folder instead of Create account folder for `Destination/Platform/Playlist`. Without a source folder, the playlist goes directly inside the destination. Clear Downloads removes the prepared sources. Clear Queue cancels active transfers and removes queue entries. The speed limit applies per transfer to yt-dlp, gallery-dl, aria2 and N_m3u8DL-RE. Zero means unlimited. Windows GPU acceleration controls WebView2 rendering and takes effect on restart.

Search History by file, account or source and filter by category. Delete and Clear history remove records. Use the … menu to copy a path or permanently delete a file after confirmation. Settings scans for media players, including registered Screenbox installations on Windows. FFmpeg and ffprobe provide thumbnails and durations.

Optional Windows integrations include aria2 for direct attachments and N_m3u8DL-RE for HLS and DASH manifests. Install FFmpeg for stream merging. The stream adapter expects MP4 output.

Install the following tools individually in Settings or with `tools install`.

- **Patreon-DL** handles accessible posts, collections and creator feeds. Install Node.js 22, 24, 25 or 26 x64 with npm first. The adapter excludes locked and protected media.
- **TwitchDownloaderCLI** handles VODs, clips and chat. Select Chat for JSON or Chat render for a video with FFmpeg.
- **Instaloader** handles Instagram posts and profiles. Stories and highlights require an existing authorized session. Select only your own trusted `session-USERNAME` file in Settings.
- **spotDL** saves Spotify track, album or playlist metadata with candidate YouTube matches in a `.spotdl` manifest. The adapter saves links and metadata.

Settings supports [custom themes](docs/THEMES.md) and opt-in Firefox profiles. Automatic mode retries failed X discovery with Firefox and then Chrome. Select No browser to disable browser access. Choose Firefox and a profile to let supported engines retry sign-in requests automatically. Myriad-DL selects a single detected profile automatically. You can also import an existing Netscape cookie file for the current launch. Myriad-DL keeps the selection in memory and delegates cookie handling to the engines. yt-dlp can update the selected cookie file. Clear session disables access for subsequent operations.

## Command line

The standalone Windows CLI is built with `cargo build -p myriad-cli --release` and distributed as `cli/myriad-dl.exe`. The desktop and CLI share package installations, history and queue status. Run the CLI from its own directory or add it to PATH.

```sh
myriad-dl analyze <url> --json
myriad-dl plan <url> --json
myriad-dl download <url> --output <directory> --json
myriad-dl download <twitch-url> --output <directory> --type "Chat" --json
myriad-dl queue list --json
myriad-dl queue status <id> --json
myriad-dl queue cancel <id>
myriad-dl tools list --json
myriad-dl tools install yt-dlp
```

Commands emit a single JSON result to stdout. Downloads wait for completion and emit progress snapshots to stderr. Exit codes are 0 for success, 1 for an operation failure and 2 for incorrect arguments. Queue retries are available in the original desktop session.

## Install the agent skill

The [Myriad-DL skill](skills/myriad-dl/SKILL.md) uses the standalone CLI. Extract the Windows CLI archive to a separate directory or build the CLI with Cargo on Linux. Add its directory to PATH or tell the agent where the executable is. The desktop and CLI executables share a name on Windows.

Copy the bundled `skills/myriad-dl` directory to your agent's skill directory, or install the [v0.2 skill archive](https://github.com/MaximilianLJ/myriad-dl/releases/download/v0.2/myriad-dl-skill.zip) using either command below. Restart your agent to discover the skill.

**PowerShell**

```powershell
$dir = Join-Path $HOME '.codex/skills'
if (Test-Path "$dir/myriad-dl") { throw 'Myriad-DL skill already installed' }
$zip = Join-Path ([IO.Path]::GetTempPath()) "myriad-dl-$([guid]::NewGuid()).zip"
Invoke-WebRequest 'https://github.com/MaximilianLJ/myriad-dl/releases/download/v0.2/myriad-dl-skill.zip' -OutFile $zip
Expand-Archive -LiteralPath $zip -DestinationPath $dir
```

**Linux**

```sh
dir="$HOME/.codex/skills"
mkdir -p "$dir"
zip=$(mktemp)
curl -fL 'https://github.com/MaximilianLJ/myriad-dl/releases/download/v0.2/myriad-dl-skill.zip' -o "$zip" && unzip -n "$zip" -d "$dir"
```

You can also ask an agent to install it.

> Install the Myriad-DL skill from the MaximilianLJ/myriad-dl v0.2 release. Verify the archive against SHA256SUMS.txt, copy the myriad-dl directory into your skills directory and check that the standalone CLI responds to `myriad-dl --version --json`.

## Development

On Windows, keep the generated WebView2Loader.dll next to the portable executable when using Rust's GNU target. The NSIS installer includes this file.

Install Node.js 24+, stable Rust with rustfmt and Clippy, and the [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/). Run `npm ci` and `npm run tauri dev`. For a Windows build, run `npm run tauri build`. See [contributing](CONTRIBUTING.md) and the [implementation plan](docs/PRODUCT_SPEC.md).

Linux support is experimental. The available packages have not been comprehensively tested across distributions. Please report compatibility issues, installation problems and unexpected behaviour through GitHub Issues.

## Reporting problems

Please report bugs through [GitHub Issues](https://github.com/MaximilianLJ/myriad-dl/issues). Include your operating system, application version, relevant logs and reproduction steps. Never include authentication cookies, credentials or private account data.

## License

[GPL-3.0-or-later](LICENSE). See [third-party notices](THIRD_PARTY_NOTICES.md).
