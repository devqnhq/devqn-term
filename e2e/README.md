# End-to-end tests

They start the real app, use every feature the way a person does, and look at the result where it counts: the file on the
server, the text in the terminal, the clipboard. A new feature needs a test here. A bug gets one that fails first.

With Docker, `e2e/docker.sh` does everything below in a container.

The tests run on Linux, as root, on a computer made for testing: `servers.sh` adds a user with a known password.
The names below are those of Ubuntu 26.04. Before that, and on Debian 13, `webkitgtk-webdriver` is `webkit2gtk-driver`.

```sh
sudo apt-get install -y webkitgtk-webdriver xvfb dbus-x11 gnome-keyring xclip x11-utils x11-apps xterm openssh-server \
  pure-ftpd tigervnc-standalone-server tigervnc-tools xrdp xorgxrdp tftp-hpa iputils-ping traceroute python3-pyftpdlib
npm ci && npx tauri build --debug --no-bundle
sudo e2e/servers.sh
sudo e2e/run.sh            # everything, about 8 minutes
sudo e2e/run.sh files ftp  # some of the files in tests/
```

What went wrong is in `/tmp/e2e-out`, with a picture of the window for each failure.

| File           | What it covers                                                                               |
| -------------- | -------------------------------------------------------------------------------------------- |
| `sessions.mjs` | Session list, keychain, folders, search, tabs, import, export                                |
| `terminal.mjs` | SSH, local, Telnet and serial terminals, clipboard, panes, snippets, reconnecting, X11, logs |
| `files.mjs`    | File manager, over SFTP. `ftp.mjs` repeats it over FTP and FTPS, and tries a jump host       |
| `network.mjs`  | Tunnels, jump hosts, one command on many servers, tools, keys, file servers                  |
| `remote.mjs`   | RDP and VNC                                                                                  |
| `keepass.mjs`  | Passwords from a KeePass file, for SSH and VNC                                               |
| `update.mjs`   | Looking for a new version, and refusing one that is not ours                                 |
| `settings.mjs` | Looks, language, restart, master password, damaged files, portable use                       |

Not covered, because it needs Windows: the keyboard hook and file clipboard of RDP, PowerShell, CMD and WSL, the recycle
bin, drives, a single window, dragging files out to Explorer, and the last step of an update, which runs the
installer.
