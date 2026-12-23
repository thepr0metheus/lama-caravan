#!/usr/bin/env python3
"""Guard: the Rust build CI keeps between pipelines is the one scripts/ci_rust_cache.py checks, and cargo meets it only after the
check (issue #531).

The `rust` job of .gitlab-ci.yml keeps its build and cargo's downloaded crates between pipelines (`cache:`). Before the first cargo,
`ci_rust_cache.py prepare` dates every source by its content against the record the build carries, or removes a build it cannot
trust; after the last cargo, `ci_rust_cache.py record` writes that record for the next job. Each half fails silently when the wiring
around it is wrong: the job passes on a build cargo took for fresh while it was made of other sources, or passes, cold every time,
on a cache it can never use.

Fails on, for every job that caches one of the folders the script checks or runs the script:
- `prepare` run other than once, or after a cargo command: cargo reads a build nobody checked;
- `record` run other than once, or before a cargo command: the record does not say the build that goes into the cache, and the next
  job throws the cache away;
- `cache: paths` not the folders the script checks (`RustCache.FOLDERS`): a folder cached and not checked is trusted blind, and a
  folder checked and not cached makes every restore look broken;
- the cache key not made from rust/Cargo.lock and rust/rust-toolchain.toml: a new lock or a new compiler is restored into the old
  build, and the cache grows by every crate version it ever held;
- a key prefix other than the one whose old archives the script removes (`OldArchives.PREFIX`): every old key's archive stays on
  the runner's disk for good;
- CARGO_HOME of the job not the folder of the project the cached registry lies in (`RustCache.CARGO_HOME`): cargo downloads its
  crates past the cache;
- a cargo command given a build folder of its own (`CARGO_TARGET_DIR`, `--target-dir`; the scout's build has one, #759) outside the
  cached ones: nobody keeps that build and nobody checks it, and the job makes it from nothing every time, in silence;
- a cache written in a form this guard does not read — a flow list, a flow mapping, an alias, a merge key, a list of caches: what it
  holds would be read as nothing, and every rule above would pass or fail on a guess;
and when no job caches the build at all: every `rust` job builds everything again, as it did before #531.
Negative self-test: scripts/test_guards_fail.py.

Run: python3 scripts/check_ci_rust_cache.py
"""
import posixpath
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent

sys.path.insert(0, str(Path(__file__).resolve().parent))
from _ci_file import CiFile  # noqa: E402
from ci_rust_cache import OldArchives, RustCache  # noqa: E402


class CacheJob:
    """A job as the cache of the Rust build needs it said: what it caches, by which files and prefix the key is made, its CARGO_HOME,
    its steps in the order they run, before_script first, and the parts of its cache written in a form the outline keeps as text."""

    #: Where the cache is read as blocks and lists, and nothing but them.
    BLOCKS = (("cache",), ("cache", "key"))
    LISTS = (("cache", "paths"), ("cache", "key", "files"))

    def __init__(self, name, outline):
        self.name = name
        self.paths = [path.rstrip("/") for path in outline.items.get(("cache", "paths"), [])]
        self.key_files = outline.items.get(("cache", "key", "files"), [])
        self.prefix = outline.scalars.get(("cache", "key", "prefix"), "").strip("\"'")
        self.cargo_home = outline.scalars.get(("variables", "CARGO_HOME"), "").strip("\"'")
        self.steps = outline.items.get(("before_script",), []) + outline.items.get(("script",), [])
        #: (the keys, the text) of every part of the cache this guard cannot read.
        self.unread = [(path, text) for path, text in outline.scalars.items()
                       if path[:1] == ("cache",) and (path in self.BLOCKS + self.LISTS or "<<" in path)]
        if ("cache",) in outline.items:
            self.unread.append((("cache",), "\n".join(outline.items[("cache",)])))

    def mentions(self, folders):
        """Whether the job caches one of `folders`, read in the form it is written in."""
        return bool(set(folders) & set(self.paths)) or any(folder in text for _, text in self.unread for folder in folders)


class RustCacheGuard:
    """Every item of the module's docstring."""

    STEP = re.compile(r"\bpython3\s+(?:\.\./)?scripts/ci_rust_cache\.py\s+(prepare|record)\b")
    CARGO = re.compile(r"(?:^|[\s;&|(])cargo\s")
    #: A build folder of a command's own, and a step that goes into another folder: the first is said as seen from the second.
    TARGET = re.compile(r"(?:\bCARGO_TARGET_DIR=|\s--target-dir[= ])(\S+)")
    CD = re.compile(r"cd (\S+)")
    KEY_FILES = ("rust/Cargo.lock", "rust/rust-toolchain.toml")
    CARGO_HOMES = tuple(f"{project}/{RustCache.CARGO_HOME}" for project in ("$CI_PROJECT_DIR", "${CI_PROJECT_DIR}"))

    def __init__(self, root=ROOT):
        ci = CiFile(root)
        self.jobs = [CacheJob(name, ci.outline(name)) for name in ci.jobs]

    def involved(self):
        """The jobs that cache one of the checked folders or run the script."""
        return [job for job in self.jobs if job.mentions(RustCache.FOLDERS) or any(self.STEP.search(step) for step in job.steps)]

    def problems(self):
        involved = self.involved()
        if not involved:
            return [f"{CiFile.PATH}: ни одно задание не кэширует {RustCache.TARGET} — задание rust каждый раз собирает всё с нуля"]
        return [problem for job in involved for problem in self.job_problems(job)]

    @staticmethod
    def places(job, pattern):
        """(step, offset, match) of every match of `pattern` in the job's steps, in the order the commands run, within a step too."""
        return [(index, found.start(), found) for index, step in enumerate(job.steps) for found in pattern.finditer(step)]

    @classmethod
    def own_targets(cls, job):
        """(the line, the folder) of every command given a build folder of its own, the folder as seen from the root of the project."""
        at = "."
        for line in "\n".join(job.steps).splitlines():
            if moved := cls.CD.fullmatch(line):
                at = posixpath.normpath(posixpath.join(at, moved.group(1)))
            for found in cls.TARGET.finditer(line):
                yield line, posixpath.normpath(posixpath.join(at, found.group(1)))

    def job_problems(self, job):
        where = f"{CiFile.PATH}: задание {job.name}"
        out = [f"{where}: {'.'.join(path)} записан в виде, который гвард не читает («{text.splitlines()[0][:40] if text else ''}»: "
               "плоский список или словарь, ссылка на якорь, слияние, список кэшей) — запишите кэш блоком и списками"
               for path, text in job.unread]
        said = self.places(job, self.STEP)
        prepares = [(index, at) for index, at, found in said if found.group(1) == "prepare"]
        records = [(index, at) for index, at, found in said if found.group(1) == "record"]
        cargo = [(index, at) for index, at, _ in self.places(job, self.CARGO)]
        if len(prepares) != 1:
            out.append(f"{where}: ci_rust_cache.py prepare идёт {len(prepares)} раз, а нужен один раз до первого cargo — без него cargo "
                       "судит о восстановленной сборке по временам checkout и может счесть собранным код, которого не компилировал")
        elif cargo and prepares[0] > cargo[0]:
            out.append(f"{where}: «{job.steps[cargo[0][0]][:60]}» запускает cargo раньше ci_rust_cache.py prepare — cargo читает "
                       "сборку, которую никто не проверил")
        if len(records) != 1:
            out.append(f"{where}: ci_rust_cache.py record идёт {len(records)} раз, а нужен один раз после последнего cargo — без записи "
                       "следующее задание не возьмёт кэш и соберёт всё с нуля")
        elif cargo and records[0] < cargo[-1]:
            out.append(f"{where}: «{job.steps[cargo[-1][0]][:60]}» запускает cargo после ci_rust_cache.py record — запись не о той "
                       "сборке, что уйдёт в кэш, и следующее задание кэш отбросит")
        if sorted(job.paths) != sorted(RustCache.FOLDERS):
            out.append(f"{where}: cache: paths — {', '.join(job.paths) or 'ни одной папки'}, а ci_rust_cache.py проверяет "
                       f"{', '.join(RustCache.FOLDERS)}: папку из кэша без проверки cargo берёт вслепую, а проверяемая папка не из кэша "
                       "делает каждый кэш сломанным")
        if sorted(job.key_files) != sorted(self.KEY_FILES):
            out.append(f"{where}: ключ кэша из файлов {', '.join(job.key_files) or 'ни одного'}, а нужен из {', '.join(self.KEY_FILES)} — "
                       "новый Cargo.lock или новый Rust ляжет на старую сборку, и кэш растёт старыми версиями крейтов")
        if not (job.prefix == OldArchives.PREFIX or job.prefix.startswith(f"{OldArchives.PREFIX}-")):
            out.append(f"{where}: приставка ключа кэша — «{job.prefix or 'не задана'}», а ci_rust_cache.py убирает старые архивы только "
                       f"с приставкой «{OldArchives.PREFIX}»: архив каждого старого ключа останется на диске раннера навсегда")
        if job.cargo_home not in self.CARGO_HOMES:
            out.append(f"{where}: CARGO_HOME — «{job.cargo_home or 'не задан'}», а кэш держит реестр крейтов в {RustCache.CARGO_HOME} "
                       "папки проекта: cargo качает крейты мимо кэша")
        for line, folder in self.own_targets(job):
            if not any(folder == kept or folder.startswith(f"{kept}/") for kept in RustCache.FOLDERS):
                out.append(f"{where}: «{line[:60]}» собирает в {folder}, а кэш держит {', '.join(RustCache.FOLDERS)}: эту сборку никто не "
                           "хранит и не проверяет, и задание каждый раз делает её с нуля")
        return out


def main():
    guard = RustCacheGuard()
    problems = guard.problems()
    if problems:
        print("ci rust cache: FAILED", file=sys.stderr)
        for problem in problems:
            print(f"  - {problem}", file=sys.stderr)
        return 1
    names = ", ".join(job.name for job in guard.involved())
    print(f"ci rust cache OK: {names} кэширует {', '.join(RustCache.FOLDERS)} по ключу «{OldArchives.PREFIX}» из "
          f"{', '.join(RustCacheGuard.KEY_FILES)}; prepare до первого cargo, record после последнего")
    return 0


if __name__ == "__main__":
    sys.exit(main())
