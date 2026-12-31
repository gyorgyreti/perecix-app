#!/bin/bash
# Only for the CI's throwaway machine: installs and removes real programs.
set -eu
[ -n "${CI:-}" ] || { echo "only in the CI"; exit 1; }
fail() { echo "::error title=Trial::$1"; exit 1; }
version() { /usr/libexec/PlistBuddy -c "Print :CFBundleShortVersionString" "$1/Contents/Info.plist" 2>/dev/null || true; }
mkdir -p pictures
hub=${HUB:-target/debug/examples/hub}  # made by build-here.sh, if it comes from there
# as if a browser had saved it: what does the Mac say at the first start?
downloaded() {
  xattr -w -r com.apple.quarantine "0083;$(printf %x "$(date +%s)");Safari;$(uuidgen)" "$1"
  # "open" waits for the answer to macOS's question, and nobody is here to give it: it gets ten seconds.
  open "$1" & local asked=$!; sleep 10; screencapture -x "pictures/$2" || true
  kill "$asked" 2>/dev/null || true
  killall CoreServicesUIAgent 2>/dev/null || true; xattr -d -r com.apple.quarantine "$1" 2>/dev/null || true
}
# fresh <id>: installed, started and removed on this kind of Mac
if [ "$1" = fresh ]; then
  [ -n "${HUB:-}" ] || cargo build -q -p hub-core --example hub
  case "$2" in safe) app="Perecix Safe"; exe=george-safe;; notes) app="Perecix Notes"; exe=perecix-notes;; capture) app="Perecix Capture"; exe=perecix-capture;; scripts) app="Perecix Scripts"; exe=perecix-scripts;; *) fail "unknown: $2";; esac
  place="/Applications/$app.app"
  if "$hub" status | grep "^$2 .*NotYet"; then
    echo "::warning title=$app ($(uname -m))::its newest release has no Mac file yet, so it was not tried"; exit 0
  fi
  "$hub" install "$2" || fail "$app is not installed"
  lipo -archs "$place/Contents/MacOS/$exe" | grep -q "$(uname -m)" || fail "$app has no part for $(uname -m)"
  "$hub" launch "$2"; sleep 8
  pgrep -f "$place/Contents/MacOS/$exe" > /dev/null || fail "$app does not run"
  screencapture -x "pictures/$2-$(uname -m).png" || true
  v=$(version "$place")
  "$hub" uninstall "$2"
  [ ! -e "$place" ] || fail "$app is still installed"
  echo "::notice title=$app ($(uname -m))::$v installed, started, removed"
elif [ "$1" = safe ]; then
  [ -n "${HUB:-}" ] || cargo build -q -p hub-core --example hub
  hub() { "$hub" "$@" || fail "hub $*"; }
  SAFE="/Applications/Perecix Safe.app"; RUN="$SAFE/Contents/MacOS/george-safe"
  hub status
  # 0.8.1 was the first one with a part for Intel
  if [ "$(uname -m)" = arm64 ]; then old=0.7.0 kind=aarch64; else old=0.8.1 kind=universal; fi
  curl -sfL -o "$RUNNER_TEMP/old.tar.gz" "https://github.com/gyorgyreti/perecix-safe/releases/download/v$old/Perecix.Safe_$kind.app.tar.gz"
  tar -xzf "$RUNNER_TEMP/old.tar.gz" -C /Applications
  [ "$(version "$SAFE")" = "$old" ] || fail "the old Safe is not there"
  cp -R "$SAFE" "$RUNNER_TEMP/"
  downloaded "$RUNNER_TEMP/Perecix Safe.app" "safe-$old-from-a-browser.png"
  if "$hub" status | grep '^safe .*NotYet'; then
    echo "::warning title=Safe (macOS)::its newest release has no Mac file yet, so the update was not tried"; exit 0
  fi
  hub launch safe; sleep 8
  before=$(pgrep -f "$RUN") || fail "the old Safe does not run"
  hub install safe; sleep 5
  v=$(version "$SAFE")
  [ -n "$v" ] && [ "$v" != "$old" ] || fail "not updated: $v"
  after=$(pgrep -f "$RUN") || fail "Safe was running, but it was not started again"
  [ "$before" != "$after" ] || fail "the old Safe still runs"
  new="$RUNNER_TEMP/new"; mkdir -p "$new"
  url=$(curl -sfL https://github.com/gyorgyreti/perecix-safe/releases/latest/download/latest.json | jq -r '.platforms["darwin-aarch64"].url')
  curl -sfL "$url" | tar -xz -C "$new"
  diff -r "$new/Perecix Safe.app" "$SAFE" || fail "the bundle is not the released one"
  hub uninstall safe
  [ ! -e "$SAFE" ] || fail "still installed"
  [ -d "$HOME/Library/Application Support/George Safe" ] || fail "the user's data is gone"
  hub install safe
  [ "$(version "$SAFE")" = "$v" ] || fail "not installed afresh"
  hub launch safe; sleep 5; pgrep -f "$RUN" > /dev/null || fail "the fresh Safe does not start"
  downloaded "$new/Perecix Safe.app" safe-from-a-browser.png
  [ -z "$(find /Applications -maxdepth 1 -name '.perecix-*')" ] || fail "leftovers in Applications"
  echo "::notice title=Safe (macOS)::updated from $old to $v while running, removed, installed afresh"
else
  tar -xzf "${2:-target/Perecix_universal.app.tar.gz}" -C /Applications
  for a in arm64 x86_64; do
    codesign -dv --arch $a /Applications/Perecix.app/Contents/MacOS/perecix || fail "no signed $a part"
  done
  codesign --verify --deep --strict /Applications/Perecix.app || fail "the bundle is not signed as a whole"
  # The question is asked about a copy: while it is on the screen, macOS refuses to open the app itself (-10673).
  cp -R /Applications/Perecix.app "$RUNNER_TEMP/"
  downloaded "$RUNNER_TEMP/Perecix.app" perecix-from-a-browser.png
  for i in 1 2 3 4 5; do open /Applications/Perecix.app && break; sleep 3; done; sleep 15
  pgrep -f /Applications/Perecix.app/Contents/MacOS/perecix > /dev/null || fail "it does not run"
  screencapture -x pictures/perecix.png || true
  echo "::notice title=Perecix (macOS)::installed and running"
fi
