# Myriad-DL

A desktop interface for downloading media you have permission to save. Windows 11 x64 is the primary target.

## Downloading

Open Settings to check yt-dlp, gallery-dl and FFmpeg. On Windows x64, install missing tools there or supply them through PATH. Myriad-DL checks the upstream release digest and stores installed tools under `%LOCALAPPDATA%\Myriad-DL\tools`. Audio extraction requires FFmpeg.

Paste an HTTP or HTTPS address, review the detected source, select the media types and destination, then click Download. Paste more links to build a batch. Select a preview to customize the source. Two transfers can run concurrently. Preview probes inspect up to 101 items. The queue displays unknown totals as a question mark.

History records saved files in a local SQLite database. Settings lets you select a media player. FFmpeg and ffprobe provide thumbnails and durations.

Optional Windows integrations include aria2 for direct attachments and N_m3u8DL-RE for HLS and DASH manifests. Install FFmpeg for stream merging. The stream adapter expects MP4 output. The other optional packages are planned.

Settings supports [custom themes](docs/THEMES.md) and opt-in Firefox profiles. A session uses the selected profile or an existing Netscape cookie file while the app runs. Myriad-DL keeps the selection in memory and delegates cookie handling to the engines. yt-dlp can update the selected cookie file. Clear session disables access for subsequent operations.

## Command line

The standalone Windows CLI is built with `cargo build -p myriad-cli --release` and distributed as `cli/myriad-dl.exe`. The desktop and CLI share package installations, history and queue status. Run the CLI from its own directory or add it to PATH.

```sh
myriad-dl analyze <url> --json
myriad-dl download <url> --output <directory> --json
myriad-dl queue list --json
myriad-dl queue status <id> --json
myriad-dl queue cancel <id>
myriad-dl tools list --json
myriad-dl tools install yt-dlp
```

Commands emit a single JSON result to stdout. Downloads wait for completion and emit progress snapshots to stderr. Exit codes are 0 for success, 1 for an operation failure and 2 for incorrect arguments. Queue retries are available in the original desktop session.

## Development

On Windows, keep the generated WebView2Loader.dll next to the portable executable when using Rust's GNU target. The NSIS installer includes this file.

Install Node.js 24+, stable Rust with rustfmt and Clippy, and the [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/). Run `npm ci` and `npm run tauri dev`. For a Windows build, run `npm run tauri build`. See [contributing](CONTRIBUTING.md) and the [implementation plan](docs/PRODUCT_SPEC.md).

Linux support is experimental. The available packages have not been comprehensively tested across distributions. Please report compatibility issues, installation problems and unexpected behaviour through GitHub Issues.

## Reporting problems

Please report bugs through [GitHub Issues](https://github.com/MaximilianLJ/myriad-dl/issues). Include your operating system, application version, relevant logs and reproduction steps. Never include authentication cookies, credentials or private account data.

## License

[GPL-3.0-or-later](LICENSE). See [third-party notices](THIRD_PARTY_NOTICES.md).
