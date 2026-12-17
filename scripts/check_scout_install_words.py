#!/usr/bin/env python3
"""The board's words about installing a scout, held to the script that installs it (issue #108).

For two weeks after the one-command install (2026-11-02) the board's tour still sent people to `./install.sh` from a clone, the old-scout
tip to `git pull`, and the forget dialog to an `./uninstall.sh` that is no longer in any folder a person stands in. And the add-scout window
never said that its command installs on Linux x86_64 only: on a Mac mini it stopped at its first step, with no word from the board before
(2026-11-15). The words live in six languages, apart from the script they speak of, and nothing tied the two. This does:

- the systems the words name are the systems the installer's first step lets through: the machines of the release's table
  (contract/scout_platforms.json), which the controller writes into the script, a line each (issue #111). A system added to one and not to the
  other is red, and the guard names the texts to rewrite in every language. A release may carry fewer than the table, a delivery that could not
  build the scout for a Mac: the words name what the caravan installs on, and the window's line under the command says what this release carries;
- every language's add-scout hints and tour name each of those systems;
- the way to take a scout off is the path the installer leaves, in every language's forget dialog and in the controller's answers;
- none of these texts sends anybody to a way that is gone: `./install.sh`, `./uninstall.sh` of the current folder, `git pull`.

Negative self-test: scripts/test_guards_fail.py.

Run: python3 scripts/check_scout_install_words.py
"""
import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent


class ScoutInstallWords:
    """What the installer does and what the board says of it, read from the files, and every place the two part."""

    INSTALLER = "rust/crates/scout/install.sh"
    #: The kinds of machine a release carries a scout for: the controller writes a line for each into the installer (fleet/scout_bundle.rs).
    PLATFORMS = "contract/scout_platforms.json"
    #: The bundle's `scripts/` folder (deploy/nas/release_ship.py packs this folder as `scripts/` beside the program).
    UNINSTALLER = "rust/crates/scout/scripts/uninstall.sh"
    PAIRING = "rust/crates/admin/src/fleet/scout_pairing.rs"
    LANGS = "static/js/i18n-data.js"
    MESSAGES = "static/js/i18n/{lang}.js"
    TOUR = "static/js/onboarding-strings.js"

    #: What the words say of each system the installer takes: the parts every text that names systems carries, in every language. Darwin-arm64
    #: came with the scout for a Mac (issue #111), in the merge request of its words.
    SYSTEMS = {"Linux-x86_64": ("Linux", "x86_64"), "Darwin-arm64": ("macOS", "Apple Silicon")}
    #: The texts that say where a scout installs, as (dictionary, key).
    NAME_SYSTEMS = (("messages", "scoutInstallHint"), ("messages", "scoutAddHint"), ("tour", "tourIxClientsB"))
    #: The texts that say how a scout is taken off.
    NAME_UNINSTALL = (("messages", "dlgForgetSilentScout"),)
    #: Every text that tells somebody how to put a scout on, update it or take it off.
    WATCHED = NAME_SYSTEMS + NAME_UNINSTALL + (("messages", "nodeScoutOldTitle"),)
    GONE = (
        (re.compile(r"(?<![\w/~.-])\./install\.sh"), "./install.sh — a scout is put on by the command of ＋ Add scout"),
        (re.compile(r"(?<![\w/~.-])\./uninstall\.sh"), "./uninstall.sh — it is not in the folder a person stands in"),
        (re.compile(r"\bgit pull\b"), "git pull — the scout has no clone to pull"),
    )
    _STRING = re.compile(r'^ {2}(\w+): "((?:[^"\\]|\\.)*)",?$', re.M)

    def __init__(self, root=ROOT):
        self.root = root
        self.problems = []

    def read(self, rel):
        return (self.root / rel).read_text(encoding="utf-8")

    def systems_installed(self):
        """The systems the installer's first step lets through. It finds its machine (`"$system" == "$SYSTEM"`) among the lines the controller
        writes into its blank `@@BUNDLES@@`, one for each kind of machine of the release's table, as `uname` names it. Empty when the script no
        longer finds its machine that way."""
        script = self.read(self.INSTALLER)
        if "@@BUNDLES@@" not in script or not re.search(r'"\$system"\s*==\s*"\$SYSTEM"', script):
            return set()
        return {row["uname"] for row in json.loads(self.read(self.PLATFORMS))["platforms"]}

    def uninstall_path(self):
        """Where the installer leaves the uninstaller: its home, the link to the release it runs, and the bundle's scripts folder. None, said
        as a problem, when the installer no longer says one of them in a way read here."""
        script = self.read(self.INSTALLER)
        home = re.search(r'SCOUT_HOME="\$\{CARAVAN_SCOUT_HOME:-\$\{HOME\}/([^}"]+)\}"', script)
        link = re.search(r'ln -sfn "releases/\$\{COMMIT\}" "\$\{SCOUT_HOME\}/(\w+)"', script)
        if not (home and link and (self.root / self.UNINSTALLER).is_file()):
            self.problems.append(f"{self.INSTALLER} no longer says where the scout lives (SCOUT_HOME, the `current` link) in a way this guard "
                                 f"reads, or {self.UNINSTALLER} is gone: teach this guard the new place")
            return None
        return f"~/{home.group(1)}/{link.group(1)}/scripts/uninstall.sh"

    def texts(self):
        """Every watched text of every language, as {(lang, dictionary, key): text}; a language or a text missing is a problem."""
        langs = re.findall(r'code: "(\w+)"', self.read(self.LANGS).split("export const LANGS = [", 1)[-1].split("\n];", 1)[0])
        tour_blocks = dict(re.findall(r"^(\w+): \{\n(.*?)\n\},", self.read(self.TOUR), re.S | re.M))
        found = {}
        for lang in langs or ["(none)"]:
            path = self.root / self.MESSAGES.format(lang=lang)
            dictionaries = {"messages": dict(self._STRING.findall(path.read_text(encoding="utf-8"))) if path.is_file() else {},
                            "tour": dict(self._STRING.findall(tour_blocks.get(lang, "")))}
            for dictionary, key in self.WATCHED:
                text = dictionaries[dictionary].get(key)
                if text is None:
                    self.problems.append(f"{lang}: no {key} in its {dictionary} to read")
                else:
                    found[(lang, dictionary, key)] = text
        return found

    def check(self):
        installed = self.systems_installed()
        if not installed:
            self.problems.append(f"{self.INSTALLER} no longer finds its machine among the lines of {self.PLATFORMS} the controller writes into "
                                 "@@BUNDLES@@ (\"$system\" == \"$SYSTEM\"): teach this guard the new form")
        for system in sorted(installed - set(self.SYSTEMS)):
            keys = ", ".join(key for _, key in self.NAME_SYSTEMS)
            self.problems.append(f"{self.INSTALLER} now installs on {system} ({self.PLATFORMS}), and the board's words name only "
                                 f"{', '.join(self.SYSTEMS)}: rewrite {keys} in every language, then give {system} its row in SYSTEMS here")
        for system in sorted(set(self.SYSTEMS) - installed):
            self.problems.append(f"the board's words promise {system}, and {self.INSTALLER} refuses it: take it out of the words and SYSTEMS")
        texts = self.texts()
        named = {system: parts for system, parts in self.SYSTEMS.items() if system in installed}
        path = self.uninstall_path()
        for (lang, dictionary, key), text in sorted(texts.items()):
            if (dictionary, key) in self.NAME_SYSTEMS:
                for system, parts in named.items():
                    lacking = [part for part in parts if part not in text]
                    if lacking:
                        self.problems.append(f"{lang}: {key} does not name {system} (no {', '.join(lacking)})")
            if path and (dictionary, key) in self.NAME_UNINSTALL and path not in text:
                self.problems.append(f"{lang}: {key} does not name {path}, where the installer leaves the uninstaller")
            for pattern, why in self.GONE:
                if pattern.search(text):
                    self.problems.append(f"{lang}: {key} sends people to {why}")
        pairing = self.read(self.PAIRING)
        for pattern, why in self.GONE:
            if pattern.search(pairing):
                self.problems.append(f"{self.PAIRING}: a controller's answer sends people to {why}")
        if path and path not in pairing:
            self.problems.append(f"{self.PAIRING}: the answer for a scout paired elsewhere does not name {path}")
        own = re.search(r"^#\s+(~/\S+/uninstall\.sh)\s*$", self.read(self.UNINSTALLER), re.M)
        if path and (not own or own.group(1) != path):
            self.problems.append(f"{self.UNINSTALLER}: its own usage line does not name {path}")
        return len(texts)

    def report(self):
        checked = self.check()
        if self.problems:
            print("scout install words: FAILED — the board says one thing of installing a scout, and the installer does another")
            for problem in self.problems:
                print("  - " + problem)
            return 1
        print(f"scout install words OK: {checked} texts name {', '.join(self.SYSTEMS)} as the installer does, and no way that is gone")
        return 0


def main():
    return ScoutInstallWords().report()


if __name__ == "__main__":
    sys.exit(main())
