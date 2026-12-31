# Codebase map

Read this to find the file to change.

| Subject | Backend (`src-tauri/src`) | Interface (`src`) |
| --- | --- | --- |
| Commands called by the interface, start of the app | `lib.rs` | |
| Window, tabs, panes, menus, shortcuts | | `App.svelte`, `state.svelte.ts`, `keys.ts` |
| A tab in a window of its own | `open_window`, `move_output` in `lib.rs` | `Alone.svelte`, `away` in `App.svelte` |
| SSH: signing in, jump hosts, SFTP channel | `ssh.rs` | `Terminal.svelte` |
| Local shells, serial ports | `term.rs` | `Terminal.svelte` |
| Telnet, port scan, DNS, ping, Wake-on-LAN | `net.rs` | `Terminal.svelte`, `ToolsDialog.svelte` |
| X11 forwarding | `x11.rs` | |
| FTP and FTPS | `ftp.rs` | the same as for file operations, below |
| File operations, the same for local, SFTP and FTP | `files.rs` | `FileManager.svelte`, `FilePane.svelte`, `pane.svelte.ts` |
| Transfer queue, name conflicts, comparing folders | `transfer.rs` | `Queue.svelte`, `ConflictDialog.svelte`, `SyncDialog.svelte`, `transfers.svelte.ts` |
| Files dragged out to Explorer, only Windows | `drag.rs`, `drag_out` in `lib.rs` | `takeOut` in `FilePane.svelte` |
| Undo for servers | `history.rs` | `HistoryDialog.svelte`, `history.svelte.ts` |
| Editing a server file in another program | `edit.rs` | `FilePane.svelte` |
| Editing and comparing in the app | | `Editor.svelte`, `DiffDialog.svelte` |
| Uploading what changes in a folder | `watch.rs` | `FileManager.svelte` |
| RDP: connection, picture, keyboard | `rdp.rs`, `picture.rs`, `keyboard.rs` | `Screen.svelte` |
| VNC | relay in `lib.rs` | `Vnc.svelte` |
| Tunnels | `tunnel.rs`, `tunnel_open` in `lib.rs` | `TunnelDialog.svelte`, `tunnels.svelte.ts` |
| HTTP, FTP and TFTP servers | `serve.rs` | `Servers.svelte` |
| One command on many servers | `run_command` in `lib.rs` | `RunDialog.svelte` |
| Session list | `store.rs` | `Tree.svelte`, `SessionDialog.svelte`, `Home.svelte` |
| Importing from other tools | `import/` | `ImportDialog.svelte` |
| Passwords, master password | `vault.rs`, `screenlock.rs` | `SettingsDialog.svelte`, `Password.svelte` |
| Passwords from a KeePass file | `keepass.rs`, `known` in `lib.rs` | `keepass.svelte.ts`, `KeePassDialog.svelte`, `SettingsDialog.svelte`, `SessionDialog.svelte` |
| New versions | `update.rs` | `update.svelte.ts`, the bar in `App.svelte` |
| Known server keys and certificates | `trust.rs` | |
| Questions to the user while connecting | `ask.rs` | `AskDialog.svelte` |
| Translations | `i18n.rs` | `i18n.svelte.ts`, `locales/` |
| Names of buttons under the pointer | | `tips.ts`, `.tip` in `app.css` |
| Selecting with a square, in files and sessions | | `band.ts`, `.band` in `app.css` |

Other places:

| Folder | Content |
| --- | --- |
| `src-tauri/vendor` | IronRDP crates with one fix each, see [modules/rdp](modules/rdp/README.md) |
| `src-tauri/tests` | Tests against servers, see [testing](development/testing/README.md) |
| `e2e` | Tests that use the real app |
| `scripts` | Check translations, write `latest.json` for a release |
| `packaging/msix` | Package for the Microsoft Store, see [release](development/release.md) |

New to the code? Read `files.rs`, then `transfer.rs` with its tests, then the part `// ---- File ----` of `lib.rs`. That is
where a mistake costs data.
