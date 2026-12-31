#!/usr/bin/env bash
# Makes the Windows installer of the current commit on this PC, runs the tests, and hands it over to the Build workflow, which
# makes the Mac's and tries the Windows one on a clean machine. The Windows pair of build-here.sh; what is said there holds
# here too: no signing key, and it runs only when started.
#
#   & "$env:ProgramFiles\Git\bin\bash.exe" .github/build-here-windows.sh     from PowerShell; its own "bash" may be WSL's
#
#   (nothing)   commit first, start this, then push and open the pull request (or start Build by hand)
#   --no-hand   the same without GitHub, to look at the files
#
# The draft release is named local-windows-<key> here, so that Build knows which files come. The installer is only made
# here: its trial installs, updates and removes real apps, which this PC may have in use.
# Never run it on someone else's pull request: it runs what is in it.
#
# Everything it needs is in ~/.perecix-build (PERECIX_BUILD to change it): rustup, cargo, and jq and gh in bin.
# See "Building on our own PC" in the README.
set -euo pipefail
case $(uname) in MINGW* | MSYS* | CYGWIN*) ;; *) echo "Start it with Git's bash on Windows; build-here.sh is for the Mac."; exit 1 ;; esac
hand=yes
for a in "$@"; do case $a in --no-hand) hand= ;; *) echo "unknown: $a"; exit 2 ;; esac; done
repo=$(git rev-parse --show-toplevel); cd "$repo"
name=perecix-app
export GH_REPO=gyorgyreti/$name
T=$(cygpath -m "${PERECIX_BUILD:-$HOME/.perecix-build}"); W=$T/$name; mkdir -p "$W"
began=$SECONDS
say() { printf '%4d s  %s\n' $((SECONDS - began)) "$*"; }
[ -z "$(git status --porcelain)" ] || { echo "Commit first: the files have to come from a commit."; exit 1; }
for f in rustup cargo/bin/cargo.exe bin/jq.exe; do [ -e "$T/$f" ] || { echo "$T/$f is missing, see the README."; exit 1; }; done

# The tools keep their own things in the same folder, not in the user's.
export RUSTUP_HOME=$T/rustup CARGO_HOME=$T/cargo npm_config_cache=$T/npm CI=true
PATH=$(cygpath -u "$T")/bin:$(cygpath -u "$T")/cargo/bin:$PATH

commit=$(git rev-parse HEAD); key=$(.github/tested.sh key); draft=local-windows-$key
if [ -n "$hand" ]; then
  gh auth status > /dev/null 2>&1 || { echo "gh is not signed in: gh auth login"; exit 1; }
  if gh release view "local-$key" > /dev/null 2>&1; then echo "Our Mac is already working on this."; exit 1; fi
  gh release view "$draft" > /dev/null 2>&1 || gh release create "$draft" --draft --title "Being built on our own PC" --notes "Build takes the files from here, then deletes it." > /dev/null
  say "GitHub knows about it: push now"
fi
pids=()
# Windows programs don't end with the bash that started them: the whole tree has to be ended by Windows.
stop() { local w; w=$(cat "/proc/$1/winpid" 2> /dev/null) && MSYS_NO_PATHCONV=1 taskkill /F /T /PID "$w" > /dev/null 2>&1 || true; }
finish() {
  code=$?
  for p in ${pids[@]+"${pids[@]}"}; do stop "$p"; done
  [ "$(cat "$T/running/pid" 2> /dev/null)" != $$ ] || rm -rf "$T/running"
  if [ $code != 0 ] && [ -n "$hand" ]; then
    gh release delete "$draft" --yes 2> /dev/null || true
    say "it failed: run all the jobs of Build again, and GitHub makes everything itself"
  fi
}
trap finish EXIT
# One at a time on this computer, of all our apps: the emulators of the others need it for themselves. (A folder, as Git's
# bash makes copies instead of links.)
told=
until mkdir "$T/running" 2> /dev/null; do
  other=$(cat "$T/running/pid" 2> /dev/null || true)
  if [ -n "$other" ] && ! kill -0 "$other" 2> /dev/null; then rm -rf "$T/running"; continue; fi
  [ -n "$told" ] || say "waiting for another build here"; told=yes; sleep 5
done
echo $$ > "$T/running/pid"

# Two copies, as two builds in one folder would wait for each other. What was compiled earlier stays in them.
copy() {
  [ -d "$W/$1/.git" ] || git clone -q --no-checkout -c core.autocrlf=false -c core.longpaths=true "$repo" "$W/$1"
  git -C "$W/$1" fetch -q --tags --force "$repo" "$commit"
  git -C "$W/$1" checkout -q --force --detach "$commit"
  cd "$W/$1"
  [ "$(git rev-parse HEAD)" = "$commit" ] || exit 1
  if ! cmp -s app/package-lock.json app/node_modules/.made-from; then (cd app && npm ci); cp app/package-lock.json app/node_modules/.made-from; fi
}
# How many tests and checks of a step are done: Perecix Deploy shows the percentage from these lines.
progress() {  # progress <step> [1 when the step itself is ready too]
  local count
  count=$(grep -cE '^(test .* [.][.][.] ok|ok: | *[0-9]+ s  fine: )' "$W/$1.log" 2> /dev/null)
  echo "PROGRESS $1 $((${count:-0} + ${2:-0}))"
}
# Runs a step in the background, its output goes to a file.
step() {
  local n=$1; shift
  (
    s=$SECONDS; set +e
    export PYTHONUNBUFFERED=1; : > "$W/$n.log"
    (last=; while sleep 2 && kill -0 $$ 2> /dev/null; do now=$(progress "$n"); [ "$now" = "$last" ] || echo "$now"; last=$now; done) & watch=$!
    (set -e; "$@") > "$W/$n.log" 2>&1
    result=$?
    { kill $watch; wait $watch; } 2> /dev/null
    if [ $result = 0 ]; then progress "$n" 1; say "$n: ready in $((SECONDS - s)) s"; else say "$n: FAILED, see $W/$n.log"; tail -25 "$W/$n.log"; exit 1; fi
  ) &
  pids+=($!)
}
all_well() { local p bad=; for p in "${pids[@]}"; do wait "$p" || bad=yes; done; pids=(); [ -z "$bad" ] || exit 1; }

windows() {
  copy windows
  # The NSIS that Tauri downloads stays in the copy too, not in the user's folder.
  cd app; npx tauri build --bundles nsis --config '{"bundle":{"useLocalToolsDir":true}}'
}
tests() {
  copy tests
  (cd app && npm run check && npm run build)
  cargo test --workspace
  # for the trials with real apps on GitHub's clean machine (trial.ps1)
  cargo build -p hub-core --example hub
}

mkdir -p "$W/out"; find "$W/out" "$W/windows/target/release/bundle" -type f -delete 2> /dev/null || true
step windows windows
step tests tests
all_well

cp "$W"/windows/target/release/bundle/nsis/*-setup.exe "$W/tests/target/debug/examples/hub.exe" "$W/out/"
jq -n --arg commit "$commit" '{commit: $commit}' > "$W/out/ready.json"
say "made and tested: $(cd "$W/out" && ls | tr '\n' ' ')"
if [ -n "$hand" ]; then
  # ready.json goes last: Build takes the files when it sees it
  (cd "$W/out" && gh release upload "$draft" --clobber ./*-setup.exe hub.exe && gh release upload "$draft" --clobber ready.json)
  say "handed over to Build"
fi
