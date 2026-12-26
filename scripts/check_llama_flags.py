#!/usr/bin/env python3
"""Every flag the controller can write to llama-server is one the server knows.

llama.cpp took `--mmap`, `--no-mmap` and `--mlock` away for `--load-mode`. A new build was put on the machine and everything went on looking well: a cell with one of them says
"invalid argument" and does not start, and two of thirty did, only nobody had started those two yet (2026-11-03). The flags are read out of the code that writes them and held to contract/llama-server-help.txt, the
`--help` of the build last checked. A new build: write that file again; what it no longer knows goes red here.

`config/extra.rs` is left out: it reads what an operator pasted, the old flags too, and writes fields.

Since llama.cpp is a package of the caravan (#229, engines/llama-server/engine.toml) the help is that package's: the commit its header
names is the one the package pins, or the flags are held to a build no machine installs from the caravan. And the web UI the package
fetches for its pin is named after the pinned tag, `llama-ui-<tag>.tar.gz`: its first install step finds the UI of its own version by
the folder's name, and a file of another name would leave the pin to llama.cpp's own download, quietly.

Run: python3 scripts/check_llama_flags.py
"""
import re
import sys
import tomllib
from pathlib import Path

from _rust_source import RustSource
from check_engine_names import Sources

ROOT = Path(__file__).resolve().parent.parent
# The code that writes a line, and the tables that advise one (#651): an advice goes into the line as the value of the alias whose
# command writes its flag, so a flag the build does not know would be advised to every new build of it. The page advises too: the depth
# of a held draft (static/js/cell-config.js DraftDepth) and the YaRN of a long window.
WRITERS = ("rust/crates/admin/src/config/args.rs", "rust/crates/admin/src/config/args/*.rs", "rust/crates/admin/src/config/args/migration/*.rs",
           "rust/crates/admin/src/models/defaults.rs", "rust/crates/admin/src/models/family_advice.rs",
           "static/js/cell-config.js")
HELP = ROOT / "contract" / "llama-server-help.txt"
PACKAGE = ROOT / "engines" / "llama-server" / "engine.toml"
FLAG = re.compile(r'"(--[a-z0-9][a-z0-9-]*)"')
KNOWN = re.compile(r"(?<![\w-])(--[a-z0-9][a-z0-9-]*)")
HEADER_COMMIT = re.compile(r"^# llama-server --help of the build .*\bcommit ([0-9a-f]{7,40})\)", re.MULTILINE)
UI = "llama-ui-"


def pinned(help_text):
    """What ties the help and the package's web UI to the package's pin: problems in words, none when they hold."""
    problems = []
    if not PACKAGE.is_file():
        return [f"{PACKAGE.relative_to(ROOT)} is not there: the help is the package's"]
    package = tomllib.loads(PACKAGE.read_text(encoding="utf-8"))
    git = package.get("source", {}).get("git", {})
    commit, tag = git.get("commit", ""), git.get("tag", "")
    said = HEADER_COMMIT.search(help_text)
    if not said:
        problems.append(f"{HELP.relative_to(ROOT)}: its first line names no commit of the build it is the help of")
    elif not commit.startswith(said.group(1)):
        problems.append(f"{HELP.relative_to(ROOT)} is the help of commit {said.group(1)}, and the package pins {commit or 'none'}: "
                        "write the help again from the build of the pin")
    uis = [one.get("name", "") for one in package.get("fetch", []) if one.get("name", "").startswith(UI)]
    if uis != [f"{UI}{tag}.tar.gz"]:
        problems.append(f"{PACKAGE.relative_to(ROOT)}: the web UI fetched for the pin is named {uis or 'nowhere'}, not "
                        f"{UI}{tag}.tar.gz — the first install step finds it by the version that names the folder")
    return problems


def preview_keys(help_text):
    """#670: the key written by the builders, its documented environment name and the one rule that hides it (`KeyMask`, `SecretSigns`) cannot drift."""
    src = ROOT / "rust/crates/admin/src"
    problems = []
    mask = src / "config/shown/key_mask.rs"
    flags = re.search(r'const FLAGS: [^=]+ = \[([^]]+)\];', mask.read_text(encoding="utf-8").split("#[cfg(test)]")[0])
    if not flags:
        return ["the preview has no key rule"]
    names = FLAG.findall(flags[1])
    # The full name and its two approved abbreviations, independently of the engine's argument parser.
    key = re.search(r'^--([\w-]+) KEY\s+API key\b[^\n]*(?:\n +[^\n]*)*?\(env: (\w+)\)', help_text, re.MULTILINE)
    if not key:
        return ["the pinned help no longer says the API key and its environment variable"]
    flag = "--" + key[1]
    # A variable is told by a word of its name (#772), and the documented one by its last.
    if names != [flag, flag[:-1], flag[:-2]] or key[2].lower().split("_")[-1] not in RustSource.words("admin/src/config/shown/secrets.rs", "WORDS"):
        problems.append("the preview must hide the key, its two abbreviations and every variable whose name says a key")
    tables = ("config/args/migration.rs", "config/args/service.rs", "config/extra.rs")
    for module in tables:
        table = src / module
        pairs = re.findall(r'\("([^"]+)", "API_KEY"\)', table.read_text(encoding="utf-8").split("#[cfg(test)]")[0])
        if pairs != [flag]:
            problems.append(f"{table.name}: the API_KEY writer and the preview disagree")
    # Scan each crate's production code. Only the validated mapping itself and the plain field lists are declarations.
    options = "|".join("--" + name[2:].replace("-", "[-_]") for name in names)
    secret = re.compile(rf'"(?:{options}|(?:\w*_)?API_KEY)(?:=|")')
    tests = Sources().tests
    trees = sorted(path.relative_to(RustSource.CRATES) for path in RustSource.CRATES.glob("*/src") if path.is_dir())
    for path, lines in RustSource.files(*trees):
        module = path.removeprefix("rust/crates/admin/src/")
        if path in tests or module.endswith("_tests.rs") or "tests" in module.split("/"):
            continue
        body = "\n".join(lines)
        if module == "config/shown/key_mask.rs":
            body = body.replace(flags[0], "", 1)
        if module in tables:
            body = body.replace(f'("{flag}", "API_KEY")', "", 1)
        if module in ("config/fields.rs", "config/text.rs"):
            body = re.sub(r'^ +"API_KEY",$', "", body, count=1, flags=re.MULTILINE)
        if secret.search(body):
            problems.append(f"{module}: key names belong only in KeyMask")
    return problems


def main():
    if not HELP.is_file():
        print(f"llama flags: FAILED — {HELP.relative_to(ROOT)} is not there")
        return 1
    help_text = HELP.read_text(encoding="utf-8", errors="replace")
    known = set(KNOWN.findall(help_text))
    problems = pinned(help_text) + preview_keys(help_text)
    written = 0
    for pattern in WRITERS:
        for path in sorted(ROOT.glob(pattern)):
            code = path.read_text(encoding="utf-8").split("#[cfg(test)]")[0]
            for number, line in enumerate(code.splitlines(), 1):
                for flag in FLAG.findall(line):
                    written += 1
                    if flag not in known:
                        problems.append(f"{path.relative_to(ROOT)}:{number}: {flag}")
    if not written:
        problems.append("no flag was found in the code that writes them: the guard looks past it")
    if problems:
        print("llama flags: FAILED — the controller writes what the checked llama-server does not know (a cell with it does not start), "
              "or the help and the package's web UI are not its pin's")
        for problem in problems:
            print("  - " + problem)
        return 1
    print(f"llama flags OK: {written} written, all known to the build of {HELP.relative_to(ROOT)}, the package's pin and its web UI")
    return 0


if __name__ == "__main__":
    sys.exit(main())
