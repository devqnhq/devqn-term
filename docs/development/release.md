# Release

Read this when a version is ready to be published. Only the owner pushes, tags and publishes.

1. Set the version in `package.json`, `src-tauri/tauri.conf.json` and `src-tauri/Cargo.toml`, then run `npm install` and
   `cargo check --manifest-path src-tauri/Cargo.toml` so both lock files follow.
2. Add `## <version>` to `CHANGELOG.md`. That part becomes the text of the release; without it `release.yml` stops.
3. Run every test in [testing](testing/README.md), the part for Windows too.
4. Commit as `chore(release): <version>`. Look through the changes for real addresses, names and passwords.
5. Push `main` and wait until `ci.yml` is green. Download `installer` from that run and try it on Windows: this file, not
   one built on your computer, is what users get.
6. Tag that commit and push only this tag:

   ```sh
   git tag v<version>
   git push origin v<version>
   ```

   Never use `git push --tags`: old tags would start old releases.
7. `release.yml` takes the installer that `ci.yml` built for the same commit, signs it for installed copies, and publishes
   it with `latest.json`, which tells them about it.
8. Download the installer from the release page, install it and look at the version in the title of the window.
9. Start the version before and update it from inside the app.

The version before stays on the release page, so users can go back.

## Microsoft Store

Pack the program from the published installer, not one built on your computer:

```sh
powershell -ExecutionPolicy Bypass -File packaging/msix/build.ps1 -Exe <devqn-term.exe> -Out DevQN-Term.msix
```

The Store signs the package. To try it before that, sign a copy with a test certificate for the same publisher, and
remove the certificate afterwards. The Store version and the installer version share their sessions, and only one of
them runs at a time.
