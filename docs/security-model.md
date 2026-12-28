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
| What undo keeps | Encrypted with AES-256-GCM, key in the keychain, see [undo](modules/undo/README.md) |
| RDP log | `logs/rdp-<date>.log`, deleted after 7 days, without addresses, user names or passwords |

With a master password, the passwords are encrypted before they go into the keychain. The id of the session is part of
the check, so an entry cannot be swapped for another one.

## Trust

`trust.rs` remembers the key or certificate of each server as `ssh host:port`, `rdp ...` or `ftp ...`. An unknown one is
shown to the user, a changed one gives a warning. A server behind jump hosts is remembered as `... via jump:port`,
because the same private address is another computer in another network. Entries of older versions lack that part for SSH
and FTP: they count only if the key is the same.

## Never

- Never send anything anywhere but to the servers the user opens. No telemetry, no account.
- Never write a password to a file, a log or an error message, and never read passwords while importing.
- Never give the page a password. The only exception is VNC, where the page speaks the protocol.
- Never trust data from a server: names go through `files::safe_name`, and files that would run as a program are not
  opened directly (`PROGRAMS` in `edit.rs`).
- Never make a new key when the old one cannot be read. What it protects would be lost.
- Never loosen the content security policy in `tauri.conf.json` to make something work.
