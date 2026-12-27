#!/usr/bin/env python3
"""What the sync puts into the public copy, and the guards and tests it runs there: asked of the sync itself (issues #657, #711).

scripts/sync-public.sh takes the files it carries (git's list minus EXCLUDE_RE), puts them into the copy, and runs test_guards_fail,
test_cell_servers and a list of guards on them; the first no stops the release. This asks it twice.

On made-up trees (`MadeUpRuns`): a private tree, a public copy and the GitHub it leads to, each a git of its own in one temporary folder,
and the real script run on them by `--public-checks DIR`, as a release, as a dry run, and in the states it must refuse. There every file is
known by name, so a choice that lets everything go, or nothing, is seen at once. In this tree it is not: the checks pass on the private
files too, so a copy that held all of them passed (#711). These trees take nothing from this one but the script, what it makes the commits
with (scripts/public_records.py, #791) and the names of its checks, so they are asked in every tree: here, in the public copy, which has no
private file and no private list of words, and in the copies scripts/test_guards_fail.py makes, which have no git. Two programs in them are
stand-ins: `python3` writes down the check it was started for and can be told to say no, and `rsync`, which CI's image has not, copies the
files of the list it was given. One question has a third: a `git` that cannot reach GitHub when it is asked for a tag. What the commits say
and hold is asked by scripts/test_public_records.py.

On this tree (`ThisTree`, issue #657, step 4): the sync puts the files of the copy into a folder and runs its checks on them. CI ran those
on the private tree only, which holds the files EXCLUDE_RE keeps private: a guard that leans on such a file passes there and fails on the
copy, as the first self-test of check_public_pictures did (#539), and it would have been seen on the day of the release. The files must be
the ones the guards take for the copy: the sync reads EXCLUDE_RE by `grep -E`, they by Python's `re`. A tree with no git has no list of
files to carry: this half is SKIPPED there, and the last line says so.

Neither the files nor the list of checks is written twice. The folders are made here, empty, and removed after; nothing leaves the machine:
git is let use its `file` transport alone.

Cost: 23 s for the made-up trees (measured on the Mac mini at work, 22 s of its processors), and one more run of test_guards_fail, about 200 s
of the `checks` job (measured there too: 272 s on the copy, 276 s on the private tree, 8 cores). The coordinator chose this over a job of its own on 2026-12-17: no change to
.gitlab-ci.yml, to scripts/check_ci_merge.py or to the six required jobs.

Negative self-test: scripts/test_guards_fail.py empties EXCLUDE_RE, has it leave out nothing, takes it away from the choice and turns the
choice round, gives the release and the mode git's whole list, reads names as git quotes them, empties the lists of checks, lets a failed check
pass, asks the copy for a tag instead of GitHub, takes no answer for a no, lets a file pass that no scan could read, and takes out of the
release the refusals and the scans asked here; each must turn this red.

Run: python3 scripts/test_public_copy_guards.py [--only WORDS]
"""
import argparse
import fcntl
import os
import re
import shutil
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor
from functools import partial
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

from check_public_leaks import SYNC, MirrorRules  # noqa: E402  (what stays out of the copy lives in the sync script, once)
from test_public_records import MACHINE, MADE_UP_WORD, NET, PRIVATE_LIST, PUBLISHER, READERS, SCRIPT, WORDS  # noqa: E402

ROOT = Path(__file__).resolve().parents[1]
MODE = "--public-checks"
#: The line the sync prints for test_guards_fail: its own last line after the mark.
GUARDS_LINE = re.compile(r"test_guards_fail\s+✓ (.*)")

LIB = "rust/crates/admin/src/lib.rs"


def own(environ):
    """An environment that leads git and the sync nowhere. Under a hook, `git rebase --exec` or `git bisect run` GIT_DIR names the repository at
    work, and the sync's `git init` and `git add` in a temporary folder went into that one."""
    return {name: value for name, value in environ.items() if not name.startswith(("GIT_", "CARAVAN_"))}


def version_line(version):
    return f'//! The controller.\n\npub const VERSION: &str = "{version}";\n'


#: The made-up private tree, version 9.8.7. The files a sync carries, and the ones it must not: a name for each shape of EXCLUDE_RE — a
#: file, a folder whole, a name at any depth — and beside them public names that only begin alike. A name in Russian letters on either side,
#: for git writes one in quotes and by the numbers of its bytes unless it is asked for names as they are.
GOES_OUT = {".gitignore": "var/\n", "README.md": "The new front page.\n", "docs/progress.md": "A public doc.\n",
            "docs/launch-settings-short.md": "Another.\n", "docs/обзор.md": "One more.\n", LIB: version_line("9.8.7"),
            "CHANGELOG.md": "# Changelog\n\n## 9.8.7 — 2026-12-27\n\n- New.\n\n## 9.8.6 — 2026-12-17\n\n- Old.\n"}
STAYS = {"AGENTS.md": "How the agents work.\n", "docs/launch-settings.md": "A plan.\n", "docs/progress/step-1.md": "A step.\n",
         "docs/progress/шаг-2.md": "Another step.\n",
         "docs/PROGRESS-1.md": "A desk's notes.\n", "deploy/nas/ship.py": "\n", PRIVATE_LIST: f"rule: \\b{MADE_UP_WORD}\\b\n"}
#: What GitHub holds: the commit the copy was cloned at, and the release after it, v9.8.6, which the copy has not seen. The private tree had
#: these very files then; the two `gone` ones have left it since.
ON_GITHUB = ({".gitignore": "var/\n", "README.md": "The first front page.\n", "docs/gone-1.md": "Old.\n"},
             {"README.md": "The old front page.\n", "docs/gone-2.md": "Late.\n", LIB: version_line("9.8.6"),
              "CHANGELOG.md": "# Changelog\n\n## 9.8.6 — 2026-12-17\n\n- Old.\n"})
GONE = dict.fromkeys(("docs/gone-1.md", "docs/gone-2.md"))
#: How a change comes into the private main: by a merge, titled in Russian as the merge requests are. The title is not for GitHub.
MERGE = "Merge branch '{}' into 'main'\n\nНовая правка\n\nSee merge request !7"
CYRILLIC = re.compile("[\u0400-\u04ff]")


class Trees:
    """A made-up private tree and a copy of it in one folder, and the GitHub the copy leads to. The real sync script lies in the private
    tree, so a run of it works on these alone."""

    #: Writes down the folder it was started in and its first word, and says no to the word it is told to, a program of the private tree by its
    #: path there. `-c`, by which the sync takes its lock, and the program that makes the commits are no checks: the real Python runs them.
    PYTHON = ('#!/bin/sh\ncase "$1" in -c|*/public_records.py) exec "$REAL_PYTHON" "$@" ;; esac\nprintf "%s|%s\\n" "$PWD" "$1" >> "$STARTED"\n'
              '[ "${1#"$CARAVAN_PRIVATE"/}" != "$SAYS_NO" ] || { echo "the stand-in says no"; exit 1; }\necho "1 passed, 0 failed"\n')
    #: `./` before each name: GNU tar takes a name of its list that begins with a hyphen for a key.
    RSYNC = ('#!/bin/sh\n[ "$1" = -a ] && [ $# -eq 4 ] || { echo "the stand-in rsync was given: $*" >&2; exit 2; }\n'
             'sed "s|^|./|" "${2#--files-from=}" | tar -C "$3" -cf - -T - | tar -C "$4" -xf -\n')

    def __init__(self, root, name):
        self.root, self.folder = root, root / name
        self.private, self.copy, self.set, self.started = (self.folder / part for part in ("private", "copy", "set", "started"))
        self.github, self.merges = root / "github.git", 0
        # Whoever runs the sync has a git identity of their own: the public commit must not carry it.
        person = {f"GIT_{who}_{what}": said for who in ("AUTHOR", "COMMITTER")
                  for what, said in (("NAME", "A Person"), ("EMAIL", "person@example.org"))}
        # LC_ALL as in the terminal of the Mac a release is made on: `comm` takes two Russian names of one length for one name there.
        self.env = {**own(os.environ), **person, "LC_ALL": "en_US.UTF-8",
                    "GIT_CONFIG_GLOBAL": os.devnull, "GIT_CONFIG_NOSYSTEM": "1", "GIT_ALLOW_PROTOCOL": "file",
                    "PATH": f"{root / 'tools'}{os.pathsep}{os.environ['PATH']}", "REAL_PYTHON": sys.executable,
                    "STARTED": str(self.started), "SAYS_NO": "", "CARAVAN_PRIVATE": str(self.private),
                    "CARAVAN_PUBLIC": str(self.copy), "CARAVAN_PUBLIC_REMOTE": str(self.github)}

    @classmethod
    def made(cls, root):
        """The first trees of a folder: every other is a copy of them (`again`)."""
        trees = cls(root, "made")
        cls.write(root / "tools", {"python3": cls.PYTHON, "rsync": cls.RSYNC})
        for tool in (root / "tools").iterdir():
            tool.chmod(0o755)
        text = SYNC.read_text(encoding="utf-8")
        checks = {name for name in re.findall(r"\b(?:check|test|testability)_\w+", text) if (ROOT / "scripts" / f"{name}.py").is_file()}
        scripts = {"scripts/sync-public.sh": text, **{f"scripts/{name}.py": "\n" for name in checks},
                   **{rel: (ROOT / rel).read_text(encoding="utf-8") for rel in (SCRIPT, *READERS)}}
        trees.goes_out = {*GOES_OUT, *scripts}
        trees.git(root, "init", "-q", "--bare", "-b", "main", trees.github)
        seed = root / "seed"
        trees.repository(seed, ON_GITHUB[0])
        trees.git(seed, "push", "-q", trees.github, "main")
        trees.git(root, "clone", "-q", trees.github, trees.copy)
        trees.committed(seed, {**ON_GITHUB[1], **scripts})
        trees.git(seed, "tag", "v9.8.6")
        trees.git(seed, "push", "-q", trees.github, "main", "v9.8.6")
        # The copy's own: a file git ignores there, what a run that died has left, a tag of a release that was made and not sent, and a git
        # told to fetch no tags: what is out already is asked of GitHub.
        cls.write(trees.copy, {"var/state.json": "{}\n", "docs/left-over.md": "Left over.\n", "docs/запас.md": "Left over.\n", "-left.md": "Left over.\n"})
        trees.git(trees.copy, "tag", "v9.8.7")
        trees.git(trees.copy, "config", "remote.origin.tagOpt", "--no-tags")
        # The private tree at the commit the last release was made of, and what has come into it since.
        trees.repository(trees.private, {**ON_GITHUB[0], **ON_GITHUB[1], **scripts, **STAYS})
        trees.merged(GOES_OUT)
        trees.merged(GONE)
        trees.on_github = trees.sent()
        return trees

    def again(self, name):
        trees = Trees(self.root, name)
        for mine, theirs in ((self.private, trees.private), (self.copy, trees.copy)):
            shutil.copytree(mine, theirs)
        trees.set.mkdir()
        trees.goes_out, trees.on_github, trees.merges = self.goes_out, self.on_github, self.merges
        return trees

    @staticmethod
    def write(tree, files):
        """The files by name; one that has no text leaves the tree."""
        for rel, body in files.items():
            if body is None:
                (tree / rel).unlink()
                continue
            (tree / rel).parent.mkdir(parents=True, exist_ok=True)
            (tree / rel).write_text(body, encoding="utf-8")

    def git(self, where, *words):
        done = subprocess.run(["git", "-C", str(where), *map(str, words)], capture_output=True, text=True, env=self.env)
        if done.returncode:
            raise RuntimeError(f"git {' '.join(map(str, words))}: {done.stderr}")
        return done.stdout.strip()

    def names(self, where, listing, *words):
        """The names a listing of git's gives, as they are."""
        return {name for name in self.git(where, listing, "-z", *words).split("\0") if name}

    def repository(self, tree, files):
        tree.mkdir(parents=True)
        self.git(tree, "init", "-q", "-b", "main")
        self.committed(tree, files)

    def committed(self, tree, files):
        self.write(tree, files)
        self.git(tree, "add", "-A")
        self.git(tree, "commit", "-q", "-m", "Change the made-up project")

    def merged(self, files, words="Change the made-up project\n\nIt was asked for."):
        """A change of the private tree, come as every one comes there: from a branch, by a merge with a commit of its own, and with its words
        for GitHub."""
        self.merges += 1
        branch = f"change-{self.merges}"
        self.git(self.private, "checkout", "-q", "-b", branch)
        self.committed(self.private, {**files, **({f"{WORDS}{branch}.md": f"## {branch}\n\n{words}\n"} if words else {})})
        self.git(self.private, "checkout", "-q", "main")
        self.git(self.private, "merge", "-q", "--no-ff", "-m", MERGE.format(branch), branch)
        self.git(self.private, "branch", "-q", "-D", branch)

    def run(self, *words, says_no=""):
        return subprocess.run(["bash", str(self.private / "scripts" / "sync-public.sh"), *words], capture_output=True, text=True,
                              cwd=self.folder, env={**self.env, "SAYS_NO": says_no})

    def sent(self):
        """Everything GitHub holds: the sync sends nothing, whatever it was asked."""
        return self.git(self.github, "for-each-ref")

    def ahead(self):
        """How many commits the copy has that GitHub has not."""
        return int(self.git(self.copy, "rev-list", "--count", "--all", "--not", "--remotes=origin"))

    def new(self):
        """The commits of the copy's branch that GitHub has not, the oldest first: name, author, committer, parents, message."""
        said = self.git(self.copy, "log", "-z", "--reverse", "--format=%H%n%an <%ae>%n%cn <%ce>%n%P%n%B", "HEAD", "--not", "--remotes=origin")
        return [commit.split("\n", 4) for commit in said.split("\0") if commit]

    def checks(self, folder):
        """The checks the sync started in a folder, in their order, each by its first word."""
        lines = self.started.read_text(encoding="utf-8").splitlines() if self.started.is_file() else []
        return [word for where, _, word in (line.partition("|") for line in lines) if where == str(folder)]


def notes(line, rel="docs/notes.md"):
    """A file, a new one if none is named, with the trouble in its second line: a scan that reads the first alone passes it."""
    return lambda trees: trees.merged({rel: f"Notes.\n{line}\n"})


def uncommitted(trees):
    """A file no commit holds, in a tree whose git is told not to speak of such files."""
    trees.write(trees.private, {"docs/new.md": "New.\n"})
    trees.git(trees.private, "config", "status.showUntrackedFiles", "no")


def unreadable(trees):
    """A link to a file that is not there: git keeps the link, and no scan can read it."""
    (trees.private / "docs" / "link.md").symlink_to("nowhere.md")
    trees.merged({})


def silent(trees):
    """A GitHub that gives its commits and does not answer about its tags."""
    tools = trees.folder / "tools"
    trees.write(tools, {"git": '#!/bin/sh\ncase " $* " in *" ls-remote "*) echo "no answer" >&2; exit 128 ;; esac\nexec "$REAL_GIT" "$@"\n'})
    (tools / "git").chmod(0o755)
    trees.env.update(REAL_GIT=shutil.which("git"), PATH=f"{tools}{os.pathsep}{trees.env['PATH']}")


def ignored(trees):
    """A file the private tree holds and the copy's git ignores: it is copied there, and no commit of the copy could take it."""
    trees.write(trees.private, {"var/kept.txt": "Kept at home.\n"})
    trees.git(trees.private, "add", "-f", "var/kept.txt")
    trees.merged({"docs/new.md": "New.\n"})


def busy(trees):
    """Another run of the sync over the same copy: its lock is held as long as these trees stand. Held as a shared one, for a sync that would
    share its own must not pass either."""
    trees.other_run = open(trees.copy / ".git" / "caravan-sync.lock", "w")
    fcntl.flock(trees.other_run, fcntl.LOCK_SH)


#: What a release must refuse: the trouble, how it comes, what its refusal must say, a regular expression, so that it stops for that and
#: nothing else, and the words it is started with, when they are the trouble. A scan must say no in its own words: the program that
#: makes the commits reads the files by the same rules, stops too, and would hide a scan the sync has lost.
REFUSED = [
    ("a second remote in the copy", lambda trees: trees.git(trees.copy, "remote", "add", "private", trees.private), "remote: private"),
    ("a file no commit of the private tree holds", uncommitted, "незакоммиченные"),
    ("an address of the home network", notes(f"The board is at {NET}."), r"docs/notes\.md:2:[\s\S]*ОТКАЗ: найдены запретные строки"),
    ("a machine's name", notes(f"The scout runs on {MACHINE}."), r"docs/notes\.md:2:[\s\S]*ОТКАЗ: имена машин флота"),
    ("a word of the private list", notes(f"Reviewed by {MADE_UP_WORD}."), r"docs/notes\.md:2:[\s\S]*ОТКАЗ: имена агентов или их машины"),
    ("a leak in a file GitHub has already", notes(f"The board is at {NET}.", "README.md"),
     r"README\.md:2:[\s\S]*ОТКАЗ: найдены запретные строки"),
    ("a leak in a script", notes(f"# The board is at {NET}.", "scripts/test_cell_servers.py"),
     r"scripts/test_cell_servers\.py:2:[\s\S]*ОТКАЗ: найдены запретные строки"),
    ("a leak in a file whose name begins with a hyphen", notes(f"The board is at {NET}.", "-notes.md"),
     r"-notes\.md:2:[\s\S]*ОТКАЗ: найдены запретные строки"),
    ("a file the scans cannot read", unreadable, "прочитал не все файлы"),
    ("a version GitHub has a tag of", lambda trees: trees.merged({LIB: version_line("9.8.6")}), "9.8.6 уже вышла"),
    ("a GitHub that does not say whether it has the tag", silent, "не ответил"),
    ("a version the changelog has no section of", lambda trees: trees.merged({LIB: version_line("9.8.8")}), "9.8.8"),
    ("a no of the words on the pictures", None, "текст на картинках", (), "scripts/public_picture_text.py"),
    ("a change with no words for GitHub", lambda trees: trees.merged({"docs/new.md": "New.\n"}, words=None),
     r"## change-3\n[\s\S]*ОТКАЗ: записи не собраны"),
    ("a file the last commit holds and the checked copy does not", ignored, "var/kept.txt"),
    ("another run that is still going on", busy, "ещё идёт"),
    ("a word it does not know", None, "--dryrun", ("--dryrun",)),
]
#: The checks of each kind the sync runs on the copy: a no of any one stops it.
KINDS = ("-m", "scripts/check_", "scripts/testability_names.py", "scripts/test_guards_fail.py", "scripts/test_cell_servers.py")


class NoSuchQuestion(Exception):
    """`--only` with words that are in the name of no question."""


class MadeUpRuns:
    """The sync asked on the made-up trees: what goes out, what it runs on it, what its release leaves, and what it refuses."""

    def __init__(self):
        self.runs = 0

    def problems(self, only=""):
        with tempfile.TemporaryDirectory(prefix="caravan-public-copy-made-up-") as tmp:
            self.made = Trees.made(Path(tmp).resolve())
            bad, checks = self.mode()
            if bad:
                return bad  # A choice or a list of checks that is wrong here is wrong in the release too: said once.
            asked = [ask for name, ask in self.questions(checks).items() if only in name]
            if not asked:
                raise NoSuchQuestion(f"--only {only}: no question has these words in its name")
            self.runs = 1 + len(asked)
            with ThreadPoolExecutor(max_workers=4) as pool:
                return [line for found in pool.map(lambda ask: ask(), asked) for line in found]

    def questions(self, checks):
        """What is asked after the mode, by name. A no of a check is asked of the mode, one check of each kind, for a run of it costs a
        third of a release; and of the release, the last check."""
        noes = [(next(check for check in checks if check.startswith(kind)), (MODE, "set")) for kind in KINDS] + [(checks[-1], ())]
        rows = REFUSED + [(f"a no of {check}{f' in {MODE}' if words else ''}", None, "проверки на публичном дереве", words, check)
                          for check, words in noes]
        return {"the release": partial(self.release, checks), "a dry run": self.dry_run, "a run started by git itself": self.under_git,
                **{row[0]: partial(self.refused, *row) for row in rows}}

    @staticmethod
    def stopped(way, run):
        return [f"{way} stops on the made-up trees, where it must go on: {' '.join((run.stdout + run.stderr).split())[-400:]}"]

    def chosen(self, way, files):
        """The files that went out against the ones that must."""
        wrong = [(sorted(files - self.made.goes_out), "goes out, and it stays private"),
                 (sorted(self.made.goes_out - files), "does not go out, and it must")]
        return [f"{way}: {', '.join(names[:8])} — {why}" for names, why in wrong if names]

    def mode(self):
        """`--public-checks DIR`: the files it puts there, and the checks it runs on them."""
        trees = self.made.again("mode")
        run = trees.run(MODE, "set")
        if run.returncode:
            return self.stopped(MODE, run), []
        checks = trees.checks(trees.set)
        bad = self.chosen(MODE, trees.names(trees.set, "ls-files"))
        bad += [f"{MODE} runs no {kind}… on the copy: the sync's list of checks has lost it, and holds {checks}"
                for kind in KINDS if not any(check.startswith(kind) for check in checks)]
        return bad + self.nothing_left(MODE, trees), checks

    def release(self, checks):
        """The run with no word: a commit for every change on top of GitHub's newest, each in the publisher's name and with no Russian word;
        the last of them holds the chosen files and no other. Nothing is sent."""
        trees = self.made.again("release")
        run = trees.run()
        if run.returncode:
            return self.stopped("the release", run)
        bad = self.nothing_sent("the release", trees)
        bad += self.chosen("the release", trees.names(trees.copy, "ls-tree", "-r", "--name-only", "HEAD"))
        commits, before = trees.new(), trees.git(trees.github, "rev-parse", "main")
        for name, author, committer, parents, message in commits:
            bad += [f"a commit of the release has {what} {said!r}, and it must have {must!r}" for what, said, must in
                    (("the author", author, PUBLISHER), ("the committer", committer, PUBLISHER), ("the parent", parents, before)) if said != must]
            if CYRILLIC.search(message):
                bad.append(f"a commit of the release speaks Russian: {message!r}")
            before = name
        if not len(commits) == trees.ahead() == trees.merges:
            bad.append(f"the release leaves {trees.ahead()} commits in the copy, {len(commits)} of them on its branch, for {trees.merges} changes")
        branch = re.search(r"push origin (\S+):main\n", run.stdout)
        if not branch or trees.git(trees.copy, "rev-parse", branch.group(1)) != trees.git(trees.copy, "rev-parse", "HEAD"):
            bad.append("the push command the release prints does not name the branch of its commit")
        # A person makes the tag by the command the release prints, with a git identity of their own around it.
        made = next((line for line in run.stdout.splitlines() if " tag -a " in line), "false")
        subprocess.run(["bash", "-c", made], env=trees.env, capture_output=True)
        tag = trees.git(trees.copy, "for-each-ref", "refs/tags/v9.8.7", "--format=%(taggername) %(taggeremail) on %(*objectname)")
        if tag != f"{PUBLISHER} on {trees.git(trees.copy, 'rev-parse', 'HEAD')}":
            bad.append(f"the command the release prints for the tag, {made.strip()!r}, makes this one: {tag!r}")
        if trees.git(trees.copy, "show", "HEAD:README.md") != GOES_OUT["README.md"].strip():
            bad.append("the release holds the README of GitHub and not of the private tree")
        if not (trees.copy / "var" / "state.json").is_file():
            bad.append("the release took away a file the copy's git ignores")
        if trees.checks(trees.copy) != checks:
            bad.append(f"the release runs {trees.checks(trees.copy)} on the copy, and {MODE} runs {checks}")
        return bad

    def dry_run(self):
        """A dry run goes to its end where a release would stop, at a version that is out already: it says so and leaves nothing."""
        trees = self.made.again("dry-run")
        trees.merged({LIB: version_line("9.8.6")})
        run = trees.run("--dry-run")
        if run.returncode:
            return self.stopped("a dry run", run)
        bad = [] if "настоящий прогон откажет" in run.stdout else ["a dry run does not say that the release would stop at its version"]
        return bad + self.nothing_left("a dry run", trees)

    def under_git(self):
        """The other half of this test, started as a hook or `git rebase --exec` starts it: GIT_DIR names the repository at work, and
        CARAVAN_PRIVATE another tree. It must ask the tree it stands in, and leave that repository as it was."""
        trees, at_work = self.made.again("under-git"), self.made.again("at-work")
        trees.merged({"docs/here-only.md": "In this tree alone.\n"})
        repository = at_work.private / ".git"

        def state():
            return at_work.git(at_work.private, "ls-files", "-s"), (repository / "config").read_text(encoding="utf-8")

        before = state()
        bad = ThisTree(root=trees.private, environ={**trees.env, "GIT_DIR": str(repository), "CARAVAN_PRIVATE": str(at_work.private)}).problems()
        return bad + ([] if state() == before else ["started by git itself, this test writes into the repository git is at work on"])

    def refused(self, trouble, make, says, words=(), says_no=""):
        """A run that must stop: with the words that name the trouble, no commit, and nothing sent."""
        trees = self.made.again("-".join(["refused", *re.findall(r"\w+", trouble)]))
        if make:
            make(trees)
        run = trees.run(*words, says_no=says_no)
        said = run.stdout + run.stderr
        if not run.returncode:
            return [f"the sync goes on with {trouble}"] + self.nothing_sent(trouble, trees)
        if "ОТКАЗ:" not in said or not re.search(says, said):
            return [f"the sync stops with {trouble}, and does not say «{says}»: {' '.join(said.split())[-400:]}"]
        return self.nothing_left(f"the refusal of {trouble}", trees)

    def nothing_left(self, way, trees):
        left = trees.ahead()
        return ([f"{way} leaves {left} commits in the copy"] if left else []) + self.nothing_sent(way, trees)

    @staticmethod
    def nothing_sent(way, trees):
        return [] if trees.sent() == trees.on_github else [f"{way} changed what GitHub holds: the sync sends nothing"]


class ThisTree:
    """One run of the sync's `--public-checks` on the files of this tree, in a folder of its own, and what it said. `MadeUpRuns.under_git` asks
    it of a made-up tree."""

    def __init__(self, absent="", root=ROOT, environ=os.environ):
        self.root, self.sync, self.env = root, root / "scripts" / "sync-public.sh", own(environ)
        self.absent = absent or ("" if (root / ".git").exists() else "no git in this tree: the copy is git's list of files")
        self.files, self.said = set(), ""

    def listed(self, folder):
        said = subprocess.run(["git", "ls-files", "-z"], cwd=folder, capture_output=True, text=True, check=True, env=self.env)
        return {name for name in said.stdout.split("\0") if name}

    def problems(self):
        if self.absent:
            return []
        folder = Path(tempfile.mkdtemp(prefix="caravan-public-copy-"))
        try:
            run = subprocess.run(["bash", str(self.sync), MODE, str(folder)], capture_output=True, text=True, env=self.env)
            self.said = run.stdout + run.stderr
            if run.returncode != 0:
                return [f"the checks the sync runs on the public copy fail on its files:\n{self.said}"]
            self.files = self.listed(folder)
        finally:
            shutil.rmtree(folder, ignore_errors=True)
        exclude = MirrorRules(self.sync.read_text(encoding="utf-8")).exclude
        apart = self.files ^ {path for path in self.listed(self.root) if not exclude.search(path)}
        if apart:
            return [f"the copy does not hold git's list minus EXCLUDE_RE as the guards read it, by `re`: {', '.join(sorted(apart)[:8])}"]
        if not GUARDS_LINE.search(self.said):
            return [f"the sync's {MODE} did not say what test_guards_fail ran:\n{self.said}"]
        return []

    def summary(self):
        if self.absent:
            return f"this tree's own copy: SKIPPED — {self.absent}"
        return (f"{len(self.files)} files of the copy; the sync's guard list, testability_names, test_cell_servers passed; "
                f"test_guards_fail: {GUARDS_LINE.search(self.said).group(1)}")


def main():
    parser = argparse.ArgumentParser(description="What the sync puts into the public copy, and what it runs there.")
    parser.add_argument("--only", default="", metavar="WORDS", help="the made-up trees alone: the mode, and the questions with these words in "
                                                                    "their name, «a dry run», «a second remote», «a no of»")
    only = parser.parse_args().only
    made_up, this_tree = MadeUpRuns(), ThisTree(only and "not asked, --only")
    try:
        bad = made_up.problems(only) or this_tree.problems()
    except NoSuchQuestion as no:
        parser.error(no)
    if bad:
        print("public copy guards: FAILED", file=sys.stderr)
        for line in bad:
            print(f"  - {line}", file=sys.stderr)
        return 1
    print(f"public copy guards OK: {made_up.runs} runs on made-up trees choose, check and refuse as they must; {this_tree.summary()}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
