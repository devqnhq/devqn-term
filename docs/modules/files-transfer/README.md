# Files and transfers

Read this before changing SFTP, FTP, the queue, synchronizing or automatic upload. Mistakes here cost people their files.
Code: `files.rs`, `ftp.rs`, `transfer.rs`, `watch.rs`, `edit.rs`.

- [resume.md](resume.md): continuing a transfer without mixing two files
- [name-conflicts.md](name-conflicts.md): same names, hidden files, one file under two names
- [ftp-multiple-lines.md](ftp-multiple-lines.md): FTP on networks with several internet lines

## How it works

- `transfer.rs` knows nothing of the interface, so tests use it directly.
- `files::copy` opens the target only when the source gave data. A source that cannot be read leaves the target alone.
- `ftp.rs` finds out by itself how a server wants to transfer (`WAYS`). Port 990 speaks TLS from the first byte.
- The queue opens more FTP connections for parallel files. A server that allows only one gets one file at a time.

## Synchronizing

- "Also delete" runs only after `Queue::arrived` says that every file of the batch arrived.
- It then compares again, and deletes only what is still extra with the same size and time. Copying can take hours.
  For a folder it only notices what was added, removed or renamed directly inside it, not a file edited in there.
- Comparing uses `list_all`, which fails if a list can only be read in part. A file missing from a list would be deleted
  on the other side.

## Automatic upload

`watch.rs` looks at the folder again and again instead of asking the system for changes. It skips folders such as `.git`
and `node_modules`, stops at 50,000 files and never deletes anything on the server.
