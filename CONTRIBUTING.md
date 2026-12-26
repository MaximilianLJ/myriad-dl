# Contributing

Follow the setup in README.md. Keep the core reusable and the desktop bridge small. Use rustfmt, strict TypeScript and the existing Svelte conventions. Add regression tests for new behavior.

Run these checks from the repository root.

```sh
npm run check
npm run build
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
npm run tauri build
```

Open a focused pull request with reproduction steps, test results, platform details and any substantial AI assistance. Check new dependencies for license compatibility and preserve required notices. Exclude private data and downloaded media.
