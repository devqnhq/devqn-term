# FTP with several internet lines

Read this before changing how `ftp.rs` opens data connections.

Some networks send every connection out through another line, so with another address. FTP servers refuse a data
connection that does not come from the address that signed in, with 425, 426 or without a word.

- `stubborn` opens the connection to the same port again. That saves signing in again.
- After 425 or 426, `Luck` asks for a new port, up to 16 times (`TRIES`) or 20 seconds (`PATIENCE`).
- What still fails is a `Crossed` error, and the queue tries the file again, up to 12 times.
- `dropped` notices a server that closes the data connection and says nothing.
- `over` and `Talk` decide when to stop waiting on a port that stays open. The wait grows with each try, as some servers
  are just slow.
- An empty list that the server never confirmed is an error in `list_all`. Otherwise synchronizing would delete files.
- **Never leave a running STOR and sign in again.** The old one may still write, and the content ends up wrong.

`src-tauri/tests/ftp_lines.rs` plays such a server. To try real ones, preload a library that changes `connect`, with
Pure-FTPd and vsftpd.
