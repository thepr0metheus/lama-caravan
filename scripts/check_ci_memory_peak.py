#!/usr/bin/env python3
"""Guard: every CI job ends its script by saying the most memory its container held (issue #531).

How many jobs the runner takes at once, and how much memory each one gets, is decided by these lines: on 2026-12-06 the owner chose
three jobs at a time with 4 GB each, and the runner is set that way. A peak equal to the container's ceiling says nothing of its own:
it says the job REACHED the ceiling (`/sys/fs/cgroup/memory.max`), so the line says that in words and keeps the number back — on
2026-12-07 the `rust` job of pipeline 2568 printed 4294967296 байт, the 4 GB ceiling, and it read as what the job needs (#550).
The line is a trap on EXIT of the shell the job's before_script and
script run in: `default: before_script` of .gitlab-ci.yml defines `memory_peak`, which prints the cgroup's `memory.peak` or
«нет данных» without the file, and sets the trap first thing, so it fires when the script ends, passed or failed, and leaves the
job's exit code as it was (scripts/test_ci_memory_peak.py runs it so).

after_script cannot say the peak: the Docker executor starts the job's container again for it, and a container started again counts
its peak from nothing. On 2026-12-06 an after_script that read memory.peak said 5 MiB after a five-minute Rust build.

Fails on:
- `default: before_script` whose first step is not `&memory-peak`, does not read /sys/fs/cgroup/memory.peak, does not say
  «нет данных» without it, or sets no `trap memory_peak EXIT`;
- a job with a before_script of its own whose first step is not `*memory-peak`: GitLab takes it in place of the default one;
- a job that takes no before_script of the default (`inherit: default: false`, a list without it, the same as a flow mapping) and
  has none of its own, or says what it takes in a form this guard does not read (an alias, a merge key);
- a trap on EXIT in a job's own steps that does not call memory_peak: a shell keeps one trap a signal, the last one set;
- the step that reads no `/sys/fs/cgroup/memory.max`, or says no «дошёл до потолка контейнера»: the runner's ceiling printed as what
  the job needs, the number the runner's slot size is then chosen by (scripts/test_ci_memory_peak.py runs both cases);
- an after_script that reads memory.peak: it prints the peak of its own few commands, a small number that reads like a real one.
Negative self-test: scripts/test_guards_fail.py.

Run: python3 scripts/check_ci_memory_peak.py
"""
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent

sys.path.insert(0, str(Path(__file__).resolve().parent))
from _ci_file import CiFile  # noqa: E402


class MemoryPeakLine:
    """The step `default: before_script` begins with, as the guard and scripts/test_ci_memory_peak.py read it."""

    ANCHOR = "&memory-peak"
    ALIAS = "*memory-peak"
    PEAK = "/sys/fs/cgroup/memory.peak"
    #: A read of the file, not a mention of it: `cat` or a redirection.
    READ = re.compile(r"(?:\bcat\s+|<\s*)" + re.escape(PEAK))
    #: What the container may hold at most: a peak of this size says the job reached it, never what the job needs (#550).
    CEILING = "/sys/fs/cgroup/memory.max"
    READ_CEILING = re.compile(r"(?:\bcat\s+|<\s*)" + re.escape(CEILING))
    #: The words of the step that says a peak of the ceiling's size: its own number is not there.
    CEILING_WORDS = "дошёл до потолка контейнера"
    NO_DATA = "нет данных"
    TRAP = re.compile(r"(?m)^\s*trap\s+memory_peak\s+EXIT\s*$")

    def __init__(self, ci):
        default = ci.outline("default") if "default" in ci.jobs else None
        steps = default.items.get(("before_script",), []) if default is not None else []
        #: The first step of the default before_script as written, the anchor's line first; None when there is none.
        self.step = steps[0] if steps else None

    def shell(self):
        """The step's commands without the anchor's line: what the job's shell runs."""
        if self.step is None:
            return None
        first, _, rest = self.step.partition("\n")
        return rest if first.startswith(self.ANCHOR) else self.step

    def problems(self):
        where = f"{CiFile.PATH}: первый шаг default: before_script"
        if self.step is None:
            return [f"{CiFile.PATH}: в default: нет before_script — задания кончаются, не сказав пика своей памяти, и размер слота "
                    "раннера выбирают вслепую"]
        out = []
        if not self.step.startswith(self.ANCHOR):
            out.append(f"{where} без якоря {self.ANCHOR} — задание со своим before_script не может начать его с того же шага")
        if not self.READ.search(self.step):
            out.append(f"{where} не читает {self.PEAK} — строка пика скажет не то число")
        if self.NO_DATA not in self.step:
            out.append(f"{where} не говорит «{self.NO_DATA}», когда {self.PEAK} нет — пустая строка выглядит как пик, который просто "
                       "не напечатали")
        if not self.TRAP.search(self.step):
            out.append(f"{where} не ставит trap memory_peak EXIT — функция есть, а пика в конце задания нет")
        if not self.READ_CEILING.search(self.step):
            out.append(f"{where} не читает {self.CEILING} — пик на потолке контейнера печатается числом, и по нему выбирают размер "
                       "слота раннера")
        if self.CEILING_WORDS not in self.step:
            out.append(f"{where} не говорит «{self.CEILING_WORDS}» — число потолка контейнера читается как сколько нужно заданию")
        return out


class MemoryPeakGuard:
    """Every item of the module's docstring."""

    #: The top-level blocks of .gitlab-ci.yml that are not jobs.
    NOT_JOBS = {"default", "variables", "workflow", "stages", "include"}
    #: A trap set on EXIT (or 0) in a step: `trap '…' EXIT`, `trap "…" 0`, `trap name EXIT`.
    EXIT_TRAP = re.compile(r"\btrap\s+('[^']*'|\"[^\"]*\"|\S+)\s+(?:EXIT|0)\b")

    def __init__(self, root=ROOT):
        ci = CiFile(root)
        self.line = MemoryPeakLine(ci)
        self.outlines = {name: ci.outline(name) for name in ci.jobs if name not in self.NOT_JOBS}
        self.default_after = ci.outline("default").items.get(("after_script",)) if "default" in ci.jobs else None

    def problems(self):
        out = list(self.line.problems())
        if self.default_after and any(MemoryPeakLine.READ.search(step) for step in self.default_after):
            out.append(self.after_script_problem("default:"))
        for name, outline in self.outlines.items():
            out.extend(self.job_problems(name, outline))
        return out

    def job_problems(self, name, outline):
        where = f"{CiFile.PATH}: задание {name}"
        out = []
        own = outline.items.get(("before_script",))
        if own is not None and own[0] != MemoryPeakLine.ALIAS:
            out.append(f"{where}: свой before_script начинается не с {MemoryPeakLine.ALIAS} — он заменяет общий, и задание кончается, "
                       "не сказав пика памяти")
        inherited = self.inherited(outline)
        if own is None and inherited is not None and not self.keeps_before_script(inherited):
            out.append(f"{where}: не наследует before_script из default (inherit: default: {inherited}), и своего нет — оно кончается, "
                       "не сказав пика памяти")
        for step in (own or []) + outline.items.get(("script",), []):
            for found in self.EXIT_TRAP.finditer(step):
                if "memory_peak" not in found.group(1):
                    out.append(f"{where}: trap {found.group(1)} EXIT без memory_peak — он заменяет ловушку пика, и задание кончается, "
                               "не сказав пика памяти")
        after = outline.items.get(("after_script",)) or ([outline.scalars[("after_script",)]] if ("after_script",) in outline.scalars else [])
        if any(MemoryPeakLine.READ.search(step) for step in after):
            out.append(self.after_script_problem(f"задании {name}"))
        return out

    @staticmethod
    def after_script_problem(where):
        return (f"{CiFile.PATH}: after_script в {where} читает {MemoryPeakLine.PEAK} — контейнер для after_script запущен заново, и "
                "это пик его собственных команд, а не задания: малое число, которое выглядит настоящим")

    #: `default: …` inside a flow mapping, `inherit: {default: false, variables: [A]}`: its value, a flow list or a word.
    FLOW_DEFAULT = re.compile(r"[{,]\s*default\s*:\s*(\[[^\]]*\]|[^,}\s]+)")

    @classmethod
    def inherited(cls, outline):
        """What the job says of `inherit: default` — the items of a list, or the text of a value — or None when it says nothing.
        A form this guard does not read is said as itself, and keeps_before_script reads it as a refusal."""
        if ("inherit", "default") in outline.items:
            return outline.items[("inherit", "default")]
        if ("inherit", "default") in outline.scalars:
            return outline.scalars[("inherit", "default")]
        said = outline.scalars.get(("inherit",)) or outline.scalars.get(("inherit", "<<"))
        if said is None:
            return None
        if said.startswith("{"):
            found = cls.FLOW_DEFAULT.search(said)
            return found.group(1) if found else None
        return said

    @staticmethod
    def keeps_before_script(inherited):
        """Whether `inherit: default` — `true`, `false`, a flow list or the items of one — keeps before_script. Anything else (an
        alias, a merge key) keeps nothing this guard can see."""
        if isinstance(inherited, list):
            return "before_script" in inherited
        if inherited.startswith("["):
            return "before_script" in [word.strip() for word in inherited.strip("[]").split(",")]
        return inherited == "true"


def main():
    guard = MemoryPeakGuard()
    problems = guard.problems()
    if problems:
        print("ci memory peak: FAILED", file=sys.stderr)
        for problem in problems:
            print(f"  - {problem}", file=sys.stderr)
        return 1
    jobs = [name for name in guard.outlines if not name.startswith(".")]
    print(f"ci memory peak OK: {len(jobs)} заданий ставят trap memory_peak EXIT до первой своей команды; строка — "
          f"{MemoryPeakLine.PEAK}, её потолок {MemoryPeakLine.CEILING} словами или «{MemoryPeakLine.NO_DATA}»")
    return 0


if __name__ == "__main__":
    sys.exit(main())
