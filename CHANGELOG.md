# Changelog

## Unreleased

- Added Windows package installs and queue adapters for Patreon-DL, TwitchDownloaderCLI, Instaloader and spotDL.
- Added Twitch chat export and rendering, optional Instaloader sessions and Spotify metadata manifests.
- Bundled an agent skill for the standalone CLI and added the `--type` download option.

## v0.1.0

Early development release for Windows 11 x64. Linux packaging is experimental.

- Desktop URL probing, media previews, configurable batches and a two-transfer queue.
- yt-dlp and gallery-dl support, FFmpeg conversion, optional aria2 transfers and N_m3u8DL-RE stream merging.
- SQLite history, file previews, player discovery and local file actions.
- Opt-in Firefox and cookie-file sessions, Windows Acrylic, dark and light appearance and validated JSON themes.
- A standalone JSON CLI sharing the desktop queue and package registry.

### Limitations

Engine support varies by site. The initial probes inspect up to 101 items. Some transfers report only file counts. Retry requires the original desktop session. The stream adapter expects MP4 output. Patreon-DL, TwitchDownloaderCLI, Instaloader and spotDL remain planned.

### Installation

Run the Windows x64 NSIS installer with Microsoft Edge WebView2 available. Open Settings to install the tools you need. The Windows portable build requires WebView2Loader.dll alongside the executable. Extract the separate CLI archive and run its executable from a terminal.

Myriad-DL is GPL-3.0-or-later. External downloaders are separate packages. See [third-party notices](THIRD_PARTY_NOTICES.md) and [usage instructions](README.md).

### Feedback

Encountered a bug? Please report it through [GitHub Issues](https://github.com/MaximilianLJ/myriad-dl/issues). Include your operating system, application version, relevant logs and reproduction steps. Never include authentication cookies, credentials or private account data.

Linux support is experimental. The available packages have not been comprehensively tested across distributions. Please report compatibility issues, installation problems and unexpected behaviour through GitHub Issues.
