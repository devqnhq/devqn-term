# Undo for servers

Read this before changing `history.rs`, or adding an action that changes something on a server.

- Before the app replaces, edits, renames or deletes something on a server, it keeps the old state **on this computer**.
  Nothing is installed on the server. Files on this computer are not covered.
- What belongs to one action is one set and is undone together. An undo is a set too, so it can be undone.
- Each set is a journal that only grows. The old state is on disk **before** the server is touched, so a crash in the
  middle can be undone.
- Contents are stored once per hash and encrypted with a key from the keychain (`vault::history_key`).
- Limits: files over 64 MB are not kept, and deleting more than 512 MB asks first. The defaults are 30 days and 2 GB.
- Before an undo, the app checks what changed on the server since. Files someone else changed are left alone.
- A new action that changes a server must go through the history: `keeping` in `lib.rs` shows how.
