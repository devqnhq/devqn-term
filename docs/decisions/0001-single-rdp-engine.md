# 0001: one RDP engine, built into the app

Read this before adding another way to open a remote desktop.

**Situation.** Windows has its own Remote Desktop control. A Rust library, IronRDP, can do the same without Windows.

**Decision.** The app uses IronRDP only, on every system. It never starts or embeds the Remote Desktop of Windows.

**Why.**

- One engine means one set of bugs, and a fix helps everyone.
- It works on macOS and Linux too.
- The app controls the picture, the keyboard and the check of the certificate itself.

**Price.** We fix what IronRDP lacks ourselves: three crates are kept in `src-tauri/vendor`, see
[modules/rdp](../modules/rdp/README.md). H.264 is off, and shortcuts of the system and copying files need code for Windows.
