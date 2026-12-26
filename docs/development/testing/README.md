# Testing

Use this page to choose the tests for a change.

| Tests | What they cover | Run them |
| --- | --- | --- |
| [Unit](unit.md) | Rules in the code, files, the queue | After every change |
| [Live servers](live-servers.md) | SSH, SFTP, FTP and RDP against a server | After a change in `ssh.rs`, `ftp.rs`, `transfer.rs`, `rdp.rs` |
| [End to end](e2e.md) | Every feature, used in the real app on Linux | Before every release, and for a new feature |
| [Windows](windows.md) | What only exists on Windows | Before every release |

A bug gets a test that fails on the old code. A new feature gets a test in `e2e`.
