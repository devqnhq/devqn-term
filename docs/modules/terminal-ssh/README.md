# Terminal and SSH

Read this before changing SSH, a local shell or a serial port. Code: `ssh.rs`, `term.rs`, `net.rs` (Telnet), `x11.rs`,
`Terminal.svelte`.

- **Open the shell before SFTP.** OpenSSH gives its welcome text to the first channel only (`ssh::open_shell`).
- **Jump hosts:** `ssh::dial_via` gives a stream through another session. Libraries that insist on a real socket, such as
  the one for FTP, get one from `ssh::socket_via`. It must `close()` the channel at the end, or a transfer that was given
  up fills the SSH connection and stops everything in it.
- **Serial ports:** closing the tab must free the port. Otherwise it stays taken until the app quits.
- The clipboard works like in Windows Terminal: the right button copies a selection and pastes without one, and Ctrl+C
  copies if something is selected.
- The bar with processor and memory runs `ssh::STATS`, a plain shell command. Nothing is installed on the server.
- **A tab in a window of its own** (`Alone.svelte`, also for RDP): the tab stays in the main window, marked `away`. Only
  the main window saves settings and sessions. `move_output` switches the output, and sends the window before an empty
  message, so it knows that it got everything and hands over its text. The new window gives the tab back only after it
  has the output and the text itself. A connection can end on the way, when neither window listens, so `move_output` also
  returns whether the tab is still connected. The new window must never call `close_leftovers`, which ends every
  session.
