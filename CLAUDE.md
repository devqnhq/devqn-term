# DevQN Term

Desktop app for SSH, SFTP, FTP, RDP and VNC. Rust backend (`src-tauri/src`), Svelte 5 and TypeScript interface (`src`),
joined by Tauri 2. Public repository, MIT.

**Start at [docs/README.md](docs/README.md).** It names the one file to read for each kind of work. Never read the
whole `docs` folder.

## Always

- Never put real addresses, server names, user names, passwords or keys in code, tests, logs, pictures or commits.
  Use made-up data such as `10.0.0.5`.
- This repository is public. Do not write about security holes or data loss that are not fixed yet.
- Change only what was asked. A feature without a clear reason does not go in.
- A new feature gets a test in `e2e`. A bug gets a test that fails first.
- Say which tests ran and which did not. Never call something done that has not run.
- If a change makes a page in `docs` wrong, correct the page in the same change.
- Do not push, tag or release unless the owner says so. Never `git push --tags`.
