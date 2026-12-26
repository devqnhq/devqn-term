# Documentation

Use this page to find the one file you need. **Do not read the whole folder.**

| When you | Read |
| --- | --- |
| look for the file to change | [codebase-map.md](codebase-map.md) |
| want to know how the parts work together | [architecture.md](architecture.md) |
| touch passwords, keys, trust or stored data | [security-model.md](security-model.md) |
| set up a computer, run or build the app | [development/setup.md](development/setup.md) |
| write code, a commit or a translation | [development/conventions.md](development/conventions.md) |
| make a release | [development/release.md](development/release.md) |
| test something | [development/testing/README.md](development/testing/README.md) |
| change SSH, terminals or serial ports | [modules/terminal-ssh/README.md](modules/terminal-ssh/README.md) |
| change SFTP, FTP, the queue or synchronizing | [modules/files-transfer/README.md](modules/files-transfer/README.md) |
| change RDP | [modules/rdp/README.md](modules/rdp/README.md) |
| change undo for servers | [modules/undo/README.md](modules/undo/README.md) |
| change tunnels | [modules/tunnels/README.md](modules/tunnels/README.md) |
| ask why something was chosen | [decisions/README.md](decisions/README.md) |

What changed in each version is in [CHANGELOG.md](../CHANGELOG.md).

## Keeping this folder useful

- One subject per file, and each fact in one place. Elsewhere, link to it.
- Do not repeat what the code shows. Write down traps, reasons and steps.
- A file over 150 lines, or with three unrelated subjects, becomes a folder with a `README.md` as its index.
- If a page and the code disagree, check the code, then correct the page.
