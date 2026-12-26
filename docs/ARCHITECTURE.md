# Architecture

The Cargo workspace separates the framework-independent `myriad-core` crate from the Tauri host in `src-tauri`. The Svelte frontend in `src` handles presentation. The host owns native dialogs and translates commands into core operations.

The core owns metadata probes, backend processes and queue state. Known domains and file extensions guide probe order. Valid metadata determines the engine. A maximum of two jobs run concurrently. The frontend polls snapshots and reports unknown counts separately from transfer bytes.

The CLI calls the same operations. SQLite stores history, preferences and queue snapshots. Workers claim up to two shared slots and check cancellation while reading downloader output. The original process holds retry inputs in memory. Treat URLs, extractor output and filenames as untrusted. Pass process arguments directly and keep credentials out of diagnostics.
