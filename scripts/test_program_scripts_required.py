#!/usr/bin/env python3
"""Each script that needs the Rust programs refuses without them when told they are required (issue #370).

The scripts scripts/check_ci_program_scripts.py finds pass without a program on a machine with no Rust, and CI runs them only in the jobs
that set CARAVAN_RUST_REQUIRED="1". That variable is the whole difference between a run and a quiet pass: with it, a missing program is
a refusal, and its line must not read as a skip — «boot smoke: SKIPPED» beside a non-zero exit read as a pass in a log. Every program
named points at a path with no file, so nothing is started and nothing found elsewhere stands in.

Cases, for every program script:
- required, no program: the exit is not 0, and the last line does not say it skipped;
- not required, no program: the exit is 0 — a machine with no Rust still runs the checks (the negative of the first case).

Run: python3 scripts/test_program_scripts_required.py
"""
import os
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(Path(__file__).resolve().parent))
from check_ci_program_scripts import ProgramScripts  # noqa: E402


class Run:
    """One program script, started with no program anywhere it could find one."""

    PROGRAMS = ("CARAVAN_RUST_ADMIN_BIN", "CARAVAN_RUST_PROXY_BIN", "CARAVAN_RUST_SCOUT_BIN")

    def __init__(self, script, required, nowhere):
        env = {key: value for key, value in os.environ.items() if key != "CARAVAN_RUST_REQUIRED"}
        env.update({name: str(nowhere / name.lower()) for name in self.PROGRAMS})
        env["PYTHONDONTWRITEBYTECODE"] = "1"
        if required:
            env["CARAVAN_RUST_REQUIRED"] = "1"
        proc = subprocess.run([sys.executable, script], cwd=ROOT, env=env, capture_output=True, text=True, timeout=120)
        self.code = proc.returncode
        lines = (proc.stdout + proc.stderr).strip().splitlines()
        self.last = lines[-1] if lines else ""


def main():
    scripts = ProgramScripts().paths
    failed = []
    with tempfile.TemporaryDirectory(prefix="caravan-no-programs-") as tmp:
        nowhere = Path(tmp) / "nowhere"
        for script in scripts:
            required = Run(script, True, nowhere)
            if required.code == 0:
                failed.append(f"{script}: CARAVAN_RUST_REQUIRED=1 и программы нет, а выход 0 — «{required.last}»")
            elif "skipped" in required.last.lower():
                failed.append(f"{script}: отказ (код {required.code}) говорит «пропущено» — «{required.last}»")
            free = Run(script, False, nowhere)
            if free.code != 0:
                failed.append(f"{script}: без CARAVAN_RUST_REQUIRED и без программы выход {free.code} — машина без Rust не пройдёт "
                              f"проверки: «{free.last}»")
    if not scripts:
        failed.append("scripts/check_ci_program_scripts.py не нашёл ни одного скрипта программ — проверять нечего")
    if failed:
        print("program scripts required: FAILED", file=sys.stderr)
        for line in failed:
            print(f"  - {line}", file=sys.stderr)
        return 1
    print(f"program scripts required OK: {len(scripts)} скриптов краснеют без программы при CARAVAN_RUST_REQUIRED=1 и проходят без неё")
    return 0


if __name__ == "__main__":
    sys.exit(main())
