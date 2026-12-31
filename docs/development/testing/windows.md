# Testing on Windows

Read this before a release, or after a change to something that only exists on Windows. The end-to-end tests run on Linux
and cannot see any of this. Use servers and folders made for testing.

Windows and installer:

- Install over the last version, start, uninstall. Sessions stay.
- Update from inside the app, with a session open: it asks first, installs, and opens again as the new version.
- Lock the screen with a master password set and a session open: the session stays, the next one asks for the master
  password.
- Start the app twice: the first window comes to the front, no second one opens.

Terminals and files:

- PowerShell, CMD, WSL and Git Bash open and take Vietnamese text.
- A serial port opens, and is free after the tab is closed.
- "Open with..." shows the list of Windows, for a local and for a server file. Closing it opens nothing.
- Files and folders dragged out to Explorer arrive, from this computer, SFTP and FTP. Escape and coming back to the window
  copy nothing. Canceling, and a lost connection, leave no half file.
- Files dragged from Explorer arrive. Deleted files on this computer go to the recycle bin. All drives are listed.
- Signing in with Pageant, and X11 with VcXsrv.

RDP, with a real Windows server:

- Windows key, Alt+Tab and Alt+F4 go to the server, and come back to this computer when the screen loses the focus.
- Vietnamese typed with Unikey or EVKey arrives correctly.
- Text and files are copied both ways. Files dropped on the screen arrive. Sound plays.

Then write down which of these ran, and which did not.
