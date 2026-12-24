#!/usr/bin/env bash
# Puts the files of a release into out/ and signs the update packages: assemble.sh <Build's run> <part>...
# Parts: windows, mac. What is already in out/ stays as it is, so the Mac's files can be added later.
# Needs VERSION, GH_TOKEN and the updater's signing key.
set -euo pipefail
run=$1; shift
mkdir -p out
for part in "$@"; do
  gh run download "$run" --name "Perecix-$part" --dir "raw/$part"
  # GitHub changes the spaces of the names to dots
  find "raw/$part" -type f | while read -r f; do mv "$f" "out/$(basename "$f" | tr ' ' .)"; done
done
for f in out/*-setup.exe out/*.app.tar.gz; do
  if [ -f "$f" ] && [ ! -f "$f.sig" ]; then app/node_modules/.bin/tauri signer sign --app-version "$VERSION" "$f" > /dev/null; fi
done
node .github/latest.mjs out "$VERSION" "https://github.com/$GITHUB_REPOSITORY"
ls -l out
