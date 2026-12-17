#!/usr/bin/env python3
"""Exercise the MR report check at its offline command-line boundary."""

import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest


ROOT = Path(__file__).resolve().parent
NOTES = ROOT / "fixtures/mr-report-notes.json"
PATHS = ROOT / "fixtures/mr-report-paths.txt"


class MrReportCheckTests(unittest.TestCase):
    def setUp(self):
        self.body = json.loads(NOTES.read_text(encoding="utf-8"))[0]["body"]

    def check(self, *args, notes=None):
        return subprocess.run(
            [sys.executable, str(ROOT / "check_mr_report.py"), *args],
            input=notes, text=True, encoding="utf-8", capture_output=True, timeout=10,
        )

    def check_notes(self, notes, paths=PATHS):
        return self.check("--notes-file", "-", "--changed-paths-file", str(paths), notes=json.dumps(notes))

    def assert_rejected(self, result, message):
        self.assertEqual(result.returncode, 1, result.stderr)
        self.assertIn(message, result.stderr)

    def test_complete_report(self):
        result = self.check("--notes-file", str(NOTES), "--changed-paths-file", str(PATHS))
        self.assertEqual(result.returncode, 0, result.stderr)

    def test_complete_report_on_later_page(self):
        result = self.check(
            "--notes-file", "-", "--notes-file", str(NOTES), "--changed-paths-file", str(PATHS), notes="[]",
        )
        self.assertEqual(result.returncode, 0, result.stderr)

    def test_incomplete_report(self):
        cases = (
            ("heading", "## Красный прогон", "## Запуск", "Красный прогон"),
            ("command", "- Команда:", "- Результат:", "Команда"),
            ("test", "- Тест:", "- Результат:", "Тест"),
            ("iid on second pipeline", " / iid 2143", "", "iid"),
            ("skill names", "- `gitlab-code`\n- `patterns`", "", "Скиллы"),
        )
        for case, original, replacement, message in cases:
            with self.subTest(case=case):
                body = self.body.replace(original, replacement)
                self.assert_rejected(self.check_notes([{"system": False, "body": body}]), message)

    def test_report_must_be_one_author_comment(self):
        red_run, pipelines = self.body.split("## Пайплайны")
        cases = (
            [],
            [{"system": True, "body": self.body}],
            [{"system": False, "body": f"```markdown\n{self.body}\n```"}],
            [{"system": False, "body": body} for body in (red_run, "## Пайплайны" + pipelines)],
        )
        for notes in cases:
            with self.subTest(notes=notes):
                self.assert_rejected(self.check_notes(notes), "заметк")

    def test_missing_changelog_entry(self):
        with tempfile.TemporaryDirectory() as directory:
            paths = Path(directory) / "paths.txt"
            paths.write_text("docs/changelog.d/entry.md\nchangelog.d/README.md\n", encoding="utf-8")
            self.assert_rejected(self.check_notes([{"system": False, "body": self.body}], paths), "changelog.d/")

    def check_release(self, base, head, paths=""):
        """The report complete, `paths` the MR's changelog.d/ files, `base` and `head` its CHANGELOG.md before and after (issue #658)."""
        with tempfile.TemporaryDirectory() as directory:
            files = {name: Path(directory) / name for name in ("paths.txt", "base.md", "head.md")}
            for (name, path), text in zip(files.items(), (paths, base, head)):
                path.write_text(text, encoding="utf-8")
            return self.check("--notes-file", str(NOTES), "--changed-paths-file", str(files["paths.txt"]),
                              "--changelog-base", str(files["base.md"]), "--changelog-head", str(files["head.md"]))

    OLD = "# Changelog\n\n## Unreleased\n\nPointer.\n\n## 2.1.45 — 2026-11-21\n\n- Old entry.\n"

    def test_release_section_is_the_entry(self):
        head = self.OLD.replace("## 2.1.45", "## 2.2.0 — 2026-12-17\n\n- New entry.\n\n## 2.1.45")
        result = self.check_release(self.OLD, head)
        self.assertEqual(result.returncode, 0, result.stderr)

    def test_old_section_edited_is_no_entry(self):
        head = self.OLD.replace("- Old entry.", "- Old entry, said otherwise.")
        self.assert_rejected(self.check_release(self.OLD, head), "changelog.d/")

    def test_entry_passes_beside_the_changelog(self):
        result = self.check_release(self.OLD, self.OLD, paths="changelog.d/2026-12-17-some-fix.md\n")
        self.assertEqual(result.returncode, 0, result.stderr)

    def test_one_changelog_side_alone_is_an_error(self):
        result = self.check("--notes-file", str(NOTES), "--changed-paths-file", str(PATHS), "--changelog-head", str(PATHS))
        self.assertNotEqual(result.returncode, 0, result.stderr)

    def test_non_array_response_is_an_error(self):
        self.assert_rejected(self.check_notes({"message": "Unauthorized"}), "JSON")


if __name__ == "__main__":
    unittest.main()
