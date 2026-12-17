#!/usr/bin/env python3
"""The scout's frozen answers are re-recorded only by a manual CI job, of the comparison's own program.

tests/frozen/scout.jsonl is what the scout promised, recorded on Linux. After #189 the file had only its version edited by hand
(issue #191): the promise stopped being a recording, and the next change would edit it by hand again. The sanctioned way to record
it again is the job `rust-scout-rerecord` in .gitlab-ci.yml — the comparison with --write, manual, its file handed over base64 in
the trace and as an artifact. A recording made on a Mac is another promise: part of the machine's readings is absent there.

What fails:
- the re-recording job is gone: the sanctioned way is gone, and the promise goes back to hand edits;
- the job is not manual: every pipeline rewrites the promise with whatever this run said, and a difference never goes red;
- the job is manual without allow_failure: the pipeline waits for a hand on what is meant to be an event, not a gate;
- the job does not extend the comparison: the image, the scout binary and the needs get a second home, and the recording is made
  of a different program than the comparison reads;
- the comparison lost CARAVAN_RUST_REQUIRED or the scout binary: without them a run with no binary says "nothing compared" and
  exits green, and the re-recording would print the old file back as if it were fresh;
- the job's script does not write (--write gone), or does not hand the file over (no base64 command between the markers, no artifact);
- the comparison itself runs --write: the promise is rewritten by every pipeline;
- a field is let out of the promise without a witness: `RACING_BY_RECORDING` of the comparison is a ratchet, and a name enters it only with
  the day two recordings of one binary were made and what differed between them. `ready` is there for that reason (2026-12-01, jobs 9325 and
  9326, minutes apart, same binary, `healthSeconds` 0.3 and 0.2);
- a racing field is still recorded: exempted from comparison but not from the recording, so a re-record keeps the race and the next run goes
  red for losing it — which is how `ready` read in pipeline #1955: `NEWER` forgives what a run says and a kept answer does not, and says
  nothing of a recording that kept the field;
- one field exempted twice, by `RACING_BY_RECORDING` and by `NEWER`: two ways of looking away from the same place, and the re-record absorbs
  whatever the run said there.

Negative self-test: scripts/test_guards_fail.py.

Run: python3 scripts/check_scout_rerecord.py
"""
import ast
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent


class ScoutRerecord:
    """The re-recording job's contract with the comparison it records for."""

    CI = ".gitlab-ci.yml"
    COMPARE = "rust-scout-conformance"
    RERECORD = "rust-scout-rerecord"
    SCRIPT = "test_rust_scout_conformance.py"
    HARNESS = "scripts/test_rust_scout_conformance.py"
    FROZEN = "tests/frozen/scout.jsonl"
    #: A top-level job and its block: the name at column zero, then indented or empty lines until the next name at column zero.
    JOB = re.compile(r"^([A-Za-z_][A-Za-z0-9_-]*):[ \t]*\n((?:(?:[ \t]+[^\n]*|[ \t]*)\n)*)", re.M)
    #: A witness of a racing field: the day the two recordings were made, and the two recordings themselves, named by their numbers.
    WITNESS = re.compile(r"\b\d{4}-\d{2}-\d{2}\b.*?\bjobs? (\d{3,}) and (\d{3,})\b")

    def __init__(self, root: Path = ROOT):
        self.root = root

    def jobs(self):
        """Every top-level job's block, or None when this tree has no GitLab CI file."""
        path = self.root / self.CI
        if not path.is_file():
            return None
        text = path.read_text(encoding="utf-8")
        if not text.endswith("\n"):
            text += "\n"
        return {found.group(1): found.group(2) for found in self.JOB.finditer(text)}

    def racing(self):
        """The ratchet of `RACING_BY_RECORDING`: every name is exempted by its witness, and once.

        A racing field is taken out of the promise, which means a difference in it never goes red again — so the list is an exception, and an
        exception without its witness is how a promise quietly stops promising. The witness is the day and the two recordings of one binary that
        differed, because nothing else says a field floats: `ready` was exempted from the comparison alone in pipeline #1955, and the difference
        stayed red until someone named the race.
        """
        path = self.root / self.HARNESS
        if not path.is_file():
            return [f"{self.HARNESS}: сравнения нет — нечем ни сверять эталон, ни переснимать его"]
        lists = {}
        for node in ast.walk(ast.parse(path.read_text(encoding="utf-8"))):
            if isinstance(node, (ast.Assign, ast.AnnAssign)):
                target = node.targets[0] if isinstance(node, ast.Assign) else node.target
                if isinstance(target, ast.Name) and target.id in ("RACING_BY_RECORDING", "NEWER", "UNPROMISED"):
                    lists[target.id] = node
        bad = []
        racing = lists.get("RACING_BY_RECORDING")
        if racing is None:
            return [f"{self.SCRIPT}: нет `RACING_BY_RECORDING` — поле, которое всплывает между записями, нечем закрепить, и его вычёркивают из "
                    f"обещания одним словом без доказательства"]
        try:
            names = ast.literal_eval(racing.value)
        except ValueError:
            names = None
        if not isinstance(names, dict):
            bad.append(f"{self.SCRIPT}: `RACING_BY_RECORDING` — не словарь «поле: доказательство» — напротив имени нет того, что доказывает "
                       f"его плавальность, и список растёт молча")
            names = {}
        for name, witness in names.items():
            recordings = self.WITNESS.search(witness) if isinstance(witness, str) else None
            if not recordings or recordings.group(1) == recordings.group(2):
                bad.append(f"{self.SCRIPT}: `{name}` в RACING_BY_RECORDING без доказательства из двух записей — надо назвать день и оба номера "
                           f"записей одной программы, как у `ready`")
        if "UNPROMISED" not in lists or not self.includes_recordings(lists["UNPROMISED"].value):
            bad.append(f"{self.SCRIPT}: RACING_BY_RECORDING не вошло в UNPROMISED — поле не сравнивают, но пишут в запись: пересъёмка сохраняет "
                       f"гонку, и следующий прогон краснеет за то, что её проиграл")
        if "NEWER" in lists:
            try:
                newer = set(ast.literal_eval(lists["NEWER"].value))
            except ValueError:
                newer = set()
            for name in sorted(set(names) & newer):
                bad.append(f"{self.SCRIPT}: `{name}` прощён дважды — RACING_BY_RECORDING и NEWER отводят глаза одному месту, и пересъёмка "
                           f"вберёт в обещание всё, что там сказал запуск")
        return bad

    @classmethod
    def includes_recordings(cls, expression):
        """The documented exceptions must be added to the union of omitted fields."""
        if isinstance(expression, ast.BinOp) and isinstance(expression.op, ast.BitOr):
            return cls.includes_recordings(expression.left) or cls.includes_recordings(expression.right)
        return ast.unparse(expression) == "set(RACING_BY_RECORDING)"

    def problems(self):
        jobs = self.jobs()
        if jobs is None:
            return [f"{self.CI} нет — пересъёмку эталона нечем закрепить"]
        bad = self.racing()
        compare = jobs.get(self.COMPARE)
        if compare is None:
            bad.append(f"{self.COMPARE}: задания нет — эталон не с чем сверять, и пересъёмке нечего наследовать")
        else:
            if "--write" in compare:
                bad.append(f"{self.COMPARE}: сравнение само пишет эталон (--write) — каждый конвейер перезаписывает обещание, "
                           f"и расхождение никогда не краснеет")
            if 'CARAVAN_RUST_REQUIRED: "1"' not in compare:
                bad.append(f"{self.COMPARE}: нет CARAVAN_RUST_REQUIRED: \"1\" — запуск без бинарника скаута скажет "
                           f"«nothing compared» и выйдет зелёным; пересъёмка напечатает старый файл как будто свежий")
            if "CARAVAN_RUST_SCOUT_BIN:" not in compare:
                bad.append(f"{self.COMPARE}: нет CARAVAN_RUST_SCOUT_BIN — скаут для сравнения и записи не назван")
        block = jobs.get(self.RERECORD)
        if block is None:
            bad.append(f"{self.RERECORD}: задания пересъёмки нет — эталон снова придётся править руками (задача #191)")
            return bad
        for key, word, why in (
            ("extends", self.COMPARE, "образ, бинарник скаута и needs живут в одном месте с сравнением; иначе запись снимается "
                                      "с другой программы, чем та, что читает эталон"),
            ("when", "manual", "пересъёмка — событие по решению, а не фон каждого конвейера: автоматическая запись подменяет "
                               "обещание тем, что сказал этот запуск"),
            ("allow_failure", "true", "manual без allow_failure держит конвейер в ожидании руки на событии, а не на воротах"),
        ):
            if not re.search(rf"^  {key}:[ \t]*{re.escape(word)}[ \t]*$", block, re.M):
                bad.append(f"{self.RERECORD}: нет `{key}: {word}` — {why}")
        if f"{self.SCRIPT} --write" not in block:
            bad.append(f"{self.RERECORD}: сценарий не пишет эталон ({self.SCRIPT} --write) — задание пересъёмки ничего не переснимает")
        if "===BEGIN scout.jsonl base64===" not in block or "===END===" not in block or f"base64 -w 76 {self.FROZEN}" not in block:
            bad.append(f"{self.RERECORD}: записанный файл не печатается base64 между маркерами — запись не забрать из журнала целиком")
        if not re.search(r"^  artifacts:", block, re.M) or self.FROZEN not in block:
            bad.append(f"{self.RERECORD}: нет артефакта {self.FROZEN} — запасного пути забрать запись нет")
        return bad


def main():
    bad = ScoutRerecord().problems()
    if bad:
        print("scout rerecord: FAILED", file=sys.stderr)
        for line in bad:
            print(f"  - {line}", file=sys.stderr)
        return 1
    print("scout rerecord OK: эталон скаута переснимается только manual-заданием rust-scout-rerecord "
          "(то же сравнение, тот же образ и бинарник; файл отдаётся base64 в журнал и артефактом)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
