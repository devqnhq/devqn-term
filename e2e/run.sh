#!/bin/bash
# Runs the end-to-end tests on a screen, a session bus and a keychain of their own.
cd "$(dirname "$0")/.." || exit 1
rm -rf /tmp/e2e-keys; mkdir -p /tmp/e2e-keys
export HOME=/tmp/e2e-keys
exec dbus-run-session -- xvfb-run -a -s '-screen 0 1400x900x24' bash -c \
  'echo -n x | gnome-keyring-daemon --unlock --components=secrets >/dev/null 2>&1; exec node e2e/run.mjs "$@"' run "$@" 2>/tmp/e2e-stderr.txt
