"""Strata for a caravan cell: its pack and draft layer made from the model the
scout brought, its config written, its server started in this process's place.

run_strata.sh runs this with Strata's own Python, so Strata's facts are read
from Strata itself — its setup.py's tables (models, families, draft
vocabularies, the KV-streaming rule) and its tools (iq_pack.py, mtp_rt.py,
gguf_reader) — instead of copied here, where they would drift with every
Strata release. The Strata it reads is the version its package installed
(engines/strata, engines/strata-ds: ~/engines/<id>/<version>), or the one of
before while it is there; nothing is installed here. `--strata-home` is
Strata's Terminal, the folder of its setup.py: a checkout's terminal/ since
0.2.16, the checkout itself before (run_strata.sh tells them apart). Settled
against the Strata named once by `KNOWS` below for Qwen, against the one
the package strata-ds pins for DeepSeek (v0.2.13.1, the last that runs it),
against v0.2.28 for the .strata builds of Qwen4-35B-A3B (Qwen4Launch, on
the program strata-q4-lite, which came with v0.2.26), and against v0.2.33 for
the same builds on Strata's main engine `strata`, where Strata v0.2.32 and newer
run them (Qwen4MainRoute: Strata converts a build's dense half once, into the
cell's scratch folder);
the rules a Strata of before lacks are asked with getattr, so an older Strata
put back keeps starting. The parts of its setup this does
not do it refuses by name: the low-RAM mode and several cards. Unsloth's ~4-bit
packs (UD-IQ4_XS, UD-Q4_K_XL) run with the RAM budget of their experts that
Strata's own rule recommends for the machine (`--resident-budget-gib`).

What it makes goes to CARAVAN_CELL_SCRATCH, the scout's scratch folder of the
cell: kept with the cell's models when it caches them, gone with them when it
does not. A start whose model, draft layer, token subset and Strata are those
of the last start uses what that start made (made.json) instead of writing
2.3 GB to the disk again — the disks' wear is why the cells keep their models
(the owner, 2026-10-13). Made anew, the pack takes seconds from the GGUF and
the draft layer's runtime as long from its file.

    python strata_launch.py --strata-home ~/Strata --port 22009 \\
        <first GGUF part> [--mtp mtp-q2_0.gguf] [--context N] [--kv int8] ...
    python strata_launch.py --strata-home <version>/terminal 22009 \\
        <build's folder>/Qwen4-35B-A3B-Compact.strata --family qwen4 [--loop on] ...
"""
# Third-party code: Strata (https://github.com/Niko1221/Strata), releases v0.2.19, v0.2.13.1, v0.2.28 and v0.2.33. The engine's arguments
# and the config this launcher writes follow Strata's setup.py: its step 7 for the Qwen packs, v0.2.19 (strata_control/setup_config.py
# config_for; StrataLaunch.engine_args and .config), its install_dsv41 for DeepSeek-V4.1-Flash, v0.2.13.1 (setup_config.py
# dsv41_config_for; DeepSeekLaunch.ds_pack and .config), its install_qwen4's step 7 for a .strata build of Qwen4-35B-A3B, v0.2.28
# (setup.py; Qwen4Launch.config, Qwen4Route), and its qwen4_main_prepare_if_needed for the same build on the main engine, v0.2.33
# (setup.py; Qwen4MainRoute). Strata's own tables and functions are called at run time, not copied; the steps of setup a cell does
# not take are named in DeepSeekLaunch, Qwen4Launch and Qwen4MainRoute. Those parts come under Strata's licence:
#
#   MIT License
#
#   Copyright (c) 2026 Niko1221 and the Strata contributors
#
#   Permission is hereby granted, free of charge, to any person obtaining a copy
#   of this software and associated documentation files (the "Software"), to deal
#   in the Software without restriction, including without limitation the rights
#   to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
#   copies of the Software, and to permit persons to whom the Software is
#   furnished to do so, subject to the following conditions:
#
#   The above copyright notice and this permission notice shall be included in all
#   copies or substantial portions of the Software.
#
#   THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
#   IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
#   FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
#   AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
#   LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
#   OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
#   SOFTWARE.
from __future__ import annotations

import argparse
import importlib.util
import json
import os
import re
import shutil
import subprocess
import sys
import time
from pathlib import Path


class GgufTensors:
    """The names of the tensors a GGUF's header lists, read by Strata's own header reader (tools/gguf_reader.py): the header
    alone, never the tensors' data, so asking a part of tens of GB costs a few kB. One reader for every question a start asks of
    a file's tensors — which part holds the n-gram table (ple), whether a draft layer is Strata's own (draft_source). A name is
    the header's whichever reader reads it, so a name found here is the name Strata's tools look up. A file the reader cannot
    read (no GGUF, another GGUF version, a header cut short: its ValueError, which names the file) or the system cannot open is
    refused in those words, not left to a traceback."""

    def __init__(self, tools: Path):
        self.tools = tools

    def of(self, path: Path) -> set[str]:
        """The names of the tensors in `path`'s header."""
        if str(self.tools) not in sys.path:
            sys.path.insert(0, str(self.tools))
        from gguf_reader import GGUFFile   # Strata's own reader: the header only
        try:
            return {tensor.name for tensor in GGUFFile(path).tensors}
        except (OSError, ValueError) as exc:
            raise StrataLaunch.Refusal(f"Strata's reader cannot read {path}: {exc}")


class StrataLaunch:
    """One start of a Strata cell, from its arguments to the exec of Strata's
    server. Each step raises Refusal with what is missing; nothing is guessed."""

    #: The Strata this launcher was written against: the version its setup.py's tables and rules
    #: were read from, and the version the pins hold. Named once, here — the refusal that says
    #: which version the launcher knows reads this, so the words and the check cannot name two
    #: versions. A newer Strata is not refused for being newer: it is refused by the name of the
    #: rule it lacks.
    KNOWS = "v0.2.19"

    #: The trained window of Qwen3.8-Flash-Next: a start that names no window
    #: asks for it (the owner, 2026-10-26: an empty context field means the
    #: window the model was trained for — it was 131072, Strata's figure for a
    #: 32 GB card); past it Strata's setup adds yarn with the factor
    #: context / 262144, and so does this.
    TRAINED_CONTEXT = 262144
    #: The KV positions per layer kept in VRAM when the cache streams from RAM
    #: (setup.py step 7 writes the same number).
    KV_RESIDENT = "32768"
    PART = re.compile(r"^(?P<stem>.+)-00001-of-(?P<count>\d{5})(?P<ext>\.gguf)$", re.IGNORECASE)

    #: Where Linux says the machine's memory (MemTotal), the line Strata's own ram_gb reads.
    MEMINFO = Path("/proc/meminfo")

    class Refusal(Exception):
        """A start that cannot work, said in one line for the cell's log."""

    def __init__(self, args: argparse.Namespace, env: dict | None = None, meminfo: Path = MEMINFO):
        self.args = args
        if args.context is None:
            args.context = self.default_window()
        self.env = dict(os.environ if env is None else env)
        self.home = Path(args.strata_home).expanduser()
        scratch = args.work or self.env.get("CARAVAN_CELL_SCRATCH") or ""
        self.work = Path(scratch).expanduser() if scratch else Path.home() / ".cache" / "caravan-strata" / str(args.port)
        self.meminfo = meminfo
        self.setup = None
        self.tensors = GgufTensors(self.home / "tools")

    def default_window(self) -> int | None:
        """The window of a start that names none: the one the model was trained for."""
        return self.TRAINED_CONTEXT

    # ── Strata itself ───────────────────────────────────────────────────────
    #: What a start that finds no Strata, or not the whole of it, is told to do.
    INSTALL = "install its package on the machine (engines/strata, or engines/strata-ds for DeepSeek)"

    def strata(self):
        """Strata's setup.py as a module: its tables and rules. Loaded by path,
        so no other `setup` on the path can stand in for it; its folder goes on
        the path for the packages it imports (strata_control, since v0.2). The
        engine a family runs is its own question (engine(), DeepSeek's dsv41_engine())."""
        if self.setup is not None:
            return self.setup
        path = self.home / "setup.py"
        if not path.is_file():
            raise self.Refusal(f"no Strata installed at {self.home} (no setup.py) — {self.INSTALL}")
        spec = importlib.util.spec_from_file_location("strata_setup", path)
        module = importlib.util.module_from_spec(spec)
        sys.path.insert(0, str(self.home))
        try:
            spec.loader.exec_module(module)
        except Exception as exc:  # noqa: BLE001 — any failure is "cannot read it"
            raise self.Refusal(f"cannot read Strata's setup.py at {path}: {exc}")
        need = ("MODELS", "FAMILIES", "DRAFT_VOCABS", "EXE", "gguf_choice", "kv_streaming_wanted",
                "kv_streaming_ram_gb", "low_ram_wanted", "ram_gb", "resident_budget_gib")
        missing = [name for name in need if not hasattr(module, name)]
        if missing:
            raise self.Refusal(f"this Strata has no setup.{missing[0]} — the caravan's launcher knows {self.KNOWS}")
        self.setup = module
        return module

    def engine(self) -> tuple[Path, dict]:
        """The engine binary and its build record (where its CUDA libraries are):
        the package's install compiled them; refused, naming what is missing, when not."""
        exe = self.home / "engine" / self.strata().EXE
        record = self.home / "engine" / "BUILD.json"
        if not record.is_file():
            raise self.Refusal(f"Strata's engine is not built at {self.home}: no engine/BUILD.json — {self.INSTALL}")
        build = json.loads(record.read_text(encoding="utf-8"))
        if not exe.is_file():
            raise self.Refusal(f"Strata's engine is not built: {exe} — {self.INSTALL}")
        return exe, build

    def lib_dirs(self, exe: Path, build: dict) -> list[str]:
        """The folders of the engine's libraries, by Strata's own rule (engine_lib_dirs): its build record's — a compiled engine names its
        toolkit's —, else NVIDIA's CUDA wheels in Strata's Python, where a ready-made engine finds them. A Strata without the rule reads
        the record alone."""
        rule = getattr(self.strata(), "engine_lib_dirs", None)
        return list(rule(exe.parent)) if rule else (build.get("lib_dirs") or build.get("cuda_dirs") or [])

    def ram(self) -> float:
        """The machine's RAM in GiB, which Strata's rules of the machine are asked with: the low-RAM mode, KV streaming, the experts'
        budget, DeepSeek's plan. Strata's ram_gb reads MemTotal too, and from 0.2.17 takes the smallest memory limit of the process's
        cgroup instead where it is lower — in a container, the container's limit is the RAM there is. A caravan cell runs in a scope of
        its own whose ceiling its scout sizes from what this very start will hold (rules::ScopeCeiling: 70 % of the machine at the least),
        and read as the RAM it would send the IQ3 packs of a 64 GB machine to the low-RAM mode, which choice() refuses, and keep their KV
        cache in VRAM. So MemTotal is read here, as Strata read it up to 0.2.16 and as the controller weighs a Strata cell's memory
        (StrataRunner); where Linux says none, Strata's own reading stands."""
        try:
            for line in self.meminfo.read_text(encoding="utf-8").splitlines():
                if line.startswith("MemTotal:"):
                    return int(line.split()[1]) * 1024 / 2**30
        except (OSError, ValueError, IndexError):
            pass
        return self.strata().ram_gb()

    # ── the model ───────────────────────────────────────────────────────────
    def shards(self) -> list[Path]:
        """The model's parts, the first first: the scout brings them beside
        the first one."""
        first = Path(self.args.model).expanduser()
        match = self.PART.match(first.name)
        parts = [first] if not match else [
            first.with_name(f"{match['stem']}-{i:05d}-of-{match['count']}{match['ext']}")
            for i in range(1, int(match["count"]) + 1)]
        missing = [p for p in parts if not p.is_file()]
        if missing:
            raise self.Refusal(f"the model's file is not here: {missing[0]}")
        return parts

    def choice(self, first: Path) -> tuple[str, str]:
        """(family, size) as Strata names them, from the first part's name —
        the published names are the only ones Strata knows how to run."""
        found = self.strata().gguf_choice(first.name)
        if not found:
            raise self.Refusal(f"Strata does not know the file {first.name}: it runs the published "
                               f"Qwen3.8-Flash-Next GGUFs, by their names")
        family, size = found
        ram = self.ram()
        if self.strata().low_ram_wanted(size, ram):
            raise self.Refusal(f"{size} needs Strata's low-RAM mode on this machine "
                               f"({ram:.0f} GB of RAM), which the caravan's Strata cell "
                               f"does not set up yet")
        return family, size

    def ple(self, shards: list[Path]) -> Path | None:
        """The part holding the n-gram table (per_layer_token_embd), named to
        the engine when the model has two parts; with more, the engine finds
        it from the first (setup.py step 7)."""
        if len(shards) > 2:
            return None
        for shard in shards:
            if "per_layer_token_embd.weight" in self.tensors.of(shard):
                return shard
        raise self.Refusal("the model has no per_layer_token_embd tensor — is it a Qwen3.8-Flash-Next GGUF?")

    # ── what Strata makes from it ───────────────────────────────────────────
    def run(self, argv: list[str]) -> None:
        """One of Strata's tools, in the cell's environment: each finds its GGUF library itself (tools/_paths.py — the llama.cpp
        gguf-py its setup fetched up to 0.2.15, Strata's own reader since 0.2.16). STRATA_GGUF_PY is not set: from 0.2.16 it swaps in
        llama.cpp's package, and a folder without it ends the tool."""
        print("[strata] " + " ".join(argv), flush=True)
        done = subprocess.run(argv, env=self.env, cwd=str(self.home))
        if done.returncode != 0:
            raise self.Refusal(f"{Path(argv[1]).name} failed (exit {done.returncode})")

    def pack(self, first: Path, family: str) -> Path:
        """Every tensor as the GGUF stores it, the experts read from the GGUF
        at start (iq_pack.py: seconds). Strata's Q2_0 repack for AVX-512 is a
        40 GB conversion and is not made here; the pack works without it."""
        out = self.work / "pack"
        shutil.rmtree(out, ignore_errors=True)
        args = list(self.strata().FAMILIES[family].get("pack_args", []))
        self.run([sys.executable, str(self.home / "tools" / "iq_pack.py"), "--gguf", str(first),
                  "--out", str(out), *args])
        if not (out / "native_experts.txt").is_file() or not (out / "tokenizer" / "vocab.json").is_file():
            raise self.Refusal(f"the pack in {out} is incomplete")
        return out

    def draft(self) -> Path | None:
        """The MTP draft layer's runtime, from its GGUF, with the token subset
        asked for: None when the cell names no draft layer — Strata then runs
        without speculative decoding, about half as fast."""
        source = self.draft_source()
        if source is None:
            return None
        rt = self.work / "mtp" / "rt"
        shutil.rmtree(rt.parent, ignore_errors=True)
        self.run([sys.executable, str(self.home / "tools" / "mtp_rt.py"), "--gguf", str(source), "--out", str(rt)])
        vocab = self.home / "data" / self.strata().DRAFT_VOCABS[self.args.draft_vocab]
        if not vocab.is_file():
            raise self.Refusal(f"Strata has no draft vocabulary {self.args.draft_vocab}: {vocab}")
        shutil.copyfile(vocab, rt / "draft_vocab.bin")
        return rt

    #: The tensors Strata's tools/mtp_rt.py makes the draft layer's runtime from, by name and in its order (v0.2.11 to v0.2.19):
    #: the layer's routed experts as Strata packs them. Only Strata's own layer, mtp-q2_0.gguf, carries them. A llama.cpp MTP file
    #: holds the layer under llama.cpp's names, and mtp_rt.py stopped on one with a bare KeyError 8 s into the start, the one
    #: reason the board then showed (issue #250, 2026-11-22: Unsloth's mtp-Qwen3.8-Flash-Next-Q4_K_M.gguf).
    DRAFT_EXPERTS = ("mtp.layers.0.mlp.experts.gate_up_proj", "mtp.layers.0.mlp.experts.down_proj")

    def draft_source(self) -> Path | None:
        """The draft layer's file the cell names, refused when it is not there or is not Strata's own packed layer, in one line
        naming the file: config() asks this before the pack, so no tool of Strata's has run yet. None when the cell names none."""
        if not self.args.mtp:
            return None
        source = Path(self.args.mtp).expanduser()
        if not source.is_file():
            raise self.Refusal(f"the draft layer's file is not here: {source}")
        names = self.tensors.of(source)
        missing = [name for name in self.DRAFT_EXPERTS if name not in names]
        if missing:
            raise self.Refusal(f"the draft layer {source.name} is not Strata's packed MTP layer (mtp-q2_0.gguf): a llama.cpp MTP "
                               f"file does not fit Strata. {source} has no tensor {missing[0]}, which Strata's mtp_rt.py reads")
        return source

    def drafter(self, rt: Path | None) -> str:
        """Which drafter this start runs, as Strata's server reads it in the config's `drafting`.
        It has to be written, not left out: from Strata v0.2.10 the server decides the drafter from
        this key, and its default is Auto — Auto is DFlash2 for the models it was made for. So a key
        left out would run a drafter the cell did not name (and take its VRAM): this says what the
        cell itself chose — the layer it names, or none."""
        return "mtp" if rt else "off"

    #: What a start wrote last, beside what it made: what it made it from.
    MADE = "made.json"

    def made_from(self, first: Path, build: dict, family: str) -> dict:
        """What the pack and the draft layer are made of: the model's first
        part and the draft layer's file (path, size, time), the token subset,
        the pack's options and the Strata that makes them."""
        def file(path):
            st = path.stat()
            return [str(path), st.st_size, st.st_mtime_ns]
        return {"model": file(first),
                "mtp": file(self.draft_source()) if self.args.mtp else None,
                "draftVocab": self.args.draft_vocab,
                "packArgs": list(self.strata().FAMILIES[family].get("pack_args", [])),
                "strata": [build.get("version"), build.get("src")]}

    def reusable(self, made: dict) -> bool:
        """The last start made the same things from the same files, and they
        are all still there."""
        try:
            last = json.loads((self.work / self.MADE).read_text(encoding="utf-8"))
        except (OSError, ValueError):
            return False
        pack = self.work / "pack"
        whole = (pack / "native_experts.txt").is_file() and (pack / "tokenizer" / "vocab.json").is_file()
        if made.get("mtp"):
            whole = whole and (self.work / "mtp" / "rt" / "experts.bin").is_file()
        return last == made and whole

    def card_arch(self, gpu: int) -> int | None:
        """The architecture of card `gpu` as Strata's engine counts them (RTX 3090: 86, RTX 5090: 120), from the compute
        capability nvidia-smi names; None when it does not say (no nvidia-smi, no such card)."""
        try:
            out = subprocess.run(["nvidia-smi", "--query-gpu=index,compute_cap", "--format=csv,noheader"],
                                 capture_output=True, text=True, timeout=10, env=self.env).stdout
        except (OSError, subprocess.SubprocessError):
            return None
        for line in out.splitlines():
            index, _, cap = (part.strip() for part in line.partition(","))
            if index == str(gpu) and re.fullmatch(r"\d+\.\d+", cap):
                return int(cap.replace(".", ""))
        return None

    def has_code_for(self, build: dict, gpu: int) -> None:
        """Refuses when the engine was compiled for other architectures than the card's: a CUDA kernel image of another
        architecture does not run, and the cell would die at its first kernel with "no kernel image" a minute into the
        start. The engine says what it was built for (BUILD.json `archs`, and `ptx` when it carries PTX for newer
        cards); a card nvidia-smi does not name is not refused (2026-10-17: an engine built for the RTX 5090 alone
        met a cell pinned to the RTX 3090 that came to stand beside it)."""
        # A ready-made engine's record can write them as one string ("86;120"): Strata's own reader knows; v0.1.42 has none.
        read = getattr(self.strata(), "arch_numbers", None)
        archs = sorted(read(build.get("archs")) if read else (int(a) for a in build.get("archs") or []))
        arch = self.card_arch(gpu) if archs else None
        if arch is None or arch in archs or (build.get("ptx") and arch > max(archs)):
            return
        raise self.Refusal(f"Strata's engine has code for {', '.join(f'sm_{a}' for a in archs)} and GPU {gpu} is sm_{arch}: "
                           f"pin the cell to a card the engine has code for, or install the package strata again: "
                           f"its install compiles the engine for every card of the machine")

    def gpu(self) -> int:
        """The card, numbered as nvidia-smi numbers them: the one the cell's
        environment pins, else the first. Strata's server sets the engine's
        CUDA_VISIBLE_DEVICES from it."""
        pinned = self.env.get("CUDA_VISIBLE_DEVICES")
        if pinned is None:
            return 0
        if not pinned.strip().isdigit():
            raise self.Refusal(f"Strata runs on one card; CUDA_VISIBLE_DEVICES is {pinned!r}")
        return int(pinned.strip())

    def budget_mode(self, size: str) -> bool:
        """Does this pack keep only a budget of its experts in RAM? Strata's rule for the machine: an Unsloth pack whose
        experts fit with room beside them keeps them all. v0.1.42 has no such rule: every such pack kept a budget."""
        strata = self.strata()
        if not strata.MODELS[size].get("budget"):
            return False
        rule = getattr(strata, "unsloth_budget", None)
        return rule(size, self.ram()) if rule else True

    def engine_env(self, family: str, size: str) -> dict:
        """The engine settings Strata's setup writes for this pack on CUDA (its `hip` answer is False). Most packs have
        none; v0.1.42 has no such rule and writes none."""
        rule = getattr(self.strata(), "unsloth_default_env", None)
        return rule(family, size, False, self.budget_mode(size)) if rule else {}

    def engine_args(self, first: Path, ple: Path | None, pack: Path, rt: Path | None,
                    family: str, size: str) -> list[str]:
        """The engine's arguments, as Strata's setup.py step 7 writes them."""
        a, strata = self.args, self.strata()
        profile = strata.FAMILIES[family].get("profile", "expert-profile.bin")
        args = ["--pack", str(pack), "--native", str(first)]
        if ple:
            args += ["--ple-gguf", str(ple)]
        args += ["--expert-profile", str(self.home / "data" / profile), "--expert-cache", "auto",
                 "--prefill", "auto"]
        if rt:
            args += ["--spec", "4", "--spec-min-p", "0.5", "--mtp", str(rt)]
        args += ["--max-context", str(a.context)]
        if a.context > self.TRAINED_CONTEXT:
            args += ["--rope-scaling", "yarn", "--rope-scale", f"{a.context / self.TRAINED_CONTEXT:g}"]
        if a.context > 8192:
            args += ["--kv", a.kv]
        if strata.kv_streaming_wanted(size, a.context, a.kv, self.ram()):
            args += ["--kv-resident", self.KV_RESIDENT]
        if self.budget_mode(size):
            # Unsloth's ~4-bit packs hold more experts than the RAM does: the engine keeps a budget of them in RAM and reads
            # the rest from the file. The size is Strata's own recommendation for this machine (the RAM less what it leaves the
            # system and the file cache the rest is read through — 17 GiB from 0.2.17, 24 before —, less the RAM a streamed KV
            # cache takes), as setup writes it.
            kv_ram = strata.kv_streaming_ram_gb(a.context, a.kv) if "--kv-resident" in args else 0.0
            args += ["--resident-budget-gib", f"{strata.resident_budget_gib(size, self.ram(), kv_ram):g}"]
        if a.vram_reserve_mib:
            args += ["--vram-reserve-mib", str(a.vram_reserve_mib)]
        return args

    def config(self) -> Path:
        """Everything above, written as Strata's server reads it."""
        exe, build = self.engine()
        shards = self.shards()
        family, size = self.choice(shards[0])
        gpu = self.gpu()
        self.has_code_for(build, gpu)
        self.work.mkdir(parents=True, exist_ok=True)
        ple = self.ple(shards)
        made = self.made_from(shards[0], build, family)
        if self.reusable(made):
            pack = self.work / "pack"
            rt = self.work / "mtp" / "rt" if self.args.mtp else None
            print(f"[strata] the pack and the draft layer of the last start are this model's: kept", flush=True)
        else:
            (self.work / self.MADE).unlink(missing_ok=True)
            pack = self.pack(shards[0], family)
            rt = self.draft()
            (self.work / self.MADE).write_text(json.dumps(made, indent=1), encoding="utf-8")
        cfg = {
            "exe": str(exe),
            "args": self.engine_args(shards[0], ple, pack, rt, family, size),
            "cwd": str(self.home),
            "tokenizer": str(pack / "tokenizer"),
            "model_name": self.args.name or self.strata().FAMILIES[family]["name"],
            "log": str(self.work / "engine.log"),
            "lib_dirs": self.lib_dirs(exe, build),
            "port": self.args.port,
            "gpu": gpu,
            "draft_vocab": self.args.draft_vocab,
            "drafting": self.drafter(rt),
        }
        env = self.engine_env(family, size)
        if env:
            cfg["env"] = env
        path = self.write_config(cfg)
        print(f"[strata] {size} ({family}), context {self.args.context}, KV {self.args.kv}, "
              f"draft layer {'on' if rt else 'off'}: {path}", flush=True)
        return path

    def write_config(self, cfg: dict) -> Path:
        """All three families pass the cache budget to the engine, including an explicit zero."""
        budget = self.args.conversation_cache_mib
        if budget is not None:
            if not 0 <= budget <= 1048576:
                raise self.Refusal("--conversation-cache-mib must be 0..1048576 MiB")
            cfg["args"].extend(["--conversation-cache-mib", str(budget)])
        path = self.work / "strata.json"
        path.write_text(json.dumps(cfg, indent=1), encoding="utf-8")
        return path

    def server_argv(self, config: Path) -> list[str]:
        # On the machine's loopback, as every cell listens: the scout reaches it there (rules::CellDoor::LISTEN).
        return [sys.executable, str(self.home / "serve" / "server.py"), "--engine", "strata",
                "--config", str(config), "--host", "127.0.0.1", "--port", str(self.args.port), *getattr(self.args, "extra", [])]

    def start(self) -> None:
        """Make it all and become Strata's server: the scout tracks this
        process, so it must be the server, not a parent waiting on one."""
        argv = self.server_argv(self.config())
        os.chdir(self.home)
        os.execve(argv[0], argv, self.env)

    @staticmethod
    def parser() -> argparse.ArgumentParser:
        ap = argparse.ArgumentParser(description="Start Strata for a caravan cell")
        ap.add_argument("port", type=int)
        ap.add_argument("model", help="the model's first GGUF part (Qwen4: the build's .strata file)")
        ap.add_argument("--strata-home", default=str(Path.home() / "Strata"),
                        help="Strata's Terminal, the folder of its setup.py: a checkout's terminal/ since 0.2.16 (run_strata.sh names it)")
        ap.add_argument("--family", choices=["qwen", DeepSeekLaunch.FAMILY, Qwen4Launch.FAMILY], default="qwen",
                        help="qwen: Qwen3.8-Flash-Next on Strata's engine; deepseek41: an IST-DAS DeepSeek-V4.1-Flash set on strata-dsv41; "
                             "qwen4: a .strata build of Qwen4-35B-A3B on strata-q4-lite")
        ap.add_argument("--loop", choices=["on", "off"], default="off",
                        help="Qwen4: Strata's Loop (2 steps), with the Loop file beside the build; off by default")
        ap.add_argument("--mtp", default="", help="the MTP draft layer's GGUF (mtp-q2_0.gguf)")
        ap.add_argument("--engram", default="", help="DeepSeek: the n-gram table every IST-DAS set reads")
        ap.add_argument("--meta", default="", help="DeepSeek: the first part of Unsloth's set, for the Engram's hash parameters")
        ap.add_argument("--dspark", default="", help="DeepSeek: the DSpark drafter")
        ap.add_argument("--mmproj", default="", help="DeepSeek: the picture reader; without it the cell reads text only")
        ap.add_argument("--cards", help="DeepSeek: comma-separated physical NVIDIA GPU indices; default: all supported cards")
        ap.add_argument("--context", type=int, default=None,
                        help="context window in tokens. If omitted, DeepSeek and Qwen4 use the installed Strata defaults. "
                             "Qwen3.8-Flash-Next uses its trained window.")
        ap.add_argument("--conversation-cache-mib", type=int, help="conversation cache budget in MiB (0 disables it)")
        ap.add_argument("--kv", choices=["int8", "q4_0", "k8v4"], default="int8")
        ap.add_argument("--draft-vocab", choices=["cyrillic", "cjk", "en", "fr"], default="cyrillic")
        ap.add_argument("--vram-reserve-mib", type=int, default=0)
        ap.add_argument("--name", default="")
        ap.add_argument("--work", default="", help="where the pack goes (default: CARAVAN_CELL_SCRATCH)")
        return ap


class DeepSeekLaunch(StrataLaunch):
    """One start of an IST-DAS DeepSeek-V4.1-Flash set on Strata's own engine for it, strata-dsv41 (Papyrus
    caravan-big-models-ssd, step 1): the engine its package installed (engines/strata-ds: the release's DeepSeek
    engine package, checked by Strata's signature), the pack made from the files the scout brought (the set's parts,
    the Engram, Unsloth's metadata part, the DSpark drafter, the picture reader), the chosen cards, Strata's
    server started in this process's place. Strata's Qwen engine is no part of it: the package does not compile one.

    Each step is the one Strata's setup.py takes in install_dsv41, done with Strata's own tables and functions (its
    pack recipe, its plan of where the experts go, its engine's settings), so a Strata release that changes them
    changes this too. What setup does that a cell does not: download (the caravan brings the files), check SHA-256
    (the library's files are /hf's, checked there), and the 16-word test question (the cell's own first answer is that)."""

    FAMILY = "deepseek41"
    #: What Strata's own setup.py must have for this: v0.2.9's DeepSeek steps.
    NEED = ("MULTI_FILE_FAMILIES", "DSV41_CONTEXT", "DSV41_PROFILES", "dsv41_exe", "get_dsv41_engine", "dsv41_layout_of",
            "dsv41_pack_cmd", "dsv41_pack_info", "dsv41_pack_has_tower", "dsv41_prefill_chunk_args", "dsv41_config_env",
            "gpus", "gpu_problem", "ram_gb")

    def __init__(self, args: argparse.Namespace, env: dict | None = None, meminfo: Path = StrataLaunch.MEMINFO):
        super().__init__(args, env, meminfo)
        self.ds = None

    def deepseek(self):
        """Strata's setup.py, refused when it has no DeepSeek steps (a Strata older than 0.2.9)."""
        if self.ds is None:
            strata = self.strata()
            missing = [name for name in self.NEED if not hasattr(strata, name)]
            if missing:
                raise self.Refusal(f"this Strata has no setup.{missing[0]}: DeepSeek needs Strata 0.2.9 or newer")
            self.ds = strata
        return self.ds

    def default_window(self) -> int | None:
        """None: the window Strata's DeepSeek engine was checked at is read from Strata itself, in window()."""
        return None

    def window(self) -> int:
        """The window asked for, else the one Strata's DeepSeek engine was checked at."""
        return self.args.context or self.deepseek().DSV41_CONTEXT

    def the_set(self, first: Path) -> tuple[str, dict]:
        """(the set's name in Strata's table, its row), from its first part's name in either layout."""
        for name, row in self.deepseek().MULTI_FILE_FAMILIES[self.FAMILY]["models"].items():
            firsts = [row["shards"][0], *(row.get("shards6") or [])[:1]]
            if row.get("recipe") == "ista" and first.name in firsts:
                return name, row
        raise self.Refusal(f"Strata does not know {first.name} as the first part of an IST-DAS DeepSeek-V4.1-Flash set")

    def parts(self, first: Path, row: dict) -> list[Path]:
        """The set's own parts, from the folder the scout brought them to: the six-part layout's five, or the four."""
        strata = self.deepseek()
        layout = strata.dsv41_layout_of(row, lambda name: (first.parent / name).is_file())
        parts = [first.parent / name for name in (row["shards6"] if layout == "six" else row["shards"])]
        missing = [part for part in parts if not part.is_file()]
        if missing:
            raise self.Refusal(f"the set's part is not here: {missing[0]}")
        return parts

    def companion(self, raw: str, what: str, needed: bool = True) -> Path | None:
        """A file the set reads beside its parts, as the cell names it; refused when it is needed and not here."""
        if not raw and not needed:
            return None
        path = Path(raw).expanduser()
        if not raw or not path.is_file():
            raise self.Refusal(f"{what} is not here: {raw or '(the cell names none)'}")
        return path

    def dsv41_engine(self) -> tuple[Path, list[str]]:
        """DeepSeek's engine and the folders of its libraries, as the package installed it (Strata's dsv41_exe finds it
        in engine-dsv41/). A start fetches nothing: an engine fetched at a start would be the feed's word of that day,
        not the one the package pins (the feed keeps DeepSeek's engine of 0.2.13 frozen, for Strata up to 0.2.13.1)."""
        strata = self.deepseek()
        eng = self.home / "engine"
        exe = strata.dsv41_exe(eng)
        if exe is None:
            raise self.Refusal(f"DeepSeek's engine (strata-dsv41) is not installed at {self.home}: "
                               f"install the package strata-ds on the machine")
        lib_dirs: list[str] = []
        if Path(exe).parent != eng:
            from strata_control import dsv41_engine
            lib_dirs = list(dsv41_engine.lib_dirs(exe))
        return Path(exe), lib_dirs

    def cards(self) -> list[dict]:
        """Filter Strata's full nvidia-smi inventory before it plans the DeepSeek start."""
        strata = self.deepseek()
        cards = [card for card in strata.gpus() if strata.gpu_problem(card) is None]
        if self.args.cards is not None:
            raw = self.args.cards
            if not re.fullmatch(r"(0|[1-9][0-9]*)(,(0|[1-9][0-9]*))*", raw):
                raise self.Refusal(f"invalid DeepSeek GPU selection: {raw!r}")
            indices = raw.split(",")
            if len(set(indices)) != len(indices):
                raise self.Refusal(f"duplicate card in DeepSeek GPU selection: {raw}")
            by_index = {str(card["index"]): card for card in cards}
            missing = [index for index in indices if index not in by_index]
            if missing:
                raise self.Refusal(f"DeepSeek GPU selection unavailable or unsupported: {', '.join(missing)}")
            return [by_index[index] for index in indices]
        if not cards:
            raise self.Refusal("Strata finds no card it can run DeepSeek on (nvidia-smi names none, or none it can use)")
        return cards

    def made_by(self, files: list[Path | None], exe: Path) -> dict:
        """What the pack is made of: the files (path, size, time), the engine, and the Strata that makes it — its
        setup.py, whose tools make the pack (the Qwen engine's record is no part of a DeepSeek start)."""
        def file(path):
            if path is None:
                return None
            st = path.stat()
            return [str(path), st.st_size, st.st_mtime_ns]
        return {"family": self.FAMILY, "files": [file(path) for path in files], "engine": file(exe),
                "strata": file(self.home / "setup.py")}

    def pack_whole(self, pack: Path, mmproj: Path | None) -> bool:
        whole = (pack / "tokenizer" / "vocab.json").is_file() and (pack / "tensors.txt").is_file()
        return whole and (mmproj is None or self.deepseek().dsv41_pack_has_tower(pack))

    def ds_pack(self, parts, engram, meta, dspark, mmproj, row, exe, lib_dirs) -> Path:
        """The engine's map of the files, the hash tables, the tokenizer and the chat template, a few MB: Strata's recipe
        for an official set, its shipped profile of the experts used most, and its engine's own check that every file
        the pack names is there."""
        strata = self.deepseek()
        out = self.work / "pack"
        shutil.rmtree(out, ignore_errors=True)
        self.run(strata.dsv41_pack_cmd(parts[0].parent, [part.name for part in parts], engram, meta, dspark, out, mmproj))
        profile = Path(strata.DSV41_PROFILES) / row["profile"]
        if profile.is_file():
            shutil.copyfile(profile, out / "expert-profile.bin")
        good, why = strata.dsv41_pack_info(exe, out, lib_dirs)
        if not good:
            raise self.Refusal(f"the pack in {out} is not complete: {(why or '').strip()[-300:]}")
        return out

    def config(self) -> Path:
        """Everything above, written as Strata's server reads it."""
        if self.args.cards is not None:
            # These server options can replace the GPU layout after the planner has counted it.
            overrides = ("--gpu", "--config", "--split-serve", "--engine")
            for word in getattr(self.args, "extra", []):
                option = word.split("=", 1)[0]
                if len(option) > 2 and option.startswith("--") and any(flag.startswith(option) for flag in overrides):
                    raise self.Refusal(f"{word} conflicts with the DeepSeek GPU selection")
        strata = self.deepseek()
        first = Path(self.args.model).expanduser()
        name, row = self.the_set(first)
        parts = self.parts(first, row)
        engram = self.companion(self.args.engram, "the Engram (DeepSeek-V4.1-Flash-Engram-IQ4_NL.gguf)")
        meta = self.companion(self.args.meta, "the metadata part of Unsloth's set")
        dspark = self.companion(self.args.dspark, "the DSpark drafter")
        mmproj = self.companion(self.args.mmproj, "the picture reader", needed=False)
        cards = self.cards()
        exe, lib_dirs = self.dsv41_engine()
        self.work.mkdir(parents=True, exist_ok=True)
        made = self.made_by([*parts, engram, meta, dspark, mmproj], exe)
        pack = self.work / "pack"
        if self.reused(made) and self.pack_whole(pack, mmproj):
            print("[strata] the pack of the last start is this set's: kept", flush=True)
        else:
            (self.work / self.MADE).unlink(missing_ok=True)
            pack = self.ds_pack(parts, engram, meta, dspark, mmproj, row, exe, lib_dirs)
            (self.work / self.MADE).write_text(json.dumps(made, indent=1), encoding="utf-8")
        from strata_control import dsv41_context, dsv41_fit
        window = self.window()
        problem = dsv41_context.problem(window, dsv41_context.read_limit(pack))
        if problem:
            raise self.Refusal(problem)
        plan = dsv41_fit.plan([{**card, "vram_gb": float(card.get("vram_gb") or 0)} for card in cards], self.ram(),
                              None, window, model=name, named=True)
        if self.args.cards is not None:
            planned = {card["index"] for card in plan["cards"]}
            skipped = [str(card["index"]) for card in cards if card["index"] not in planned]
            if skipped:
                raise self.Refusal(f"Strata's DeepSeek planner cannot use GPU {', '.join(skipped)}")
        # The pinned planner omits --tp for one card, but the engine initializes it to 2.
        parallel_args = ["--tp", str(plan["tp"])] if self.args.cards is not None and len(cards) == 1 else plan["args"]
        family = strata.MULTI_FILE_FAMILIES[self.FAMILY]
        args = ["--pack", str(pack), "--max-context", str(window), "--eos", "1", "--vision", "on" if mmproj else "off",
                "--dspark", "auto", "--dspark-conf", "0.65", *strata.dsv41_prefill_chunk_args(cards, self.ram()),
                *parallel_args, *self.vision_reserve(mmproj, plan)]
        # No `drafting` key here: this start's drafter is the DSpark, not the drafter that key chooses.
        # strata_control/drafting.py leaves a model it was not made for with its own flags (DeepSeek is not
        # one of its families), so a choice written here would say something about a drafter this start
        # does not use.
        cfg = {"exe": str(exe), "args": args, "cwd": str(self.home), "tokenizer": str(pack / "tokenizer"),
               "model_name": self.args.name or family["name"], "arch": family["arch"], "log": str(self.work / "engine.log"),
               "lib_dirs": lib_dirs, "port": self.args.port, "engine_ready_s": 3600}
        env = strata.dsv41_config_env(cards)
        if env:
            cfg["env"] = env
        numbers = [card["index"] for card in cards]
        cfg["gpu"] = numbers if len(numbers) > 1 else numbers[0]
        if len(numbers) > 1:
            cfg["gpus_asked"] = True
        path = self.write_config(cfg)
        for line in plan.get("lines") or []:
            print(f"[strata] {line}", flush=True)
        print(f"[strata] {name} (DeepSeek-V4.1-Flash), context {window}, cards {numbers}, "
              f"pictures {'on' if mmproj else 'off'}: {path}", flush=True)
        return path

    def vision_reserve(self, mmproj: Path | None, plan: dict) -> list[str]:
        """The VRAM each card keeps free for the picture reader's work, as Strata's setup writes it last in the engine's arguments
        (dsv41_vision_reserve_args: --reserve-mib 900 with pictures on a card of its own memory, 0.2.10 on): a picture turn takes the
        tower's buffers from what the experts leave. A Strata before the rule wrote none, and none is written."""
        rule = getattr(self.deepseek(), "dsv41_vision_reserve_args", None)
        return list(rule("on" if mmproj else "off", False, plan)) if rule else []

    def reused(self, made: dict) -> bool:
        """The last start made its pack from the same files with the same engine."""
        try:
            return json.loads((self.work / self.MADE).read_text(encoding="utf-8")) == made
        except (OSError, ValueError):
            return False


class Qwen4Launch(StrataLaunch):
    """One start of a .strata build of Qwen4-35B-A3B (Compact, Balanced, Ultra: Strata's own quantization) on the program Strata runs it
    on (epic #527): strata-q4-lite up to Strata v0.2.31 (Qwen4Route), its main engine `strata` from v0.2.32 (Qwen4MainRoute, #713) —
    the program the package strata installed beside its version (#544), the files the library keeps in the build's own folder (#529:
    the PLE table, the Loop file and tokenizer/ beside the .strata), the config Strata's setup.py writes for a .strata build on an
    NVIDIA card, and Strata's same server started in this process's place, told where the program is. Strata's own tables and
    functions name the program, its arguments and the build's key (its qwen4_family): the launcher keeps no table of flags of its own.
    Nothing is downloaded; what is made is what Strata's route needs (the tokenizer, or the main engine's files); a file the build's
    folder lacks is refused by name.

    The config's model_name is the build's key: Strata's server reads the build from it, and under another name it drops the Loop
    without a word (Strata #8403). The cell's own name is an alias the server answers to as well (Strata #297).

    What setup does that a start does not: download (the caravan's library brings the files), the fit advice (the controller weighs a
    cell's memory), the draft layer (MTP) and pictures (the Vision shard), several cards, AMD and a Mac."""

    FAMILY = "qwen4"
    #: The first Strata with strata-q4-lite and its Qwen4 family (2026-12-04): the version a refusal asks for. The package's step that
    #: installs the program names the same version to a person (engines/strata/engine.toml, its last [[install]]).
    FIRST = "v0.2.26"
    #: What a start reads of Strata's own package, by module: a Strata without one of them is refused by that name before a file is read.
    NEED = {"qwen4_family": ("SHAPE", "STRATA_PROGRAM", "QWEN4_STRATA_ENGINE_MIN", "MODEL_FILES", "PLE_KINDS", "LOOP_FILE", "TOKENIZER_DIR",
                             "TOKENIZER_FILES", "ARCH", "DEFAULT_CONTEXT", "DEFAULT_EFFORT", "EFFORT_CONFIG_KEY", "LOOP_CONFIG_KEY",
                             "LOOP_DIRECT_CONFIG_KEY", "build_of_file", "model_key", "exe_reference", "engine_args", "engine_has_program",
                             "find_file", "ple_file", "loop_ready"),
            "shape_engine": ("installed",),
            "engine_component": ("ENV_DIR", "program_path")}
    #: And of its setup.py: the step that makes the tokenizer the server reads.
    SETUP_NEEDS = ("qwen4_tokenizer_dir",)
    #: The variable the controller's start tells the requests the build holds at once by (#580): the count its figure of the card counts,
    #: by Strata's own rule over the card Strata reads. The config says it as Strata's `parallel`, which its server takes over its own
    #: choice (serve/qwen4_kind.py, _requested_parallel, at v0.2.28). Unset, Strata chooses at its start, as before.
    PARALLEL_ENV = "CARAVAN_STRATA_PARALLEL"
    #: The card a caravan Strata cell runs on, as Strata's rules name it: NVIDIA's (the scout gives the cell one, gpu()). Strata is asked
    #: by it which program runs a build and what that program needs.
    BACKEND = "cuda"

    def __init__(self, args: argparse.Namespace, env: dict | None = None, meminfo: Path = StrataLaunch.MEMINFO,
                 clock=time.monotonic):
        super().__init__(args, env, meminfo)
        self.qwen4_family = None
        self.shape_engine = None
        self.engine_component = None
        #: The seconds the log says Strata's conversion took are read from it: a parameter, so a test says what they were.
        self.clock = clock

    def default_window(self) -> int | None:
        """None: Strata's default window for Qwen4 is read from Strata itself, in window()."""
        return None

    def qwen4(self):
        """Strata's Qwen4 family (strata_control.qwen4_family), read with the two modules beside it a start reads (shape_engine,
        engine_component), every name of NEED and SETUP_NEEDS checked first: a Strata without one is refused by it — a Strata before
        0.2.26 has no qwen4_family at all."""
        if self.qwen4_family is None:
            setup = self.strata()
            read, missing = {}, []
            for module, names in self.NEED.items():
                try:
                    read[module] = importlib.import_module(f"strata_control.{module}")
                except ImportError:
                    missing.append(f"strata_control.{module}")
                    continue
                missing += [f"{module}.{name}" for name in names if not hasattr(read[module], name)]
            missing += [f"setup.{name}" for name in self.SETUP_NEEDS if not hasattr(setup, name)]
            if missing:
                raise self.Refusal(f"this Strata has no {missing[0]}: Qwen4-35B-A3B needs Strata {self.FIRST} or newer — install it on /engines")
            self.shape_engine, self.engine_component = read["shape_engine"], read["engine_component"]
            self.qwen4_family = read["qwen4_family"]
        return self.qwen4_family

    def window(self) -> int:
        """The window asked for, else Strata's default for Qwen4. Strata's engine_args keeps it within what the build takes."""
        return self.args.context or self.qwen4().DEFAULT_CONTEXT

    def unkept(self) -> None:
        """What the cell asks for that Strata's config of a .strata build does not carry, refused by name rather than dropped: a draft
        layer (Qwen4's is a file of its own in that config, not the Flash-Next layer the caravan names) and a VRAM reserve (Strata's
        arguments of the build name none: strata-q4-lite keeps its own)."""
        if self.args.mtp:
            raise self.Refusal(f"the caravan does not hand Qwen4-35B-A3B a draft layer yet: the cell names {self.args.mtp} — start it with none")
        if self.args.vram_reserve_mib:
            raise self.Refusal(f"the caravan does not hand strata-q4-lite a VRAM reserve yet: the cell asks for {self.args.vram_reserve_mib} "
                               f"MiB — start it with none")

    def requests(self) -> int | None:
        """The requests the start tells (PARALLEL_ENV), None where it tells none. A word that is no count of 1 or more is refused by
        name: a server that held more requests than its card was weighed by would take the room the controller gave another cell."""
        said = self.env.get(self.PARALLEL_ENV, "")
        if not said:
            return None
        if not (said.isascii() and said.isdigit()) or int(said) < 1:
            raise self.Refusal(f"{self.PARALLEL_ENV}={said} is no count of requests: the controller tells 1 or more")
        return int(said)

    def route(self, build: str) -> Qwen4Route:
        """How this Strata runs the build on an NVIDIA card, by its own rule (Qwen4MainRoute.takes): on its main engine where its
        uses_main_converter says so — for every .strata build on such a card from v0.2.32 (ONE ENGINE, Strata's owner, 2026-12-14: that
        package holds no strata-q4-lite any more) —, on strata-q4-lite otherwise: v0.2.26 to v0.2.29, which have no such rule, and
        v0.2.30 and v0.2.31, whose rule is an older one, by the card's size, and which have no tier_engine_ready. Those get the line of
        before #713, word for word."""
        if Qwen4MainRoute.takes(self.qwen4(), build, self.BACKEND):
            return Qwen4MainRoute(self, build)
        return Qwen4Route(self, build)

    def components(self, route: Qwen4Route) -> Path:
        """The version's folder of components, beside its Terminal: the package strata's last step installs the route's program there
        (#544). Checked by Strata's own reading of what is installed, the packages' manifests: the newest holds the program, at
        QWEN4_STRATA_ENGINE_MIN or newer, and is what the route needs of it besides (route.ready). The server checks every file's SHA-256
        and the signature at its start."""
        family = self.qwen4()
        components = self.home.parent / "components"
        have = self.shape_engine.installed(family.SHAPE, components)
        newest = have[-1] if have else None
        program = route.program()
        if newest is None or not self.engine_component.program_path(newest.exe, program).is_file():
            raise self.Refusal(f"this Strata has no {program}, the program of Qwen4-35B-A3B, in {components}: install Strata "
                               f"{route.FIRST} or newer on /engines (a version installed without it: remove it there and install it again)")
        if family.engine_has_program(components, program) is not True:
            raise self.Refusal(f"{program} {newest.version} in {components} is older than {family.QWEN4_STRATA_ENGINE_MIN}, "
                               f"the first that runs Qwen4-35B-A3B's .strata builds: install Strata {route.FIRST} or newer on /engines")
        route.ready(components, f"{program} {newest.version}")
        return components

    def build(self) -> tuple[Path, str]:
        """The build's .strata file and the build it is (Compact, Balanced, Ultra), by the file's name: the only way Strata tells them."""
        family = self.qwen4()
        model = Path(self.args.model).expanduser()
        if not model.is_file():
            raise self.Refusal(f"the model's file is not here: {model}")
        build = family.build_of_file(model)
        if build is None:
            raise self.Refusal(f"Strata does not know the file {model.name}: it runs Qwen4-35B-A3B's .strata builds by their names "
                               f"({', '.join(family.MODEL_FILES.values())})")
        return model, build

    def ple_table(self, model: Path) -> Path:
        """The build's PLE table, the n-gram embeddings the program reads beside it: the first of Strata's kinds, in its order, found
        beside the build at the size Strata pins (its find_file), so a file cut short is not taken."""
        family = self.qwen4()
        names = [family.ple_file(kind) for kind in family.PLE_KINDS]
        found = [path for path in (family.find_file(name, model) for name in names) if path is not None]
        if not found:
            raise self.Refusal(f"the PLE table of {model.name} is not beside it: {model.parent} has no {' or '.join(names)} of its pinned "
                               f"size — download the build's files on /hf")
        return found[0]

    def loop_file(self, model: Path, build: str) -> Path | None:
        """The Loop file the start hands Strata: none with Loop off, as Strata's setup names it only with Loop on; with Loop on, the file
        beside the build at its pinned size. Refused when Strata does not run Loop for the build on an NVIDIA card (its loop_ready):
        its server, asked the same, would start without the Loop the cell asked for."""
        if self.args.loop != "on":
            return None
        family = self.qwen4()
        if not family.loop_ready(build):
            raise self.Refusal(f"this Strata does not run Loop for Qwen4-35B-A3B {build} on an NVIDIA card: start the cell with Loop off")
        found = family.find_file(family.LOOP_FILE, model)
        if found is None:
            raise self.Refusal(f"the Loop file of {model.name} is not beside it: {model.parent} has no {family.LOOP_FILE} of its pinned "
                               f"size — download the build's files on /hf, or start the cell with Loop off")
        return found

    def tokenizer(self, model: Path) -> Path:
        """The tokenizer the server reads (vocab.json, the converted tokenizer.json, the chat template), made by setup.py's own step
        from the four files beside the build (its tokenizer/ folder, #529) into the cell's scratch folder, where the next start finds
        it made. `own`: Strata downloads none of them, as for a person's own files."""
        family = self.qwen4()
        try:
            made = self.strata().qwen4_tokenizer_dir(model, self.work / family.TOKENIZER_DIR, None, own=True)
        except Exception as exc:  # noqa: BLE001 — any failure of Strata's step is "cannot make it", in one line
            raise self.Refusal(f"Strata cannot make the tokenizer of {model.name}: {exc}")
        if made is None:
            raise self.tokenless(model)
        return Path(made)

    def tokenless(self, model: Path) -> StrataLaunch.Refusal:
        """The refusal of a build whose tokenizer files Strata does not find beside it, whichever route was to read them."""
        family = self.qwen4()
        return self.Refusal(f"Strata finds no tokenizer for {model.name} in {model.parent / family.TOKENIZER_DIR}: it needs "
                            f"{', '.join(family.TOKENIZER_FILES)} there, at the sizes and SHA-256 Strata pins — download the build's "
                            f"files on /hf")

    def config(self) -> Path:
        """Everything above, written as Strata's server reads it: the config Strata's setup.py writes for a .strata build on the route's
        program (Qwen4Route.parts, Qwen4MainRoute.parts), with the cell's port, card, scratch folder and name, and the requests its start
        tells. The route's files are made last, once every check has passed."""
        self.unkept()
        requests = self.requests()
        family = self.qwen4()
        model, build = self.build()
        route = self.route(build)
        components = self.components(route)
        ple = self.ple_table(model)
        loop = self.loop_file(model, build)
        gpu = self.gpu()
        self.work.mkdir(parents=True, exist_ok=True)
        parts = route.parts(model, ple, loop)
        effort = family.DEFAULT_EFFORT
        cfg = {
            "exe": parts.exe,
            "args": parts.args,
            "cwd": str(self.home),
            "tokenizer": str(parts.tokenizer),
            "model_name": family.model_key(build),
            "arch": family.ARCH,
            "log": str(self.work / "engine.log"),
            # The program's package names its own libraries, and the server puts them first (with_component_engine).
            "lib_dirs": [],
            "port": self.args.port,
            "gpu": gpu,
            # As setup writes it for a .strata build: Qwen4's own draft layer is a key of its own, which the cell does not name.
            "drafting": "off",
            family.EFFORT_CONFIG_KEY: effort,
            # Setup's rule beside the effort it writes: thinking is off only with the effort off.
            "thinking": "off" if effort == "off" else "on",
        }
        if parts.env is not None:
            cfg["env"] = parts.env
        if loop is not None:
            cfg[family.LOOP_CONFIG_KEY] = str(loop)
            cfg[family.LOOP_DIRECT_CONFIG_KEY] = True
        if requests is not None:
            cfg["parallel"] = requests
        if self.args.name:
            cfg["aliases"] = [self.args.name]
        self.env[self.engine_component.ENV_DIR] = str(components)
        path = self.write_config(cfg)
        print(f"[strata] Qwen4-35B-A3B {build} on {route.program()}, Loop {'on' if loop else 'off'}: {path}", flush=True)
        return path


class RouteParts:
    """What a config of a .strata build of Qwen4 says differently by the program that runs it: the program (`exe`, a reference the server
    resolves in the version's components), its arguments, the tokenizer's folder, and the environment the server gives the program —
    None where Strata's config for the route has no `env` at all (strata-q4-lite's), which is not an empty one."""

    def __init__(self, exe: str, args: list[str], tokenizer: Path, env: dict | None = None):
        self.exe, self.args, self.tokenizer, self.env = exe, args, tokenizer, env


class Qwen4Route:
    """A .strata build of Qwen4-35B-A3B on strata-q4-lite, the standalone program Strata v0.2.26 to v0.2.31 run it on with an NVIDIA
    card (v0.2.30 and v0.2.31 too, whose older rule is not asked: Qwen4MainRoute.takes): straight from the .strata file, with the tokenizer setup's own step makes into the cell's scratch folder (install_qwen4, step
    7, v0.2.28). Why a class beside Qwen4Launch: the program, what it needs of its package and the config's parts it decides are one
    fact per route, and Qwen4MainRoute says them otherwise; the launcher asks the route instead of asking which route it is."""

    #: The first Strata with this route: the version a refusal asks for.
    FIRST = Qwen4Launch.FIRST

    def __init__(self, launch: Qwen4Launch, build: str):
        self.launch, self.build = launch, build
        self.family = launch.qwen4()

    def program(self) -> str:
        """The program of the version's components that runs the build."""
        return self.family.STRATA_PROGRAM

    def ready(self, components: Path, engine: str) -> None:
        """What the route needs of the newest package `engine` in `components` beyond its program at its version: nothing here."""

    def parts(self, model: Path, ple: Path, loop: Path | None) -> RouteParts:
        """The program's reference and arguments as Strata's setup writes them for strata-q4-lite (exe_reference, engine_args), and the
        tokenizer made in the cell's scratch folder."""
        family, launch = self.family, self.launch
        return RouteParts(family.exe_reference(self.build),
                          family.engine_args(model, ple=ple, loop=loop, ctx=launch.window(), kv=launch.args.kv),
                          launch.tokenizer(model))


class Qwen4MainRoute(Qwen4Route):
    """A .strata build of Qwen4-35B-A3B on Strata's main engine `strata`, where Strata v0.2.32 and newer run it with an NVIDIA card (ONE
    ENGINE: that package holds no strata-q4-lite). The engine reads the build's experts from the .strata file in place and its dense
    half from a GGUF Strata converts once, with the engine pack and the experts' profile beside it: setup.py's qwen4_main_prepare
    (v0.2.33) makes them in the cell's scratch folder, main/<build>/, and the config is the one its qwen4_main_prepare_if_needed writes.

    Strata's own rules decide everything about those files: whether there is room (its main_disk_check, run before anything is written:
    what it writes and 5 GB more), and whether what is there is current (the GGUF's stamp names the .strata's size and digest, the pack
    has its mark) — so the next start of the build on the same Strata finds them made and writes nothing, as the pack of a Flash-Next
    cell is kept. The scratch folder is the cell's own: kept with the cell's models when the cell caches them; a cell that does not gets
    a new one, and converts at every start (docs/strata-models.md). The draft layer and pictures are not converted: the caravan hands Qwen4
    neither (Qwen4Launch.unkept). Nothing is installed: setup's qwen4_ensure_zstd would install zstandard with pip, so its absence is
    refused first."""

    #: The first Strata whose NVIDIA package runs Qwen4 on its main engine: the version a refusal asks for.
    FIRST = "v0.2.32"
    #: Strata's rule that names a build's route, and the name that came with ONE ENGINE in FIRST. v0.2.30 and v0.2.31 have the rule
    #: already, an older one by the card's size that sends a build the card cannot hold to their main route, but not the name: their
    #: Qwen4 stays on strata-q4-lite, as before #713, and their rule is not asked (it reads the card, and a folder of components that is
    #: not the version's: STRATA_COMPONENTS_DIR is named only at the start).
    RULE, SINCE = "uses_main_converter", "tier_engine_ready"
    #: What the route reads of Strata's qwen4_family beyond Qwen4Launch.NEED, and of its setup.py: a Strata without one is refused by
    #: that name before a file is written.
    NEED = ("program_for", "tier_engine_ready", "main_paths", "main_disk_need_bytes", "main_engine_args", "MAIN_ENV", "QWEN4_ON_MAIN_ENV")
    SETUP_NEEDS = ("qwen4_tokenizer_raw", "qwen4_main_prepare")
    #: The modules of Strata's Python its conversion reads the .strata with (v0.2.33's requirements.txt pins zstandard 0.25.0).
    MODULES = ("zstandard",)

    @classmethod
    def takes(cls, family, build: str, backend: str) -> bool:
        """Does this Strata run the build on its main engine, by its own rule, asked only of a Strata of ONE ENGINE (SINCE)? Either
        name absent is that answer: no."""
        if getattr(family, cls.SINCE, None) is None:
            return False
        rule = getattr(family, cls.RULE, None)
        return rule is not None and bool(rule(build, backend))

    def __init__(self, launch: Qwen4Launch, build: str):
        super().__init__(launch, build)
        self.setup = launch.strata()
        missing = [f"qwen4_family.{name}" for name in self.NEED if not hasattr(self.family, name)]
        missing += [f"setup.{name}" for name in self.SETUP_NEEDS if not hasattr(self.setup, name)]
        if missing:
            raise StrataLaunch.Refusal(f"this Strata has no {missing[0]}: Qwen4-35B-A3B on its main engine needs Strata {self.FIRST} or "
                                       f"newer — install it on /engines")
        self.paths = self.family.main_paths(launch.work, build)

    def program(self) -> str:
        return self.family.program_for(self.build, Qwen4Launch.BACKEND)

    def ready(self, components: Path, engine: str) -> None:
        """The engine declares the main route, by Strata's own reading of its manifest (tier_engine_ready): an engine of before would
        not load the build."""
        if self.family.tier_engine_ready(self.build, Qwen4Launch.BACKEND, components) is not True:
            raise StrataLaunch.Refusal(f"{engine} in {components} is not ready for Qwen4-35B-A3B's .strata builds on Strata's main engine "
                                       f"(its tier_engine_ready: the engine's manifest does not declare strata_on_main): install Strata "
                                       f"{self.FIRST} or newer on /engines")

    def parts(self, model: Path, ple: Path, loop: Path | None) -> RouteParts:
        """The main engine's files made (prepare), then the config's parts as qwen4_main_prepare_if_needed writes them: the program's
        reference with the main route asked for by name, its arguments over the converted files, the tokenizer of the engine pack, and
        Strata's environment of the route."""
        self.prepare(model, ple)
        family, launch = self.family, self.launch
        return RouteParts(family.exe_reference(self.build, Qwen4Launch.BACKEND, env={family.QWEN4_ON_MAIN_ENV: "1"}),
                          family.main_engine_args(self.paths, ple, ctx=launch.window(), kv=launch.args.kv, loop=loop, build=self.build,
                                                  backend=Qwen4Launch.BACKEND),
                          self.paths["pack"] / "tokenizer",
                          dict(family.MAIN_ENV))

    def lacking(self) -> list[str]:
        """The modules of MODULES Strata's Python cannot import."""
        missing = []
        for name in self.MODULES:
            try:
                importlib.import_module(name)
            except ImportError:
                missing.append(name)
        return missing

    def prepare(self, model: Path, ple: Path) -> None:
        """Strata's preparation of the build for its main engine, said in the cell's log: where, what Strata counts it writes at most,
        then what it wrote and how long it took — nothing, on a start that finds it made. Every way it stops is one refusal naming the
        folder: no room (Strata's words: what it needs, what is free), a step that failed (its lines above), a file the config names
        and Strata did not make."""
        launch, folder, build = self.launch, self.paths["dir"], self.build
        lacking = self.lacking()
        if lacking:
            raise StrataLaunch.Refusal(f"Strata's Python has no {lacking[0]}, which its conversion for the main engine reads the .strata "
                                       f"file with: a start installs nothing — install Strata again on /engines")
        try:
            tok = self.setup.qwen4_tokenizer_raw(model, launch.work / self.family.TOKENIZER_DIR, own=True)
        except Exception as exc:  # noqa: BLE001 — any failure of Strata's step is "cannot find it", in one line
            raise StrataLaunch.Refusal(f"Strata cannot read the tokenizer of {model.name}: {exc}")
        if tok is None:
            raise launch.tokenless(model)
        most = self.family.main_disk_need_bytes(build, mtp=False, vision=False)
        print(f"[strata] preparing Qwen4-35B-A3B {build} for Strata's main engine in {folder}: up to {most / 1e9:.1f} GB, made once for "
              f"this folder", flush=True)
        before, began = MadeFiles(folder), launch.clock()
        try:
            done = self.setup.qwen4_main_prepare(self.paths, model, ple, tok, build=build)
        except SystemExit as exc:
            raise StrataLaunch.Refusal(f"Strata could not prepare Qwen4-35B-A3B {build} for its main engine in {folder}: it stopped with "
                                       f"exit {exc.code}, its lines above say why")
        except Exception as exc:  # noqa: BLE001 — a tool, the disk or Strata's own refusal to acquire: one line, not a traceback
            raise StrataLaunch.Refusal(f"Strata could not prepare Qwen4-35B-A3B {build} for its main engine in {folder}: {exc}")
        if not done.get("ok"):
            if done.get("reason") == "disk":
                raise StrataLaunch.Refusal(f"Strata has no room to prepare Qwen4-35B-A3B {build} for its main engine in {launch.work}: "
                                           f"{done.get('message')}")
            raise StrataLaunch.Refusal(f"Strata could not prepare Qwen4-35B-A3B {build} for its main engine in {folder}: "
                                       f"{done.get('message') or done.get('reason')}")
        for path in (self.paths["gguf"], self.paths["profile"], self.paths["pack"] / "native_experts.txt",
                     self.paths["pack"] / "tokenizer" / "vocab.json"):
            if not path.is_file():
                raise StrataLaunch.Refusal(f"Strata's files for its main engine in {folder} are incomplete: no {path}")
        count, size = MadeFiles(folder).written_since(before)
        took = launch.clock() - began
        if count:
            print(f"[strata] prepared in {took:.0f} s: {count} files, {size / 1e9:.1f} GB written in {folder}", flush=True)
        else:
            print(f"[strata] prepared already: nothing written in {folder} ({took:.0f} s)", flush=True)


class MadeFiles:
    """The files under a folder, by their size and time: what a step wrote is what differs after it. Strata's qwen4_main_prepare says
    whether it succeeded, not what it made again — its own rules decide that —, so the log's account is read from the folder."""

    def __init__(self, folder: Path):
        self.stamps = {}
        if folder.is_dir():
            for path in folder.rglob("*"):
                if path.is_file():
                    st = path.stat()
                    self.stamps[path] = (st.st_size, st.st_mtime_ns)

    def written_since(self, before: MadeFiles) -> tuple[int, int]:
        """How many files are new or changed since `before`, and their bytes."""
        changed = [path for path, stamp in self.stamps.items() if before.stamps.get(path) != stamp]
        return len(changed), sum(self.stamps[path][0] for path in changed)


class LaunchArguments:
    """Help observes the installed server without reading a model, allocating memory or starting a cell."""

    @staticmethod
    def help(words: list[str]) -> int:
        args = StrataLaunch.parser().parse_args(["0", "unused", *[word for word in words if word != "--engine-help"]])
        print(StrataLaunch.parser().format_help())
        server = Path(args.strata_home).expanduser() / "serve" / "server.py"
        if not server.is_file():
            print(f"strata: server help is unavailable: {server}", file=sys.stderr)
            return 1
        try:
            return subprocess.run([sys.executable, str(server), "--help"], timeout=30, check=False).returncode
        except (OSError, subprocess.TimeoutExpired) as exc:
            print(f"strata: server help failed: {exc}", file=sys.stderr)
            return 1


def main(argv: list[str] | None = None) -> int:
    """Why a function: the entry point the launcher runs — it only parses and
    hands over to the family's start."""
    words = list(sys.argv[1:] if argv is None else argv)
    if "--engine-help" in words:
        return LaunchArguments.help(words)
    args, extra = StrataLaunch.parser().parse_known_args(words)
    args.extra = extra[1:] if extra[:1] == ["--"] else extra
    if args.context is not None and args.context <= 0:
        print("strata: --context must be a positive number of tokens", file=sys.stderr)
        return 2
    if args.loop == "on" and args.family != Qwen4Launch.FAMILY:
        print(f"strata: Loop is Qwen4-35B-A3B's (--family {Qwen4Launch.FAMILY}): --family {args.family} has none", file=sys.stderr)
        return 2
    start = {DeepSeekLaunch.FAMILY: DeepSeekLaunch, Qwen4Launch.FAMILY: Qwen4Launch}.get(args.family, StrataLaunch)
    try:
        start(args).start()
    except StrataLaunch.Refusal as exc:
        print(f"strata: {exc}", file=sys.stderr, flush=True)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
