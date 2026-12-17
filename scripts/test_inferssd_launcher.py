#!/usr/bin/env python3
"""Value snapshot: the launcher of InferSSD's cells (engines/inferssd/run_inferssd.sh), and the install steps of its package it reads.

The scout installs InferSSD from its package (engines/inferssd/engine.toml) into the folder of its version, and a start names that
folder (CARAVAN_ENGINE_HOME). The launcher installs nothing: it runs that version, else the build it made itself before the package
(releases/<commit> of the engine's home of before), else refuses. Every tool around it is a stand-in here: the venv's `python` runs the
real inferssd_launch.py, and the venv's `inferssd` is a script that checks the typed launch as v0.1.1 checks it and writes down what it
was asked. The launcher sees NO other tool of the machine (the PATH is a folder of links to the plain utilities), so a tool installed
here cannot answer for a stand-in.

Pinned, each claim with the answer that would pass it wrongly:
  * a start that cannot serve says so before anything runs: no model, not a GGUF, a missing file, a part other than the first, a part
    of the model missing beside the first, a window or batches that are no counts, a port that is no number;
  * a start runs on the version its package installed: its .venv and its descriptor, engine-resources.json, as the package's steps make
    them — the version the start names wins over a build of before beside it;
  * a start that names no version runs the build its launcher made before the package, and only one it marked finished;
  * nothing is installed: where no build stands the start refuses, names the package, runs nothing and makes no folder; a version
    without its descriptor or its venv is refused by its place; ~/engines/inferssd holding a package's versions makes no home of before;
  * the owned launch receives a typed policy, cache and receipts on the cell's disk; the window, the batches and the pinned card reach
    it; retired environment aliases are refused by the engine stand-in, not accepted as a successful start;
  * the package's liburing step stops an install without the headers, in words that name what to install.

Run: python3 scripts/test_inferssd_launcher.py
"""
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
PACKAGE = ROOT / "engines" / "inferssd"
LAUNCHER = PACKAGE / "run_inferssd.sh"
#: The commit of tag v0.1.1: the build the launcher made at a cell's first start before the package, under releases/<commit>.
BEFORE = "d326616c257585fd8e9176de1fc36fcd823c09f7"
UTILITIES = ("basename", "dirname", "cat", "env")

_fail = []


def check(cond, msg):
    print(("  ok  " if cond else " FAIL ") + msg)
    if not cond:
        _fail.append(msg)


# The venv's python: the cell's wrapper is run for real, with the machine's memory read from a file of the test's.
VENV_PYTHON = r'''#!/bin/bash
echo "venv-python $0 $*" >> "$LOG"
if [[ "$1" == */inferssd_launch.py ]]; then
  exec "$REAL_PYTHON" "$STUB_LAUNCH" "$@"
fi
'''

# The venv's inferssd: the typed launch v0.1.1 runs, held to what it refuses; anything else is written down and refused.
INFERSSD = r'''#!@PYTHON@
import argparse, json, os, sys
from pathlib import Path
for name in ("LAUNCH_SCOPE", "LLAMA_SERVER_HOST", "PROMPT_CACHE_DIR", "VRAM_RESERVE_MIB"):
    if name in os.environ: raise SystemExit("retired environment variable " + name)
p=argparse.ArgumentParser()
sub=p.add_subparsers(dest="command", required=True)
launch=sub.add_parser("launch")
launch.add_argument("--execute", action="store_true", required=True)
for key in ("resources", "runtime-policy", "model", "port", "context", "batch", "ubatch", "prompt-cache", "output-dir"):
    launch.add_argument("--"+key, required=True)
launch.add_argument("--set", action="append", default=[])
# v0.1.1 launch/typed_command.py: what follows "--" is the server's own, handed to its llama-server after the typed options;
# launch/typed.py _resolve refuses there an option the typed launch owns (a few of its list here).
launch.add_argument("extra", nargs=argparse.REMAINDER)
a=p.parse_args()
extra=a.extra[1:] if a.extra[:1]==["--"] else a.extra
for word in extra:
    name=word.split("=",1)[0]
    name=name.replace("_","-") if name.startswith("--") else name
    if name in ("--model","--host","--port","--parallel","--ctx-size","--batch-size","--cache-disk") or name.startswith(("--ssd-","-m","-np","-c","-b")):
        raise SystemExit("model, listener and SSD settings use explicit typed launch options")
assert int(a.ubatch) <= int(a.batch) and int(a.ubatch) > 0
# v0.1.1 configuration/settings.py::parse cross-field contract. Omitting
# margin leaves the registry's 64 MiB, which cannot cover a 256 MiB reserve.
settings=dict(word.split("=",1) for word in a.set)
if int(settings.get("vram.margin_mib","64")) < int(settings.get("vram.reserve_mib","0")) + 64:
    raise SystemExit("VRAM margin must exceed reserve by 64 MiB")
policy=json.loads(Path(a.runtime_policy).read_text())
assert policy["platform"]=="linux" and policy["memory_budget_bytes"]>0
assert not Path(a.output_dir).exists()
with open(os.environ["LOG"], "a") as out:
    out.write("SERVER " + sys.argv[0] + " " + " ".join(sys.argv[1:]) + "\n")
    out.write("LAUNCH " + json.dumps({**vars(a), "extra":extra, "policy":policy, "cuda":os.environ.get("CUDA_VISIBLE_DEVICES")}) + "\n")
'''

LAUNCH = '''import os, runpy, sys
module = runpy.run_path(sys.argv.pop(1))
module["InferSSDLaunch"].main(memory_info=os.environ["MEMINFO"])
'''


class Package:
    """What the package's steps leave in the folder of its version, read off engine.toml: the venv its first step makes and the
    descriptor its engine-resources.py step writes. The launcher reads the same two places; a step that moved either is a start that
    finds nothing."""

    STEPS = tomllib.loads((PACKAGE / "engine.toml").read_text(encoding="utf-8"))["install"]

    @classmethod
    def venv(cls):
        made = re.fullmatch(r"python3 -m venv (\S+)", cls.STEPS[0]["run"])
        return made.group(1) if made else None

    @classmethod
    def descriptor(cls):
        said = [re.search(r"engine-resources\.py .*--output (\S+)", step["run"]) for step in cls.STEPS]
        found = [match.group(1) for match in said if match]
        return found[0] if len(found) == 1 else None

    @classmethod
    def step(cls, needle):
        return next(step["run"] for step in cls.STEPS if needle in step["run"])


class Sandbox:
    """A home folder with the stand-in tools, and a library of one split model on its fast disk."""

    def __init__(self):
        self.dir = Path(tempfile.mkdtemp(prefix="caravan-inferssd-")).resolve()
        self.home = self.dir / "home"
        self.bin = self.dir / "bin"
        self.bin.mkdir(parents=True)
        self.home.mkdir()
        # The scout lays the shared rule of an engine's home in $HOME; the launcher runs from its package's folder.
        shutil.copy(ROOT / "cells" / "engine_home.sh", self.home / "engine_home.sh")
        self.log = self.dir / "calls.log"
        self.log.write_text("")
        for name in UTILITIES:
            os.symlink(shutil.which(name), self.bin / name)
        self.stubs = {}
        for name, body in (("STUB_VENV_PYTHON", VENV_PYTHON), ("STUB_INFERSSD", INFERSSD.replace("@PYTHON@", sys.executable)),
                           ("STUB_LAUNCH", LAUNCH)):
            path = self.dir / name.lower()
            path.write_text(body)
            path.chmod(0o755)
            self.stubs[name] = str(path)
        self.library = self.dir / "fast" / "DeepSeek-V4.1-Flash-1017-GGUF" / "mrfakename" / "Q8_0"
        self.library.mkdir(parents=True)
        for part in range(1, 4):
            self.part(part).write_bytes(b"x")
        self.version = self.home / "engines" / "inferssd" / "v0.1.1"
        self.before = self.home / "inferssd" / "releases" / BEFORE
        self.meminfo = self.dir / "meminfo"
        self.meminfo.write_text("MemTotal: 16777216 kB\nMemAvailable: 10485760 kB\n")

    def part(self, index):
        return self.library / f"DeepSeek-V4.1-Flash-1017-Q8_0-{index:05d}-of-00003.gguf"

    def venv(self, folder):
        for name, stub in (("python", "STUB_VENV_PYTHON"), ("inferssd", "STUB_INFERSSD")):
            path = folder / "bin" / name
            path.parent.mkdir(parents=True, exist_ok=True)
            shutil.copy(self.stubs[stub], path)
            path.chmod(0o755)

    def install_version(self):
        """The version as the scout's install of the package leaves it: the checkout, its venv, its descriptor, the installer's mark."""
        self.venv(self.version / Package.venv())
        (self.version / Package.descriptor()).write_text("{}")
        (self.version / ".caravan-engine.json").write_text("{}")
        return self.version

    def build_before(self, mark=True):
        """The build run_inferssd.sh made itself before the package: releases/<commit> with its venv beside the source."""
        self.venv(self.before / "venv")
        (self.before / "source").mkdir(parents=True, exist_ok=True)
        (self.before / "engine-resources.json").write_text("{}")
        if mark:
            (self.before / ".caravan-installed").write_text("")
        return self.before

    def run(self, *args, env=None):
        full = {"HOME": str(self.home), "PATH": str(self.bin), "LOG": str(self.log), "REAL_PYTHON": sys.executable,
                "MEMINFO": str(self.meminfo), **self.stubs}
        full.update(env or {})
        return subprocess.run(["/bin/bash", str(LAUNCHER), *args], env=full, capture_output=True, text=True,
                              cwd=str(self.dir), timeout=60)

    def calls(self):
        return [line for line in self.log.read_text().splitlines() if line]

    def launch(self):
        said = [line[7:] for line in self.calls() if line.startswith("LAUNCH ")]
        return json.loads(said[-1]) if said else None

    def forget(self):
        self.log.write_text("")

    def close(self):
        shutil.rmtree(self.dir, ignore_errors=True)


def refusals_before_anything_runs():
    box = Sandbox()
    try:
        box.install_version()
        named = {"CARAVAN_ENGINE_HOME": str(box.version)}
        first = str(box.part(1))
        cases = (
            ((), "no model given"),
            (("--context", "4096"), "no model given"),
            ((str(box.dir / "model.safetensors"),), "is no GGUF file"),
            ((str(box.library / "absent-00001-of-00003.gguf"),), "is missing: download the model on the /hf page first"),
            ((str(box.part(2)),), "is not the first part of its model: pick the part DeepSeek-V4.1-Flash-1017-Q8_0-00001-of-00003.gguf"),
        )
        for args, words in cases:
            r = box.run("22032", *args, env=named)
            check(r.returncode == 1 and words in r.stderr and box.calls() == [], f"{list(args) or 'no model'}: refused ({words!r}), nothing run")
        box.part(3).unlink()
        r = box.run("22032", first, env=named)
        check(r.returncode == 1 and "-00003-of-00003.gguf is missing: the model is 3 files" in r.stderr and box.calls() == [],
              "a part of the model missing beside the first: refused, the part named")
        box.part(3).write_bytes(b"x")
        r = box.run("22032", "--context", "lots", first, env=named)
        check(r.returncode == 1 and "--context must be a positive number of tokens, not 'lots'" in r.stderr, "a window that is no number: refused")
        for flags in (("--batch", "lots"), ("--ubatch", "0"), ("--batch", "512", "--ubatch", "1024")):
            r = box.run("22032", *flags, first, env=named)
            check(r.returncode == 1 and ("positive token counts" in r.stderr or "must not exceed" in r.stderr) and box.calls() == [],
                  f"invalid prefill sizes {flags}: refused before anything runs")
        r = box.run("port", first, env=named)
        check(r.returncode == 1 and "the port must be a number" in r.stderr, "a port that is no number: refused")
    finally:
        box.close()


def a_start_runs_on_the_version_its_package_installed():
    box = Sandbox()
    try:
        version = box.install_version()
        venv = version / Package.venv()
        first = str(box.part(1))
        r = box.run("22032", first, env={"CARAVAN_ENGINE_HOME": str(version)})
        check(r.returncode == 0, f"the start serves on the version it names: {r.stderr[-300:]}")
        calls = box.calls()
        launch = box.launch()
        check(any(c.startswith(f"venv-python {venv}/bin/python ") and c.split()[2] == str(PACKAGE / "inferssd_launch.py") for c in calls),
              f"the version's own Python runs the wrapper beside the launcher: {calls[:1]}")
        check(launch is not None and launch["resources"] == str(version / Package.descriptor()),
              "the descriptor the package's step writes, in the version's folder")
        check(any(c.startswith(f"SERVER {venv}/bin/inferssd launch ") for c in calls), "the version's own inferssd runs the typed launch")
        check(launch is not None and launch["command"] == "launch" and launch["execute"] and launch["model"] == first
              and launch["port"] == "22032" and launch["context"] == "32768", "the typed server start: complete local model, port and context")
        check(launch is not None and (launch["batch"], launch["ubatch"]) == ("1024", "1024"), "default prefill uses bounded chunks, not the whole 32k context")
        check(launch is not None and launch["extra"] == ["--metrics"], "issue #139: the server keeps its metrics, whose speed the board reads as llama.cpp's")
        check(launch is not None and not launch["set"], "no invented GPU reserve for an unpinned cell")
        check(launch is not None and launch["policy"]["memory_budget_bytes"] == 10485760 * 1024 - 512 * 1024**2,
              "an explicit available-RAM envelope, not the model's size or all physical memory")

        # A build of before stands beside it: the version the start names wins.
        before = box.build_before()
        box.forget()
        r = box.run("22032", first, env={"CARAVAN_ENGINE_HOME": str(version)})
        check(r.returncode == 0 and str(before) not in "\n".join(box.calls()) and box.launch()["resources"].startswith(str(version)),
              "negative: the version named, not the build of before beside it")

        box.forget()
        scratch = box.dir / "fast" / "cell-scratch"
        r = box.run("22032", "--context", "65536", "--batch", "4096", "--ubatch", "256", first,
                    env={"CARAVAN_ENGINE_HOME": str(version), "CARAVAN_CELL_SCRATCH": str(scratch), "CUDA_VISIBLE_DEVICES": "1",
                         "LLAMA_SERVER_HOST": "10.0.0.5", "LAUNCH_SCOPE": "obsolete"})
        launch = box.launch()
        check(r.returncode == 0 and launch is not None and launch["context"] == "65536" and launch["cuda"] == "1",
              f"the window and the selected card reach the engine: {r.stderr[-200:]}")
        check(launch is not None and (launch["batch"], launch["ubatch"]) == ("4096", "256"), "configured logical and physical prefill batches reach typed launch")
        check(launch is not None and launch["extra"] == ["--metrics"], "issue #139: a pinned card's start keeps the metrics too")
        check(launch is not None and launch["set"] == ["vram.reserve_mib=256", "vram.margin_mib=320"]
              and launch["prompt_cache"] == f"{scratch}/inferssd/prompt-cache",
              "typed reserve and prompt cache on the cell's disk; obsolete listener and scope aliases removed")
        check((scratch / "inferssd").is_dir(), "the cell's runtime folder made beside its model")
    finally:
        box.close()


def a_start_that_names_no_version_runs_the_build_of_before():
    box = Sandbox()
    try:
        before = box.build_before()
        r = box.run("22032", str(box.part(1)))
        launch = box.launch()
        check(r.returncode == 0 and launch is not None and launch["resources"] == str(before / "engine-resources.json")
              and any(c.startswith(f"SERVER {before}/venv/bin/inferssd launch ") for c in box.calls()),
              f"the build its launcher made before the package, under releases/{BEFORE[:8]}: {r.stderr[-200:]}")
    finally:
        box.close()


def nothing_is_installed():
    box = Sandbox()
    try:
        first = str(box.part(1))
        r = box.run("22032", first)
        check(r.returncode == 1 and "install the package inferssd on this machine" in r.stderr and box.calls() == [],
              "no build anywhere: refused, the package named, nothing run")
        check(not (box.home / "engines").exists() and not (box.home / "inferssd").exists(), "and nothing was made")
        box.build_before(mark=False)
        r = box.run("22032", first)
        check(r.returncode == 1 and "install the package inferssd" in r.stderr and box.calls() == [],
              "a build of before its launcher never marked finished is none")
        shutil.rmtree(box.home / "inferssd")

        box.version.mkdir(parents=True)
        (box.version / ".caravan-engine.json").write_text("{}")
        r = box.run("22032", first, env={"CARAVAN_ENGINE_HOME": str(box.version)})
        check(r.returncode == 1 and f"no InferSSD build in the package's version at {box.version} — install it again" in r.stderr
              and box.calls() == [], "a version with no descriptor: refused by its place, nothing run")
        (box.version / Package.descriptor()).write_text("{}")
        r = box.run("22032", first, env={"CARAVAN_ENGINE_HOME": str(box.version)})
        check(r.returncode == 1 and "has no" in r.stderr and "bin/inferssd — install it again" in r.stderr and box.calls() == [],
              "a version whose install stopped before its venv: refused, nothing run")

        # ~/engines/inferssd holds a package's version, and the start names none: no home of before is made among the versions.
        r = box.run("22032", first)
        check(r.returncode != 0 and "holds the versions of a package" in r.stderr and box.calls() == [],
              "a start that names no version where versions stand: refused by the rule of an engine's home, nothing run")
    finally:
        box.close()


def the_package_s_steps_are_what_the_launcher_reads():
    check(Package.venv() == ".venv", f"the first step makes the venv the launcher runs, .venv of the checkout: {Package.venv()!r}")
    check(Package.descriptor() == "engine-resources.json", f"one step writes the descriptor the launcher reads: {Package.descriptor()!r}")
    launcher = LAUNCHER.read_text(encoding="utf-8")
    check(f'VENV="$ENGINE_HOME/{Package.venv()}"' in launcher and f'RESOURCES="$ENGINE_HOME/{Package.descriptor()}"' in launcher,
          "negative: the launcher reads the same two places the steps make")
    # The liburing step, run as the scout runs a step (sh -c in the version's folder), on a compiler that has the headers and one that has not.
    step = Package.step("liburing.h")
    with tempfile.TemporaryDirectory(prefix="caravan-inferssd-step-") as tmp:
        tools = Path(tmp) / "bin"
        tools.mkdir()
        cc = tools / "cc"
        for has, words in ((True, ""), (False, "liburing-dev")):
            cc.write_text("#!/bin/sh\ncat > /dev/null\n" + ("exit 0\n" if has else "echo 'fatal error: liburing.h' >&2; exit 1\n"))
            cc.chmod(0o755)
            r = subprocess.run(["/bin/sh", "-c", step], cwd=tmp, env={"PATH": f"{tools}:/usr/bin:/bin"}, capture_output=True, text=True, timeout=30)
            if has:
                check(r.returncode == 0 and r.stderr == "", "the headers there: the step passes, silent")
            else:
                check(r.returncode == 1 and words in r.stderr and "fatal error" not in r.stderr,
                      "no headers: the install stops, in words that name the package to install")


if __name__ == "__main__":
    for test in (refusals_before_anything_runs, a_start_runs_on_the_version_its_package_installed,
                 a_start_that_names_no_version_runs_the_build_of_before, nothing_is_installed, the_package_s_steps_are_what_the_launcher_reads):
        print(test.__name__)
        test()
    print(f"\n{'FAILED: ' + str(len(_fail)) if _fail else 'all ok'}")
    sys.exit(1 if _fail else 0)
