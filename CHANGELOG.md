# Changelog

## Unreleased

- A tab with a very long scrollback, such as 100000 lines, keeps all of it when it moves to a window of its own and
  back. Before, the old lines could be lost
- A tab that comes back from its own window while it waits to reconnect keeps what was printed there
- An RDP tab that comes back from its own window says why it is not connected, and asks for the password again if the
  server refused it
- A connection that is lost just while the window of its tab opens is noticed, and comes back by itself if the session
  is set to do so
- A tab that comes back from its own window while the server is down goes on reconnecting. Before, it stopped after one
  attempt
- A connection that is lost just while a tab comes back is noticed. Before, the tab looked connected and did nothing
- A tab whose own window is closed right after it opened no longer freezes

## 1.12.0

- Windows: locking the screen also locks the master password and KeePass. Open sessions stay connected. A tunnel that
  loses its connection meanwhile comes back after unlocking. Can be turned off in the settings
- With a locked master password, connecting asks for the master password. Before, it asked for the one of the server
- With a locked master password, duplicating a session, giving it a new password and running a command on many servers
  ask for the master password first. Before, the copy had no password and the new password was not saved
- Sessions can take their password from a KeePass file (`.kdbx`), with or without a key file. Choose the file in the
  settings and the entry in the session. The app asks for the password of the file once, and only reads the file
- A terminal or RDP tab can move to a window of its own, for a second screen: right-click the tab, "Open in its own
  window". The session stays connected. Closing that window brings the tab back
- Importing a session list that was exported here and changed since: the changed sessions no longer share the saved
  password and the tunnels of the ones they were copied from, and keep their own jump host

## 1.11.1

- File panels and the session list: what is selected can be dragged from anywhere in its rows, as in Explorer. Before,
  only the picture and the name worked, and elsewhere the drag started a new selection
- Windows: dragging a large folder of a server across another program no longer makes the window stand still
- Windows: a file dragged out that arrives at the second try is no longer reported as failed

## 1.11.0

- Windows: files and folders can be dragged out of the window, to Explorer, the desktop or another program. Those of a
  server are copied by Windows, with its own progress window. They are only copied, never moved
- Files: "Open with..." in the menu of the right button opens one file in a program you choose. A server file is
  uploaded again on every save. On Windows it is the list of programs of Windows itself; scripts and programs from a
  server are not offered there, because the list could run them
- The plus button next to the tabs shows the start screen, with the sessions used last, without closing anything
- A server file opened in two programs is one copy on this computer now. Before, the program that saved last silently
  replaced what the other one had saved
- Files dragged from the right panel to the left one, or while other tabs with files are open, arrive now

## 1.10.4

- File panels and the session list: draw a square with the mouse to select, as on the desktop. `Ctrl` adds to the
  selection. To move files or sessions, drag them by the picture or the name
- The names of buttons show sooner under the pointer, and also on computers where Windows did not show them
- A button below the session list moves it to the right of the window, and back
- The session list can be hidden, with the first button of the toolbar or `Ctrl+Shift+B`
- Session list: while you drag, the name follows the pointer, what moves is faded, and the folder or place it would go to
  is marked
- Looking for a new version without a network, or when GitHub does not answer, says so in plain words

## 1.10.3

- The app tells you about a new version, and installs it when you click. It asks GitHub at the start and once a day; you
  can turn this off in the settings. The Microsoft Store version leaves it to the Store
- Terminal: after clearing the scrollback while reading older lines, new output is followed again
- Passwords: the eye that shows what was typed stays there after leaving the field
- SSH and FTPS: two servers with the same private address behind different jump hosts no longer give a false warning that
  the key has changed

## 1.10.2

- Synchronizing with "also delete" compares the folders again before it deletes. Extra files that changed, or came
  back at the source, while others were being copied are kept
- FTP: after a search or comparison was stopped or failed, the next action no longer takes the old answer of the server
  for its own

## 1.10.1

Fixes for cases where a file could be lost or damaged:

- Two transfers to the same file no longer run at the same time, which mixed them. The second one asks and waits
- Copying a file onto itself through two sessions of the same server no longer empties it
- A source that cannot be read, such as a file locked by another program, leaves the target as it was
- Trying a failed transfer again never continues a file that is not ours, or a source that changed meanwhile
- Synchronizing with "also delete" deletes only after every file has arrived. What has the name of a link at the source
  is kept, a list that can only be read in part is an error, and the direction cannot change while comparing
- FTP servers often hide files such as `.htaccess`. The app now asks before replacing them, and undo and
  synchronizing no longer take them for missing
- Windows servers do not tell "A.txt" from "a.txt". Uploads ask before replacing such a file, and two new files with
  such names both arrive, one as "a (1).txt". The same goes for downloads to Windows
- Starting a skipped file again asks again instead of replacing what is there
- A stopped transfer never continues in what another one wrote under the same name
- A file you save under the name of a running download is kept, and the download gets a number
- New file and rename never replace an existing file, also when the list on screen is old
- Starting the app twice shows the window that is open. Two windows could overwrite each other's sessions and history
- Clearing the history while files are on their way no longer breaks the rest of them
- The built-in FTP server keeps the old file when the connection for the new one never comes
- Text typed into the comparison window while it saves counts as unsaved
- Removing the master password stops if some passwords cannot be read, instead of losing them

- An empty file or folder on some FTP servers no longer blocks the whole session
- After deleting a file, the keyboard still works in the list

Terminal:

- The right mouse button works like in Windows Terminal: with a selection it only copies, without one it pastes
- Ctrl+C copies if something is selected, and interrupts otherwise
- Ctrl+Tab in a terminal goes to the next tab. It skipped one

Security and others:

- More kinds of server files that would run as a program are not opened directly, such as Python scripts and installers
- The certificate of an RDP server behind a jump host is remembered by the address of that server and of the jump host,
  so a change is noticed. You will be asked about it once more
- Closing a serial tab frees the port
- Emptying the history deletes all kept copies at once. Those of the last ten minutes stayed for a while

## 1.10.0

- Undo for servers: what you replace, edit, rename or delete over SFTP or FTP is kept, and a whole upload goes back with
  one click. You see what will happen first, files that someone changed since are left alone, and an undo can be undone.
  Nothing is installed on the server
- Earlier versions of a file: compare them with the present one, or save them
- The kept copies are encrypted with a key in the keychain of your system
- FTP sessions without encryption say so
- VNC gets what you copied only when you paste, not whenever its window has the focus
- The page of the app can only ask for the passwords of VNC sessions, which it needs. All others stay in the backend
- On macOS and Linux, only you can open the data folder

## 1.9.0

- Tunnels work without opening a session: one window lists the tunnels of every server, and each one starts with a
  click on a connection of its own
- The form shows the way the traffic takes, from this computer through the SSH server to the service, and the address to
  type into other programs
- Tunnels have names, connect again on their own after the connection drops, and can start together with the app
- F5, Ctrl+R and other browser keys no longer reload the whole app and drop its connections. Connections left behind by
  a page that is gone are closed
- The bar under a terminal says that its numbers are about the server, and explains them

## 1.8.0

- The path box has an arrow that lists the folders opened recently
- Saving in the built-in editor keeps the byte order mark of a file. PowerShell scripts and other Windows files with
  accents broke without it
- VNC: copy and paste text in both directions, full screen, and servers that ask for a user name. Cancelling the
  password closes the connection
- Telnet shows what you type when the server does not, and Enter works with services that are not Telnet
- Tunnels can be edited. An empty port on this computer means the same port as the target, and a second tab of a session
  no longer complains that its tunnels are already open
- New sessions can be saved and connected with one click
- Settings: browse for the editor, and open the data folder
- Run on many servers: filter the list, start with the selected sessions, stop, and choose the user name
- SSH keys: install a key you already have, and use it for the session right away
- Wake-on-LAN goes out through every network card
- "Always start in these folders" also works in tabs opened with "Open files only"
- The app remembers the size of the terminal text and of the files next to it

## 1.7.1

- F4 on a file of this computer opens the editor chosen in Settings too, as on a server

## 1.7.0

- The path box remembers the last 20 folders of this computer and of each server. Clear it to pick one, type to search
  them, or press the down arrow

## 1.6.1

- F4 on a server file opens the editor chosen in Settings. Without one it opens the built-in editor, as before

## 1.6.0

- FTP works on networks with several internet lines, where every connection may leave with another address. Refused or
  cut data connections are tried again on their own, and transfers continue where they stopped
- FTP sessions really use the jump host that is set for them. Everything then goes through one SSH connection
- Long FTP transfers and idle sessions are less likely to be dropped by routers
- Opening folders over FTP and SFTP takes about half the requests, and folders seen before show at once
- File lists have a ".." row that goes to the parent folder
- Many tabs: scroll the tab bar with the wheel or its arrows, or pick a tab from the list at the end of the bar
- Close all tabs, with one question instead of one for each tab
- RDP logs: one file per day, deleted after 7 days

## 1.5.0

- RDP on Windows: every shortcut goes to the server while its screen has the focus, also the Windows key, Alt+Tab,
  Alt+F4, Ctrl+Esc and Print Screen. A button above the screen gives them back to this computer
- RDP: Vietnamese keyboards such as UniKey and EVKey work, and so does every program that types characters
- RDP on Windows: copy and paste files and folders in both directions, or drop them from Explorer on the screen
- RDP: text copied in a terminal of the app can be pasted on the server
- RDP: holding Alt or the Windows key no longer counts as pressing it again and again
- RDP: Ctrl+Alt+End sends Ctrl+Alt+Del, and Num Lock and Caps Lock match this computer

## 1.4.0

- RDP pictures are put together in memory and shown as whole frames. Before, every small piece was drawn on its own and
  waited for the window, which looked like constant refreshing
- RDP uses the modern graphics channel, skips areas that did not really change, and never waits for the window
- RDP: data of the sound, clipboard and graphics channels that arrives while the screen size changes is no longer lost.
  Losing it could leave a black screen when sound was on
- One RDP engine, the one built into the app. The Remote Desktop control of Windows and its buttons are gone

## 1.3.1

- Built-in RDP engine: changing the window size or going full screen no longer ends the connection, and compressed messages of the server no longer break sign-in or the picture
- RDP: a server that stops answering during sign-in no longer leaves a black tab. After 25 seconds the app tries another way, and the log names the step
- The window title shows the version

## 1.3.0

- RDP uses the engine built into the app by default, now with sound and the mouse pointers of the server. The control of Windows is optional, and is tried automatically if the built-in engine cannot connect or shows no picture
- Windows: checking for a black screen no longer freezes the app for ten seconds, and signing in no longer changes the resolution again
- Select several sessions with Ctrl, Shift or Ctrl+A, then connect, move, group or delete them together. Arrow keys work in the list
- Auto upload: files saved in a local folder go to the server right away, over SFTP or FTP
- A release build opens a real Remote Desktop session on Windows Server and fails if there is no picture

## 1.2.1

- FTP works with servers behind NAT, servers that require TLS, implicit TLS on port 990, active mode only, and servers that want data connections to resume the TLS session
- FTP finds a working way to transfer when it connects, shows the answer of the server, and no longer calls every refusal a wrong password
- A refused FTP password is asked again instead of failing with the saved one forever
- FTP transfers work with servers that allow a single connection; idle connections that a router dropped are noticed quickly

## 1.2.0

- Windows: new container for the RDP control, which must now have its own window inside the tab
- Windows: if the RDP control still shows no picture, the app notices and goes on with the built-in engine. A button changes the engine by hand
- Built-in RDP engine: sign-in no longer fails with "RSA public key modulus is shorter than 512 bits"
- RDP: the resolution is no longer changed during sign-in; a small log without addresses or names helps with bug reports
- SSH: the welcome text of the server is always shown. The file panel could swallow it
- File servers for HTTP, FTP and TFTP that share a folder of this computer, without a time limit
- Master password that encrypts the saved passwords

## 1.1.0

- File manager with two panels for SFTP, FTP and SSH sessions, also between two servers
- Transfer queue: parallel files, pause, resume after a lost connection, speed limit, choices for existing files
- Show differences, synchronize folders, compare and merge text files, search, bookmarks, permissions for whole trees
- Edit server files in another program with automatic upload; syntax colors in the built-in editor
- Home page, toolbar names, terminal menu, colored errors and addresses, tabs can be renamed, colored and dragged
- Windows: RDP no longer opens a separate window and leaves the tab black. Full screen now stays inside the app
- Reconnecting from the tab menu works again

## 1.0.0

- RDP uses the control built into Windows; IronRDP on macOS and Linux
- New session types: FTP/FTPS, VNC, Telnet, serial, local shells
- Tunnels, jump hosts, X11 forwarding, session logs, automatic reconnect
- Server load bar, split panes, command palette, snippets, one command on many servers
- Import from 14 tools and formats
- English and Vietnamese, light and dark appearance

## 0.2.0

- Rewritten with Rust, Tauri and Svelte for Windows, macOS and Linux

## 0.1.0

- First version, for Windows only
