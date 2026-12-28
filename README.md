# Myriad-DL

Download videos, audio, images and galleries you have permission to save. Myriad-DL includes a desktop app and a standalone CLI.

## Get started

1. Download the [Windows installer or portable ZIP](https://github.com/MaximilianLJ/myriad-dl/releases). Windows 11 x64 is the primary target. Linux packages are experimental.
2. Open **Settings**. Myriad-DL detects installed tools. Install missing tools for your downloads.

   | Tool | Use |
   | --- | --- |
   | yt-dlp | Videos, audio and playlists |
   | gallery-dl | Images, galleries and social accounts |
   | FFmpeg | Format conversion, audio extraction and stream merging |

3. Paste one or more links in **Download**. Review the previews, choose media types and a destination, then click **Download**. A `+` after the count means discovery is still running.

For installed Windows copies, the app checks GitHub at startup. Select the update notice or use **Settings → Check for app updates**. The update button verifies the installer and restarts the app after a silent update. For portable copies, download a fresh ZIP.

## Downloads and history

- **Formats and quality** — Set defaults in Settings or override them per download. Choose an audio format such as MP3 to extract audio, or a video format such as MP4. Video quality depends on the available resolutions.
- **Folders** — Enable **Create Myriad-DL folder** in Settings for a shared parent folder. Under Destination, combine **Create source folder** with either account or playlist grouping. Example path `Downloads/Myriad-DL/YouTube/Playlist name`.
- **Browser access** — For X, Automatic mode retries failed discovery with Firefox, then Chrome. Choose a specific browser or **No browser** in Settings.
- **Existing files** — Choose a different destination if a file already exists. The app preserves existing files and skips duplicate items in a batch.
- **History** — Search or filter saved downloads. **Delete** and **Clear history** remove records only. Use **…** to copy a path or permanently delete a file.

Optional Windows tools include aria2 for direct downloads, N_m3u8DL-RE for streams, TwitchDownloaderCLI for clips and chat, Instaloader for Instagram and Patreon-DL for accessible posts. Patreon-DL requires Node.js and npm. spotDL saves Spotify metadata and candidate links in a `.spotdl` file.

## Command line

Extract the CLI archive separately from the desktop app. Run the CLI from its directory or add it to PATH. Replace the placeholders below with your URL and destination.

```sh
myriad-dl tools list --json
myriad-dl analyze "URL" --json
myriad-dl plan "URL" --json
myriad-dl download "URL" --output "DIRECTORY" --json
myriad-dl queue list --json
myriad-dl queue cancel JOB_ID
```

The CLI shares the desktop queue and history. Download progress goes to stderr and the final JSON result goes to stdout.

## Install the agent skill

Download [myriad-dl-skill.zip](https://github.com/MaximilianLJ/myriad-dl/releases/download/v0.3.1/myriad-dl-skill.zip) or copy the bundled [skill folder](skills/myriad-dl). For Codex, place it at `~/.codex/skills/myriad-dl` and restart Codex. Tell the agent where to find the standalone CLI.

## Development

Install Node.js 24+, stable Rust and the [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/). Run `npm ci` and `npm run tauri dev`. Build the desktop app with `npm run tauri build` or the CLI with `cargo build -p myriad-cli --release`.

See [contributing](CONTRIBUTING.md) and [custom themes](docs/THEMES.md).

Report bugs on [GitHub Issues](https://github.com/MaximilianLJ/myriad-dl/issues) with your OS, app version and steps to reproduce. Remove credentials, cookies and private data from logs.

[GPL-3.0-or-later](LICENSE) · [Third-party notices](THIRD_PARTY_NOTICES.md)
