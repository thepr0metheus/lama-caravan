#!/usr/bin/env python3
"""The public records: every change merged into the private main since the last release, as a commit for GitHub (issue #791).

Up to 2.2.0 a release went to GitHub as one commit with the whole code: 757 merges between 2.1.0 and 2.2.0 were one commit there, and nobody
outside could tell when a line changed or why. The owner, 2026-12-27: the private history stays at home, and each new change goes to GitHub as
a clean commit of its own, together with the release.

scripts/sync-public.sh asks this after it has made and checked the snapshot of the code, and holds the last record to that snapshot. By hand
it writes the same records into any empty folder, to be read before a release.

It reads three things and changes none of them:
- the private main here: the first-parent line of HEAD, where every merge is one change;
- GitHub's main, as the last fetch left it in the public copy;
- the words of the records: docs/public-records/*.md, a section `## <branch>` for each change, in English — the subject of the commit, an empty
  line, what changed and why. The author of a change writes it in the merge request of the change. Words written later name the merge by its
  branch, or by the beginning of its number when one branch was merged twice. A change that came inside another has no merge of its own in
  main: its words go with the change that brought them.

What it does:
1. Finds the change the last release was made of: its files, without those its own EXCLUDE_RE kept private, are GitHub's files, all of them. No
   such change: GitHub holds what this main never made, and the run stops.
2. Reads the words of every change after it. All that is missing or must not go out is said at once.
3. Reads every version of every file those changes hold, once, by the rules of the sync: the keys, the texts, the names, the pictures and the
   words on them. What is no picture and no text in UTF-8 stops too, for nobody has read it, unless GitHub has that very version, and so does a
   repository inside the tree, for git keeps the number of its commit there. A version that was private when it was made stays private, and so
   does one that is private today. What GitHub shows of the same file already, its name, a line or the whole picture, stops the last change
   alone, whose files are the release: a rule made stricter since then stops it in every change up to the one that takes it away, and would
   join them all in one record.
4. Makes a record of each change whose files pass. A change that does not pass waits, and goes in one record with every change up to the one
   that mends it. What the last change leaves unmended stops the run. A key is named by its kind, its place and its merge, and is never printed:
   it lies in the private history, so a person has to change it, though no record holds it. A change makes no record when it leaves GitHub's
   files as they were: it moved private files alone, or did not pass and was taken back whole, or was taken back whole before any other change
   came. The run names each of these, and each file that stands in a record and not in the release: it came and left between two releases.

It writes one repository into the folder it is given: GitHub's main, and the records on top of it. Nothing there leads to the private
repository. It sends nothing.

Run: python3 scripts/public_records.py <the public copy> <an empty folder>
"""
import os
import re
import subprocess
import sys
import tempfile
from pathlib import Path
from typing import NamedTuple

sys.path.insert(0, str(Path(__file__).resolve().parent))

from check_public_leaks import ROOT, SELF, SYNC, Keys, MirrorRules  # noqa: E402  (the rules live in the sync script, once)
from check_public_pictures import CHANGELOG, PICTURE, Picture  # noqa: E402  (what a picture is and what shows it, once)
from public_picture_text import PictureText, Vision  # noqa: E402  (what may stand on a picture, once)

#: Where the words of the records are. EXCLUDE_RE keeps the folder private: on GitHub the words are the commits themselves.
WORDS = "docs/public-records/"


class Refused(Exception):
    """Why nothing is written."""


class Git:
    """One repository, asked by git's own commands."""

    #: Git names its repository to what it starts, a hook or `git bisect run`, and every command here would go there and not to its own folder.
    ENV = {name: value for name, value in os.environ.items() if not name.startswith("GIT_") or name.startswith("GIT_CONFIG_")}

    def __init__(self, folder):
        self.folder = str(folder)

    def __call__(self, *words, data=None, **env):
        done = subprocess.run(["git", "-C", self.folder, *words], input=data, capture_output=True, env={**self.ENV, **env})
        if done.returncode:
            raise Refused(f"git {' '.join(words[:2])} в {self.folder}: {done.stderr.decode('utf-8', 'replace').strip()}")
        return done.stdout

    def line(self, *words, **more):
        return self(*words, **more).decode("utf-8").strip()

    def blobs(self, names):
        """The contents of the named blobs, one after another in that order."""
        with tempfile.TemporaryFile() as asked:
            asked.write("".join(f"{name}\n" for name in names).encode())
            asked.seek(0)
            with subprocess.Popen(["git", "-C", self.folder, "cat-file", "--batch"], stdin=asked, stdout=subprocess.PIPE, env=self.ENV) as said:
                for _ in names:
                    size = int(said.stdout.readline().split()[2])
                    yield said.stdout.read(size + 1)[:-1]

    def known(self, words):
        """Those of the words that are the number of something here, whole or its beginning."""
        said = self("cat-file", "--batch-check", data="".join(f"{word}\n" for word in words).encode()).decode()
        return [word for word, line in zip(words, said.splitlines()) if not line.endswith(" missing")]


class File(NamedTuple):
    """A file of a commit: its mode, the number of its contents, its path."""

    mode: str
    blob: str
    path: str


class Change:
    """A merge into the private main: its number, the branch it brought, its date, and the files main held after it."""

    MERGE = re.compile(r"Merge branch '(.+)' into 'main'")

    def __init__(self, number, date, subject, files):
        self.number, self.date, self.files = number, date, files
        merged = self.MERGE.fullmatch(subject)
        #: What the section of its words is called. A commit that is no merge has no branch, and is called by its number.
        self.name = merged.group(1) if merged else number[:10]
        #: The files of these that a record may hold, and whether GitHub would see the change at all: it does not when only private files moved.
        self.carried, self.seen = [], True
        #: Its own words, and those of the changes that came inside it.
        self.section, self.inside = None, []


class PrivateMain:
    """The private main: its changes, newest first, and what each of them kept private."""

    RULE = re.compile(r"^EXCLUDE_RE='(.*)'\s*$", re.M)

    def __init__(self):
        self.git = Git(ROOT)
        self.seen, self.rules = {}, {}

    def files(self, git, commit):
        """The files of a commit. One object stands for a file wherever it stays the same: there are thousands in each of many commits."""
        found = []
        for line in git("ls-tree", "-r", "-z", "--full-tree", commit).split(b"\0")[:-1]:
            if line not in self.seen:
                meta, path = line.decode("utf-8").split("\t", 1)
                mode, _, blob = meta.split(" ")
                self.seen[line] = File(mode, blob, path)
            found.append(self.seen[line])
        return found

    def rule(self, files):
        """What a sync of these files would have kept private: EXCLUDE_RE of the sync script among them. None before there was one."""
        blob = next((file.blob for file in files if file.path == SELF), None)
        if blob not in self.rules:
            said = self.RULE.search(self.git("cat-file", "blob", blob).decode("utf-8")) if blob else None
            self.rules[blob] = re.compile(said.group(1)) if said else None
        return self.rules[blob]

    def since(self, github, files):
        """The changes after the last one that left main as GitHub holds it, the oldest first; those before it, back to the release, which together
        changed nothing there; and the files main held after it."""
        lines = self.git.line("log", "--first-parent", "--date=raw", "--format=%H %cd %s", "HEAD").split("\n")
        # That one held GitHub's changelog. Nothing older than the oldest such commit is looked into: there are thousands, and a refusal would
        # take minutes.
        changelog = next((file.blob for file in files if file.path == "CHANGELOG.md"), None)
        held = self.git("cat-file", "--batch-check", data="".join(f"{line.split(' ')[0]}:CHANGELOG.md\n" for line in lines).encode()).decode()
        oldest = max((place for place, said in enumerate(held.splitlines()) if said.split(" ")[0] == changelog), default=-1)
        changes = []
        for line in lines[:oldest + 1]:
            number, seconds, zone, subject = line.split(" ", 3)
            change = Change(number, f"{seconds} {zone}", subject, self.files(self.git, number))
            rule = self.rule(change.files)
            if rule is None:
                break
            change.carried = [file for file in change.files if not rule.search(file.path)]
            changes.append(change)
        same = [place for place, change in enumerate(changes) if change.carried == files]
        if same:
            return changes[:same[0]][::-1], changes[same[0]:same[-1]][::-1], changes[same[0]].files
        raise Refused(f"на GitHub лежит не то, что ожидалось: код коммита {github[:7]} не равен ни одному состоянию домашнего main. "
                      "Поверх него ничего не собрано: сначала узнайте, откуда этот коммит")


class Section:
    """The words of one change as they will stand on GitHub: a subject, an empty line, what changed and why."""

    SUBJECT = 72
    CYRILLIC = re.compile("[\u0400-\u04ff]+")
    #: GitHub makes a link of a number after `#` or `!`, to a task of the public project, and calls the person after `@`.
    LINK = re.compile(r"(?<![\w&])[#!]\d+|(?<!\w)@\w[\w-]*")
    #: A second signature under a commit, and the models that write code here or run on the machines. The list is short and cannot be whole:
    #: the words are read by a person or an agent too.
    MODEL = re.compile(r"\bco-authored-by\b|\b(claude|opus|sonnet|haiku|codex|gpt|gemini|gemma|qwen|mistral|deepseek)|\bllama\b(?!\.cpp|-)", re.I)
    NUMBER = re.compile(r"\b[0-9a-f]{7,40}\b")

    def __init__(self, name, text, where):
        self.name, self.text, self.where = name, text, where

    def troubles(self, rules, known):
        """Everything for which these words must not go out. `known` tells which of some words are the numbers of commits here."""
        subject, _, rest = self.text.partition("\n")
        said = [f"кириллица: «{found}»" for found in self.CYRILLIC.findall(self.text)[:1]]
        said += [f"«{found}» станет на GitHub чужой ссылкой" for found in self.LINK.findall(self.text)]
        said += [f"«{found.group()}»: имя модели или вторая подпись" for found in self.MODEL.finditer(self.text)]
        said += [f"домашнее слово: «{rules.shown(line)}»" for _, line in rules.found(self.where, self.text)]
        said += [f"«{found}»: номер домашнего коммита" for found in known(self.NUMBER.findall(self.text))]
        if len(subject) > self.SUBJECT:
            said.append(f"в заголовке {len(subject)} знаков, а должно быть не больше {self.SUBJECT}")
        if not re.match(r"\n\S", rest):
            said.append("после заголовка нет пустой строки и слов, что изменилось и зачем")
        return [f"{self.name}: {why}" for why in said]


class Words:
    """The sections of docs/public-records/, and which change each of them tells."""

    HEAD = re.compile(r"^## (.*?)\s*$", re.M)

    def __init__(self):
        self.sections = [Section(name, words, f"{WORDS}{path.name}") for path in sorted((ROOT / WORDS).glob("*.md"))
                         for name, words in self.cut(path.read_text(encoding="utf-8"))]
        #: The names of the sections whose words GitHub has already.
        self.gone = set()

    @classmethod
    def cut(cls, text):
        """The sections of a file, each as its name and its words: the same ones whatever ends its lines."""
        parts = cls.HEAD.split(text.replace("\r\n", "\n"))
        return [(name, words.strip()) for name, words in zip(parts[1::2], parts[2::2])]

    def twice(self):
        """Sections of one name: neither can be taken for the words of the change."""
        named = {}
        for section in self.sections:
            named.setdefault(section.name, []).append(section.where)
        return [f"{name}: два раздела с этим именем, {', '.join(where)}" for name, where in named.items() if len(where) > 1]

    def give(self, git, changes, before, sent):
        """Gives each section to its change, and says what stands in the way. A section whose branch main never merged goes to the change that
        brought it. Words GitHub's commits say already, `sent`, are nobody's now: a branch of that name may come again."""
        came, old = {}, self.held(git, before).keys()
        for change in changes:
            came.update(dict.fromkeys(self.held(git, change.files).keys() - old - came.keys(), change))
        bad = self.twice()
        for section in self.sections:
            if section.text and section.text in sent:
                self.gone.add(section.name)
                continue
            own = [change for change in changes if section.name == change.name
                   or Section.NUMBER.fullmatch(section.name) and change.number.startswith(section.name)]
            if len(own) > 1:
                bad.append(f"{section.name}: влита дважды, и чьи это слова, не видно. Назовите разделы номерами слияний: "
                           + ", ".join(f"## {change.number[:10]}" for change in own))
            elif own and own[0].section and own[0].section.name != section.name:  # two of one name are said already
                bad.append(f"{own[0].name}: два раздела слов у одной правки, ## {own[0].section.name} и ## {section.name}. Оставьте один")
            elif own:
                own[0].section = section
            elif section.name in came and came[section.name].seen:
                came[section.name].inside.append(section)
            elif section.name in came:
                bad.append(f"{section.name}: слияния этой ветки в main нет, а правка, с которой пришёл раздел, записи не даёт. Перенесите слова "
                           "в раздел ветки, с которой правка вошла")
        return bad

    def held(self, git, files):
        """The words among the files of a commit, by the name of their section."""
        texts = git.blobs([file.blob for file in files if file.path.startswith(WORDS)])
        return dict(section for text in texts for section in self.cut(text.decode("utf-8", "replace")))


class Versions:
    """Every version of a file the records could carry, read once by the rules of the sync: what stops it, and which pictures it shows."""

    #: A file, a file to run and a link. What else a tree may hold is a repository inside it, and git keeps the number of its commit there.
    MODES = ("100644", "100755", "120000")

    def __init__(self, git, rules, files, github):
        self.git, self.rules, self.clean = git, rules, set()
        self.files = sorted((file for file in files if file.mode in self.MODES), key=lambda file: file.blob)
        self.pictures = [file for file in self.files if PICTURE.search(file.path)]
        #: The files GitHub has, by path, and what those that were asked for show.
        self.github, self.shown = {file.path: file.blob for file in github}, {}
        nested = {file: [f"{rules.shown(file.path)}: вложенный репозиторий, на GitHub ушёл бы номер его коммита"]
                  for file in files if file.mode not in self.MODES}
        #: All that stops a version, and what is left of it without what GitHub shows of that file already.
        self.stopped, self.news, self.shows = nested, dict(nested), {}
        #: The versions with a key GitHub does not show there: the line of each and what is said of it, never the key.
        self.keys = {}
        drawn = [Picture(path) for path in sorted({file.path for file in self.pictures})]
        with tempfile.TemporaryDirectory(prefix="caravan-public-records-") as tmp:
            for number, (file, data) in enumerate(zip(self.files, git.blobs([file.blob for file in self.files]))):
                text = data.decode("utf-8", "replace")
                found = self.troubles(file.path, text)
                if not (self.is_out(file) or self.readable(file.path, data)):
                    found.append((None, f"{rules.shown(file.path)}: не текст в UTF-8, его некому прочитать"))
                self.stopped[file] = [why for _, why in found]
                news = [(what, why) for what, why in found if what not in self.shown_of(file.path)]
                self.news[file] = [why for _, why in news]
                if keys := [(what, why) for what, why in news if what and Keys.kind(what)]:
                    self.keys[file] = keys
                if PICTURE.search(file.path):
                    (Path(tmp) / f"{number}{Path(file.path).suffix}").write_bytes(data)
                elif file.path != SELF and not CHANGELOG.match(file.path):
                    self.shows[file] = {picture.rel for picture in drawn if picture.shown_by(file.path, text)}
            for said in PictureText(Path(tmp), Vision()).refusals():
                number, dot, rest = said.partition(".")
                if not (dot and number.isdigit()):
                    raise Refused(said)
                file = self.files[int(number)]
                for found in (self.stopped,) if self.is_out(file) else (self.stopped, self.news):
                    found[file].append(f"{rules.shown(file.path)}:{rest.partition(':')[2]}")

    @staticmethod
    def readable(path, data):
        """Whether the rules or the reader of pictures can read a version. An SVG is a text. UTF-16 puts a zero byte beside each letter, and no rule
        finds a word there."""
        if PICTURE.search(path) and not path.lower().endswith(".svg"):
            return True
        try:
            return "\0" not in data.decode("utf-8")
        except UnicodeDecodeError:
            return False

    def is_out(self, file):
        """Whether GitHub has this very version of the file."""
        return self.github.get(file.path) == file.blob

    def shown_of(self, path):
        """What GitHub shows of a file: its name and its lines."""
        if path not in self.shown:
            self.shown[path] = {what for data in self.git.blobs([self.github[path]] if path in self.github else [])
                                for what in (path, *data.decode("utf-8", "replace").split("\n"))}
        return self.shown[path]

    def troubles(self, path, text):
        """What the scans of the sync stop in one version, each line with why, and the file's own name with why, which they do not read."""
        named = [(path, f"домашнее слово в имени файла: {self.rules.shown(path)}")] if self.rules.hits(path, 0, path) else []
        if path != SELF:
            # A line that holds nothing of the rules is clean in any file, and most lines of a version stand in the one before it.
            lines = set(text.split("\n"))
            self.clean |= {line for line in lines - self.clean if not self.rules.hits("", 0, line)}
            if lines <= self.clean:
                return named
        return named + [(line, f"{self.rules.shown(path)}:{number}: {self.rules.shown(line)}") for number, line in self.rules.found(path, text)]

    def of(self, files, last):
        """Why these files, taken together, must not go out; nothing when they may. Those of the last change are the release."""
        shown = set().union(*(self.shows.get(file, ()) for file in files))
        return [why for file in files for why in (self.stopped if last else self.news)[file]] + [
            f"{self.rules.shown(file.path)}: картинку не показывает ни один файл"
            for file in files if PICTURE.search(file.path) and file.path not in shown]


class Records:
    """The records of the changes since the last release: whose files and words they carry, and the repository they are written into."""

    def __init__(self, copy):
        text = SYNC.read_text(encoding="utf-8")
        self.main, self.copy, self.rules = PrivateMain(), Git(copy), MirrorRules(text)
        if not self.rules.words.rule:
            raise Refused(f"частного списка слов нет или в нём нет правил: {self.rules.private_list}. Без него имена агентов не проверены")
        #: Whose name the records carry: said in the sync script, once.
        self.name, self.mail = (re.search(rf'^{word}="(.*)"$', text, re.M).group(1) for word in ("IDENT_NAME", "IDENT_MAIL"))
        self.github = self.copy.line("rev-parse", "refs/remotes/origin/main")
        there = self.main.files(self.copy, self.github)
        #: GitHub's files without those that are private today: the first record is held to them.
        self.held = self.open_today(there)
        #: The changes that leave GitHub's files as they were: no record stands for them. Those of them right after the release, which came and were
        #: taken back. And the keys all the changes brought.
        self.unseen, self.quiet, self.keys = [], [], []
        self.changes = self.told(there)
        self.groups = self.grouped()

    def open_today(self, files):
        return [file for file in files if not self.rules.exclude.search(file.path)]

    def told(self, there):
        """The changes GitHub has not seen, each with its files and its words."""
        changes, self.quiet, before = self.main.since(self.github, there)
        held = self.held
        for change in changes:
            change.carried = self.open_today(change.carried)
            change.seen, held = change.carried != held, change.carried
        words = Words()
        bad = words.give(self.main.git, changes, before, self.copy("log", "--format=%B", self.github).decode("utf-8", "replace"))
        self.unseen = self.quiet + [change for change in changes if not change.seen]
        changes = [change for change in changes if change.seen]
        bad += [why for change in changes for section in (change.section, *change.inside) if section
                for why in section.troubles(self.rules, self.main.git.known)]
        silent = [change for change in changes if not change.section]
        if silent:
            bad.append(f"слов нет у правок: {len(silent)}. Допишите в {WORDS} разделы:")
            used = " — слова этого раздела ушли с прошлым выпуском, замените их новыми"
            bad += [f"    ## {change.name}{used if change.name in words.gone else ''}" for change in silent]
        if bad:
            raise Refused("слова записей не готовы:\n" + "\n".join(f"  {line}" for line in bad))
        return changes

    def grouped(self):
        """The changes by record. The files of a record are those of its last change, the first whose files pass after the ones before it."""
        versions = Versions(self.main.git, self.rules, {file for change in self.quiet + self.changes for file in change.carried}, self.held)
        self.keys = self.leaked(versions)
        groups, waiting, held = [], [], self.held
        for change in self.changes:
            waiting.append(change)
            why = versions.of(change.carried, last=change is self.changes[-1])
            if why:
                continue
            if change.carried == held:
                self.unseen += waiting
            else:
                groups.append(waiting)
            waiting, held = [], change.carried
        if waiting:
            raise Refused(f"код после правки {waiting[0].name} не проходит проверку, и ни одна следующая правка этого не чинит:\n"
                          + "\n".join(f"  {line}" for line in why[:20] + self.keys))
        return groups

    def leaked(self, versions):
        """What is said of the keys the changes brought: each once, where it came first, and the merge it came with."""
        said = {}
        for change in self.quiet + self.changes if versions.keys else ():
            for file in change.carried:
                for line, why in versions.keys.get(file, ()):
                    said.setdefault((file.path, line), f"{why}, слияние {change.number[:10]}, {change.name}")
        return ["ключи лежат в домашней истории, смените их (docs/operations.md, «Ключ в файле»): " + "; ".join(said.values())] if said else []

    def write(self, out):
        """GitHub's main and the records on top of it, in a repository of their own. It borrows the objects it needs while it is made; then it
        takes them in and forgets where they came from. A run that stops leaves nothing in the folder."""
        with tempfile.TemporaryDirectory(prefix=".public-records-", dir=out.parent) as tmp:
            made = Path(tmp) / "records"
            self.main.git("init", "-q", "--bare", "-b", "main", str(made))
            git, borrowed = Git(made), made / "objects" / "info" / "alternates"
            borrowed.write_text("".join(f"{lender.line('rev-parse', '--path-format=absolute', '--git-path', 'objects')}\n"
                                        for lender in (self.main.git, self.copy)), encoding="utf-8")
            tip = self.github
            for number, group in enumerate(self.groups):
                tip = self.record(git, {"GIT_INDEX_FILE": str(Path(tmp) / f"index-{number}")}, tip, group)
            git("update-ref", "refs/remotes/origin/main", self.github)
            git("update-ref", "refs/heads/main", tip)
            git("repack", "-q", "-a", "-d")
            borrowed.unlink()
            git("fsck", "--connectivity-only", "--no-dangling")
            made.rename(out)

    def record(self, git, index, tip, group):
        """One commit on top of `tip`: the files of the group's last change, the words of them all, the date of the last."""
        files = "".join(f"{file.mode} {file.blob}\t{file.path}\0" for file in group[-1].carried)
        git("update-index", "-z", "--index-info", data=files.encode("utf-8"), **index)
        words = [section.text for change in group for section in (change.section, *change.inside)]
        who = {f"GIT_{role}_{what}": said for role in ("AUTHOR", "COMMITTER")
               for what, said in (("NAME", self.name), ("EMAIL", self.mail), ("DATE", group[-1].date))}
        return git.line("commit-tree", git.line("write-tree", **index), "-p", tip, data=("\n\nAlso: ".join(words) + "\n").encode("utf-8"), **who)

    def summary(self):
        lines = [f"записей: {len(self.groups)}, правок в них: {sum(map(len, self.groups))}, поверх {self.github[:7]}"]
        lines += ["в одной записи, по отдельности не прошли проверку: " + ", ".join(change.name for change in group)
                  for group in self.groups if len(group) > 1]
        inside = [f"{section.name} (с {change.name})" for group in self.groups for change in group for section in change.inside]
        if inside:
            lines.append("слияния этих веток в main нет, их слова ушли с правкой, которая их принесла: " + ", ".join(inside))
        # The names GitHub holds today, and after each record, the release last. What is in neither end came and left on the way. The entries of
        # the changelog do so at every release, which folds them into one file.
        held = [{file.path for file in files if not CHANGELOG.match(file.path)} for files in (self.held, *(group[-1].carried for group in self.groups))]
        passing = set().union(*held) - held[0] - held[-1]
        if passing:
            lines.append("стоят в записях, а в выпуск не входят, прочтите их: " + ", ".join(sorted(passing)))
        lines += self.keys
        if self.unseen:
            lines.append("без записи, на GitHub от них ничего не меняется: " + ", ".join(change.name for change in self.unseen))
        return "\n".join(f"  {line}" for line in lines)


def main(argv):
    if len(argv) != 3:
        print(__doc__.strip().rpartition("\n")[2], file=sys.stderr)
        return 2
    out = Path(argv[2]).resolve()
    try:
        if out.exists() and any(out.iterdir()):
            raise Refused(f"папка не пуста: {out}")
        records = Records(argv[1])
        records.write(out)
    except (Refused, OSError) as no:
        print(f"\nОТКАЗ: {no}", file=sys.stderr)
        return 1
    print(records.summary())
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
