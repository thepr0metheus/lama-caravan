#!/usr/bin/env python3
"""The public records on made-up trees: what goes to GitHub as commits, what is joined, and what stops them (issue #791).

scripts/public_records.py makes a commit for GitHub out of every change merged into the private main since the last release. Each question
here makes a private tree and a public copy of its last release, each a git of its own in a temporary folder, merges made-up changes into
the private one as GitLab does, and runs the real script on them. Then it reads the repository the script wrote, by git, and holds it to
what is written here by hand: the words, the author, the date, the files. Nothing leaves the machine: no made-up git has a remote.

The trees take from this one the script, the readers of the rules it asks and scripts/sync-public.sh, which holds the rules. The private
list of words is made up, so the questions are the same in the public copy, which has no such list.

Negative self-test: scripts/test_guards_fail.py takes out each refusal and each promise asked here; each must turn this red.

Run: python3 scripts/test_public_records.py [--only WORDS]
"""
import argparse
import os
import re
import shutil
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor
from datetime import datetime, timedelta, timezone
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

from check_public_leaks import SELF, SYNC, MirrorRules  # noqa: E402  (what stays out of the copy lives in the sync script, once)

ROOT = Path(__file__).resolve().parents[1]
SCRIPT = "scripts/public_records.py"
#: What the script asks: the readers of the rules, taken as they stand in this tree.
READERS = [f"scripts/{name}.py" for name in ("check_public_leaks", "check_public_pictures", "public_picture_text")]
#: The check of a merge request, which asks the script's own rules of the words.
CHECK = "scripts/check_public_words.py"
PRIVATE_LIST = MirrorRules(SYNC.read_text(encoding="utf-8")).private_list
WORDS = "docs/public-records/"
#: Whose name the records carry.
PUBLISHER = "thepr0metheus <thepr0metheus@users.noreply.github.com>"
#: The names the scans stop on, in halves: this file goes to the mirror too.
NET, MACHINE, MADE_UP_WORD = "192." + "168.7.7", "at" + "las", "zzprobeword"
SVG = '<svg xmlns="http://www.w3.org/2000/svg"><text>{}</text></svg>\n'
#: A made-up key of GitLab and what it is made of, apart for the same reason. No part of the second may be printed, its first letters neither.
RANDOM = "Zq7Rt2Lm9Xw4Vb6Nc1Kd8Pf3Hs5Jg0Tb"
KEY = "glpat-" + RANDOM
#: What the last release sent to GitHub, by name, and what the private tree held beside it. One of the files is no text (`Trees.BYTES`).
OUT_THEN = {"README.md": "The front page.\n", "CHANGELOG.md": "# Changelog\n", "docs/a.md": "Zero.\n", "docs/plan-b.md": "A public plan.\n",
            "docs/t.db": "\0\udcff\n", "docs/t.md": "![Table](t.svg)\n", "docs/t.svg": SVG.format("The front page")}
PRIVATE = {"AGENTS.md": "How the agents work.\n", "docs/progress/step.md": "A step.\n", PRIVATE_LIST: f"rule: \\b{MADE_UP_WORD}\\b\n"}


class Link(str):
    """A symbolic link: the text of the file is where it leads."""

    MODE = 120000


class Program(str):
    """A file to run."""

    MODE = 100755


class Nested(str):
    """A repository inside the tree: git keeps the number of its commit in place of a file, and nothing of what it holds."""


class Trees:
    """A private tree at the commit its last release was made of, and the public copy with that release on it. Every question has its own: a
    copy of the first ones, which are made once."""

    DAY = datetime(2026, 12, 20, tzinfo=timezone(timedelta(hours=4)))
    #: How the bytes of a file that is no UTF-8 go through a text here, and come out the same.
    BYTES = "surrogateescape"

    def __init__(self, folder, made=None):
        self.home, self.copy, self.out = (folder / part for part in ("home", "copy", "out"))
        person = {f"GIT_{who}_{what}": said for who in ("AUTHOR", "COMMITTER")
                  for what, said in (("NAME", "A Person"), ("EMAIL", "person@example.org"))}
        self.env = {**{name: value for name, value in os.environ.items() if not name.startswith(("GIT_", "CARAVAN_"))}, **person,
                    "GIT_CONFIG_GLOBAL": os.devnull, "GIT_CONFIG_NOSYSTEM": "1"}
        self.hour = 0
        if made:
            shutil.copytree(made.home, self.home)
            shutil.copytree(made.copy, self.copy)
            self.on_github = made.on_github
            return
        scripts = {rel: (ROOT / rel).read_text(encoding="utf-8") for rel in (SELF, SCRIPT, CHECK, *READERS)}
        for tree in (self.home, self.copy):
            tree.mkdir(parents=True)
            self.git(tree, "init", "-q", "-b", "main")
        self.commit(self.home, {**OUT_THEN, **PRIVATE, **scripts})
        self.commit(self.copy, {"README.md": "The first front page.\n"})
        self.commit(self.copy, {**OUT_THEN, **scripts})
        self.git(self.copy, "update-ref", "refs/remotes/origin/main", "HEAD")
        self.on_github = self.git(self.copy, "rev-parse", "HEAD")

    def git(self, where, *words, data=None):
        done = subprocess.run(["git", "-C", str(where), *map(str, words)], input=data, capture_output=True, encoding="utf-8", errors=self.BYTES,
                              env=self.env)
        if done.returncode:
            raise RuntimeError(f"git {' '.join(map(str, words))}: {done.stderr}")
        return done.stdout.strip()

    @classmethod
    def write(cls, tree, files):
        """The files by name; one that has no text leaves the tree."""
        for rel, body in files.items():
            if body is None or isinstance(body, Nested):
                (tree / rel).unlink(missing_ok=True)
                continue
            (tree / rel).parent.mkdir(parents=True, exist_ok=True)
            if isinstance(body, Link):
                (tree / rel).symlink_to(body)
            else:
                (tree / rel).write_text(body, encoding="utf-8", errors=cls.BYTES, newline="")

    def commit(self, tree, files):
        self.write(tree, files)
        self.git(tree, "add", "-A")
        self.git(tree, "commit", "-q", "-m", "Правка (#123)")

    def merge(self, branch, files, words=None):
        """A change of the private main, merged as GitLab merges it: the commit of a branch, and the merge that names the branch, one hour after
        the last. Its words come with it, in a file of their own. Told to git as one stream: eight commands of git in one."""
        self.hour += 1
        if words is not None:
            files = {**files, f"{WORDS}{self.hour}.md": f"## {branch}\n\n{words}\n"}
        self.write(self.home, files)
        moved = "".join(f"D {rel}\n" if body is None else f"M 160000 {body} {rel}\n" if isinstance(body, Nested) else
                        f"M {getattr(body, 'MODE', 100644)} inline {rel}\n{self.said(body)}" for rel, body in files.items())
        when = f"committer A Person <person@example.org> {int((self.DAY + timedelta(hours=self.hour)).timestamp())} +0400\n"
        title = f"Merge branch '{branch}' into 'main'\n\nПравка\n\nSee merge request !7"
        return self.git(self.home, "fast-import", "--quiet", data=(
            f"commit refs/heads/change\nmark :1\n{when}{self.said('Правка (#123)')}from refs/heads/main^0\n{moved}\n"
            f"commit refs/heads/main\nmark :2\n{when}{self.said(title)}from refs/heads/main^0\nmerge :1\n{moved}\nget-mark :2\n"))

    @classmethod
    def said(cls, text):
        """A text as git's stream takes it: its length in bytes, then itself."""
        return f"data {len(text.encode('utf-8', cls.BYTES))}\n{text}\n"

    def run(self, **env):
        return subprocess.run([sys.executable, str(self.home / SCRIPT), str(self.copy), str(self.out)], capture_output=True, text=True,
                              env={**self.env, **env})

    def check(self, branch, base):
        """The check of a merge request, of this branch and with this commit as its base."""
        return subprocess.run([sys.executable, str(self.home / CHECK), "--branch", branch], capture_output=True, text=True,
                              env={**self.env, "CI_MERGE_REQUEST_DIFF_BASE_SHA": base})

    def records(self):
        """The commits the script wrote on top of GitHub's newest, the oldest first: number, author, committer, dates, parent, words."""
        said = self.git(self.out, "log", "-z", "--reverse", "--format=%H%n%an <%ae>%n%cn <%ce>%n%aI %cI%n%P%n%B", f"{self.on_github}..main")
        return [record.split("\n", 5) for record in said.split("\0") if record]

    def files(self, record):
        """The files of a record by name, each with its text; this tree's own scripts are left out of the answer."""
        names = self.git(self.out, "ls-tree", "-r", "--name-only", record).splitlines()
        return {name: self.git(self.out, "show", f"{record}:{name}") + "\n" for name in names if not name.startswith("scripts/")}

    def holds(self, where, number):
        return not subprocess.run(["git", "-C", str(where), "cat-file", "-e", number], capture_output=True, env=self.env).returncode


class Questions:
    """What is asked of the script, by name. Each question makes its own trees and answers with what is wrong."""

    @staticmethod
    def went(trees):
        """The run, and what is wrong with it at once: it must end well and leave a repository."""
        run = trees.run()
        said = " ".join((run.stdout + run.stderr).split())[-400:]
        if run.returncode:
            return [f"the script stops, and it must go on: {said}"]
        return [] if trees.out.is_dir() else [f"the script ends well and writes no repository: {said}"]

    @staticmethod
    def refused(trees, *says):
        """The run must stop, say why, and leave no repository behind."""
        run = trees.run()
        said = run.stdout + run.stderr
        if not run.returncode:
            return ["the script goes on, and it must stop"]
        bad = [f"the script stops and does not say «{words}»: {' '.join(said.split())[-600:]}" for words in ("ОТКАЗ:", *says) if words not in said]
        return bad + ([f"a stopped run leaves {trees.out.name}"] if trees.out.exists() and any(trees.out.iterdir()) else [])

    @staticmethod
    def told(records, expected):
        """The words of the records against the words written by hand."""
        words = [record[5].strip("\n") for record in records]
        return [] if words == expected else [f"the records say {words}, and they must say {expected}"]

    def each_change(self, trees):
        """Every merged change is a commit of its own, with its words, its date and its files, on top of what GitHub has."""
        run = {"tools/run.sh": Program("#!/bin/sh\n")}
        first = trees.merge("feat/one", {"docs/a.md": "One.\n", **run}, "Say one in the docs\n\nThe page said nothing of it.")
        trees.merge("722-two", {"docs/a.md": "Two.\n", "AGENTS.md": "More.\n"}, "Say two\n\nOne was wrong.\nIt was not enough.")
        bad = self.went(trees)
        if bad:
            return bad
        records = trees.records()
        bad = self.told(records, ["Say one in the docs\n\nThe page said nothing of it.", "Say two\n\nOne was wrong.\nIt was not enough."])
        before = trees.on_github
        for (number, author, committer, dates, parent, _), hour, text in zip(records, (1, 2), ("One.\n", "Two.\n")):
            when = f"2026-12-20T{hour:02}:00:00+04:00"
            for what, said, must in (("author", author, PUBLISHER), ("committer", committer, PUBLISHER), ("parent", parent, before),
                                     ("dates", dates, f"{when} {when}"), ("files", trees.files(number), {**OUT_THEN, **run, "docs/a.md": text}),
                                     ("file to run", trees.git(trees.out, "ls-tree", "--format=%(objectmode)", number, *run), "100755")):
                if said != must:
                    bad.append(f"the {what} of record {hour}: {said!r}, and it must be {must!r}")
            before = number
        # The folder stands alone: the private repository is not to be reached from it, nor is anything of it that no record holds.
        for name, number in (("a private merge", first), ("a private file", trees.git(trees.home, "rev-parse", "HEAD:AGENTS.md"))):
            if trees.holds(trees.out, number):
                bad.append(f"the repository of the records gives {name} by its number")
        if not trees.holds(trees.out, f"{trees.on_github}^{{tree}}"):
            bad.append("the repository of the records does not hold the release it stands on")
        return bad

    def without_record(self, trees, *names):
        """One record must stand there, of feat/one; the run must name every change that has none."""
        run = trees.run()
        if run.returncode:
            return [f"the script stops, and it must go on: {run.stderr}"]
        told = next((line for line in run.stdout.splitlines() if "без записи" in line), "")
        return self.told(trees.records(), ["Say one\n\nIt was missing."]) + [
            f"the run does not say that {name} makes no record: {run.stdout!r}" for name in names if name not in told]

    def only_private(self, trees):
        """A change of private files alone makes no record, and needs no words."""
        trees.merge("feat/one", {"docs/a.md": "One.\n"}, "Say one\n\nIt was missing.")
        trees.merge("chore/private", {"AGENTS.md": "More of it.\n"})
        return self.without_record(trees, "chore/private")

    def taken_back_at_once(self, trees):
        """Changes right after the release that together left GitHub's files as they were: main begins anew after them, and the run still names them."""
        trees.merge("feat/other", {"docs/a.md": "Other.\n"}, "Say another\n\nIt was asked for.")
        trees.merge("fix/other", {"docs/a.md": OUT_THEN["docs/a.md"]}, "Take it back\n\nIt was wrong.")
        trees.merge("feat/one", {"docs/a.md": "One.\n"}, "Say one\n\nIt was missing.")
        return self.without_record(trees, "feat/other", "fix/other")

    def for_a_day(self, trees):
        """A file that came and left between two releases goes out in the record of its day. The release does not show it, so the run names it, and not
        a file GitHub had before, nor one that stays, nor an entry of the changelog: a release folds them all into one file."""
        entry = "changelog.d/2026-12-20-day.md"
        trees.merge("feat/day", {"docs/day.md": "A day.\n", "docs/step.md": "Open.\n", "docs/b.md": "Stays.\n", entry: "- Said.\n"},
                    "Say it for a day\n\nIt was asked for.")
        trees.merge("fix/day", {"docs/day.md": None, "docs/step.md": None, "docs/progress/step.md": "Closed.\n", "docs/plan-b.md": None, entry: None},
                    "Take it back\n\nIt was not for long.")
        told = next((line for line in trees.run().stdout.splitlines() if "docs/day.md" in line), "")
        return [] if told.endswith(": docs/day.md, docs/step.md") else [f"the run does not name the two files the release does not hold, and them alone: {told!r}"]

    def nested_repository(self, trees):
        """A repository inside the tree would go out as the number of its commit, one of this history or one of another. It waits for the change that
        takes it away, and stops the last. A key in its name is not printed."""
        bad = []
        for sort, number, rel, says in (("its own", trees.git(trees.home, "rev-parse", "HEAD"), "tools/clone", "tools/clone: вложенный"),
                                        ("another", "0f1e2d3c" * 5, f"tools/{KEY}", "не печатается: вложенный")):
            again = Trees(trees.home.parent / sort.replace(" ", "-"), trees)
            again.merge("feat/tool", {rel: Nested(number), "docs/a.md": "One.\n"}, "Add a tool\n\nIt was missing.")
            found = self.refused(again, says, "feat/tool")
            again.merge("fix/tool", {rel: None}, "Take it back\n\nIt has a home of its own.")
            found += self.went(again) or self.told(again.records(), ["Add a tool\n\nIt was missing.\n\nAlso: Take it back\n\nIt has a home of its own."])
            bad += [f"{sort} commit: {line}" for line in found]
        return bad

    def no_merge(self, trees):
        """A commit made in main itself has no branch: the run asks for its words by the beginning of its number, and takes them so."""
        trees.commit(trees.home, {"docs/a.md": "Straight.\n"})
        number = trees.git(trees.home, "rev-parse", "HEAD")
        bad = self.refused(trees, f"## {number[:10]}")
        trees.merge("feat/one", {"docs/a.md": "One.\n", f"{WORDS}late.md": f"## {number[:10]}\n\nSay it\n\nIt came straight.\n"},
                    "Say one\n\nIt was missing.")
        return bad or self.went(trees) or self.told(trees.records(), ["Say it\n\nIt came straight.", "Say one\n\nIt was missing."])

    def mended(self, trees):
        """A change the scans stop goes with every change up to the one that mends it, in one record; no version they stop is in it."""
        trees.merge("feat/one", {"docs/a.md": "One.\n"}, "Say one\n\nIt was missing.")
        trees.merge("feat/leak", {"docs/b.md": f"Notes.\nThe board is at {NET}.\n"}, "Say where the board is\n\nNobody knew.")
        leaked = trees.git(trees.home, "rev-parse", "HEAD:docs/b.md")
        trees.merge("feat/between", {"docs/a.md": "Between.\n"}, "Say between\n\nIt came between.")
        trees.merge("fix/leak", {"docs/b.md": "Notes.\n"}, "Say less of the board\n\nThe address is not for the docs.")
        bad = self.went(trees)
        if bad:
            return bad
        records = trees.records()
        bad = self.told(records, ["Say one\n\nIt was missing.",
                                  "Say where the board is\n\nNobody knew.\n\nAlso: Say between\n\nIt came between.\n\n"
                                  "Also: Say less of the board\n\nThe address is not for the docs."])
        if trees.holds(trees.out, leaked):
            bad.append("the version the scans stop is in the repository of the records")
        return bad

    def never_mended(self, trees):
        """What no later change mends stops the run, and is named by its file, its line and the change it came with."""
        trees.merge("feat/leak", {"docs/b.md": f"Notes.\nThe scout runs on {MACHINE}.\n"}, "Say where the scout runs\n\nNobody knew.")
        trees.merge("feat/one", {"docs/a.md": "One.\n"}, "Say one\n\nIt was missing.")
        return self.refused(trees, "docs/b.md:2", "feat/leak")

    def stricter(self, trees):
        """A rule made stricter after the release stops a line GitHub has shown since then, the name of a file, the words on a picture. They are no
        news in the same file, and join no changes: they would join all of them, up to the one that takes them away. The same line is news in a
        file where GitHub does not show it."""
        words = "rule: front page\nrule: plan-b\n" + PRIVATE[PRIVATE_LIST]
        trees.merge("feat/one", {"docs/a.md": "One.\n"}, "Say one\n\nIt was missing.")
        trees.merge("feat/more", {"README.md": "The front page.\nIt says more.\n"}, "Say more\n\nIt said little.")
        trees.merge("feat/see", {"docs/b.md": "The front page.\n"}, "Say what to see\n\nNobody knew.")
        trees.merge("fix/see", {"docs/b.md": "See the first page.\n"}, "Say it better\n\nThe word was wrong.")
        trees.merge("fix/front", {"README.md": "The first page.\nIt says more.\n", "docs/plan-b.md": None, "docs/plan-2.md": "A public plan.\n",
                                  "docs/t.svg": SVG.format("The first page"), PRIVATE_LIST: words}, "Name the page\n\nThe word was wrong.")
        return self.went(trees) or self.told(trees.records(), [
            "Say one\n\nIt was missing.", "Say more\n\nIt said little.",
            "Say what to see\n\nNobody knew.\n\nAlso: Say it better\n\nThe word was wrong.", "Name the page\n\nThe word was wrong."])

    def stricter_to_the_end(self, trees):
        """What GitHub shows already stops the last change: its files are the release, and the sync would stop them."""
        trees.merge("feat/one", {"docs/a.md": "One.\n"}, "Say one\n\nIt was missing.")
        trees.merge("feat/rule", {"docs/a.md": "Two.\n", PRIVATE_LIST: "rule: front page\n" + PRIVATE[PRIVATE_LIST]}, "Say two\n\nOne was wrong.")
        return self.refused(trees, "README.md:1", "feat/rule")

    def undone(self, trees):
        """What did not pass and was taken back whole leaves GitHub's files as they were: no empty commit stands for it."""
        trees.merge("feat/one", {"docs/a.md": "One.\n"}, "Say one\n\nIt was missing.")
        trees.merge("feat/leak", {f"docs/{MADE_UP_WORD}.md": "Nothing.\n"}, "Add a page\n\nIt was missing.")
        trees.merge("fix/leak", {f"docs/{MADE_UP_WORD}.md": None}, "Take the page back\n\nIts name is not for the docs.")
        return self.without_record(trees, "feat/leak", "fix/leak")

    def no_private_list(self, trees):
        """Without the private list the names it holds would go out unseen."""
        trees.merge("feat/one", {"docs/a.md": "One.\n"}, "Say one\n\nIt was missing.")
        (trees.home / PRIVATE_LIST).unlink()
        return self.refused(trees, PRIVATE_LIST)

    def private_word(self, trees):
        """A word of the private list stops a file, the sync script among them."""
        text = SYNC.read_text(encoding="utf-8") + f"# Reviewed by {MADE_UP_WORD}.\n"
        trees.merge("feat/word", {SELF: text}, "Say who reviewed\n\nNobody knew.")
        return self.refused(trees, SELF)

    def named_file(self, trees):
        """A file whose name holds a word the scans stop on, with nothing wrong inside."""
        trees.merge("feat/name", {f"docs/{MADE_UP_WORD}.md": "Nothing.\n"}, "Add a page\n\nIt was missing.")
        return self.refused(trees, f"docs/{MADE_UP_WORD}.md")

    #: A key in files of every sort: the sort, the file, its text, and what the refusal must say of it.
    KEYS = [
        ("a page", "docs/b.md", f"Notes.\nThe token is `{KEY}`.\n", "docs/b.md:2: ключ, GitLab"),
        ("one long line of JSON", "docs/b.json", '{"log": "' + "a word " * 300 + f'\\nsk-{RANDOM} and more"}}\n', "docs/b.json:1: ключ, sk-"),
        ("the words of a picture", "docs/t.svg", SVG.format(f"The token is {KEY}"), "docs/t.svg:1: ключ, GitLab"),
        ("the sync script", SELF, SYNC.read_text(encoding="utf-8") + f"# {KEY}\n", ": ключ, GitLab"),
        ("a line with an address too", "docs/b.md", f"{NET} {KEY}\n", "docs/b.md:1: ключ, GitLab"),
        ("the name of a file", f"docs/{KEY}.md", "Nothing.\n", "в имени файла: ключ, GitLab"),
        # An address in it, a byte that is no letter, and no file that shows it: each is said of the file by its name.
        ("the name of a picture with more to say of it", f"docs/{KEY}.svg", SVG.format(f"{NET}\0"), "не печатается:1: <svg"),
    ]

    @staticmethod
    def silent(run):
        """What a run printed of the key: nothing, not its first letters."""
        return ["the run prints a part of the key"] if RANDOM[:4] in run.stdout + run.stderr else []

    def key_in_a_file(self, trees):
        """A key in the files of the release stops the run. Its kind is said, its place and the merge it came with, and nothing of the key."""
        bad = []
        for number, (sort, rel, body, says) in enumerate(self.KEYS):
            again = Trees(trees.home.parent / f"key-{number}", trees)
            merge = again.merge("feat/key", {rel: body}, "Add a file\n\nIt was missing.")
            again.merge("feat/one", {"docs/a.md": "One.\n"}, "Say one\n\nIt was missing.")
            bad += [f"{sort}: {line}" for line in self.refused(again, says, merge[:10], "feat/key") + self.silent(again.run())]
        return bad

    def key_between(self, trees):
        """A key that came with one change and left with another goes in no record: the two are joined. The run names it, once, for a person has to
        change it: it lies in the private history."""
        merge = trees.merge("feat/setup", {"docs/b.md": f"Setup.\nThe token is `{KEY}`.\n"}, "Tell the setup\n\nNobody knew.")
        leaked = trees.git(trees.home, "rev-parse", "HEAD:docs/b.md")
        trees.merge("feat/more", {"docs/b.md": f"Setup.\nIt is short.\nThe token is `{KEY}`.\n"}, "Say it is short\n\nIt is.")
        trees.merge("fix/setup", {"docs/b.md": "Setup.\nPut your token here.\n"}, "Tell it better\n\nThe token is your own.")
        trees.merge("feat/one", {"docs/a.md": "One.\n"}, "Say one\n\nIt was missing.")
        run = trees.run()
        if run.returncode:
            return [f"the script stops, and it must go on: {run.stderr}"]
        told = [line for line in run.stdout.splitlines() if "ключ, GitLab" in line]
        bad = self.silent(run) + self.told(trees.records(), [
            "Tell the setup\n\nNobody knew.\n\nAlso: Say it is short\n\nIt is.\n\nAlso: Tell it better\n\nThe token is your own.",
            "Say one\n\nIt was missing."])
        if len(told) != 1 or not all(words in told[0] for words in ("docs/b.md:2", merge[:10], "feat/setup")):
            bad.append(f"the run must name the key once, by its file, its line and its merge, and it says {told}")
        return bad + (["the version with the key is in the repository of the records"] if trees.holds(trees.out, leaked) else [])

    def key_taken_back_at_once(self, trees):
        """A key that came right after the release and left with the next change is in no record, for the two make none. The run names it still."""
        merge = trees.merge("feat/other", {"docs/a.md": f"Other.\nThe token is `{KEY}`.\n"}, "Say another\n\nIt was asked for.")
        trees.merge("fix/other", {"docs/a.md": OUT_THEN["docs/a.md"]}, "Take it back\n\nThe token is your own.")
        trees.merge("feat/one", {"docs/a.md": "One.\n"}, "Say one\n\nIt was missing.")
        run = trees.run()
        told = [line for line in run.stdout.splitlines() if "ключ, GitLab" in line]
        return self.silent(run) + ([] if len(told) == 1 and all(words in told[0] for words in ("docs/a.md:2", merge[:10], "feat/other")) else [
            f"the run must name the key by its file, its line and its merge, and it says {told}: {run.stderr}"])

    def key_nobody_sees(self, trees):
        """What stops nothing: a key in a private file, and words that only begin like one."""
        trees.merge("feat/one", {"docs/a.md": "One.\n", "AGENTS.md": f"The token is {KEY}.\n"}, "Say one\n\nIt was missing.")
        trees.merge("feat/two", {"docs/a.md": f"Keys look like `sk-x`, `sk-…` or `glpat-YOUR-TOKEN`; a task is task-{RANDOM}.\n"},
                    "Say two\n\nOne was wrong.")
        return self.went(trees) or self.told(trees.records(), ["Say one\n\nIt was missing.", "Say two\n\nOne was wrong."])

    #: Files the scans of the sync read past: how the bytes hide the address, or what the file is instead of a text. What must be said of each.
    ODD = [
        ("another alphabet", "docs/n.md", f"Адрес {NET}\n".encode("cp1251"), "docs/n.md:1:"),
        ("two bytes a letter", "docs/n.md", f"The board is at {NET}.\n".encode("utf-16"), "docs/n.md: "),
        ("a zero byte", "docs/n.md", f"Notes.\0\nThe board is at {NET}.\n".encode(), "docs/n.md:2:"),
        ("nothing but bytes", "docs/n.md", bytes(range(256)), "docs/n.md: "),
        ("other bytes in a file GitHub has", "docs/t.db", b"\0\xfe\n", "docs/t.db: "),
    ]

    def odd_files(self, trees):
        """What cannot be read as a text stops the run, for nobody has read it; what can be read in part says its line too. The version GitHub has
        already stops nothing: every question here has one (`OUT_THEN`)."""
        bad = []
        for number, (kind, rel, body, says) in enumerate(self.ODD):
            again = Trees(trees.home.parent / f"odd-{number}", trees)
            again.merge("feat/odd", {rel: body.decode("utf-8", Trees.BYTES)}, "Add a file\n\nIt was missing.")
            bad += [f"{kind}: {line}" for line in self.refused(again, says, "не текст в UTF-8", "feat/odd")]
        return bad

    def link(self, trees):
        """A symbolic link goes out as the path it leads to."""
        trees.merge("feat/link", {"docs/share": Link(f"//{MACHINE}/share")}, "Add a link\n\nIt was missing.")
        return self.refused(trees, "docs/share:1:", "feat/link")

    def led_astray(self, trees):
        """Started by git itself, from a hook or by `git bisect run`, the script is told of another repository: it must neither read nor touch it."""
        trees.merge("feat/one", {"docs/a.md": "One.\n"}, "Say one\n\nIt was missing.")
        other = trees.home.parent / "other"
        trees.commit(self.repository(trees, other), {"kept.md": "Kept.\n"})
        was = self.everything(other)
        run = trees.run(GIT_DIR=str(other / ".git"), GIT_WORK_TREE=str(other), GIT_INDEX_FILE=str(other / ".git" / "index"))
        bad = [] if self.everything(other) == was else ["the script changed the repository git had named in GIT_DIR"]
        if run.returncode or not trees.out.is_dir():
            return bad + [f"the script stops, and it must go on: {run.stderr}"]
        return bad + self.told(trees.records(), ["Say one\n\nIt was missing."])

    @staticmethod
    def repository(trees, folder):
        folder.mkdir()
        trees.git(folder, "init", "-q", "-b", "main")
        return folder

    def pictures(self, trees):
        """A picture no file shows yet waits for the change that shows it; one with a Russian line stops the run."""
        trees.merge("feat/picture", {"docs/p.svg": SVG.format("Cards")}, "Draw the cards\n\nA picture says it sooner.")
        trees.merge("feat/shown", {"docs/a.md": "![Cards](p.svg)\n"}, "Show the cards\n\nThe page had no picture.")
        bad = self.went(trees) or self.told(trees.records(), [
            "Draw the cards\n\nA picture says it sooner.\n\nAlso: Show the cards\n\nThe page had no picture."])
        return bad

    def russian_picture(self, trees):
        trees.merge("feat/picture", {"docs/p.svg": SVG.format("Карты машины"), "docs/a.md": "![Cards](p.svg)\n"},
                    "Draw the cards\n\nA picture says it sooner.")
        return self.refused(trees, "docs/p.svg", "русская строка")

    def unread_picture(self, trees):
        """A picture of dots goes to the reader of pictures. Nobody can read this one, not a Mac either, so the run stops, on a machine with no reader too."""
        trees.merge("feat/picture", {"docs/p.png": "No picture.\n", "docs/a.md": "![Cards](p.png)\n"}, "Draw the cards\n\nA picture says it sooner.")
        return self.refused(trees, "картинк")

    def no_words(self, trees):
        """Every change without words is named at once, by the name its section must have."""
        trees.merge("feat/one", {"docs/a.md": "One.\n"})
        trees.merge("feat/two", {"docs/a.md": "Two.\n"}, "Say two\n\nOne was wrong.")
        trees.merge("fix/three", {"docs/a.md": "Three.\n"})
        return self.refused(trees, "## feat/one", "## fix/three")

    #: Words that must not go out: the trouble, the words, and what the refusal says of them.
    WRONG = [
        ("Russian", "Say one\n\nСтраница молчала.", "кириллица"),
        ("a home task", "Say one\n\nAsked for in #123.", "#123"),
        ("a merge request", "Say one\n\nSeen in !45.", "!45"),
        ("a name GitHub would call", "Say one\n\nThanks to @someone.", "@someone"),
        ("an address", f"Say one\n\nThe board is at {NET}.", "домашнее слово"),
        ("a machine", f"Say one\n\nThe scout runs on {MACHINE}.", "домашнее слово"),
        ("a private word", f"Say one\n\nReviewed by {MADE_UP_WORD}.", "домашнее слово"),
        ("a key", f"Say one\n\nThe token was {KEY}.", "ключ, GitLab"),
        ("a model", "Say one\n\nWritten by Opus.", "Opus"),
        ("a second author", "Say one\n\nIt was missing.\n\nCo-Authored-By: A Person <person@example.org>", "Co-Authored-By"),
        ("a long subject", f"Say {'one ' * 20}\n\nIt was missing.", "72"),
        ("a subject alone", "Say one", "зачем"),
        ("no line between", "Say one\nIt was missing.", "зачем"),
    ]

    def wrong_words(self, trees):
        """Every trouble of the words is said in one run, each by the section it stands in; the number of a private commit is one."""
        first = trees.merge("feat/first", {"docs/a.md": "First.\n"}, "Say first\n\nThe numbers 1048576 and deadbeef99 are no commits.")
        rows = [*self.WRONG, ("a private commit", f"Say one\n\nIt mends {first[:9]}.", first[:9])]
        for number, (_, words, _) in enumerate(rows):
            trees.merge(f"wrong/{number}", {"docs/a.md": f"{number}\n"}, words)
        run = trees.run()
        if not run.returncode:
            return ["the script goes on with words that must not go out"]
        lines = run.stderr.splitlines()
        bad = [f"{trouble}: no line of the refusal names wrong/{number} and says «{says}»" for number, (trouble, _, says) in enumerate(rows)
               if not any(f"wrong/{number}:" in line and says in line for line in lines)]
        return bad + [f"good words are refused: {line.strip()}" for line in lines if "feat/first" in line]

    def came_inside(self, trees):
        """The words of a change that came inside another go with it: main has no merge of its own for them. The run names them: words written
        ahead, for a branch that is not merged yet, look the same."""
        inner = {f"{WORDS}inner.md": "## fix/inner\n\nMend the inner\n\nIt was broken.\n"}
        trees.merge("feat/outer", {"docs/a.md": "Outer.\n", **inner}, "Build the outer\n\nIt was missing.")
        run = trees.run()
        if run.returncode:
            return [f"the script stops, and it must go on: {run.stderr}"]
        bad = self.told(trees.records(), ["Build the outer\n\nIt was missing.\n\nAlso: Mend the inner\n\nIt was broken."])
        return bad if "fix/inner (с feat/outer)" in run.stdout else [*bad, f"the run does not name the words that have no merge of their own: {run.stdout!r}"]

    def inner_trouble(self, trees):
        """The words of a change that came inside another are read as strictly as its own."""
        inner = {f"{WORDS}inner.md": "## fix/inner\n\nMend the inner\n\nSeen in !45.\n"}
        trees.merge("feat/outer", {"docs/a.md": "Outer.\n", **inner}, "Build the outer\n\nIt was missing.")
        return self.refused(trees, "fix/inner: «!45»")

    def both_names(self, trees):
        """Words by the branch and words by the number of its merge are two sections of one change, and neither may be lost in silence."""
        merge = trees.merge("feat/one", {"docs/a.md": "One.\n"}, "Say one\n\nIt was missing.")
        trees.merge("feat/two", {"docs/a.md": "Two.\n", f"{WORDS}late.md": f"## {merge[:10]}\n\nSay it better\n\nIt was short.\n"},
                    "Say two\n\nOne was wrong.")
        return self.refused(trees, "два раздела", "## feat/one", f"## {merge[:10]}")

    def early_words(self, trees):
        """Words that came before their branch, right after the release and with private files alone, have not gone out: the branch takes them."""
        trees.commit(trees.home, {f"{WORDS}early.md": "## feat/one\n\nSay one\n\nIt was missing.\n"})
        trees.merge("feat/one", {"docs/a.md": "One.\n"})
        return self.went(trees) or self.told(trees.records(), ["Say one\n\nIt was missing."])

    def late_words(self, trees):
        """Words written after the merge name it by its branch, or by its number: two merges of one branch cannot be told by its name."""
        first = trees.merge("fix/again", {"docs/a.md": "One.\n"})
        second = trees.merge("fix/again", {"docs/a.md": "Two.\n"})
        late = "## {}\n\nSay one\n\nIt was missing.\n\n## {}\n\nSay two\n\nOne was wrong.\n"
        trees.merge("feat/words", {"docs/a.md": "Three.\n", f"{WORDS}late.md": late.format(first[:10], second[:12])},
                    "Tell the changes\n\nThey had no words.")
        return self.went(trees) or self.told(trees.records(), [
            "Say one\n\nIt was missing.", "Say two\n\nOne was wrong.", "Tell the changes\n\nThey had no words."])

    def lost_words(self, trees):
        """Words of a branch main never merged, come with a change that makes no record: nobody would read them, and the run says so."""
        trees.merge("feat/one", {"docs/a.md": "One.\n"}, "Say one\n\nIt was missing.")
        trees.merge("chore/words", {f"{WORDS}lost.md": "## fix/lost\n\nSay it\n\nIt was lost.\n"})
        return self.refused(trees, "fix/lost", "записи не даёт")

    def one_name_two_merges(self, trees):
        trees.merge("fix/again", {"docs/a.md": "One.\n"}, "Say one\n\nIt was missing.")
        trees.merge("fix/again", {"docs/a.md": "Two.\n"})
        return self.refused(trees, "fix/again", "дважды")

    def gone_out(self, trees):
        """Words that went out with the last release are not the words of a new change from a branch of the same name, whatever ends the lines of
        their file; new ones in their place are."""
        trees.commit(trees.home, {f"{WORDS}old.md": "## fix/again\r\n\r\nSay it\r\n\r\nIt was missing.\r\n"})
        trees.git(trees.copy, "commit", "-q", "--amend", "-m", "Say more\n\nIt was short.\n\nAlso: Say it\n\nIt was missing.")
        trees.git(trees.copy, "update-ref", "refs/remotes/origin/main", "HEAD")
        trees.on_github = trees.git(trees.copy, "rev-parse", "HEAD")
        trees.merge("fix/again", {"docs/a.md": "Again.\n"})
        bad = self.refused(trees, "## fix/again", "с прошлым выпуском")
        trees.merge("feat/one", {"docs/a.md": "One.\n", f"{WORDS}old.md": "## fix/again\n\nSay it again\n\nOnce was not enough.\n"},
                    "Say one\n\nIt was missing.")
        return bad or self.went(trees) or self.told(trees.records(), ["Say it again\n\nOnce was not enough.", "Say one\n\nIt was missing."])

    def old_section(self, trees):
        """A merge request from a branch whose name has words in main already, left there by another change: its own are asked for at once, and not on
        the day of the release. Whatever ends the lines of their file, they are the same words."""
        trees.merge("fix/again", {"docs/a.md": "One.\n", f"{WORDS}1.md": "## fix/again\r\n\r\nSay one\r\n\r\nIt was missing.\r\n"})
        base = trees.git(trees.home, "rev-parse", "HEAD")
        trees.commit(trees.home, {"docs/a.md": "Again.\n"})
        old = trees.check("fix/again", base)
        trees.commit(trees.home, {f"{WORDS}1.md": "## fix/again\n\nSay it again\n\nOnce was not enough.\n"})
        new = trees.check("fix/again", base)
        return ([] if old.returncode and "fix/again: " in old.stderr and "прежн" in old.stderr else [
            f"the check takes the words of an earlier change for those of the branch: {old.stdout + old.stderr}"]) + (
            [f"the check refuses the words the branch has brought: {new.stderr}"] if new.returncode else [])

    def words_twice(self, trees):
        trees.merge("feat/one", {"docs/a.md": "One.\n", f"{WORDS}more.md": "## feat/one\n\nSay more\n\nIt was missing.\n"}, "Say one\n\nIt was missing.")
        return self.refused(trees, "feat/one", "два раздела")

    def closed_since(self, trees):
        """A file closed after the release: the release is still found, by the rule of its own day, and no record holds the file, not even that of
        a change made while it was open."""
        trees.merge("feat/before", {"docs/a.md": "Before.\n"}, "Say before\n\nIt was missing.")
        rule = SYNC.read_text(encoding="utf-8").replace("|docs/mockups/|", "|docs/mockups/|docs/plan-b\\.md|", 1)
        trees.merge("feat/close", {SELF: rule, "docs/plan-b.md": "A private plan now.\n"}, "Close the plan\n\nIt is not for everyone.")
        bad = self.went(trees)
        return bad or [f"a record holds docs/plan-b.md, closed today: {number[:7]}" for number, *_ in trees.records() if "docs/plan-b.md" in trees.files(number)]

    def opened_since(self, trees):
        """A file opened after the release goes out as it was when it was opened: its earlier version was private when it was made."""
        rule = SYNC.read_text(encoding="utf-8")
        trees.merge("feat/one", {"docs/a.md": "One.\n", "docs/progress/step.md": "Still a private step.\n"}, "Say one\n\nIt was missing.")
        private = trees.git(trees.home, "rev-parse", "HEAD:docs/progress/step.md")
        trees.merge("feat/open", {SELF: rule.replace("|docs/progress/|", "|", 1), "docs/progress/step.md": "A step for everyone.\n"},
                    "Open the steps\n\nThey were asked for.")
        bad = self.went(trees)
        if not bad and trees.holds(trees.out, private):
            bad.append("a version of a file goes out that was private when it was made")
        if not bad and trees.files("main").get("docs/progress/step.md") != "A step for everyone.\n":
            bad.append("the last record does not hold the file that was opened")
        return bad

    def unexpected(self, trees):
        """GitHub holds a commit the private main never made: nothing is built on it."""
        trees.merge("feat/one", {"docs/a.md": "One.\n"}, "Say one\n\nIt was missing.")
        trees.commit(trees.copy, {"README.md": "Somebody else's front page.\n"})
        trees.git(trees.copy, "update-ref", "refs/remotes/origin/main", "HEAD")
        return self.refused(trees, trees.git(trees.copy, "rev-parse", "HEAD")[:7])

    def taken_folder(self, trees):
        """The folder for the records holds something already: it is left as it is."""
        trees.merge("feat/one", {"docs/a.md": "One.\n"}, "Say one\n\nIt was missing.")
        trees.write(trees.out, {"kept.txt": "Kept.\n"})
        run = trees.run()
        if not run.returncode or "не пуста" not in run.stderr:
            return ["the script writes into a folder that is not empty, or does not say so"]
        return [] if [path.name for path in trees.out.iterdir()] == ["kept.txt"] else ["the script changed a folder that is not its own"]

    def no_place(self, trees):
        """A file where the folder should be, or nothing to put it in: a refusal with its reason, as any other."""
        trees.merge("feat/one", {"docs/a.md": "One.\n"}, "Say one\n\nIt was missing.")
        trees.out.write_text("A file.\n", encoding="utf-8")
        run = trees.run()
        bad = [] if run.returncode == 1 and run.stderr.startswith("\nОТКАЗ: ") and "Traceback" not in run.stderr else [f"no refusal: {run.stderr[-400:]}"]
        if trees.out.read_text(encoding="utf-8") != "A file.\n":
            bad.append("the script changed a file that is not its own")
        trees.out = trees.out.parent / "nowhere" / "out"
        return bad + self.refused(trees, "nowhere")

    def leaves_alone(self, trees):
        """The run reads the private tree and the public copy, and changes nothing in either."""
        trees.merge("feat/one", {"docs/a.md": "One.\n"}, "Say one\n\nIt was missing.")
        seen = {tree: self.everything(tree) for tree in (trees.home, trees.copy)}
        bad = self.went(trees)
        for tree, was in seen.items():
            changed = sorted({path for path, _ in self.everything(tree) ^ was})
            bad += [f"the run changed the {tree.name} tree: {', '.join(changed)[:300]}"] if changed else []
        return bad

    @staticmethod
    def everything(tree):
        """Every file of a tree with its bytes. Not its date: git touches an object it borrows when it would write the same one."""
        return {(str(path.relative_to(tree)), path.read_bytes()) for path in tree.rglob("*") if path.is_file() and "__pycache__" not in path.parts}

    def all(self):
        return {name.replace("_", " "): getattr(self, name) for name, _ in sorted(vars(Questions).items())
                if name not in ("went", "refused", "told", "silent", "without_record", "everything", "repository", "all") and re.fullmatch(r"[a-z_]+", name) and not name.startswith("_")}


def main():
    parser = argparse.ArgumentParser(description="The public records on made-up trees.")
    parser.add_argument("--only", default="", metavar="WORDS", help="the questions with these words in their name")
    only = parser.parse_args().only
    asked = {name: ask for name, ask in Questions().all().items() if only in name}
    if not asked:
        parser.error(f"--only {only}: no question has these words in its name")

    with tempfile.TemporaryDirectory(prefix="caravan-public-records-") as tmp, ThreadPoolExecutor(max_workers=4) as pool:
        made = Trees(Path(tmp).resolve() / "made")
        answers = pool.map(lambda row: (row[0], row[1](Trees(made.home.parents[1] / row[0].replace(" ", "-"), made))), asked.items())
        bad = [f"{name}: {line}" for name, found in answers for line in found]
    if bad:
        print("public records: FAILED", file=sys.stderr)
        for line in bad:
            print(f"  - {line}", file=sys.stderr)
        return 1
    print(f"public records OK: {len(asked)} questions on made-up trees")
    return 0


if __name__ == "__main__":
    sys.exit(main())
