#!/usr/bin/env python3
"""The Rust build of the CI `rust` job, kept between pipelines and trusted only for the sources it was built from (issue #531).

GitLab keeps `rust/target/` and cargo's downloaded crates between runs of the job (`cache:` in .gitlab-ci.yml). Cargo decides what to
build again by file times: a source newer than its build is built again, an older one is taken as built. The times of a checkout say
nothing about a cached build: git writes a file when it checks it out, not when its content changed, and the cache can come from
another working copy of the runner. Left alone, cargo either builds the whole workspace again, and the cache saves only the crates of
crates.io (seconds of the job's five minutes), or takes a source as built while the cached build was made of other content, and a
check passes on code it never compiled. Cargo's own content check, `-Z checksum-freshness`, is not in stable cargo.

So the build is cached with a record of what it was built from: the blob of every tracked file (`git ls-files -s`), the date its
content came, the date each folder above one got the files it holds, and every cached file with its size and time. `prepare`, before
cargo, gives each tracked file its time by content. A file whose content the record has gets the date the record keeps for it: every
unit built since that content came is newer, and cargo takes it as built; a unit built before, from other content, is older, and cargo
builds it again. That holds for a unit the last job did not build at all, which the cache carries as an older job left it: a date by
content is what stays true from job to job, where an old time for every unchanged file would pass such a unit as built. A file whose
content the record does not have gets a time after the whole cached build, and cargo builds what it reaches. A folder that gained or
lost a tracked file gets that time too, for a build script that watches a folder (the controller's, over engines/) reads the times
inside it. `record`, after the last cargo, writes the record of this job's build for the next job, with the times the working copy
has then: the dates `prepare` gave, or in a cold job the checkout's, older than all the job built.

A cache that cannot be trusted is not used: no record, a record of another form, a cached file missing or not of the size and time
the record says (an archive extracted in part), or a working copy git cannot read. The cached folders are removed and the job builds
cold, as it did before the cache. The record is removed as soon as it is read, so a job that stops before `record` leaves no record
of a build it changed; and `record` writes none when the working copy is not what git checked out, a tracked file changed or a file
git does not know beside them, for the build may have read it. The job never fails for its cache: a step that breaks says why and
takes the cold way; only a cached folder that cannot be removed stops the job, for a build left in place and not trusted is the one
thing worse than a slow one.

The runner keeps an archive for every cache key and removes none: `prepare` also removes this project's `rust-` archives that no job
saved for a week (`OldArchives`).

Run in the `rust` job: `python3 scripts/ci_rust_cache.py prepare` before the first cargo, `… record` after the last one.
The job's wiring is held by scripts/check_ci_rust_cache.py; the behaviour by scripts/test_ci_rust_cache.py.
"""
import argparse
import json
import math
import os
import shutil
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent


class TrackedFiles:
    """The tracked files of a working copy as git's index says them: path -> "mode blob"."""

    #: A submodule's entry: a commit, not a file cargo reads.
    GITLINK = "160000"

    def __init__(self, entries):
        self.entries = entries

    @classmethod
    def read(cls, root):
        """The index of the working copy at `root`, or None when git cannot say it."""
        try:
            out = subprocess.run(["git", "ls-files", "-s", "-z"], cwd=root, capture_output=True, check=True, timeout=120).stdout
        except (OSError, subprocess.SubprocessError):
            return None
        entries = {}
        for item in out.split(b"\0"):
            if not item:
                continue
            head, _, path = item.partition(b"\t")
            mode, blob, _stage = head.decode("ascii").split(" ")
            entries[os.fsdecode(path)] = f"{mode} {blob}"
        return cls(entries)

    @staticmethod
    def changes(root, leave_out):
        """The paths of the working copy at `root` that are not as the index has them, the folders `leave_out` not looked at: a
        tracked file changed or gone, a file git neither tracks nor ignores. None when git cannot say. What the index holds against
        the last commit does not count: the record is of the index."""
        spec = ["--", "."] + [f":(exclude){folder}" for folder in leave_out]
        try:
            out = subprocess.run(["git", "status", "--porcelain=v1", "-z", "--untracked-files=all", *spec], cwd=root,
                                 capture_output=True, check=True, timeout=120).stdout
        except (OSError, subprocess.SubprocessError):
            return None
        items = out.split(b"\0")
        changes = []
        at = 0
        while at < len(items):
            item = items[at]
            at += 1
            if len(item) < 4:
                continue
            # "XY path": X the index against the last commit, Y the working copy against the index, "??" a file git does not know.
            status = item[:2]
            if status[:1] in (b"R", b"C"):
                at += 1  # the old path of a rename in the index follows as an entry of its own
            if status == b"??" or status[1:2] != b" ":
                changes.append(os.fsdecode(item[3:]))
        return changes

    def files(self):
        """The paths that are files of the working copy: a submodule is a folder of another repository."""
        return [path for path, said in self.entries.items() if not said.startswith(self.GITLINK)]

    def folders(self):
        """Every folder above a tracked file, the root not counted."""
        return sorted({folder.as_posix() for path in self.files() for folder in Path(path).parents[:-1]})


class SourceDates:
    """When each tracked file got the content it has, and each folder above one the files it holds: whole seconds, the times cargo
    compares with the units it built."""

    def __init__(self, files, folders):
        self.files = files
        self.folders = folders

    @classmethod
    def read(cls, root, tracked):
        """The times the working copy has, each rounded up to a whole second, so a date is never older than the time it stands for."""
        return cls(cls.times(root, tracked.files()), cls.times(root, tracked.folders()))

    @staticmethod
    def times(root, paths):
        """path -> its time; a path not there has none, and the next job dates it as new content."""
        out = {}
        for path in paths:
            try:
                out[path] = math.ceil((root / path).lstat().st_mtime)
            except FileNotFoundError:
                continue
        return out

    def newest(self):
        return max([*self.files.values(), *self.folders.values()], default=0)

    def put(self, root):
        """Give every file and folder its date. A path not there has no time to take; git and cargo name it themselves."""
        for path, moment in [*self.files.items(), *self.folders.items()]:
            try:
                os.utime(root / path, (moment, moment), follow_symlinks=False)
            except FileNotFoundError:
                continue


class CachedFiles:
    """The files of the cached folders: path relative to the root -> [size, whole seconds of its time]."""

    def __init__(self, files):
        self.files = files

    @classmethod
    def scan(cls, root, folders, leave_out):
        files = {}
        for folder in folders:
            for base, _dirs, names in os.walk(root / folder):
                for name in names:
                    path = Path(base) / name
                    rel = path.relative_to(root).as_posix()
                    if rel != leave_out:
                        said = path.lstat()
                        files[rel] = [said.st_size, int(said.st_mtime)]
        return cls(files)

    def disagreements(self, recorded, tolerance):
        """The recorded files that are not here as the record says: missing, of another size, of another time."""
        out = []
        for rel, (size, mtime) in recorded.items():
            here = self.files.get(rel)
            if here is None:
                out.append(f"{rel}: нет")
            elif here[0] != size:
                out.append(f"{rel}: {here[0]} байт, в записи {size}")
            elif abs(here[1] - mtime) > tolerance:
                out.append(f"{rel}: время {here[1]}, в записи {mtime}")
        return out

    def megabytes(self):
        return sum(size for size, _ in self.files.values()) / 1e6


class CacheRecord:
    """What the cached build was made of. It lives in the build's own folder, so the two travel in one archive."""

    #: 2 since the dates by content (1 kept no dates and gave every unchanged file one old time).
    VERSION = 2

    def __init__(self, sources, dates, cached, saved_at):
        self.sources = sources
        self.dates = dates
        self.cached = cached
        self.saved_at = saved_at

    @classmethod
    def load(cls, path):
        """(record, None), or (None, why the cache cannot be trusted)."""
        try:
            said = json.loads(path.read_text(encoding="utf-8"))
        except FileNotFoundError:
            return None, "записи о сборке нет"
        except (OSError, ValueError) as error:
            return None, f"запись о сборке не читается ({error})"
        if not isinstance(said, dict) or said.get("version") != cls.VERSION:
            form = said.get("version") if isinstance(said, dict) else type(said).__name__
            return None, f"запись о сборке другого вида ({form!r}, нужен {cls.VERSION})"
        try:
            sources = {str(path): str(blob) for path, blob in said["sources"].items()}
            dates = SourceDates({str(path): int(moment) for path, moment in said["sourceDates"].items()},
                                {str(path): int(moment) for path, moment in said["folderDates"].items()})
            cached = {str(path): [int(size), int(mtime)] for path, (size, mtime) in said["cached"].items()}
            saved_at = int(said["savedAt"])
        except (KeyError, TypeError, ValueError, AttributeError) as error:
            return None, f"запись о сборке неполна ({error!r})"
        return cls(sources, dates, cached, saved_at), None

    def write(self, path):
        text = json.dumps({"version": self.VERSION, "savedAt": self.saved_at, "sources": self.sources,
                           "sourceDates": self.dates.files, "folderDates": self.dates.folders, "cached": self.cached},
                          sort_keys=True, separators=(",", ":"))
        draft = path.with_name(path.name + ".draft")
        draft.write_text(text, encoding="utf-8")
        os.replace(draft, path)

    def newest(self):
        """The latest time the cached build and its record can hold: no cached file, no date and no record is newer."""
        return max([self.saved_at, self.dates.newest()] + [mtime for _, mtime in self.cached.values()])


class OldArchives:
    """This project's archives in the cache volume of the job's slot: their sizes said in the log, and the `rust` job's archives
    that no job saved for a week removed. The runner keeps an archive for every key and removes none, and the key changes with every
    new lock or compiler: each old one would hold its 750 MB of the runner's disk in every slot for good."""

    #: The start of every key of the `rust` job's cache (`cache: key: prefix:`, held equal by scripts/check_ci_rust_cache.py).
    PREFIX = "rust"
    #: How long an archive no job saved is kept.
    KEEP = 7 * 24 * 3600

    def __init__(self, folder, now, say):
        self.folder = folder
        self.now = now
        self.say = say

    def say_sizes(self):
        """The size of the cache on the runner's disk, which the job cannot see otherwise."""
        try:
            found = sorted(path for path in self.folder.glob("*/*") if path.is_file())
            sizes = ", ".join(f"{path.parent.name}/{path.name} {path.stat().st_size / 1e6:.0f} МБ" for path in found)
        except OSError as error:
            sizes = f"не прочитать ({error})"
        self.say(f"rust cache: архивы кэша в томе этого слота — {sizes or f'в {self.folder} не видно ни одного'}")

    def prune(self):
        """Remove every `rust-` key folder whose newest file is older than KEEP. A folder that cannot be read or removed stays, and
        the log says so: the job does not fail for a disk the runner can still clean itself."""
        removed = []
        try:
            for key in sorted(self.folder.iterdir()):
                if key.is_dir() and key.name.startswith(f"{self.PREFIX}-") and self.now() - self.saved(key) > self.KEEP:
                    shutil.rmtree(key)
                    removed.append(key.name)
        except OSError as error:
            self.say(f"rust cache: старые архивы не убраны ({error}); убрано {len(removed)}")
            return
        if removed:
            self.say(f"rust cache: убраны архивы, которые {self.KEEP // 86400} дней никто не сохранял — {', '.join(removed)}")

    @staticmethod
    def saved(key):
        """When the archive of `key` was last saved: its newest file, or the folder itself when it holds none."""
        return max([path.stat().st_mtime for path in key.rglob("*") if path.is_file()] or [key.stat().st_mtime])


class RustCache:
    """The `rust` job's cache: what it keeps, and the two steps around cargo."""

    #: The build cargo writes.
    TARGET = "rust/target"
    #: CARGO_HOME of the job, under the project folder, so that its registry can be cached.
    CARGO_HOME = ".cargo-home"
    #: The folders `cache: paths` of the `rust` job names (scripts/check_ci_rust_cache.py holds the two equal).
    FOLDERS = (TARGET, f"{CARGO_HOME}/registry/index", f"{CARGO_HOME}/registry/cache")
    #: The record, inside the build it describes.
    RECORD = f"{TARGET}/ci-cache-record.json"
    #: How far a restored file's time may stand from the recorded one: a zip keeps times in whole seconds, its oldest form in two.
    TOLERANCE = 2
    #: How many changed paths a log line names.
    NAMED = 8

    def __init__(self, root=ROOT, now=time.time, say=print, archives=None):
        self.root = Path(root)
        self.now = now
        self.say = say
        #: This project's folder in the cache volume the job's container sees, or None outside CI.
        self.archives = OldArchives(Path(archives), now, say) if archives is not None else None

    def prepare(self):
        """Before the first cargo: trust the restored build for the sources it was made of, or remove it."""
        if self.archives is not None:
            self.archives.say_sizes()
            self.archives.prune()
        if not any((self.root / folder).exists() for folder in self.FOLDERS):
            self.say("rust cache: кэша нет — сборка с нуля")
            return
        record, why = CacheRecord.load(self.root / self.RECORD)
        self.drop_record()
        if record is None:
            self.discard(why)
            return
        restored = CachedFiles.scan(self.root, self.FOLDERS, self.RECORD)
        off = restored.disagreements(record.cached, self.TOLERANCE)
        if off:
            self.discard(f"{len(off)} файл(ов) кэша не такие, как в записи, архив распакован не весь: {'; '.join(off[:3])}")
            return
        tracked = TrackedFiles.read(self.root)
        if tracked is None:
            self.discard("git не назвал отслеживаемые файлы рабочей копии")
            return
        changed = sorted(path for path, said in tracked.entries.items() if record.sources.get(path) != said)
        added = [path for path in changed if path not in record.sources]
        gone = sorted(set(record.sources) - set(tracked.entries))
        fresh = max(int(self.now()), record.newest() + self.TOLERANCE + 1)
        self.dates(tracked, record.dates, set(changed), added + gone, fresh).put(self.root)
        named = ", ".join(changed[: self.NAMED] + gone[: self.NAMED]) or "ничего"
        self.say(f"rust cache: кэш взят — {len(record.cached)} файлов, {restored.megabytes():.0f} МБ; с его сборки изменилось "
                 f"{len(changed)} и удалено {len(gone)} отслеживаемых файлов ({named}); cargo соберёт то, до чего они доходят")

    def dates(self, tracked, kept, changed, moved, fresh):
        """The date each tracked file and each folder above one has earned: the date `kept` holds for content the cached build had,
        `fresh` for content it did not have. A folder keeps its date unless a tracked file in it was added or removed (`moved`), or it
        is new; then it gets `fresh`."""
        files = {path: kept.files[path] if path not in changed and path in kept.files else fresh for path in tracked.files()}
        folders = {folder: kept.folders.get(folder, fresh) for folder in tracked.folders()}
        for path in moved:
            folder = self.existing_parent(Path(path))
            if folder is not None:
                folders[folder.as_posix()] = fresh
        return SourceDates(files, folders)

    def existing_parent(self, path):
        """The nearest folder above `path` that is still in the working copy, the root itself not counted."""
        for folder in path.parents[:-1]:
            if (self.root / folder).is_dir():
                return folder
        return None

    def record(self):
        """After the last cargo: write what this job's build was made of, or nothing when that cannot be said."""
        tracked, why = self.recordable()
        if tracked is None:
            self.drop_record()
            self.say(f"rust cache: запись не сделана — {why}; следующее задание соберёт с нуля")
            return
        files = CachedFiles.scan(self.root, self.FOLDERS, self.RECORD)
        CacheRecord(tracked.entries, SourceDates.read(self.root, tracked), files.files, int(self.now())).write(self.root / self.RECORD)
        libraries = sum(size for rel, (size, _) in files.files.items() if rel.endswith((".rlib", ".rmeta"))) / 1e6
        self.say(f"rust cache: записано для следующего задания — {len(files.files)} файлов, {files.megabytes():.0f} МБ "
                 f"(из них rlib и rmeta {libraries:.0f} МБ)")

    def recordable(self):
        """(the tracked files, None) when the build was made of what git checked out, or (None, why it cannot be said so)."""
        changes = TrackedFiles.changes(self.root, (self.CARGO_HOME, self.TARGET))
        if changes is None:
            return None, "git не сказал, такая ли рабочая копия, какой он её взял"
        if changes:
            return None, (f"в рабочей копии {len(changes)} файл(ов) не такие, как их взял git, и сборка могла их прочитать: "
                          f"{', '.join(changes[: self.NAMED])}")
        tracked = TrackedFiles.read(self.root)
        if tracked is None:
            return None, "git не назвал отслеживаемые файлы"
        if not (self.root / self.TARGET).is_dir():
            return None, f"{self.TARGET} нет"
        return tracked, None

    def drop_record(self):
        (self.root / self.RECORD).unlink(missing_ok=True)

    def discard(self, why):
        """Remove the cached folders: the job builds cold. A folder that stays would be read by cargo untrusted, so a failure to
        remove one is not caught."""
        for folder in self.FOLDERS:
            if (self.root / folder).exists():
                shutil.rmtree(self.root / folder)
        self.say(f"rust cache: кэш не взят — {why}; папки кэша удалены, сборка с нуля")


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("step", choices=("prepare", "record"))
    parser.add_argument("--root", type=Path, default=ROOT)
    args = parser.parse_args(argv)
    # The Docker executor mounts the cache volume at /cache and keeps a project's archives under its path there.
    project = os.environ.get("CI_PROJECT_PATH")
    cache = RustCache(args.root, archives=Path("/cache") / project if project else None)
    try:
        getattr(cache, args.step)()
    except Exception as error:  # noqa: BLE001 — the job does not fail for its cache; it says why and builds cold.
        if args.step == "prepare":
            cache.discard(f"шаг prepare сломался ({error!r})")
        else:
            cache.drop_record()
            cache.say(f"rust cache: запись не сделана — шаг record сломался ({error!r}); следующее задание соберёт с нуля")
    return 0


if __name__ == "__main__":
    sys.exit(main())
