#!/usr/bin/env bash
# Makes the Mac's installer of the current commit on this Mac, much faster than GitHub's free machines, runs the tests, and
# hands it over to the Build workflow, which makes the rest and tries it on a clean machine. No signing key is needed here,
# and nothing here waits for work from GitHub: it runs only when started.
#
#   build-here.sh             commit first, start this, then push and open the pull request (or start Build by hand)
#   build-here.sh --no-hand   the same without GitHub, to look at the files
#
# It tells GitHub about itself first (a draft release named local-<key>, seen only by those who may write to the
# repository), and Build waits for it. If this computer is off, nobody starts it, and Build makes everything itself.
# Never run it on someone else's pull request: it runs what is in it.
#
# Everything it needs is in ~/.perecix-build (PERECIX_BUILD to change it): rustup and cargo.
# See "Building on our own Mac" in the README.
set -euo pipefail
hand=yes
for a in "$@"; do case $a in --no-hand) hand= ;; *) echo "unknown: $a"; exit 2 ;; esac; done
repo=$(git rev-parse --show-toplevel); cd "$repo"
name=perecix-app
export GH_REPO=gyorgyreti/$name
T=${PERECIX_BUILD:-$HOME/.perecix-build}; W=$T/$name; mkdir -p "$W" "$T/home"
began=$SECONDS
say() { printf '%4d s  %s\n' $((SECONDS - began)) "$*"; }
[ -z "$(git status --porcelain)" ] || { echo "Commit first: the files have to come from a commit."; exit 1; }
for f in rustup cargo/bin/cargo; do [ -e "$T/$f" ] || { echo "$T/$f is missing, see the README."; exit 1; }; done

commit=$(git rev-parse HEAD); key=$(.github/tested.sh key); draft=local-$key
if [ -n "$hand" ]; then
  if gh release view "local-windows-$key" > /dev/null 2>&1; then echo "Our PC is already working on this."; exit 1; fi
  gh release view "$draft" > /dev/null 2>&1 || gh release create "$draft" --draft --title "Being built on our own Mac" --notes "Build takes the files from here, then deletes it." > /dev/null
  say "GitHub knows about it: push now"
fi
pids=()
stop() { local c; for c in $(pgrep -P "$1"); do stop "$c"; done; kill "$1" 2> /dev/null || true; }
finish() {
  code=$?
  for p in ${pids[@]+"${pids[@]}"}; do stop "$p"; done
  if [ $code != 0 ] && [ -n "$hand" ]; then
    HOME=$user gh release delete "$draft" --yes 2> /dev/null || true
    say "it failed: run all the jobs of Build again, and GitHub makes everything itself"
  fi
  [ "$(readlink "$T/running")" != $$ ] || rm -f "$T/running"
}

user=$HOME
# The tools keep their own things in the same folder, not in the user's.
export HOME=${PERECIX_TEST_HOME:-$T/home} RUSTUP_HOME=$T/rustup CARGO_HOME=$T/cargo npm_config_cache=$T/npm CI=true
for n in $(ls -d "$user"/.nvm/versions/node/v* 2> /dev/null | sort -V | tail -1); do PATH=$n/bin:$PATH; done  # the newest one
PATH=$T/cargo/bin:$PATH
trap finish EXIT
# One at a time on this computer, of all our apps: emulators that have to share it are too slow for the trials.
told=
until ln -s $$ "$T/running" 2> /dev/null; do
  if ! kill -0 "$(readlink "$T/running")" 2> /dev/null; then rm -f "$T/running"; continue; fi
  [ -n "$told" ] || say "waiting for another build here"; told=yes; sleep 5
done

# A copy of its own; what was compiled earlier stays in it.
copy() {
  [ -d "$W/$1/.git" ] || git clone -q --no-checkout "$repo" "$W/$1"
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

mac() {
  copy mac
  .github/mac-installer.sh
}
mac_tests() {
  cd "$W/mac"
  cargo test --workspace
  # for the trials with real apps on GitHub's Intel Mac (trial.sh)
  cargo build -p hub-core --example hub --target x86_64-apple-darwin
  cp target/x86_64-apple-darwin/debug/examples/hub "$W/out/hub"
}

mkdir -p "$W/out"; find "$W/out" "$W/mac/target/universal-apple-darwin/release/bundle" -type f -delete 2> /dev/null || true
step mac mac
all_well
step mac-tests mac_tests
all_well

cp "$W"/mac/target/universal-apple-darwin/release/bundle/dmg/*.dmg "$W"/mac/target/*.app.tar.gz "$W/out/"
jq -n --arg commit "$commit" '{commit: $commit}' > "$W/out/ready.json"
say "made and tried: $(cd "$W/out" && ls | tr '\n' ' ')"
if [ -n "$hand" ]; then
  # ready.json goes last: Build takes the files when it sees it
  (cd "$W/out" && HOME=$user gh release upload "$draft" --clobber ./*.dmg ./*.app.tar.gz hub && HOME=$user gh release upload "$draft" --clobber ready.json)
  say "handed over to Build"
fi
