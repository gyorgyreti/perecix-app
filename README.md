# Perecix

[Magyarul](README.hu.md)

One app to install the Perecix apps and keep them up to date. It shows what can be installed on this machine, and says
why for what cannot.

| App | Windows (x64) | Mac | Android | Linux, iPhone |
|---|---|---|---|---|
| Perecix Safe | installs, updates, removes | installs, updates, removes | opens the APK in the browser | says why not |
| Perecix Notes | installs, updates, removes | installs, updates, removes | opens the APK in the browser | says why not |
| Perecix Home | a guide only | same | same | same |

## How it works

- **The list is built in:** `crates/hub-core/catalog.json` holds each app's repository, public key and the names it is
  installed under. A web page cannot add an app or change where it comes from.
- **The newest version** comes from the `latest.json` of the app's newest GitHub release (the format of Tauri's updater).
- **Nothing runs without a good signature:** the file must be signed by the app's own key, for that very version, and
  must come from the app's own releases.
- **Windows:** the app's own NSIS installer runs silently, for this user, without administrator rights.
- **Mac:** the bundle is swapped in one step, and the old one is put back if anything fails. An open app is asked to close
  and is started again.
- **Removing** an app never touches what the user made in it.
- **Watching for updates** in the background (start with the system, tray icon, notification) is asked for once, off until then.

## Development

Rust, Node.js 22; the interface is Svelte in Tauri 2.

```bash
cd app && npm ci && npm run tauri dev
cargo test --workspace
cd app && npm run build && python ../tests/ui.py     # the interface over a made-up backend (needs playwright)
cargo run -p hub-core --example hub status           # the core without the window
```

`Build` (GitHub Actions) makes both installers on every push, and tries them on clean machines: it updates the real Safe
from 0.7.0 while it runs, removes it, installs it afresh, installs, opens and removes Notes, then installs and opens Perecix itself.

### Adding an app

1. The app's repository makes releases with `latest.json` and signed files (`tauri-action` with an updater key does it).
2. An entry in `catalog.json`: `pubkey`, `targets`, `windows` (its Uninstall key, its exe), `macos` (bundle id, bundle name).
3. Its texts in `app/src/lib/messages.ts` (English and Hungarian), and its mark in `perecix-logo.js`.

An app that is still being made can be there too: with `pubkey` as `null` it is shown as coming soon.

### Releasing

Raise the version in `Cargo.toml`, `app/package.json` and `app/src-tauri/tauri.conf.json`, then push the tag `v<version>`.
Installed copies can only see it when the repository is public.

MIT, see [LICENSE](LICENSE).
