# Files and transfers

Read this before changing SFTP, FTP, the queue, synchronizing or automatic upload. Mistakes here cost people their files.
Code: `files.rs`, `ftp.rs`, `transfer.rs`, `watch.rs`, `edit.rs`, `drag.rs`.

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

## Dragging out of the window

`drag.rs`, only on Windows. While the pointer is over our window the page does the drag. Outside, Windows goes on with it,
and gives it back when the pointer returns.

- Files of this computer are offered as paths, those of a server as a list and a stream for each file. Explorer writes
  them itself, so they are not in the queue, and there is no undo and no continuing.
- Only copying is offered. If moving were too, the other program could delete the source.
- A stream that ends early looks like a whole file to Explorer. So `Content::fill` compares with the size, and answers
  with an error.
- Everything runs on a thread of its own, because reading from a server would stop the window. During the drag that is
  not enough, because the thread shares its input with the window. So until the button is released, a list that takes
  over 0.3 seconds is answered with `E_PENDING`, and goes on in the background.

## Automatic upload

`watch.rs` looks at the folder again and again instead of asking the system for changes. It skips folders such as `.git`
and `node_modules`, stops at 50,000 files and never deletes anything on the server.
