"""How much of the trials does this change need? Compares the files with the last released version and prints a line for
GITHUB_OUTPUT: depth (texts | part | full).

  texts  only texts changed: the installers are made and checked, and Perecix has to start
  part   only the look of the interface changed: the same, with the tests
  full   everything else, a new X or Y in the version X.Y.Z, and whenever it cannot be told: real apps are installed,
         updated and removed with it too

Usage: scope.py [full]"""

import json
import re
import subprocess
import sys

# Files of texts: a string that changed in them is a text. Elsewhere only the two texts given to tr(), tr!() and trf!() are.
TEXTS = [r"app/src/lib/messages\.ts", r"app/src-tauri/nsis/Hungarian\.nsh"]
# These carry the version number too: a change of that alone does not count.
VERSIONED = ["Cargo.toml", "Cargo.lock", "app/package.json", "app/package-lock.json", "app/src-tauri/tauri.conf.json"]
# The look of the interface. Installing, signatures, the list of the apps and the updater are not here on purpose.
LOOK = r"app/src/(App\.svelte|base\.css|lib/(Card|HomeGuide|Icon)\.svelte|lib/perecix-logo\.(js|d\.ts))"


def git(*args):
    return subprocess.run(["git", *args], capture_output=True, text=True, check=True).stdout


def without_texts(name, text):
    """The file with its texts emptied; what is filled into a text ({name}, ${name}) stays."""
    string = r'"(?:[^"\\\n]|\\.)*"' + ("" if name.endswith((".rs", ".kt")) else r"|'(?:[^'\\\n]|\\.)*'|`(?:[^`\\]|\\.)*`")
    empty = lambda m: re.sub(string, lambda s: '"' + "".join(re.findall(r"\$?\{[^}]*\}", s[0])) + '"', m[0])
    if any(re.fullmatch(p, name) for p in TEXTS):
        return re.sub(string, empty, text)
    return re.sub(rf"\btrf?!?\((?:\s*(?:this|ctx)\s*,)?\s*(?:{string})\s*,\s*(?:{string})", empty, text)


def only_texts(name, last):
    try:
        return without_texts(name, git("show", f"{last}:{name}")) == without_texts(name, git("show", f"HEAD:{name}"))
    except (subprocess.CalledProcessError, UnicodeDecodeError):
        return False  # a new, a deleted or a binary file


def depth():
    if "full" in sys.argv[1:]:
        return "full", "asked for"
    tags = [t for t in git("tag", "--merged", "HEAD", "--sort=-v:refname").split() if re.fullmatch(r"v\d+\.\d+\.\d+", t)]
    if not tags:
        return "full", "no released version to compare with"
    last, found = tags[0], "texts"
    version = json.loads(git("show", "HEAD:app/src-tauri/tauri.conf.json"))["version"]
    if version.split(".")[:2] != last[1:].split(".")[:2]:
        return "full", f"{last} -> {version}"
    for f in git("diff", "--name-only", "--no-renames", last, "HEAD").splitlines():
        if f.endswith(".md") or only_texts(f, last):
            continue
        if f in VERSIONED:
            lines = [l[1:] for l in git("diff", "-U0", last, "HEAD", "--", f).splitlines() if re.match(r"[+-](?![+-]{2} )", l)]
            if all(re.fullmatch(r'\s*"?version"?\s*[:=]\s*"[\d.]+",?\s*', l) for l in lines):
                continue
        if not re.fullmatch(LOOK, f):
            return "full", f"{f} changed since {last}"
        found = "part"
    return found, f"since {last}"


name, why = depth()
print(f"depth={name}")
print(f"::notice title=Trials::{name} ({why})", file=sys.stderr)
