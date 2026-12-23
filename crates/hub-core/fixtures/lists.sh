#!/bin/bash
# Makes the lists of catalog.rs's tests again, with a new throwaway key that is not kept: crates/hub-core/fixtures/lists.sh
set -euo pipefail
cd "$(dirname "$0")"
tauri="$PWD/../../../app/node_modules/.bin/tauri"
tmp=$(mktemp -d); trap 'rm -rf "$tmp"' EXIT
"$tauri" signer generate -w "$tmp/key" -p throwaway --ci > /dev/null
cp "$tmp/key.pub" lists.pub
node - "$tmp/catalog.json" <<'JS'
const { readFileSync, writeFileSync } = require('node:fs');
const { apps } = JSON.parse(readFileSync('../catalog.json', 'utf8')), [own, safe] = apps;
const app = (id, more) => ({ ...safe, id, repo: `https://github.com/gyorgyreti/perecix-${id}`, windows: { keys: [id], exe: `${id}.exe` }, macos: { bundle_id: `hu.perecix.${id}`, names: [`${id}.app`] }, ...more });
const logo = { line: 'M60 60V140', whole: 'M60 60V140H140', gap: ['M60 140H140'], dot: [140, 140], status: [100, 100] };
writeFileSync(process.argv[2], JSON.stringify({ serial: 7, apps: [
  { ...own, repo: 'https://github.com/gyorgyreti/something-else', pubkey: null }, safe, app('books', { logo }),
  app('future', { needs: '99.0.0' }), app('widget', { kind: 'widget' }), app('escape', { macos: { bundle_id: 'x', names: ['../Safari.app'] } }),
  app('stranger', { repo: 'https://github.com/someone/else' }), app('books', { about: {} }),
] }, null, 2));
JS
for as in catalog-7 7; do
  "$tauri" signer sign -f "$tmp/key" -p throwaway --app-version "$as" "$tmp/catalog.json" > /dev/null
  node ../../../.github/list.mjs "$tmp/catalog.json" "$([ "$as" = 7 ] && echo list-as-a-release.json || echo list-7.json)"
done
