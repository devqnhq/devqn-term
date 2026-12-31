<div align="center">

<img src="app-icon.png" width="96" alt="">

# DevQN Term

**One window for every server.**

SSH, SFTP, FTP, RDP and VNC in one free, open-source desktop app, with undo for the files on your servers.

[![Release](https://img.shields.io/github/v/release/devqnhq/devqn-term?color=0f766e)](https://github.com/devqnhq/devqn-term/releases/latest) [![CI](https://github.com/devqnhq/devqn-term/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/devqnhq/devqn-term/actions/workflows/ci.yml) [![License: MIT](https://img.shields.io/badge/license-MIT-0f766e)](LICENSE)

**[Download for Windows](https://github.com/devqnhq/devqn-term/releases/latest/download/DevQN-Term-setup.exe)** · [Website](https://term.devqn.com/) · [Changelog](CHANGELOG.md) · [Report a bug](https://github.com/devqnhq/devqn-term/issues/new/choose) · [Tiếng Việt](README.vi.md)

<img src="docs/images/ssh.png" alt="An SSH session with its files on the left, the terminal on the right and the load of the server below">

</div>

## Why DevQN Term

- **Undo for servers.** A wrong upload, edit or deletion goes back with one click, also over FTP. Nothing is installed on the server.
- **Everything in one place.** Terminals, files, remote desktops and tunnels share one session list and one window.
- **No limits.** No cap on sessions, no paid edition, no account.
- **Private.** No telemetry. Passwords stay in the keychain of your operating system.

## Screenshots

<table>
  <tr>
    <td width="50%"><img src="docs/images/undo.png" alt="The list of changes on a server, each with an Undo button"><br><b>Undo on servers</b>: take back a whole upload, or only some of its files</td>
    <td width="50%"><img src="docs/images/files.png" alt="This computer on the left, a server on the right and the transfers below"><br><b>File manager</b>: two panels, with a transfer queue that continues after a lost connection</td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/images/split.png" alt="Four terminals of four servers in one window"><br><b>Split window</b>: up to four sessions side by side</td>
    <td width="50%"><img src="docs/images/compare.png" alt="Two versions of a file with their differences marked"><br><b>Compare files</b>: see what changed, and merge it</td>
  </tr>
</table>

## Install

| System | How |
| --- | --- |
| Windows | **[Download the installer](https://github.com/devqnhq/devqn-term/releases/latest/download/DevQN-Term-setup.exe)**, or choose from [all versions](https://github.com/devqnhq/devqn-term/releases) |
| macOS, Linux | No installer yet: [build it from source](#build-from-source) |

> [!NOTE]
> The installer is not signed yet, so Windows may warn you. Choose *More info*, then *Run anyway*.

**Portable use:** create a folder named `data` next to the program, and sessions and settings stay there. Passwords still go to the keychain of the computer.

## Features

| Connection | What you get |
| --- | --- |
| **SSH** | Passwords, keys (OpenSSH, PEM, PPK), SSH agent, jump hosts, X11 forwarding, automatic reconnect |
| **SFTP, FTP, FTPS** | Two-panel file manager, undo, synchronizing, direct copies between two servers |
| **RDP** | Clipboard, sound, resizing and full screen, with [IronRDP](https://github.com/Devolutions/IronRDP). On Windows also files, every shortcut and Vietnamese keyboards |
| **VNC** | Built in, with [noVNC](https://github.com/novnc/noVNC) |
| **Others** | Telnet, serial ports and local terminals: PowerShell, CMD, WSL |

### Terminal

- File panel next to the terminal that can follow its folder
- CPU, memory, disk and network of the server, with nothing installed on it
- Tunnels (local, remote, SOCKS5) that start with one click, without opening a session
- Type into every SSH tab at once, or run one command on many servers and compare the output
- Snippets with `{{questions}}`, recording of what you type, and session logs
- Errors, warnings and addresses in color

### Files

- Drag and drop, also from the desktop and, on Windows, out to it, with parallel transfers, pause and a speed limit
- Interrupted transfers continue where they stopped
- Synchronize folders with a preview, and compare two text files
- Edit in the built-in editor, or in your own program with an upload on every save
- Auto upload: save a file here, and it is on the server
- Search, bookmarks, and permissions for whole folder trees

### Sessions

- Folders, colors (mark production in red) and notes
- Quick connect: type `root@10.0.0.5`, `rdp:admin@10.0.0.6` or `vnc:10.0.0.7:5901`
- `Ctrl+Shift+P` finds every session, tab and command
- Tabs from last time come back
- Light and dark, in English and Vietnamese

### Tools

Port scan, DNS lookup, ping, traceroute, Wake-on-LAN, SSH key generation, and HTTP, FTP and TFTP servers that share a folder of this computer.

## Import your sessions

DevQN Term finds the sessions of other programs on your computer, or reads a file you pick. It takes names, folders, hosts, ports, user names and key paths. **It never reads saved passwords.**

<details>
<summary>Supported programs and files</summary>

MobaXterm, PuTTY, KiTTY, WinSCP, mRemoteNG, RDCMan, FileZilla, Xshell, SecureCRT, Remmina, electerm, OpenSSH `~/.ssh/config`, `.rdp` and CSV.

</details>

## Keyboard shortcuts

<details>
<summary>Show the shortcuts</summary>

| Keys | Action |
| --- | --- |
| `Ctrl+Shift+P` | Search everything |
| `Ctrl+Shift+N` | New session |
| `Ctrl+Shift+B` | Hide or show the session list |
| `Ctrl+Tab` | Next tab |
| `Ctrl+Shift+C` / `V` | Copy / paste |
| `Ctrl+Shift+F` | Find in the terminal |
| `Ctrl+,` | Settings |
| `F11` | Full screen |
| `Ctrl`+right click | Terminal menu |
| `F2` `F4` `F5` `F7` `Del` | Files: rename, edit, refresh, new folder, delete |
| `↓` in the path box | Folders opened recently |

While a remote desktop has the keyboard, keys go to the remote computer.

</details>

## Security and privacy

- **Passwords** are saved only if you ask for it, in the keychain of your operating system and never in the session file. They can also come from a KeePass file (`.kdbx`), which is only read. An optional master password also encrypts them (Argon2id, AES-256-GCM).
- **Servers** show their key or certificate the first time you connect. If it changes later, you are warned.
- **Undo copies** stay on your computer, encrypted with a key in the keychain.
- **Network:** the app connects to the servers you open, and to GitHub to look for a new version, which you can turn off.
- **File servers** are off until you start one, and read only unless you allow uploads.

> [!WARNING]
> Telnet, VNC and FTP without TLS are not encrypted. Use them through a tunnel, or on a network you trust.

Found a security problem? Please report it privately, as described in [SECURITY.md](SECURITY.md).

## Build from source

You need [Rust](https://rustup.rs), [Node.js](https://nodejs.org) 22 or newer and the [Tauri requirements](https://tauri.app/start/prerequisites/) of your system. Windows also needs [NASM](https://www.nasm.us).

```sh
git clone https://github.com/devqnhq/devqn-term.git
cd devqn-term
npm ci
npx tauri dev      # run while developing
npx tauri build    # make the installer
```

The app is written in Rust and Svelte 5, joined by [Tauri 2](https://tauri.app). [docs/architecture.md](docs/architecture.md) explains how the parts work together.

## Contributing

Bug reports, ideas, translations and code are welcome. [CONTRIBUTING.md](CONTRIBUTING.md) describes the code, the tests, and how to add a language or an importer.

## License

[MIT](LICENSE). The libraries used are listed in [THIRD_PARTY.md](THIRD_PARTY.md).

<sub>DevQN Term is an independent project. Other product names belong to their owners and appear here only to say which files can be imported.</sub>
