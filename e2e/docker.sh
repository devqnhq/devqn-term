#!/bin/bash
# Runs the end-to-end tests in a container, on any computer with Docker. Arguments go to run.sh; "unit" runs the tests
# in the code instead. The build stays in the volume devqn-term-build. Results are copied to dist/e2e-out.
set -e
export MSYS_NO_PATHCONV=1 # Git Bash on Windows would change the paths below
cd "$(dirname "$0")/.."
here=$(pwd -W 2>/dev/null || pwd)
docker build -q -t devqn-term-e2e e2e
mkdir -p dist
# The capabilities are for the keychain and for pure-ftpd, which does not start without them
docker run --rm --init --shm-size=1g --cap-add=IPC_LOCK --cap-add=SYS_NICE --cap-add=DAC_READ_SEARCH -v "$here:/repo:ro" -v "$here/dist:/dist" \
  -v devqn-term-build:/work -v devqn-term-cargo:/usr/local/cargo/registry devqn-term-e2e bash -c '
  set -e
  # The build is slow on a folder of Windows, so the code is copied first
  find . -mindepth 1 -maxdepth 1 ! -name node_modules ! -name src-tauri -exec rm -rf {} +
  [ ! -d src-tauri ] || find src-tauri -mindepth 1 -maxdepth 1 ! -name target -exec rm -rf {} +
  tar -C /repo --exclude=./node_modules --exclude=./src-tauri/target --exclude=./dist --exclude=./.git -cf - . | tar -xf -
  npm ci --no-audit --no-fund
  if [ "$1" = unit ]; then exec cargo test --locked --lib --manifest-path src-tauri/Cargo.toml; fi
  npx tauri build --debug --no-bundle
  e2e/servers.sh
  code=0; e2e/run.sh "$@" || code=$?
  rm -rf /dist/e2e-out; [ ! -d /tmp/e2e-out ] || cp -r /tmp/e2e-out /dist/e2e-out
  exit $code' run "$@"
