# Contributing

Bug reports, translations, importers and features are welcome. For a larger change, open an issue first so we can agree on the approach.

**Never attach real session files, addresses, keys or passwords** to an issue or a test. Use made-up data such as `10.0.0.5`.

## Layout

The backend is Rust (`src-tauri/src`), the interface is Svelte 5 and TypeScript (`src`), joined by [Tauri 2](https://tauri.app).
[docs/codebase-map.md](docs/codebase-map.md) names the file for each subject, and [docs/README.md](docs/README.md) leads to
everything else.

## Before a pull request

```sh
npm run format
npm run check
npm run locales
cargo test --manifest-path src-tauri/Cargo.toml
```

`tests/live.rs` talks to real servers. Its tests are skipped unless you name a test server:

```sh
DQT_SSH='user:password@127.0.0.1:22' cargo test --manifest-path src-tauri/Cargo.toml --test live
```

The variables are described at the top of that file. Use a server made for testing: files are created and deleted.

The end-to-end tests in `e2e` click through every feature of the real app, against real servers. With Docker, `e2e/docker.sh`
runs them on any system. See [docs/development/testing/e2e.md](docs/development/testing/e2e.md).

## Add a language

The English text is the key, so there is nothing to look up:

1. Copy `src/locales/vi.json` to `src/locales/<code>.json`, for example `ja.json`.
2. Set `_language` to the name of the language in that language, and translate the values. Keep `{0}` and `{1}`.
3. Run `npm run locales`. It lists what is missing or no longer used.

The language then appears in Settings. In code, wrap visible text in `t('...')` (TypeScript) or `t!("...")` (Rust).

## Add an importer

Importers turn the text of a file into sessions. Pick the closest one in `src-tauri/src/import/` (`ini.rs`, `xml.rs`, `tables.rs`), add your format to `import/mod.rs`, and add a test with made-up data to `import/tests.rs`. Importers must not read passwords.
