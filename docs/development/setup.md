# Setup

Read this to run or build the app on a new computer.

| Tool | Notes |
| --- | --- |
| [Rust](https://rustup.rs), stable | |
| [Node.js](https://nodejs.org) 22 or newer | |
| Windows: Visual Studio Build Tools | The C++ compiler and a Windows SDK |
| Windows: [NASM](https://www.nasm.us) | Has to be in `PATH`. A library for encryption needs it |
| Windows: [CMake](https://cmake.org) | Has to be in `PATH`. The sound of RDP needs it |
| Linux | The packages in [ci.yml](../../.github/workflows/ci.yml) |

Once per copy of the repository, turn on the check before each commit. It runs the types and the unit tests:

```sh
git config core.hooksPath .githooks
```

To put Rust in another folder, set `RUSTUP_HOME` and `CARGO_HOME` before installing it.

```sh
npm ci
npx tauri dev                   # run while developing
npx tauri build --bundles nsis  # Windows installer, in src-tauri/target/release/bundle/nsis
```

The Windows installer can also be built on Linux, with the packages `mingw-w64`, `nsis` and `nasm` and the Rust target
`x86_64-pc-windows-gnu`:

```sh
npx tauri build --target x86_64-pc-windows-gnu --bundles nsis
```

That installer must contain `WebView2Loader.dll`. The published one is built on Windows by `ci.yml`.

The app keeps its data in the profile of the user. To develop without touching your own sessions, create a folder `data`
next to the program (`src-tauri/target/debug/data`).

To test the Linux side you only need Docker, see [e2e.md](testing/e2e.md).
