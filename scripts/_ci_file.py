""".gitlab-ci.yml as the guards read it: its top-level jobs, and a job's block by its keys.

The image of the `checks` job has no YAML library, so the guards read the file as text, the little of YAML its jobs are written in.
One reading for all of them: scripts/check_ci_program_scripts.py (#370), check_ci_rust_cache.py and check_ci_memory_peak.py (#531).
"""
import re
from pathlib import Path
from typing import NamedTuple

ROOT = Path(__file__).resolve().parent.parent


class Job(NamedTuple):
    """One job of .gitlab-ci.yml as its text says it: its name, whether it needs `rust`, whether it sets CARAVAN_RUST_REQUIRED: "1",
    the job it extends, and the scripts its lines run."""

    name: str
    needs_rust: bool
    required: bool
    extends: str
    runs: tuple
    breaks: tuple
    text: str


class CiFile:
    """.gitlab-ci.yml read as text: its top-level jobs, a job that extends another taking its needs and variables."""

    PATH = ".gitlab-ci.yml"
    TOP = re.compile(r"^([A-Za-z0-9_.-]+):[ \t]*$", re.M)
    RUNS = re.compile(r"^\s*-\s*python3\s+(scripts/[\w.-]+\.py)", re.M)
    #: The guards whose breakages a job runs by name.
    ONLY = re.compile(r"^\s*-\s*python3\s+scripts/test_guards_fail\.py\s+--only\s+([\w,]+)\s*$", re.M)

    def __init__(self, root=ROOT):
        text = (root / self.PATH).read_text(encoding="utf-8")
        found = list(self.TOP.finditer(text))
        self.jobs = {}
        for index, head in enumerate(found):
            block = text[head.end():found[index + 1].start() if index + 1 < len(found) else len(text)]
            extends = re.search(r"^\s+extends:\s*([A-Za-z0-9_.-]+)\s*$", block, re.M)
            self.jobs[head.group(1)] = Job(head.group(1), bool(re.search(r"^\s+needs:\s*\[\s*rust\s*\]", block, re.M)),
                                           'CARAVAN_RUST_REQUIRED: "1"' in block, extends.group(1) if extends else "",
                                           tuple(self.RUNS.findall(block)),
                                           tuple(name for said in self.ONLY.findall(block) for name in said.split(",")), block)

    def holds(self, job, what):
        """Whether `job`, or a job it extends, says `what` (needs_rust or required)."""
        seen = set()
        while job is not None and job.name not in seen:
            if getattr(job, what):
                return True
            seen.add(job.name)
            job = self.jobs.get(job.extends)
        return False

    def outline(self, name):
        """The block of the job `name` read by its keys: scripts/check_ci_rust_cache.py and check_ci_memory_peak.py read a job's
        cache, variables, steps and after_script so, from this one reading of the file."""
        return JobOutline(self.jobs[name].text)


class JobOutline:
    """One block of .gitlab-ci.yml read by its indentation: the items of every list (`- item`), every scalar (`key: value`) and
    every key that opens a block of its own, each under the path of keys above it — `("cache", "paths")`,
    `("variables", "CARGO_HOME")`.

    It reads the little of YAML the jobs are written in, and no more: a block scalar (`- |`) is one item of its lines, an item that
    goes on over deeper lines is one item of them, a comment is not read. A flow list (`[a, b]`), a flow mapping (`{a: b}`), an
    alias (`*name`) and a merge (`<<: *name`) stay the text they are written in, a scalar: a guard that needs a list or a block
    there names that form as one it cannot read, rather than read it as empty. The image has no YAML library, and a regular
    expression over the text cannot tell the `paths` of `cache` from those of `artifacts`.
    """

    #: A key and what follows it on its line; `<<` is YAML's merge key.
    KEY = re.compile(r"(<<|[A-Za-z0-9_.$-]+):(?:[ \t]+(.*))?")

    def __init__(self, text):
        self.items = {}
        self.scalars = {}
        #: The keys that open a block of their own: a mapping or a list below them.
        self.blocks = set()
        lines = text.splitlines()
        stack = []
        at = 0
        while at < len(lines):
            raw = lines[at]
            at += 1
            line = raw.strip()
            if not line or line.startswith("#"):
                continue
            indent = self.indent(raw)
            item = line == "-" or line.startswith("- ")
            # A list may stand at its key's own indent, so an item closes only the keys deeper than itself.
            while stack and (stack[-1][0] > indent or (stack[-1][0] == indent and not item)):
                stack.pop()
            path = tuple(key for _, key in stack)
            if item:
                value, at = self.value(line[1:].strip(), lines, at, indent)
                self.items.setdefault(path, []).append(value)
                continue
            found = self.KEY.fullmatch(line)
            if found is None:
                continue
            if found.group(2) is None or found.group(2).startswith("#"):
                stack.append((indent, found.group(1)))
                self.blocks.add(path + (found.group(1),))
            else:
                value, at = self.value(found.group(2).strip(), lines, at, indent)
                self.scalars[path + (found.group(1),)] = value

    @staticmethod
    def indent(raw):
        return len(raw) - len(raw.lstrip(" "))

    @classmethod
    def value(cls, first, lines, at, indent):
        """A value that starts as `first` on a line indented by `indent`, with the deeper lines from `at` on that are its own: the
        body of a block scalar, or the lines an item goes on over. (value, the index of the first line after it)."""
        if first.startswith(("|", ">")):
            body = []
        else:
            body = [re.sub(r"\s+#.*", "", first) if first[:1] not in "\"'" else first]
        while at < len(lines) and (not lines[at].strip() or cls.indent(lines[at]) > indent):
            if lines[at].strip():
                body.append(lines[at].strip())
            at += 1
        return "\n".join(body), at
