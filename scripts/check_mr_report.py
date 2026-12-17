#!/usr/bin/env python3
"""Check the form of an MR report and the presence of a changelog entry."""

import argparse
import json
from pathlib import Path, PurePosixPath
import re
import sys

from changelog import Changelog


class ReportNote:
    HEADING = re.compile(r"#{1,6}\s+(.+?)\s*#*")
    FENCE = re.compile(r"(`{3,}|~{3,})(.*)")
    COMMAND = re.compile(r"- Команда: `[^`\s][^`]*`")
    TEST = re.compile(r"- Тест: `[\w.:/\[\]-]+`")
    PIPELINE = re.compile(r"- id [1-9][0-9]*\s*/\s*iid [1-9][0-9]*")
    SKILL = re.compile(r"- `[\w][\w.:/-]*`")

    def __init__(self, body):
        self.sections = {}
        current = None
        fence = None
        for raw in body.splitlines():
            line = raw.strip()
            if not line:
                continue
            marker = self.FENCE.fullmatch(line)
            if fence is not None:
                if marker and marker[1].startswith(fence) and not marker[2]:
                    fence = None
                continue
            if marker:
                fence = marker[1]
                continue
            heading = self.HEADING.fullmatch(line)
            if heading:
                current = self.sections.setdefault(heading[1], [])
            elif current is not None:
                current.append(line)

    def problems(self):
        problems = []
        red_run = self.sections.get("Красный прогон", [])
        if not any(self.COMMAND.fullmatch(line) for line in red_run):
            problems.append("«Красный прогон»: добавьте строку `- Команда: …`")
        if not any(self.TEST.fullmatch(line) for line in red_run):
            problems.append("«Красный прогон»: добавьте строку `- Тест: …`")
        pipelines = self.sections.get("Пайплайны", [])
        if not pipelines or not all(self.PIPELINE.fullmatch(line) for line in pipelines):
            problems.append("«Пайплайны»: укажите id и iid каждого прогона в строке `- id 2430 / iid 2142`")
        skills = self.sections.get("Скиллы", [])
        if not skills or not all(self.SKILL.fullmatch(line) for line in skills):
            problems.append("«Скиллы»: перечислите имена в строках вида '- `gitlab-code`'")
        return problems


class MrReportCheck:
    @staticmethod
    def report_problems(notes_files):
        closest = None
        for filename in notes_files:
            text = sys.stdin.read() if filename == "-" else Path(filename).read_text(encoding="utf-8")
            notes = json.loads(text)
            if not isinstance(notes, list):
                raise ValueError("вход JSON должен быть массивом заметок MR")
            for note in notes:
                if not isinstance(note, dict) or note.get("system") is not False:
                    continue
                if not isinstance(note.get("body"), str):
                    continue
                problems = ReportNote(note["body"]).problems()
                if not problems:
                    return []
                if closest is None or len(problems) < len(closest):
                    closest = problems
        return ["опубликуйте полный доклад в одной авторской заметке MR", *(closest or [])]

    @staticmethod
    def has_entry(changed_paths):
        for line in changed_paths.splitlines():
            path = PurePosixPath(line)
            if path.parent == PurePosixPath(Changelog.FOLDER) and Changelog.NAME.fullmatch(path.name):
                return True
        return False

    @staticmethod
    def adds_release(base, head):
        """A release MR's entry is its new section (issue #658): `changelog.py release` folds every file of changelog.d/ into CHANGELOG.md
        and removes them, so no entry is added there. A section the base had already, edited, is no entry: check_changelog_fragments
        holds `## Unreleased` only, not the sections of releases."""
        return bool(Changelog.releases(head) - Changelog.releases(base))

    @classmethod
    def run(cls):
        parser = argparse.ArgumentParser(
            description=("Проверка держит форму, а не правду. Доклад ищется в заметках MR. "
                         "Заметки задачи проверка не видит, потому что CI-токен их не читает."),
            epilog=("Если доклад появился после отказа, откройте MR → Pipelines → mr-report "
                    "и нажмите Retry. Если GitLab снял auto-merge, включите его снова. "
                    "Если auto-merge остался включён, успешный повтор позволит GitLab продолжить "
                    "слияние после остальных проверок."),
        )
        parser.add_argument("--notes-file", action="append", required=True, metavar="FILE",
                            help="массив заметок GitLab в JSON, '-' для stdin, по одному параметру на страницу")
        parser.add_argument("--changed-paths-file", type=Path, required=True,
                            help="пути добавленных и изменённых файлов из git diff --name-only")
        parser.add_argument("--changelog-base", type=Path, metavar="FILE",
                            help="CHANGELOG.md на базе MR; вместе с --changelog-head: новый раздел выпуска заменяет запись")
        parser.add_argument("--changelog-head", type=Path, metavar="FILE", help="CHANGELOG.md на голове MR")
        args = parser.parse_args()
        if (args.changelog_base is None) != (args.changelog_head is None):
            parser.error("--changelog-base и --changelog-head задают только вместе")
        try:
            problems = cls.report_problems(args.notes_file)
            released = args.changelog_base is not None and cls.adds_release(
                args.changelog_base.read_text(encoding="utf-8"), args.changelog_head.read_text(encoding="utf-8"))
            if not released and not cls.has_entry(args.changed_paths_file.read_text(encoding="utf-8")):
                problems.append("добавьте в изменения MR отдельную запись в changelog.d/ (у MR выпуска запись — его новый раздел CHANGELOG.md)")
        except (OSError, ValueError) as exc:
            problems = [f"не удалось прочитать вход проверки: {exc}"]
        if problems:
            print("mr-report: FAILED\n  - " + "\n  - ".join(problems), file=sys.stderr)
            return 1
        print("mr-report: OK — форма доклада и запись в changelog.d/ или новый раздел выпуска на месте")
        return 0


if __name__ == "__main__":
    sys.exit(MrReportCheck.run())
