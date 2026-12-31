# Security model

Read this before you touch passwords, keys, trust or anything that is stored. To report a hole, see
[SECURITY.md](../SECURITY.md).

## Where things are

The data folder is `DevQNTerm` in the configuration folder of the user (`%APPDATA%` on Windows), or a folder `data` next
to the program for portable use. On macOS and Linux only the user can open it.

| What | Where |
| --- | --- |
| Passwords | Keychain of the system, entry "DevQN Term" with the id of the session. Never in a file |
| Master password | Not stored. `master.json` holds a random key encrypted with it (Argon2id, AES-256-GCM) |
| Sessions: names, hosts, users, settings | `sessions.json`, plain text |
| Known server keys and certificates | `trusted.json` |
| Passwords from KeePass | Only in memory, until "Lock KeePass", "Lock now", the lock of the Windows screen or the end of the app. `sessions.json` has the id of the entry, `settings.json` the path of the file |
| What undo keeps | Encrypted with AES-256-GCM, key in the keychain, see [undo](modules/undo/README.md) |
| RDP log | `logs/rdp-<date>.log`, deleted after 7 days, without addresses, user names or passwords |

With a master password, the passwords are encrypted before they go into the keychain. The id of the session is part of
the check, so an entry cannot be swapped for another one.

When Windows locks the screen, `screenlock.rs` does the same as "Lock now", unless `lockWithScreen` is off. macOS and
Linux do not have this yet. Connections stay open. A tunnel that has to connect again and needs a locked password keeps trying
until someone unlocks, as it asks nothing by itself. What an open tab or tunnel needs to connect again stays in memory,
also while locked: passwords typed for it, and for RDP and FTP also the saved one.

## KeePass

`keepass.rs` reads passwords from a `.kdbx` file the user chose. The file is never written. The answer that opens it is
asked for with `AskKind::Master`, so tunnels do not keep it to connect again. After "Lock KeePass" nothing gets a password
from the file until it is unlocked. Connections that are open stay open, and an open FTP tab keeps its password to sign
in again for transfers.

- The page gets the title, user name and group of the entries, never a password. VNC is the exception, as below.
- A session is tied to the id of an entry. If the entry is gone or in the recycle bin, the user is told and asked. Never
  pick another entry by its name or address: that would send a password to the wrong server.
- A password of KeePass is never copied to the keychain.
- Importing a session list drops the links. Otherwise a list from someone else could name an entry and a server of theirs.

## Trust

`trust.rs` remembers the key or certificate of each server as `ssh host:port`, `rdp ...` or `ftp ...`. An unknown one is
shown to the user, a changed one gives a warning. A server behind jump hosts is remembered as `... via jump:port`,
because the same private address is another computer in another network. Entries of older versions lack that part for SSH
and FTP: they count only if the key is the same.

## New versions

`update.rs` only installs a file signed with the private key of the owner, and only as the version it was signed for, so an
old version with a known hole cannot come back as a new one. The public key is in `tauri.conf.json`. The private key is a
secret of the `release` environment on GitHub, which only version tags can use, and the owner keeps a copy offline. Never
change the public key without a plan: installed copies trust only the one they came with.

## Never

- Never send anything anywhere but to the servers the user opens. No telemetry, no account. The one exception is the
  question to GitHub whether there is a new version. It carries nothing about the user, and can be turned off.
- Never write a password to a file, a log or an error message, and never read passwords while importing.
- Never give the page a password. The only exception is VNC, where the page speaks the protocol.
- Never trust data from a server: names go through `files::safe_name`, and files that would run as a program are not
  opened directly, nor offered in the "Open with" list of Windows (`PROGRAMS` in `edit.rs`).
- Never make a new key when the old one cannot be read. What it protects would be lost.
- Never loosen the content security policy in `tauri.conf.json` to make something work.
