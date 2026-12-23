#!/bin/bash
# Only for the CI's throwaway machine: installs and removes real programs.
set -eu
[ -n "${CI:-}" ] || { echo "only in the CI"; exit 1; }
fail() { echo "::error title=Trial::$1"; exit 1; }
version() { /usr/libexec/PlistBuddy -c "Print :CFBundleShortVersionString" "$1/Contents/Info.plist" 2>/dev/null || true; }
mkdir -p pictures
if [ "$1" = safe ]; then
  cargo build -q -p hub-core --example hub
  hub() { target/debug/examples/hub "$@" || fail "hub $*"; }
  SAFE="/Applications/Perecix Safe.app"; RUN="$SAFE/Contents/MacOS/george-safe"
  hub status
  curl -sfL -o "$RUNNER_TEMP/old.tar.gz" https://github.com/gyorgyreti/perecix-safe/releases/download/v0.7.0/Perecix.Safe_aarch64.app.tar.gz
  tar -xzf "$RUNNER_TEMP/old.tar.gz" -C /Applications
  [ "$(version "$SAFE")" = 0.7.0 ] || fail "the old Safe is not there"
  hub launch safe; sleep 8
  before=$(pgrep -f "$RUN") || fail "the old Safe does not run"
  hub install safe; sleep 5
  v=$(version "$SAFE")
  [ -n "$v" ] && [ "$v" != 0.7.0 ] || fail "not updated: $v"
  after=$(pgrep -f "$RUN") || fail "Safe was running, but it was not started again"
  [ "$before" != "$after" ] || fail "the old Safe still runs"
  codesign --verify --deep "$SAFE" || fail "the bundle is damaged"
  hub uninstall safe
  [ ! -e "$SAFE" ] || fail "still installed"
  [ -d "$HOME/Library/Application Support/George Safe" ] || fail "the user's data is gone"
  hub install safe
  [ "$(version "$SAFE")" = "$v" ] || fail "not installed afresh"
  hub launch safe; sleep 5; pgrep -f "$RUN" > /dev/null || fail "the fresh Safe does not start"
  [ -z "$(find /Applications -maxdepth 1 -name '.perecix-*')" ] || fail "leftovers in Applications"
  echo "::notice title=Safe (macOS)::updated from 0.7.0 to $v while running, removed, installed afresh"
else
  cp -R target/release/bundle/macos/Perecix.app /Applications/
  open /Applications/Perecix.app; sleep 15
  pgrep -f /Applications/Perecix.app/Contents/MacOS/perecix > /dev/null || fail "it does not run"
  screencapture -x pictures/perecix.png || true
  echo "::notice title=Perecix (macOS)::installed and running"
fi
