# Perecix

[Magyarul](README.hu.md)

One app to install the Perecix apps and keep them up to date. It shows what can be installed on this machine, and says
why for what cannot.

| App | Windows (x64) | Mac | Android | Linux, iPhone |
|---|---|---|---|---|
| Perecix Safe | installs, updates, removes | installs, updates, removes | opens the APK in the browser | says why not |
| Perecix Notes | installs, updates, removes | installs, updates, removes | opens the APK in the browser | says why not |
| Perecix Capture | installs, updates, removes | installs, updates, removes | says why not | same |
| Perecix Home | a guide only | same | same | same |

## How it works

- **The list renews itself:** `crates/hub-core/catalog.json` holds each app's repository, public key, texts and the names
  it is installed under. It is built in, and a newer one is taken from the `catalog` release, so a new app needs no new
  version of Perecix. It is taken only if it is signed with Perecix's own key and its serial is higher; a web page cannot
  add an app or change where it comes from. Where Perecix itself comes from is never taken from outside.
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
from 0.7.0 while it runs, removes it, installs it afresh, installs, opens and removes Notes and Capture, then installs and opens Perecix itself.

### Adding an app

1. The app's repository makes releases with `latest.json` and signed files (`tauri-action` with an updater key does it).
2. An entry in `catalog.json`: `about` (English and Hungarian), `pubkey`, `targets`, `windows` (its Uninstall key, its exe),
   `macos` (bundle id, bundle name), `logo` (the drawing of its mark, if `perecix-logo.js` does not know it yet). If only a
   newer Perecix can handle it: `needs` (the lowest version).
3. Raise `serial` by one and push to `main`. After a good `Build`, `List` signs and publishes the list, and installed
   copies take it at their next look.

An app that is still being made can be there too: with `pubkey` as `null` it is shown as coming soon.

### Releasing

1. In the pull request, raise the version in `Cargo.toml`, `app/package.json` and `app/src-tauri/tauri.conf.json` (and in
   the two lock files).
2. `Build` makes and tries the installers, side by side. Once it is green, merge.
3. Push the tag `v<version>` on `main`. `Release` signs, checks and publishes the very files that Build has tried. Nothing
   is built again, unless something else got to `main` in the meantime. If only the Mac is missing, because it waits long
   for a free machine, Windows comes out after five minutes, and the Mac's files are added to the same release later; until
   then Macs are not offered the update.

**Which number goes up** (X.Y.Z): X if something people are used to stops working; Y for a new feature; Z for fixes and for
changes of texts. A new app in the list needs no new version.

**How deep the trials go** depends on the files changed since the last release (`.github/scope.py`), as a Z version may be a
corrected word and a corrected updater too:

- only texts, translations or the look: the installers are made and checked, the tests run, and Perecix has to start;
- anything else (installing, signatures, the list of the apps, the updater), a new X or Y, or if it cannot be told: real apps
  are installed, updated and removed with it too.

### Building on our own Mac

GitHub's free Macs are slow, and sometimes there is none. `.github/build-here.sh` makes the Mac's installer on our own Mac,
runs the tests, and hands it over to Build. Commit, start it, and when it says "push now", push and open the pull request:
Build makes the rest, waits for the Mac's files, and tries them on a clean Mac of GitHub. Merging and releasing are the same
as above. If the computer is off, there is nothing to do: Build makes everything itself, only slower. If the script fails,
*Re-run all jobs* at Build does the same.

The computer has no signing key, and nothing runs on it that GitHub could start. **Never start it on someone else's pull
request.** It needs `rustup` and `cargo` with both of the Mac's targets in `~/.perecix-build`, and a signed in `gh`.

### Building on our own PC

`.github/build-here-windows.sh` is the same for a Windows PC: it makes the Windows installer, runs the tests, and hands the
files over. Build makes the Mac's installer meanwhile, and tries the Windows one on a clean machine; a release can come out
before the Mac is ready, as always. Commit, then start it from PowerShell, and push when it says "push now":

```
& "$env:ProgramFiles\Git\bin\bash.exe" .github/build-here-windows.sh
```

The installer is not tried on the PC: the trial installs, updates and removes real apps, which may be in use there. What is
said above about signing keys, someone else's pull requests and failures holds here too. Only one of the two computers should
work on the same content.

It needs `rustup` and `cargo`, and `jq` and a signed in `gh` in `bin`, all in `~/.perecix-build` (or in the folder named in
`PERECIX_BUILD`). On the computer itself it needs Git, Node 22 and the C++ tools of Visual Studio.

MIT, see [LICENSE](LICENSE).
