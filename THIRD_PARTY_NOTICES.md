# Third-party notices

Myriad-DL uses [Tauri](https://github.com/tauri-apps/tauri) under MIT or Apache-2.0, [Svelte](https://github.com/sveltejs/svelte), [Vite](https://github.com/vitejs/vite) and [Tailwind CSS](https://github.com/tailwindlabs/tailwindcss) under MIT. Dependency versions are recorded in the lockfiles. Each dependency retains its own license.

External tools are separate downloads. [yt-dlp](https://github.com/yt-dlp/yt-dlp) uses the Unlicense for its source and GPLv3+ for its Windows executable. [gallery-dl](https://github.com/mikf/gallery-dl) uses GPL-2.0 and the installer selects its [nightly Windows build](https://github.com/gdl-org/builds/releases). [FFmpeg](https://github.com/FFmpeg/FFmpeg) is installed from the [GPL builds](https://github.com/yt-dlp/FFmpeg-Builds). Review their licenses before distributing binaries.

[aria2](https://github.com/aria2/aria2) uses GPL-2.0. The x64 archive is checked against the [WinGet 1.37.0 manifest](https://github.com/microsoft/winget-pkgs/blob/master/manifests/a/aria2/aria2/1.37.0/aria2.aria2.installer.yaml). [N_m3u8DL-RE](https://github.com/nilaoda/N_m3u8DL-RE) uses MIT. The installer targets its v0.6.0-beta Windows build.

[Patreon-DL](https://github.com/patrickkfkan/patreon-dl), [TwitchDownloaderCLI](https://github.com/lay295/TwitchDownloader), [Instaloader](https://github.com/instaloader/instaloader) and [spotDL](https://github.com/spotDL/spotify-downloader) use MIT licenses. Each tool is installed separately. The Patreon-DL installer uses a pinned npm dependency tree with a compatibility re-export for domutils and an upstream [better-sqlite3](https://github.com/WiseLibs/better-sqlite3) binary matched to the local Node.js version.
