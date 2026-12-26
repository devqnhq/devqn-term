# Tests with servers

Read this after a change in a protocol. `src-tauri/tests/live.rs` talks to a server you name. Without its variable a test
is skipped and still counts as passed, so look at which variables you set.

**Use a server made for testing.** Files are created and deleted.

```sh
DQT_SSH='user:password@127.0.0.1:22' cargo test --manifest-path src-tauri/Cargo.toml --test live
```

| Variable | Meaning |
| --- | --- |
| `DQT_SSH`, `DQT_FTP`, `DQT_RDP` | `user:password@host:port` of the server |
| `DQT_FTPS=1` | Use TLS for `DQT_FTP` |
| `DQT_CASELESS` | An FTP server that does not tell "A" from "a", such as `e2e/caseless.py` |
| `DQT_KEY`, `DQT_AGENT=1` | Sign in with a private key, or with the SSH agent |

The others are described next to the tests that use them.

Traps:

- Run the SSH tests as the user of the server. Files made by root give "Permission denied".
- For RDP set `DQT_SOUND=1` and use a release build.

`src-tauri/tests/ftp_lines.rs` needs no server: it plays an FTP server on a network with several internet lines, see
[ftp-multiple-lines.md](../../modules/files-transfer/ftp-multiple-lines.md).
