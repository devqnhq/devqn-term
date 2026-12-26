# Architecture

Read this to learn how the parts of the app work together, before a change that touches both halves.

## Two halves

- **Interface** (`src/`): a web page in the window. It draws and takes input, nothing else.
- **Backend** (`src-tauri/src/`): connections, files, passwords.

The interface calls the backend with `invoke('command', {...})`. Every command is a function with `#[tauri::command]`,
nearly all of them in `lib.rs`. The backend answers with the result, and tells news with events (`app.emit`), such as
`transfers`, `tunnels`, `screen` and `notice`.

To follow a button: find its text in `src/`, see which command it invokes, find that command in `lib.rs`, and go on from
there.

## State

`Core` in `lib.rs` holds everything that lives longer than one call: open terminals and screens, the transfer queue, the
history, running tunnels, watched folders and file servers. Most of it is found by tab id. **An empty tab id means this
computer.**

`Fs` in `files.rs` is a file system: `Local`, `Sftp` or `Ftp`. The queue, undo and synchronizing only use `Fs`, so they
do not care which one it is.

## Example: a file dragged to a server

1. `FilePane.svelte` takes the drop and calls `transfers.svelte.ts`, which invokes `transfer_add`.
2. `Queue::add` in `transfer.rs` lists the files and looks for names that exist. If there are any, the user is asked.
3. `pump` starts waiting files, a few at a time. Each one goes through `work` and then `run`.
4. `run` lets `history.rs` keep the old version, then calls `files::copy`.
5. `files::copy` opens the target only after the source gave its first data. Afterwards the sizes are compared.
6. If the connection is lost the file waits, and continues where it stopped.

## Remote desktops

RDP is decoded in the backend and sent to the page as whole frames, see [modules/rdp](modules/rdp/README.md). For VNC the
backend only relays bytes: noVNC in the page speaks the protocol.
