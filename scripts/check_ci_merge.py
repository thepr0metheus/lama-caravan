#!/usr/bin/env python3
"""The six required jobs must run in full on every MR (#691).

This checks the repository's narrow YAML dialect, not arbitrary GitLab configurations.
The MR itself controls this file and the YAML. Before merging, independently check the
actual jobs and the CI diff against protected main (docs/rust-code.md).
Negative self-test: scripts/test_guards_fail.py.
"""
import argparse
import hashlib
import json
import sys
import tomllib
from pathlib import Path

from _ci_file import CiFile


class MergeChecks:
    """Fail closed on extra rules, overrides or jobs, including keys CiFile would skip."""

    RULE = 'if: $CI_PIPELINE_SOURCE == "merge_request_event"'
    CONFORMANCE = "image needs variables script"
    KEYS = {
        "workflow": "rules",
        "default": "tags interruptible timeout before_script",
        "mr-report": "image needs dependencies variables rules script",
        "checks": "image tags before_script script",
        "rust": "image tags variables cache script artifacts",
        "rust-conformance": CONFORMANCE,
        "rust-admin-conformance": CONFORMANCE,
        "rust-scout-conformance": CONFORMANCE,
        "rust-scout-rerecord": "extends when allow_failure script artifacts",
    }
    #: The place on the runner's machine each job asks for (#759), as the file writes it. Every job but the heavy two takes the small one of
    #: `default`. A place has its own share of the memory: a job in the wrong one is killed over it, or holds up the jobs that need it.
    TAGS = {"default": "[docker-light]", "checks": "[docker-checks]", "rust": "[docker]"}
    # Keep short steps readable. For multiline shell, pin the whole step as JobOutline reads it:
    # searching for commands also accepts an early exit, a comment or a swallowed failure.
    STEPS = {
        "mr-report": ["6e469b9c8020f514822b507d75b2aa26749fb5928a53936d07f16c7eeddeaac3"],
        "checks": [
            "python3 -m py_compile $(git ls-files '*.py')",
            "python3 scripts/testability_names.py --check",
            "61a3f5c66876243cc75b184fe52fd0707a3f572e3cf5f9ec304d498d8625200f",
            "python3 scripts/ci_checks.py",
        ],
        "rust": [
            "python3 scripts/ci_rust_cache.py prepare",
            "cd rust",
            "cargo fmt --all -- --check",
            "python3 ../scripts/test_ci_clippy.py Compiler",
            "python3 ../scripts/ci_clippy.py",
            "MALLOC_ARENA_MAX=8 CARGO_PROFILE_TEST_DEBUG=line-tables-only cargo test --locked --workspace --no-run --test '*' --features admin/half_one --config profile.test.package.admin.codegen-units=64 --config profile.test.package.admin.debug=false",
            "MALLOC_ARENA_MAX=8 CARGO_PROFILE_TEST_DEBUG=line-tables-only cargo test --locked --workspace --features admin/half_one --config profile.test.package.admin.codegen-units=64 --config profile.test.package.admin.debug=false",
            "MALLOC_ARENA_MAX=8 CARGO_PROFILE_TEST_DEBUG=line-tables-only cargo test --locked -p admin --lib --features half_two --config profile.test.package.admin.codegen-units=64 --config profile.test.package.admin.debug=false",
            "71a335d1e2d46afafd54ac522baa6fd813fb7ac9d2e4d99a0b2e680d50fb951c",
            "cargo fetch --locked",
            "python3 ../scripts/third_party_notices.py --check",
            "python3 ../scripts/ci_rust_cache.py record",
        ],
        "rust-conformance": ["python3 scripts/test_rust_conformance.py --slow", "python3 scripts/test_rust_next_row.py"],
        "rust-admin-conformance": [
            "python3 scripts/test_rust_admin_conformance.py",
            "python3 scripts/test_rust_engine_catalog.py",
            "python3 scripts/test_rust_param_agent.py",
            "python3 scripts/test_rust_alone.py",
            "python3 scripts/test_rust_whole.py --beside 3",
            "python3 scripts/check_boot_smoke.py",
            "python3 scripts/test_guards_fail.py --only check_boot_smoke",
            "python3 scripts/test_stand_whole.py",
        ],
        "rust-scout-conformance": ["python3 scripts/test_rust_scout_conformance.py"],
    }

    # A step that is a program of its own: pinned whole too, for its one line of YAML says nothing of what it runs (#759).
    PROGRAMS = {
        "scripts/ci_checks.py": "0769110dfa4faba685c54c40759428ff8e496c97c87b331d4c44c2334b7c0ef6",
        "scripts/ci_clippy.py": "679ecfdefa0d0d54d63f6de505de44ffb4963d541d67b13200549b7c4d863f58",
    }

    #: The name of the cache of `rust`: a build that keeps other files starts a new one.
    CACHE = "rust-scout-apart-64-parts-two-halves-light-release-bare-controller"

    def __init__(self, root):
        self.root = root
        self.ci = CiFile(root)

    def problems(self):
        for path, pinned in self.PROGRAMS.items():
            digest = hashlib.sha256((self.root / path).read_bytes()).hexdigest()
            if digest != pinned:
                yield f"{path}: изменена программа обязательных проверок, проверьте diff и сценарии отказа ({digest})"
        lines = (self.root / CiFile.PATH).read_text().splitlines()
        heads = [line.rstrip() for line in lines if line and not line.startswith((" ", "#"))]
        if sorted(heads) != sorted(name + ":" for name in self.KEYS):
            yield f"неверный состав блоков {heads}, нужны {list(self.KEYS)}"
            return
        for name, keys in self.KEYS.items():
            block = self.ci.jobs[name].text
            fields = [line.strip().split(":")[0] for line in block.splitlines()
                      if line.strip() and not line.lstrip().startswith("#") and not line.startswith("    ")]
            if sorted(fields) != sorted(keys.split()):
                yield f"{name}: ключи {fields}, нужны {keys}"
            outline = self.ci.outline(name)
            asks = outline.scalars.get(("tags",))
            if asks != self.TAGS.get(name):
                yield (f"{name}: место раннера — {asks or 'не названо'}, нужно {self.TAGS.get(name, 'место по умолчанию, без своих tags')} "
                       "(таблица мест — docs/rust-code.md)")
            if "rules" in keys and outline.items.get(("rules",)) != [self.RULE]:
                yield f"{name}: единственное правило запуска — {self.RULE}"
            if name in self.STEPS:
                steps = [hashlib.sha256(step.encode()).hexdigest() if "\n" in step else step
                         for step in outline.items.get(("script",), [])]
                if steps != self.STEPS[name]:
                    yield f"{name}: изменены обязательные команды, проверьте diff и сценарии отказа. Получено {steps}"
            if name.endswith("-conformance"):
                if not self.ci.jobs[name].needs_rust or outline.scalars.get(("variables", "CARAVAN_RUST_REQUIRED")) != '"1"':
                    yield f"{name}: нужны программы rust и CARAVAN_RUST_REQUIRED"
        report = self.ci.outline("mr-report")
        if report.scalars.get(("dependencies",)) != "[]":
            yield "mr-report: keep dependencies: [] so the report downloads no build artifacts"
        if sorted(report.items.get(("needs",), [])) != sorted(set(self.STEPS) - {"mr-report"}):
            yield "mr-report: стартует последним из шести, иначе он ищет доклад раньше, чем доклад написан (#654): в needs — остальные пять"
        yield from self.cargo_problems()
        yield from self.doc_problems()

    #: What a person reads of the job `rust`, and the number of its commands of tests in words.
    DOC = "docs/rust-code.md"
    COUNT = {1: "one", 2: "two", 3: "three", 4: "four"}

    def doc_problems(self):
        """The document names the cache and counts the commands. The commands became three and the text went on about one (#759)."""
        text = (self.root / self.DOC).read_text(encoding="utf-8")
        tests = sum("cargo test " in step for step in self.STEPS["rust"])
        for said in (f"The job's {self.COUNT[tests]} `cargo test` commands", f"Cache keys use `{self.CACHE}`"):
            if said not in text:
                yield f"{self.DOC}: документ отстал от задания rust, в нём нет слов «{said}»"

    #: The release builds of `rust` go without the last optimisation (#759): they are for the checks alone. The delivery builds by rust/Cargo.toml,
    #: whose profile is pinned below as it was.
    LIGHT = {"CARGO_PROFILE_RELEASE_LTO": '"off"', "CARGO_PROFILE_RELEASE_CODEGEN_UNITS": '"16"'}

    def cargo_problems(self):
        rust = self.ci.outline("rust")
        if rust.scalars.get(("cache", "key", "prefix")) != self.CACHE:
            yield f"rust: настройкам сборки тестов и отдельной папке сборки скаута нужен свой ключ кэша {self.CACHE}"
        # Read the raw keys too: quoted names, aliases and duplicate keys can hide a Cargo override.
        block = self.ci.jobs["rust"].text
        variables = []
        inside = False
        for line in block.splitlines():
            if not line.strip() or line.lstrip().startswith("#"):
                continue
            if not line.startswith("    "):
                inside = line.strip() == "variables:"
            elif inside:
                variables.append(line.strip().split(":")[0])
        expected = ["CARGO_HOME", "CARGO_INCREMENTAL", "CARGO_TERM_COLOR", "CACHE_COMPRESSION_FORMAT", "CACHE_COMPRESSION_LEVEL", *self.LIGHT]
        if sorted(variables) != sorted(expected) or rust.scalars.get(("variables", "CARGO_INCREMENTAL")) != '"0"':
            yield f"rust: изменены переменные задания {variables}, нужны {expected} и CARGO_INCREMENTAL=0"
        light = {name: rust.scalars.get(("variables", name)) for name in self.LIGHT}
        if light != self.LIGHT:
            yield f"rust: лёгкая сборка программ — {light}, нужно {self.LIGHT}"
        if self.ci.outline("checks").items.get(("before_script",)) != ["*memory-peak", "python3 --version", "node --version"]:
            yield "checks: изменены команды перед проверками"
        default = self.ci.outline("default").items.get(("before_script",), [])
        digest = hashlib.sha256(default[0].encode()).hexdigest() if len(default) == 1 else None
        if digest != "693ec75af5895c7415a4cdde67ba8c30c5f0be665754b49fce50ddc23d347ef9":
            yield f"default: перед запуском допустим только сбор пика памяти, проверьте изменения ({digest})"
        manifest = tomllib.loads((self.root / "rust/Cargo.toml").read_text())
        if manifest.get("profile") != {"release": {"codegen-units": 1, "lto": "fat", "opt-level": 3,
                                                   "panic": "unwind", "strip": "symbols"}}:
            yield "rust/Cargo.toml: нужны штатные профили dev и test и прежний release с fat LTO"
        for folder in (self.root, self.root / "rust"):
            for file in ("config", "config.toml"):
                path = folder / ".cargo" / file
                if path.exists():
                    config = tomllib.loads(path.read_text())
                    target = config.get("target", {})
                    if set(config) != {"target"} or set(target) != {"cfg(all())"} or set(target["cfg(all())"]) != {"runner"}:
                        yield f"{path}: кроме запуска тестов конфигурация Cargo меняет сборку"


class PipelineJobs:
    """The GitLab jobs API, checked from protected main. Never import code from the MR to decide its result."""

    def __init__(self, project, mr, sha, pipeline):
        self.expected = {"project_id": project, "ref": f"refs/merge-requests/{mr}/head", "sha": sha, "id": pipeline,
                         "status": "success", "source": "merge_request_event"}

    def problems(self, jobs):
        required = [job for job in jobs if job.get("name") != "rust-scout-rerecord"]
        if sorted(job.get("name", "") for job in required) != sorted(MergeChecks.STEPS):
            yield f"нужны все задания по одному разу: {sorted(MergeChecks.STEPS)}"
        for job in required:
            if job.get("status") != "success" or job.get("allow_failure") is not False:
                yield f"{job.get('name')}: нет обязательного успешного результата"
            if any(job.get("pipeline", {}).get(key) != value for key, value in self.expected.items()):
                yield f"{job.get('name')}: нужен успешный пайплайн {self.expected}"


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--jobs", nargs=4, metavar=("PROJECT_ID", "MR_IID", "SHA", "PIPELINE_ID"),
                        help="check the GitLab pipeline jobs JSON from stdin instead of local files")
    args = parser.parse_args()
    if args.jobs:
        project, mr, sha, pipeline = args.jobs
        errors = list(PipelineJobs(int(project), int(mr), sha, int(pipeline)).problems(json.load(sys.stdin)))
        summary = f"все шесть заданий прошли в пайплайне {pipeline} для {sha}"
    else:
        errors = list(MergeChecks(Path(__file__).resolve().parent.parent).problems())
        summary = "только MR, все шесть проверок обязательны, полный cargo test двумя половинами с его четырьмя настройками, clippy теми же половинами"
    if errors:
        print("ci merge: FAILED", *errors, sep="\n  - ", file=sys.stderr)
        sys.exit(1)
    print(f"ci merge OK: {summary}")
