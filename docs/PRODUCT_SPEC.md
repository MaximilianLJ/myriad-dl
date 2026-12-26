# Implementation plan

1. Establish the Windows build and repository.
2. Probe URLs with yt-dlp and gallery-dl, preview sources and queue downloads.
3. Manage engine packages, dependencies and versions in Settings.
4. Add batch overrides, supported filters, formats and queue controls.
5. Persist history in SQLite and integrate local players.
6. Add Firefox sessions and validated themes.
7. Test distinct optional integrations individually.
8. Expose the shared core through a standalone JSON CLI.
9. Review security, test packaging and prepare the early v0.1.0 release.

Windows 11 x64 is the primary test platform. AppImage, DEB and RPM are experimental targets.
