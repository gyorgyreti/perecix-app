# Perecix

[Magyarul](README.hu.md)

One app to install the Perecix apps and keep them up to date. It shows what can be installed on this machine, and says
why for what cannot.

| App | Windows (x64) | Mac | Android | Linux, iPhone |
|---|---|---|---|---|
| Perecix Safe | installs, updates, removes | installs, updates, removes | opens the APK in the browser | says why not |
| Perecix Notes | installs, updates, removes | installs, updates, removes | opens the APK in the browser | says why not |
| Perecix Capture | installs, updates, removes | installs, updates, removes | says why not | same |
| Perecix Scripts | installs, updates, removes | installs, updates, removes | says why not | same |
| Perecix Home | a guide only | same | same | same |

## How it works

- **The list renews itself:** `crates/hub-core/catalog.json` holds each app's repository, public key, texts and the names
  it is installed under. It is built in, and a newer one is taken from the `catalog` release, so a new app needs no new
  version of Perecix. It is taken only if it is signed with Perecix's own key and its serial is higher; a web page cannot
  add an app or change where it comes from. Where Perecix itself comes from is never taken from outside.
- **The newest version** comes from the `latest.json` of the app's newest GitHub release (the format of Tauri's updater).
- **Nothing runs without a good signature:** the file must be signed by the app's own key, for that very version, and
  must come from the app's own releases.
- **Windows:** the app's own NSIS installer runs silently, for this user, without administrator rights. For an app that works as
  administrator (Scripts) Windows asks for permission, at every install, update and removal.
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

Before a release GitHub tries both installers on clean machines: it updates the real Safe
from 0.7.0 while it runs, removes it, installs it afresh, installs, opens and removes Notes, Capture and Scripts, then installs and opens Perecix itself.

### Adding an app

1. The app's repository makes releases with `latest.json` and signed files (`tauri-action` with an updater key does it).
2. An entry in `catalog.json`: `about` (English and Hungarian), `pubkey`, `targets`, `windows` (its Uninstall key, its exe),
   `macos` (bundle id, bundle name; only what it has a version for is needed), `logo` (the drawing of its mark, if `perecix-logo.js` does not know it yet). If only a
   newer Perecix can handle it: `needs` (the lowest version).
3. Raise `serial` by one and push to `main`. Then start the `List` workflow by hand on `main`, with *publish* ticked: it
   signs and publishes the list, and installed copies take it at their next look. Without *publish* it is only a rehearsal.

An app that is still being made can be there too: with `pubkey` as `null` it is shown as coming soon.

### Releasing

1. In the pull request, raise the version in `Cargo.toml`, `app/package.json` and `app/src-tauri/tauri.conf.json` (and in
   the two lock files).
2. Try the change on your own computer, then merge it to `main`. Pull requests, pushes and tags start no workflow.
3. [Perecix Deploy](https://github.com/gyorgyreti/perecix-deploy) makes the release from `main`. It has the installers made and tried on our own computers,
   and GitHub tries them on clean machines and signs them. Then it publishes the very files that were tried, all systems
   together. If a trial fails, nothing is published.

**Which number goes up** (X.Y.Z): X if something people are used to stops working; Y for a new feature; Z for fixes and for
changes of texts. A new app in the list needs no new version.

**How deep the trials go:** before a release every trial runs, whatever has changed.

### Building on our own Mac

Deploy starts `.github/build-here.sh` on our own Mac: it makes the Mac's installer and runs the tests. By hand it is good
for looking at the files. Commit first, then:

```
.github/build-here.sh --no-hand
```

The computer has no signing key. The script runs what is in the commit, so **never start it on someone else's pull request.**

It needs `rustup` and `cargo` with both of the Mac's targets in `~/.perecix-build`.

### Building on our own PC

`.github/build-here-windows.sh` is the same for a Windows PC: it makes the Windows installer and runs the tests. By hand,
from PowerShell:

```
& "$env:ProgramFiles\Git\bin\bash.exe" .github/build-here-windows.sh --no-hand
```

The installer is not tried on the PC: the trial installs, updates and removes real apps, which may be in use there. What is
said above about signing keys and someone else's pull requests holds here too.

It needs `rustup` and `cargo`, and `jq` in `bin`, all in `~/.perecix-build` (or in the folder named in
`PERECIX_BUILD`). On the computer itself it needs Git, Node 22 and the C++ tools of Visual Studio.

MIT, see [LICENSE](LICENSE).
