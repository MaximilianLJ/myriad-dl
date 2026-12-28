# Changelog

## v0.3.1

Early access release. Installed Windows copies check GitHub at startup and show an update notice in the header when a newer installer is available. Select the notice to open Settings and choose Update and restart. The app verifies the installer, updates silently and reopens.

The Windows installer is unsigned. Linux packages are experimental. Report issues on [GitHub](https://github.com/MaximilianLJ/myriad-dl/issues).

## v0.3.0

Early access release. This corrects the version of the earlier v3.0 prerelease.

- Fixed DASH downloads with separate video and audio tracks. The stream engine now merges them into one MP4.
- Fixed false success reports for existing files. Skipped items no longer count as new downloads.
- Shortened the README and verified the bundled agent skill against the standalone CLI.

### Testing

Local Windows tests covered small videos, audio, images, playlists, archives, HLS and DASH. Optional integrations were tested with controlled provider fixtures. These tests cover the adapters and do not establish live access to every service.

### Installation

Use the unsigned Windows installer or extract the portable archive. Install missing engines in Settings. For the CLI and agent skill, see the [README](https://github.com/MaximilianLJ/myriad-dl/blob/v0.3.0/README.md#install-the-agent-skill).

Linux packages are experimental. Report problems through [GitHub Issues](https://github.com/MaximilianLJ/myriad-dl/issues) with your OS, version and reproduction steps. Keep credentials, cookies and private data out of reports.

## v0.2.2

Early development prerelease for Windows x64. When you add a playlist, choose **Create playlist folder** under Destination to group its files by playlist name. Selecting it turns off account grouping. Enable **Create source folder** for `Destination/Platform/Playlist`.

Enable **Create Myriad-DL folder** in Settings to put new downloads under `Destination/Myriad-DL`, including all source, account and playlist folders.

The Windows installer is unsigned. Linux packages are experimental and have not been tested across distributions. Report bugs through [GitHub Issues](https://github.com/MaximilianLJ/myriad-dl/issues) with your version, operating system and reproduction steps. Keep credentials and cookies private.

## v0.2.1

Early development prerelease for Windows x64. Settings now remembers a default output format for yt-dlp. Choose Original, MP3, M4A, FLAC, WAV, Opus, MP4, WebM or MKV. Override it per download or batch. Set a preferred video quality for supported providers such as YouTube. Conversion requires FFmpeg. Enter an exact background opacity percentage beside the slider. X discovery can retry with Firefox and Chrome or a specific browser.

The Windows installer is unsigned. Linux packages are experimental and have not been tested across distributions. Report problems through [GitHub Issues](https://github.com/MaximilianLJ/myriad-dl/issues) with your version, operating system and reproduction steps. Keep credentials and cookies private.

## v0.2

Early development prerelease for Windows 11 x64. The app and CLI report version 0.2.0.

- Check GitHub for newer app versions in installed Windows copies and open the verified installer from Settings.
- Reuse installed CLI tools, check for engine updates and select missing optional integrations in the Windows installer.
- Group downloads by platform and playlist, preview thumbnails and count accessible media in the background. Set date and media filters, choose source and account folders, and customize collection warnings.
- Search, filter and clear history. Remove queue entries, clear prepared sources and cancel the whole queue.
- Use automatic Firefox sign-in retries with a selected profile, scan for Screenbox and choose a per-transfer speed limit.
- Adjust Windows GPU acceleration for the interface. The expanded layout uses more space on larger screens.
- Added the CLI plan command and updated the agent skill.

### Installation

Run the Windows installer or extract the portable archive with WebView2Loader.dll beside the app. Open Settings to check detected engines. Extract the CLI separately. See the [skill installation instructions](https://github.com/MaximilianLJ/myriad-dl/blob/v0.2/README.md#install-the-agent-skill).

### Limitations

Counts depend on the source and access permissions. Spotify playlists produce metadata manifests. Speed limits apply to yt-dlp, gallery-dl, aria2 and N_m3u8DL-RE. Store app playback and live authenticated sources need further testing. The Windows builds are unsigned.

Myriad-DL is GPL-3.0-or-later. Download tools are installed separately. See [third-party notices](https://github.com/MaximilianLJ/myriad-dl/blob/v0.2/THIRD_PARTY_NOTICES.md).

Encountered a bug? Please report it through [GitHub Issues](https://github.com/MaximilianLJ/myriad-dl/issues). Include your operating system, application version, relevant logs and reproduction steps. Never include authentication cookies, credentials or private account data.

Linux support is experimental. The available packages have not been comprehensively tested across distributions. Please report compatibility issues, installation problems and unexpected behaviour through GitHub Issues.

## v0.1.5

Early development release for Windows 11 x64. Linux packages are experimental.

- Added Windows package installs and queue adapters for Patreon-DL, TwitchDownloaderCLI, Instaloader and spotDL.
- Added Twitch chat export and rendering, optional Instaloader sessions and Spotify metadata manifests.
- Bundled an agent skill for the standalone CLI and added the `--type` download option.

### Installation

Run the Windows installer or extract the portable archive with WebView2Loader.dll beside the application. Open Settings to install the engines you need. Patreon-DL requires Node.js 22, 24, 25 or 26 x64 with npm. Twitch rendering requires FFmpeg. Use only a trusted Instaloader session file you created yourself.

Extract the CLI archive to a separate directory. To enable the agent skill, copy the `myriad-dl` folder from the skill archive into your agent's skills directory. See the [usage instructions](https://github.com/MaximilianLJ/myriad-dl/blob/v0.1.5/README.md).

### Limitations

spotDL exports metadata and candidate links. Patreon-DL skips protected and locked content. Account-only access depends on the provider. Local fixtures verified Patreon image downloads and Twitch chat rendering. Live Instagram downloads, Spotify matching and authenticated sessions remain unverified.

Myriad-DL is GPL-3.0-or-later. Download tools are installed separately. See [third-party notices](https://github.com/MaximilianLJ/myriad-dl/blob/v0.1.5/THIRD_PARTY_NOTICES.md).

Encountered a bug? Please report it through [GitHub Issues](https://github.com/MaximilianLJ/myriad-dl/issues). Include your operating system, application version, relevant logs and reproduction steps. Never include authentication cookies, credentials or private account data.

Linux support is experimental. The available packages have not been comprehensively tested across distributions. Please report compatibility issues, installation problems and unexpected behaviour through GitHub Issues.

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
