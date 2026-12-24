#!/usr/bin/env python3
"""Guard: a script that needs the Rust programs runs where they are, and nowhere passes for a run without them (issue #370).

Some scripts start the caravan's own programs — the controller, the proxy, the scout — and compare what they answer. With no program
built they say so and pass, so that a machine with no Rust can still run them; CARAVAN_RUST_REQUIRED=1 turns that skip into a refusal.
The `checks` job of .gitlab-ci.yml runs every scripts/check_*.py and test_*.py by a glob, on an image with no Rust and no program: until
#370 nine of these scripts printed «ok» there and had checked nothing — «boot smoke: SKIPPED — нет caravan-admin» among them, a line that
looked like a check of the controller's start in every green pipeline. They run for real in the jobs that need the `rust` job and have
its programs, with CARAVAN_RUST_REQUIRED="1".

The scripts are not listed by hand: a program script is one whose code reads CARAVAN_RUST_REQUIRED (`os.environ.get(...)` or
`os.environ[...]`, read as code: the name in a string or a comment is not a read), for that is what lets it pass without a program.
One rule, read by this guard and by the program of the `checks` job, scripts/ci_checks.py, which asks it for the scripts it leaves out,
and says in one line, with no «ok», where they run.

Fails on:
- no program script at all — the guard would watch nothing;
- a program script no job runs that needs `rust` and sets CARAVAN_RUST_REQUIRED: "1" (a job that `extends` another takes its needs
  and variables) — it would run nowhere for real;
- a job that names a program script and lacks either — it would pass there with nothing checked;
- the `checks` job not run by scripts/ci_checks.py, or that program not leaving them out by this guard's list, or not saying where they run;
- a guard among them (a check_*.py) whose breakages no such job runs (`test_guards_fail.py --only <guard>`): the self-test in
  `checks` names it as run elsewhere, and that place must be there.
Negative self-test: scripts/test_guards_fail.py.

Run: python3 scripts/check_ci_program_scripts.py [--list] [--root TREE]
"""
import argparse
import ast
import sys
import warnings
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent

sys.path.insert(0, str(Path(__file__).resolve().parent))
from _ci_file import CiFile  # noqa: E402


class ProgramScripts:
    """The scripts of the `checks` glob that pass without the Rust programs unless told they are required."""

    GLOBS = ("check_*.py", "test_*.py")
    VARIABLE = "CARAVAN_RUST_REQUIRED"

    def __init__(self, root=ROOT):
        scripts = sorted({path for glob in self.GLOBS for path in (root / "scripts").glob(glob)})
        self.paths = [path.relative_to(root).as_posix() for path in scripts if self.reads(path.read_text(encoding="utf-8"))]

    @classmethod
    def reads(cls, text):
        """Whether the code of `text` reads the variable — `os.environ.get(...)` or `os.environ[...]`; the same words in a string or
        a comment (a guard's breakage, a docstring) read nothing."""
        with warnings.catch_warnings():
            # Another script's own escapes are its business: the warning would only clutter this guard's line.
            warnings.simplefilter("ignore", SyntaxWarning)
            tree = ast.parse(text)
        for node in ast.walk(tree):
            if isinstance(node, ast.Call) and isinstance(node.func, ast.Attribute) and node.func.attr == "get":
                owner, said = node.func.value, node.args[0] if node.args else None
            elif isinstance(node, ast.Subscript):
                owner, said = node.value, node.slice
            else:
                continue
            if (isinstance(owner, ast.Attribute) and owner.attr == "environ" and isinstance(said, ast.Constant)
                    and said.value == cls.VARIABLE):
                return True
        return False


class ProgramScriptsGuard:
    """Every item of the module's docstring."""

    #: The program of the `checks` job, and how it asks for the list and leaves the scripts out.
    RUNS = "scripts/ci_checks.py"
    ASKS = 'HERE / self.ASKS, "--list"'
    LEAVES = "script not in self.elsewhere]"
    SAYS = "not here: {len(self.elsewhere)} scripts"

    def __init__(self, root=ROOT):
        self.scripts = ProgramScripts(root)
        self.ci = CiFile(root)
        self.runs = (root / self.RUNS).read_text(encoding="utf-8")

    def problems(self):
        if not self.scripts.paths:
            return ["scripts/: ни одного скрипта, который читает CARAVAN_RUST_REQUIRED — гварду нечего сторожить"]
        out = []
        real = [job for job in self.ci.jobs.values() if self.ci.holds(job, "needs_rust") and self.ci.holds(job, "required")]
        for script in self.scripts.paths:
            if not any(script in job.runs for job in real):
                out.append(f"{script}: ни одно задание с needs: [rust] и CARAVAN_RUST_REQUIRED: \"1\" его не запускает — без программы он "
                           "проходит, ничего не проверив, а с программой не запускается нигде")
        for script in self.scripts.paths:
            guard = Path(script).stem
            if guard.startswith("check_") and not any(guard in job.breaks for job in real):
                out.append(f"{script}: гвард программ, а его поломки не гоняет ни одно задание с программами (test_guards_fail.py "
                           f"--only {guard}) — в checks самотест их не запускает, и никто не видел, как он краснеет")
        for job in self.ci.jobs.values():
            for script in job.runs:
                if script in self.scripts.paths and job not in real:
                    out.append(f"{CiFile.PATH}: задание {job.name} запускает {script} без needs: [rust] или без CARAVAN_RUST_REQUIRED: "
                               "\"1\" — там он пройдёт без программы")
        checks = self.ci.jobs.get("checks")
        if checks is None or self.RUNS not in checks.runs:
            out.append(f"{CiFile.PATH}: задание checks не запускает {self.RUNS} — гвард не видит, где скрипты программ могли бы пройти пустыми")
        for piece, what in ((self.ASKS, "не спрашивает у гварда список скриптов программ"),
                            (self.LEAVES, "не пропускает скрипты из этого списка"),
                            (self.SAYS, "не говорит одной строкой, где они идут")):
            if piece not in self.runs:
                out.append(f"{self.RUNS}: программа задания checks {what} («{piece}») — их «ok» снова будет значить «ничего не проверено»")
        return out


def main():
    parser = argparse.ArgumentParser(description="Scripts that need the Rust programs, and where CI runs them (#370).")
    parser.add_argument("--list", action="store_true", help="print the program scripts, space-separated, for a loop over the rest")
    parser.add_argument("--root", type=Path, default=ROOT, help="the tree that is read (scripts/ci_checks.py)")
    args = parser.parse_args()
    if args.list:
        print(" ".join(ProgramScripts(args.root).paths))
        return 0
    guard = ProgramScriptsGuard(args.root)
    problems = guard.problems()
    if problems:
        print("ci program scripts: FAILED", file=sys.stderr)
        for problem in problems:
            print(f"  - {problem}", file=sys.stderr)
        return 1
    print(f"ci program scripts OK: {len(guard.scripts.paths)} скриптов программ идут в заданиях rust-* с CARAVAN_RUST_REQUIRED, "
          "checks их не запускает")
    return 0


if __name__ == "__main__":
    sys.exit(main())
