# Unit tests

Run these after every change. They need no server and no window.

```sh
npm run check     # types of the interface
npm run locales   # translations
cargo test --lib --manifest-path src-tauri/Cargo.toml
```

Without Rust on your computer, `e2e/docker.sh unit` runs the last one in a container, on Linux.

The tests are at the end of each `.rs` file. Larger ones have their own file: `transfer/tests.rs`, `history/tests.rs` and
`import/tests.rs`. They use temporary folders and made-up data, never real sessions.
