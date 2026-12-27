#!/usr/bin/env python3
"""Nothing the public mirror would refuse: the home network's names stay private.

scripts/sync-public.sh copies the tree to the public repository and stops on the
first forbidden string — a machine's name or address, the home network's domain,
a private project. It runs only when the mirror is synced, so a leak waited for
it: on 2026-10-11 the scan would have stopped on 70 lines of docs, code, tests
and 20 translations written since the last sync, fleet names in fixtures among
them — which the project's rules forbid. This guard runs the same scan on every
build.

The patterns are read from the sync script, the one place they live: a second
copy here would drift from it, and the guard would pass what the sync refuses.
The words the copy cannot even name — the agents' names and their machine's —
are in the private list the script names (PRIVATE_LIST, issue #658): this reads
the same file, and scans the sync script itself with those rules. A tree without
the list (the public copy) is checked without them, and the last line says so.
The files are the ones the sync would carry: tracked and untracked-not-ignored
files minus the sync's exclusions, or — in a copy of the tree without git — every
file there. Binary files are skipped, as `grep -I` skips them.

Keys and tokens are asked here too (issue #791), by the one list of their kinds, `Keys`. The sync has no such list: it starts this file with
`--keys` before its own scans, for they print the line they stop. Of a key nothing is printed but its kind and its place.

Run: python3 scripts/check_public_leaks.py [--keys FOLDER]
"""
import argparse
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SELF = "scripts/sync-public.sh"
SYNC = ROOT / SELF
SKIP_DIRS = {".git", "__pycache__", "node_modules", "var", "logs"}


class PrivateWords:
    """The private list of words (issue #658): its rules, read without regard to case, and the lines it must stop and pass.

    The list stays out of the copy, so the copy has no such file: then `absent` says why and `rule` is None — no rule, said,
    not an empty one that passes everything quietly."""

    def __init__(self, path):
        self.path = path
        lines = path.read_text(encoding="utf-8").split("\n") if path.is_file() else None
        self.absent = "" if lines is not None else f"no {path.name} in this tree: the names of the agents went unchecked"
        said = {kind: [line[len(kind) + 2:] for line in lines or [] if line.startswith(kind + ": ")]
                for kind in ("rule", "stops", "passes")}
        # One expression, the rules joined as the sync joins them for grep: what each reader reads is the same string.
        self.rule = re.compile("|".join(said["rule"]), re.I) if said["rule"] else None
        self.stops, self.passes = said["stops"], said["passes"]


class Keys:
    """The keys and tokens no file of the copy may hold, by the form their issuer gives them (issue #791). A change that brings one stops in its
    own merge request; a key an older version held goes in no record for GitHub.

    The kinds are those of GitHub's open list of secret scanning patterns that this project meets: hosts of code, the providers of models,
    registries, messengers, and the caravan's own four. A key with no form of its own, thirty letters or forty digits in a row, looks like any
    other word here: Mistral's, Cohere's, Forgejo's and Mattermost's are such."""

    #: `sk-` ends many words, `task-` and `disk-` among them. A key begins after no letter, or after an escape inside a string: `\\n`.
    ALONE = r"(?:(?<![A-Za-z0-9]sk-)|(?<=\\[a-z]sk-))"
    KINDS = {
        "PRIVATE KEY": r"-----BEGIN [A-Z ]*PRIVATE KEY(?: BLOCK)?-----",
        "GitHub": r"gh[opusr]_[A-Za-z0-9]{36}|github_pat_[A-Za-z0-9_]{60}",
        "GitLab": r"gl(?:pat|dt|rt|rtr|cbt|ptt|ft|soat|agent|oas|imt|ffct|wt)-[A-Za-z0-9_-]{20}|GR1348941[A-Za-z0-9_-]{20}",
        "Anthropic": r"sk-ant-[A-Za-z0-9_-]{20}",
        "OpenAI": r"sk-(?:proj|svcacct|admin|None)-[A-Za-z0-9_-]{20}",
        # OpenAI's older form, OpenRouter, DeepSeek, Kimi, MiniMax, Qwen, OpenCode and whoever speaks as OpenAI does.
        "sk-…": rf"sk-{ALONE}(?:[a-z0-9]{{1,10}}-){{0,3}}[A-Za-z0-9_]{{30}}",
        "Hugging Face": r"hf_[A-Za-z0-9]{30}|api_org_[A-Za-z0-9]{30}",
        "Google": r"AIza[A-Za-z0-9_-]{35}|GOCSPX-[A-Za-z0-9_-]{28}|ya29\.[A-Za-z0-9_-]{30}|AQ\.[A-Za-z0-9_-]{40}",
        "Groq": r"gsk_[A-Za-z0-9]{40}",
        "xAI": r"xai-[A-Za-z0-9]{60}",
        "Perplexity": r"pplx-[A-Za-z0-9]{40}",
        "Replicate": r"r8_[A-Za-z0-9]{37}",
        "NVIDIA": r"nvapi-[A-Za-z0-9_-]{60}",
        "AWS": r"A(?:KI|SI)A[A-Z2-7]{16}",
        "Slack": r"xox[abeoprs]-[A-Za-z0-9-]{20}",
        "npm": r"npm_[A-Za-z0-9]{36}",
        "PyPI": r"pypi-AgE[A-Za-z0-9_-]{50}",
        "Docker": r"dckr_[a-z]{3}_[A-Za-z0-9_-]{27}",
        "Telegram": r"[0-9]{8,10}:AA[A-Za-z0-9_-]{33}",
        "Ollama or GLM": r"[0-9a-f]{32}\.[A-Za-z0-9_-]{16}",
        "JWT": r"eyJ[A-Za-z0-9_-]{10,}\.eyJ[A-Za-z0-9_-]{10,}\.[A-Za-z0-9_-]{10}",
        "a client of the caravan": r"lcv1_[0-9a-f]{40}",
        "an agent of the caravan": r"caravan-agent-[A-Za-z0-9_-]{40}",
        # A capital letter tells these two from a long name of words and hyphens.
        "a machine of the caravan": r"caravan-(?=[A-Za-z0-9_-]{0,31}[A-Z])[A-Za-z0-9_-]{32}(?![A-Za-z0-9_-])",
        "a judge of the caravan": r"judge-(?=[A-Za-z0-9_-]{0,42}[A-Z])[A-Za-z0-9_-]{43}",
    }
    ANY = re.compile("|".join(KINDS.values()))

    @classmethod
    def kind(cls, line):
        """The kind of the first key in the line that the list knows, or None."""
        return next(kind for kind, form in cls.KINDS.items() if re.search(form, line)) if cls.ANY.search(line) else None


class MirrorRules:
    """The sync script's patterns: what stays out of the mirror, and what may not appear in it."""

    NAMES = ("EXCLUDE_RE", "LEAK_RE", "LEAK_ALLOW", "FLEET_RE", "FLEET_ALLOW", "PRIVATE_LIST")

    def __init__(self, text):
        found = {}
        for line in text.splitlines():
            m = re.match(r"^([A-Z_]+)='(.*)'\s*$", line)
            if m and m.group(1) in self.NAMES:
                found[m.group(1)] = m.group(2)
        missing = [name for name in self.NAMES if name not in found]
        if missing:
            raise SystemExit(f"check_public_leaks: {SYNC.relative_to(ROOT)} no longer sets {', '.join(missing)}")
        self.exclude = re.compile(found["EXCLUDE_RE"])
        self.leak = re.compile(found["LEAK_RE"])
        self.leak_allow = re.compile(found["LEAK_ALLOW"])
        self.fleet = re.compile(found["FLEET_RE"])
        self.allow = re.compile(found["FLEET_ALLOW"])
        self.private_list = found["PRIVATE_LIST"]
        # Read from the tree that holds the sync script, as the sync reads it: not from a folder it is asked to scan.
        self.words = PrivateWords(ROOT / self.private_list)

    def hits(self, rel, number, line):
        """Whether the line would stop the sync: by a key in it, or by a rule read as the sync reads it, which finds something in the line, and still
        finds it once its exemption has cut the words it frees out of the line as the sync's grep prints it,
        `path:number:line`, a space in place of each. An exemption frees those words, not the line they stand in (#540).
        The keys and the private words have no exemption, and are the only rules the sync script is read by: it holds the others."""
        if Keys.kind(line) or self.words.rule and self.words.rule.search(line):
            return True
        printed = f"{rel}:{number}:{line}"
        return rel != SELF and any(rule.search(line) and rule.search(allow.sub(" ", printed))
                                   for rule, allow in ((self.leak, self.leak_allow), (self.fleet, self.allow)))

    @staticmethod
    def shown(line):
        """What may be printed of a line that stops: where there is a key, its kind alone, whatever else the line holds."""
        kind = Keys.kind(line)
        return f"ключ, {kind}: значение не печатается" if kind else line.strip()[:110]

    def found(self, rel, text):
        """The lines of a file's text the sync would stop, each with its number. The text is cut at "\n" alone, as the sync's
        grep cuts it: str.splitlines() cuts at a form feed, a carriage return and five more, and the guard then passed a line
        that grep prints with its form feed and the sync stops (issue #657)."""
        return [(n, line) for n, line in enumerate(text.split("\n"), 1) if self.hits(rel, n, line)]


def public_files(rules, root=ROOT):
    """The files the sync would carry from `root`, this tree unless another is named: relative to it, the sync script itself
    left out. The names as they are, -z: git writes a Russian one in quotes otherwise, and no reader finds the file (#789)."""
    if (root / ".git").exists():
        out = subprocess.run(["git", "ls-files", "-z", "-c", "-o", "--exclude-standard"], cwd=root,
                             capture_output=True, text=True, check=True).stdout.split("\0")
    else:
        out = [str(p.relative_to(root)) for p in root.rglob("*")
               if p.is_file() and not SKIP_DIRS.intersection(p.relative_to(root).parts)]
    return sorted(f for f in out if f.strip() and not rules.exclude.search(f) and f != SELF)


def main():
    parser = argparse.ArgumentParser(description="Nothing the public mirror would refuse.")
    parser.add_argument("--keys", type=Path, metavar="FOLDER", help="look for keys alone, in the files a sync would carry from this folder")
    folder = parser.parse_args().keys
    rules, root = MirrorRules(SYNC.read_text(encoding="utf-8")), folder or ROOT
    # The sync script too: no key and no private word is in it, so it is read by them (`hits`).
    files = public_files(rules, root) + [SELF]
    found = []
    for rel in files:
        try:
            # Bytes, decoded: read_text() would turn "\r\n" into "\n", and grep keeps the "\r" in the line (issue #657).
            text = (root / rel).read_bytes().decode("utf-8")
        except (UnicodeDecodeError, OSError):
            continue
        found += [f"{rel}:{n}: {rules.shown(line)}" for n, line in rules.found(rel, text) if not folder or Keys.kind(line)]
    if found and folder:
        print(f"check_public_leaks: FAILED — {len(found)} line(s) with a key or a token:")
        for hit in found[:40]:
            print("  - " + hit)
        return 1
    if found:
        print(f"check_public_leaks: FAILED — {len(found)} line(s) the public mirror would refuse "
              f"(scripts/sync-public.sh LEAK_RE / FLEET_RE, {rules.private_list}):")
        for hit in found[:40]:
            print("  - " + hit)
        print("  a machine's name or address, the home domain or a private project: write a neutral one "
              "(10.0.x.y, example.org; in a fixture, a name with the same first letter: sierra, foxtrot, alpha; "
              "in prose, the machine's role: the GPU machine, the controller's machine; for an agent, its part: "
              "the review's finding 5 on !1149, the coordinator)")
        print("  a key («ключ»): change it where it was issued, then take it out of the file; in a test, put a made-up one together from pieces "
              "(docs/operations.md, «Ключ в файле»)")
        return 1
    if folder:
        print(f"check_public_leaks OK: {len(files)} files, no key of the {len(Keys.KINDS)} kinds it knows")
        return 0
    unchecked = f"; private words: SKIPPED — {rules.words.absent}" if rules.words.absent else ""
    print(f"check_public_leaks OK: {len(files)} files the mirror would carry, none with a private name or a key{unchecked}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
