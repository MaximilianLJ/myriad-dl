# Architecture

The Cargo workspace separates the framework-independent `myriad-core` crate from the Tauri host in `src-tauri`. The Svelte frontend in `src` handles presentation. The host owns native dialogs and translates commands into core operations.

The core will own metadata probes, backend processes, queue state and SQLite persistence. The CLI will call these same operations. Treat URLs, extractor output and filenames as untrusted. Pass process arguments directly and keep credentials out of diagnostics.
