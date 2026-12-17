#!/usr/bin/env python3
"""The CI `rust` job's cache, scripts/ci_rust_cache.py, on small working copies of git (issue #531).

What is pinned is the contract cargo relies on: after `prepare`, a tracked file whose content the cached build had carries the date
that content came, older than every unit built from it and newer than every unit built before it, over as many jobs as the cache
lives; a file whose content differs, or a folder that gained or lost a tracked file, is newer than the whole cached build; a cache
that cannot be trusted is removed whole; `record` writes nothing it cannot vouch for. Cargo itself is not run here (the `checks` job
has none): that the times make cargo keep or build a crate was seen with cargo 1.99.1 on a small workspace when this was written,
and the `rust` job's own log says it on every run («кэш взят», and no «Compiling» line for a crate nothing reached).
"""
import contextlib
import io
import json
import os
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parent))
from ci_rust_cache import CacheRecord, RustCache, main  # noqa: E402

#: The clock of the tests: a job that runs after every time written below.
NOW = 1_900_000_000
#: A time older than any build: what a file's time can be after a checkout that kept times, or after a hand that set them.
YEAR_2000 = 946_684_800


class WorkingCopy:
    """A git working copy with tracked sources, a cached build and a cached registry, as the `rust` job has after a restore. Its
    .gitignore ignores rust/target/ and not .cargo-home/, as the repository's own does: the job's CARGO_HOME is a folder git sees."""

    SOURCES = {
        "rust/Cargo.lock": "lock\n",
        "rust/crates/a/src/lib.rs": "pub fn one() {}\n",
        "rust/crates/b/src/main.rs": "fn main() {}\n",
        "engines/x/engine.toml": "id = 'x'\n",
        "engines/y/engine.toml": "id = 'y'\n",
    }
    #: Crate a's library for the machine's own target and for another one: a job may build one of them and not the other.
    HOST, MUSL = "rust/target/debug/deps/liba.rlib", "rust/target/x86_64-unknown-linux-musl/release/deps/liba.rlib"
    CACHED = {
        HOST: b"rlib",
        MUSL: b"musl rlib",
        "rust/target/debug/b": b"program",
        ".cargo-home/registry/cache/index.crates.io/serde.crate": b"crate",
        ".cargo-home/registry/index/index.crates.io/.cache/se/rd/serde": b"index",
    }

    def __init__(self, root):
        self.root = Path(root)
        subprocess.run(["git", "init", "-q", str(self.root)], check=True)
        (self.root / ".gitignore").write_text("rust/target/\n", encoding="utf-8")
        for path, text in self.SOURCES.items():
            self.write(path, text)
        for path, data in self.CACHED.items():
            (self.root / path).parent.mkdir(parents=True, exist_ok=True)
            (self.root / path).write_bytes(data)
        self.add()

    def write(self, path, text):
        (self.root / path).parent.mkdir(parents=True, exist_ok=True)
        (self.root / path).write_text(text, encoding="utf-8")

    def add(self):
        """Track the sources as they are now; CARGO_HOME is the job's, never a source."""
        subprocess.run(["git", "add", "-A", "--", ".", f":(exclude){RustCache.CARGO_HOME}"], cwd=self.root, check=True)

    def checkout(self, moment):
        """What git leaves after a checkout: every tracked file and folder written at `moment`."""
        for path in subprocess.run(["git", "ls-files"], cwd=self.root, capture_output=True, text=True, check=True).stdout.split():
            os.utime(self.root / path, (moment, moment))
            for folder in Path(path).parents[:-1]:
                os.utime(self.root / folder, (moment, moment))

    def build(self, moment, *paths):
        """What cargo leaves after it built `paths` (all the cached files when none are named) at `moment`."""
        for path in paths or self.CACHED:
            os.utime(self.root / path, (moment, moment))

    def time(self, path):
        return int((self.root / path).stat().st_mtime)

    def cached_times(self):
        return [int((self.root / path).stat().st_mtime) for path in self.CACHED]


class RustCacheTests(unittest.TestCase):
    def setUp(self):
        self.folder = tempfile.TemporaryDirectory()
        self.copy = WorkingCopy(self.folder.name)
        self.lines = []

    def tearDown(self):
        self.folder.cleanup()

    def cache(self, now=NOW, archives=None):
        return RustCache(self.copy.root, now=lambda: now, say=self.lines.append, archives=archives)

    def recorded(self, built=NOW - 1000):
        """A cached build as a cold job left it: checked out at `built` - 100, built at `built`, its record written then; then the
        next job's checkout, ten seconds before NOW."""
        self.copy.checkout(built - 100)
        self.copy.build(built)
        self.cache(now=built).record()
        self.assertTrue((self.copy.root / RustCache.RECORD).is_file(), self.lines)
        self.copy.checkout(NOW - 10)

    def assert_cold(self):
        for folder in RustCache.FOLDERS:
            self.assertFalse((self.copy.root / folder).exists(), folder)
        self.assertIn("сборка с нуля", self.lines[-1])

    def test_no_cache_is_a_cold_build_and_touches_nothing(self):
        for folder in ("rust/target", ".cargo-home"):
            subprocess.run(["rm", "-rf", str(self.copy.root / folder)], check=True)
        self.copy.checkout(NOW - 10)
        self.cache().prepare()
        self.assertEqual(self.lines, ["rust cache: кэша нет — сборка с нуля"])
        self.assertEqual(self.copy.time("rust/crates/a/src/lib.rs"), NOW - 10)

    def test_nothing_changed_keeps_the_build_and_gives_every_source_its_date(self):
        self.recorded(built=NOW - 1000)
        self.cache().prepare()
        self.assertTrue((self.copy.root / "rust/target/debug/b").exists())
        oldest_cached = min(self.copy.cached_times())
        for path in self.copy.SOURCES:
            self.assertEqual(self.copy.time(path), NOW - 1100, path)
            self.assertLess(self.copy.time(path), oldest_cached)
        for folder in ("rust", "rust/crates/a/src", "engines", "engines/x"):
            self.assertEqual(self.copy.time(folder), NOW - 1100, folder)
        self.assertIn("изменилось 0 и удалено 0", self.lines[-1])

    def test_record_is_gone_once_read(self):
        self.recorded()
        self.cache().prepare()
        self.assertFalse((self.copy.root / RustCache.RECORD).exists())

    def test_changed_content_is_newer_than_the_whole_cached_build(self):
        self.recorded(built=NOW + 500)
        self.copy.write("rust/crates/a/src/lib.rs", "pub fn two() {}\n")
        self.copy.add()
        self.copy.checkout(NOW - 10)
        self.cache().prepare()
        newest_cached = max(self.copy.cached_times())
        self.assertGreater(self.copy.time("rust/crates/a/src/lib.rs"), newest_cached)
        self.assertEqual(self.copy.time("rust/crates/b/src/main.rs"), NOW + 400)
        self.assertEqual(self.copy.time("rust/crates/a/src"), NOW + 400)
        self.assertIn("rust/crates/a/src/lib.rs", self.lines[-1])

    def test_a_unit_no_job_built_since_its_source_changed_is_older_than_the_source(self):
        """The cache carries a unit as the job that built it left it, however many jobs did not build it since. Job 1 builds crate a
        for both targets; job 2 changes a's source and builds it for one; job 3 changes nothing. In job 3 the other target's unit
        must be older than the source, and cargo builds it again; job 2's unit must not be, and cargo keeps it."""
        start = NOW - 10_000
        self.copy.checkout(start)
        self.copy.build(start + 100)
        self.cache(now=start + 200).record()
        # Job 2: a's source changed; the job builds a for the machine's own target only.
        self.copy.write("rust/crates/a/src/lib.rs", "pub fn two() {}\n")
        self.copy.add()
        self.copy.checkout(start + 1000)
        self.cache(now=start + 1010).prepare()
        self.copy.build(start + 1020, WorkingCopy.HOST)
        self.cache(now=start + 1030).record()
        # Job 3: nothing changed.
        self.copy.checkout(start + 2000)
        self.cache(now=start + 2010).prepare()
        source = self.copy.time("rust/crates/a/src/lib.rs")
        self.assertEqual(source, start + 1010)
        self.assertGreater(source, self.copy.time(WorkingCopy.MUSL))
        self.assertLessEqual(source, self.copy.time(WorkingCopy.HOST))
        self.assertEqual(self.copy.time("rust/crates/b/src/main.rs"), start)

    def test_content_back_to_an_old_one_is_changed_whatever_its_time(self):
        """The danger the record exists for: git left the file older than the cached build, yet the build was made of other content."""
        self.copy.write("rust/crates/a/src/lib.rs", "pub fn two() {}\n")
        self.copy.add()
        self.recorded()
        self.copy.write("rust/crates/a/src/lib.rs", "pub fn one() {}\n")
        self.copy.add()
        os.utime(self.copy.root / "rust/crates/a/src/lib.rs", (YEAR_2000, YEAR_2000))
        self.cache().prepare()
        self.assertGreater(self.copy.time("rust/crates/a/src/lib.rs"), max(self.copy.cached_times()))

    def test_a_folder_that_gained_or_lost_a_file_is_newer(self):
        self.recorded()
        self.copy.write("engines/x/more.toml", "more\n")
        (self.copy.root / "engines/y/engine.toml").unlink()
        (self.copy.root / "engines/y").rmdir()
        self.copy.add()
        self.copy.checkout(NOW - 10)
        self.cache().prepare()
        newest_cached = max(self.copy.cached_times())
        self.assertGreater(self.copy.time("engines/x"), newest_cached)
        self.assertGreater(self.copy.time("engines"), newest_cached)
        self.assertEqual(self.copy.time("engines/x/engine.toml"), NOW - 1100)

    def test_no_record_means_a_cold_build(self):
        self.copy.checkout(NOW - 10)
        self.cache().prepare()
        self.assert_cold()
        self.assertIn("записи о сборке нет", self.lines[-1])

    def test_an_unreadable_record_means_a_cold_build(self):
        self.recorded()
        (self.copy.root / RustCache.RECORD).write_text("{not json", encoding="utf-8")
        self.cache().prepare()
        self.assert_cold()
        self.assertIn("не читается", self.lines[-1])

    def test_a_record_of_another_form_means_a_cold_build(self):
        self.recorded()
        path = self.copy.root / RustCache.RECORD
        said = json.loads(path.read_text(encoding="utf-8"))
        said["version"] = CacheRecord.VERSION - 1
        path.write_text(json.dumps(said), encoding="utf-8")
        self.cache().prepare()
        self.assert_cold()
        self.assertIn("другого вида", self.lines[-1])

    def test_an_incomplete_record_means_a_cold_build(self):
        for key in ("sources", "sourceDates", "folderDates", "cached", "savedAt"):
            with self.subTest(key=key), tempfile.TemporaryDirectory() as folder:
                self.copy, self.lines = WorkingCopy(folder), []
                self.recorded()
                path = self.copy.root / RustCache.RECORD
                said = json.loads(path.read_text(encoding="utf-8"))
                del said[key]
                path.write_text(json.dumps(said), encoding="utf-8")
                self.cache().prepare()
                self.assert_cold()
                self.assertIn("неполна", self.lines[-1])

    def test_an_archive_extracted_in_part_means_a_cold_build(self):
        cases = (
            ("a file lost", lambda path: path.unlink()),
            ("a file cut short", lambda path: path.write_bytes(b"r")),
            ("a file written by the extraction that broke", lambda path: os.utime(path, (NOW, NOW))),
        )
        for case, breakage in cases:
            with self.subTest(case=case), tempfile.TemporaryDirectory() as folder:
                self.copy, self.lines = WorkingCopy(folder), []
                self.recorded()
                breakage(self.copy.root / WorkingCopy.HOST)
                self.cache().prepare()
                self.assert_cold()
                self.assertIn(WorkingCopy.HOST, self.lines[-1])

    def test_a_time_kept_in_whole_seconds_is_the_same_file(self):
        self.recorded(built=NOW - 1000)
        os.utime(self.copy.root / "rust/target/debug/b", (NOW - 1000 - RustCache.TOLERANCE, NOW - 1000 - RustCache.TOLERANCE))
        self.cache().prepare()
        self.assertIn("кэш взят", self.lines[-1])

    def test_a_working_copy_git_cannot_read_means_a_cold_build(self):
        self.recorded()
        # A broken index, not a missing .git: without its own .git the copy could be read as a folder of a repository above it.
        (self.copy.root / ".git" / "index").write_bytes(b"broken")
        self.cache().prepare()
        self.assert_cold()
        self.assertIn("git", self.lines[-1])

    def test_record_says_what_the_build_was_made_of_and_when_its_content_came(self):
        self.copy.checkout(NOW - 10.6)
        self.cache().record()
        record, why = CacheRecord.load(self.copy.root / RustCache.RECORD)
        self.assertIsNone(why)
        self.assertEqual(set(record.sources), set(self.copy.SOURCES) | {".gitignore"})
        self.assertEqual(set(record.cached), set(self.copy.CACHED))
        self.assertNotIn(RustCache.RECORD, record.cached)
        self.assertEqual(record.saved_at, NOW)
        # A cold job's dates are its checkout's, rounded up: never older than the time they stand for.
        self.assertEqual(record.dates.files["rust/crates/a/src/lib.rs"], NOW - 10)
        self.assertEqual(set(record.dates.folders), {"rust", "rust/crates", "rust/crates/a", "rust/crates/a/src", "rust/crates/b",
                                                     "rust/crates/b/src", "engines", "engines/x", "engines/y"})
        self.assertEqual(record.dates.folders["engines"], NOW - 10)

    def test_record_writes_nothing_when_a_source_changed_during_the_job(self):
        self.copy.write("rust/crates/b/src/main.rs", "fn main() { changed() }\n")
        self.cache().record()
        self.assertFalse((self.copy.root / RustCache.RECORD).exists())
        self.assertIn("не такие, как их взял git", self.lines[-1])
        self.assertIn("rust/crates/b/src/main.rs", self.lines[-1])

    def test_record_writes_nothing_when_a_file_git_does_not_know_lies_beside_the_sources(self):
        """The build may have read it: the controller's build script reads every folder of engines/."""
        self.copy.write("engines/z/engine.toml", "id = 'z'\n")
        self.cache().record()
        self.assertFalse((self.copy.root / RustCache.RECORD).exists())
        self.assertIn("engines/z/engine.toml", self.lines[-1])

    def test_record_writes_nothing_without_a_build(self):
        subprocess.run(["rm", "-rf", str(self.copy.root / "rust/target")], check=True)
        self.cache().record()
        self.assertFalse((self.copy.root / "rust/target").exists())
        self.assertIn("rust/target нет", self.lines[-1])

    def test_the_archives_of_the_slot_are_named_with_their_sizes(self):
        with tempfile.TemporaryDirectory() as volume:
            archive = Path(volume) / "rust-abc-non_protected" / "cache.zip"
            archive.parent.mkdir()
            archive.write_bytes(b"x" * 3_000_000)
            os.utime(archive, (NOW, NOW))
            self.cache(archives=Path(volume)).prepare()
            self.assertEqual(self.lines[0], "rust cache: архивы кэша в томе этого слота — rust-abc-non_protected/cache.zip 3 МБ")
            self.lines.clear()
            archive.unlink()
            self.cache(archives=Path(volume)).prepare()
            self.assertIn("не видно ни одного", self.lines[0])

    def test_archives_no_job_saved_for_a_week_are_removed(self):
        week = 7 * 24 * 3600
        with tempfile.TemporaryDirectory() as volume:
            saved = {"rust-old-protected": NOW - week - 60, "rust-new-protected": NOW - week + 60, "other-old": NOW - 4 * week}
            for key, moment in saved.items():
                archive = Path(volume) / key / "cache.zip"
                archive.parent.mkdir()
                archive.write_bytes(b"zip")
                os.utime(archive, (moment, moment))
            self.recorded()
            self.cache(archives=Path(volume)).prepare()
            self.assertEqual(sorted(path.name for path in Path(volume).iterdir()), ["other-old", "rust-new-protected"])
            self.assertIn("rust cache: убраны архивы, которые 7 дней никто не сохранял — rust-old-protected", self.lines)
            self.assertIn("кэш взят", self.lines[-1])

    def test_archives_that_cannot_be_read_leave_the_cache_as_it_was(self):
        self.recorded()
        with tempfile.NamedTemporaryFile() as not_a_folder:
            self.cache(archives=Path(not_a_folder.name)).prepare()
        self.assertTrue(any(line.startswith("rust cache: старые архивы не убраны") for line in self.lines), self.lines)
        self.assertIn("кэш взят", self.lines[-1])

    def test_a_broken_step_never_fails_the_job(self):
        def broken(*_args):
            raise RuntimeError("broken on purpose")

        self.recorded()
        said = io.StringIO()
        with mock.patch.object(RustCache, "dates", broken), contextlib.redirect_stdout(said):
            code = main(["prepare", "--root", str(self.copy.root)])
        self.assertEqual(code, 0)
        for folder in RustCache.FOLDERS:
            self.assertFalse((self.copy.root / folder).exists(), folder)
        self.assertIn("шаг prepare сломался", said.getvalue())

    def test_a_broken_record_step_leaves_no_record(self):
        def broken(*_args):
            raise RuntimeError("broken on purpose")

        self.recorded()
        said = io.StringIO()
        with mock.patch.object(CacheRecord, "write", broken), contextlib.redirect_stdout(said):
            code = main(["record", "--root", str(self.copy.root)])
        self.assertEqual(code, 0)
        self.assertFalse((self.copy.root / RustCache.RECORD).exists())
        self.assertIn("шаг record сломался", said.getvalue())


if __name__ == "__main__":
    unittest.main()
