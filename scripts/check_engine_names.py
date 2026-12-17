#!/usr/bin/env python3
"""Guard: no engine's id in the caravan's own code (issue #231, epic #220).

Since 2026-11-30 every engine is a package of the catalog, `engines/<id>/engine.toml` (docs/engine-packages.md), and what the caravan
knows of an engine it is meant to read there. Code of the caravan's own that names an engine by its id is that engine written into the
program a second time, and the epic's acceptance is the opposite: an engine added by link, with not a line about it in the caravan. So
the guard reads the code of rust/, static/js/ and cells/ for the ids of the catalog (the names of its folders, read from engines/ and
never written here: a package that lands in the catalog is guarded from that day), and the code that still names one is listed in
STILL_NAMED with why. The epic is done when that list is empty.

What counts as naming an engine. Eight ids are plain English words too (translate, transcribe, whisper, prism, seamless, strata,
basalt, moonshine), and a guard that drowns in false hits is read past, while one that misses `"vllm"` in a match arm is decoration.
Decided, with the reason:
1. Code, not prose. Comments and docstrings are left out (scripts/_code_words.py reads each language); what a string literal holds is
   code, even a sentence, because it reaches the operator or a machine: a label, a log line, a launcher's name.
2. The id as a whole word, spelled as the catalog spells it: lowercase, between characters that are not letters or digits, its `-`
   written `-` or `_`. `"vllm"`, `run_strata.sh`, `strata:live_tok_s`, `--strata-home`, `run_lfm_audio.sh` name an engine.
3. An identifier names one only when it IS the id (`vllm`, `strata_ds`): a JS key `vllm:`, a property `.strata`, a module
   `mod prism;`. A longer name that holds the id (`whisper_model`, `WhisperRunner`, `translateByPath`, a library's method
   `transcribe_without_streaming`) is a name of some code about the engine, or a verb; that code names the id as data where it matters,
   and is caught there. Counting every part of every name made 2407 hits in 139 files, against the id's 1015 in 120 (measured
   2026-11-30). Capitalised words are not the id either: `Whisper` in a sentence is a display name, `STRATA_KV` a config field.
4. A word written before `(` is a call, not an id: CSS `translate(…)`, a canvas's `ctx.translate(…)`, a function defined or called.
   An id is data that a branch compares or a table looks up, and data is not called.
5. A word of the job vocabulary (contract/model_jobs.json) that holds an id is one word: `speech-translate` is a job, not the engine
   `translate` with a prefix. The job `translate` itself is the same word as the engine `translate`, and nothing in the letters tells
   the two apart: a line where the word is the job is listed in HOMONYMS, with what it means there.
6. Tests and fixtures are outside: a test names the engine it tests on purpose. A Rust file is read up to its block of tests (as
   scripts/_rust_source.py cuts it), and a file a `#[cfg(test)]` module declaration names is all tests; so are a crate's tests/,
   benches/ and tables/, and fixtures/ anywhere.

Two lists — each entry must still find what it excuses, or the guard is red until the entry goes:
- STILL_NAMED: code that names an engine today. An entry names the file, the ids it names and why the name is still there, with what
  takes it away. With `at`, only the lines that hold one of its pieces are excused (a single branch); without, the whole file (a file
  that is one engine's runner). A dictionary (the six of static/js/i18n/, field_help.json) is excused by its keys: an entry for each
  id, with the keys whose words name it, so that a new key that names an engine is red (#442). A key is written with what stands
  before it in the file, ` RUNNER:` in a script and `"RUNNER":` in JSON: `RUNNER:` alone is the end of `SPEC_RUNNER:` as well. A new
  id in an excused file, a new file that names an engine, an id or a piece that no longer finds anything: each is red.
- HOMONYMS: lines where an id's letters mean something else (the job translate, the page's function translate, a rock in a picture's
  shader). These are not engine names and stay when STILL_NAMED is empty; each says what the word means there, line by line, so that a
  branch on the engine cannot hide among them.

An entry of STILL_NAMED whose reason begins «навсегда:» (FOREVER) names an engine for good: no field of the format will take the name
away (a guide's worked example is the package its pictures show). Its reason says why after the word, or the guard is red. The guard's
line counts these apart from the working ones (#363): the epic is done when no working exception is left and the permanent ones are
named by their number, so that a list down to its permanent entries says there is nothing left to melt, and a working one is not
counted as if it would stay.

Both lists only melt: the ratchet's other half. An exception is one (file, id) pair a list excuses — a homonym is one too, for a
branch on the engine written as a homonym would pass as one. Within the tree alone an exception added with the code it excuses is
green, so the guard holds both lists to the ones the change started from — STILL_NAMED and HOMONYMS of this very file at the base of
the change, read from git without running it — and each of these is red:
- a pair the base did not excuse: a new exception;
- a pair the base excused on some lines (`at`) and the list now excuses in the whole file, or on more lines than the base did: an
  exception made wider. A piece whose words change with the same count is not wider: a line rewritten in a refactor;
- the base itself unreadable, in a merge request's pipeline, where it must be readable.
A file moved with its names is not a new exception: its entry says `was`, the path it had in the base, a file that is gone from the
tree, or still there when no entry of the list excuses it any more and no other entry says the same `was` (a class cut out of a file
takes its names with it); the base's pairs of that path are carried to the new one, no wider than they were. Splitting a file in two still takes one more
exception, and is red: such a change keeps the names in one file or takes them out.
The base: `--base-file PATH`, a copy of this file to hold the list to (the self-test's); else, in a merge request's pipeline, the commit
GitLab gives as its base (CI_MERGE_REQUEST_DIFF_BASE_SHA); in a branch pipeline (e.g. during rollback), HEAD's first parent, for
the fork point from origin/main is HEAD itself there and would hold the list to itself; else the fork point of HEAD and origin/main.
In a pipeline the base must be read, or the guard is red. Out of git (a copy of the tree), without origin/main, or with a base that
had no guard yet, the ratchet is not checked, and the guard's line says so and why. The guard's line is printed in the CI job's log
(.gitlab-ci.yml prints a passing script's last line): «ok» alone would not tell a ratchet held to its base from one held to nothing.
So a new line that says the job translate as a literal is red as well: it reads the word from the job vocabulary
(contract/model_jobs.json) or from the code that already read it, and the vocabulary stays one fact in one place.

Fails on: an id named outside both lists; an entry that excuses nothing any more, or names an id the file no longer names; an entry
for a file the guard does not read; a file of a kind it cannot read; an empty catalog; a new or wider exception than the base's; a
`was` that names a file still there and still excused, or that another entry says too.
Negative self-test: scripts/test_guards_fail.py.

Run: python3 scripts/check_engine_names.py [--base-file PATH]
"""
import argparse
import ast
import json
import os
import re
import subprocess
import sys
from pathlib import Path
from typing import NamedTuple

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(Path(__file__).resolve().parent))
from _code_words import CodeWords  # noqa: E402
from _rust_source import RustSource  # noqa: E402

#: The trees whose code is the caravan's own.
TREES = ("rust", "static/js", "cells")

#: The word a reason of STILL_NAMED begins with when the name stays for good (see the docstring): counted apart from the working ones.
FOREVER = "навсегда:"


class StillNamed(NamedTuple):
    """Code that still names engines: the file, the ids it names (space-separated), why the name is still there and what takes it
    away; `at`, the pieces of the lines it names them on — with none, anywhere in the file; `was`, the path the file had at the base
    of the change, when it moved with its names."""

    path: str
    engines: str
    why: str
    at: tuple = ()
    was: str = ""

    def ids(self):
        return self.engines.split()

    def forever(self):
        """Whether the name stays for good: the reason begins with FOREVER, and says why after it."""
        return self.why.startswith(FOREVER)


class Homonym(NamedTuple):
    """Lines where an id's letters mean something else: the file, the words (space-separated), what they mean there, and the pieces of
    the lines; `was`, as STILL_NAMED's."""

    path: str
    words: str
    means: str
    at: tuple
    was: str = ""

    def ids(self):
        return self.words.split()


class Why:
    """Why a name is still there, and what takes it away: each said once, for the entries that share it."""

    RULES_LINE = ("a class of rules builds its package's start line in code and stays for the engine's model checks and memory: the "
                  "`strata`, `strata-ds` and `vllm` packages name no [start] line and get none (#402 and #403 closed as not needed "
                  "06.12.2026), so the class keeps the line")
    REGISTRY = ("the runners' registry: it takes each package's row by the id, and seven ids of the catalog still stand here. Only "
                "Basalt's and GR00T's start lines moved to the packages' [start] (#399 and #400, merged 04.12 and 06.12.2026); the "
                "other five are still built by a class (#402, #403 and #404 closed as not needed 06.12.2026), "
                "and `llama-server` stays the runner of a config that names none. No field takes these names away: #382 closed as not "
                "needed 06.12.2026 — no order of tabs, no default engine; of the memory rules #412 and #413 closed the same day, "
                "#409–#411 were merged")
    DEFAULT = ("`llama-server` is the runner of a config that names none: the format gets no field for a default engine (#382 closed "
               "as not needed 06.12.2026)")
    FORM = ("the cell form's rows by runner: Strata's drafts, the marks of transcribe.cpp and vLLM, the panels of a runner's own "
            "fields, the default runner — the form keeps them, the format gets no field saying a runner's tab or its panel (#407 "
            "closed as not needed 06.12.2026). The model list's rows of whisper, Moonshine and NLLB left for the packages' tables of "
            "models (#440)")
    NODE = ("the board's node of a cell, by runner: its name and the row of a vLLM cell, the label of NLLB's chip — the node reads the "
            "package's words and line and keeps these rows, the format gets no field for them (#407 closed as not needed 06.12.2026); "
            "PrismML's binary of before stays on the board by the owner's word of 07.12.2026 (#431 closed as not needed). A cell of "
            "whisper or Moonshine is named by its package's table of models since #440")
    LLAMA_BEFORE = ("the llama.cpp of before — ~/llama.cpp, its builds and their update job, the `llama-server` binary it runs: the "
                    "controller starts nothing on it since #424 (merged 06.12.2026), and its code stays in the scout, on the controller, "
                    "on the board and on /engines by the owner's word of 07.12.2026 (#425, #426 and #431 closed as not needed)")
    LLAMA_TREE = ("where llama.cpp's server lies in a version's folder and in PrismML's release: the format has no field for where a "
                  "version's server lies and gets none (#404 closed as not needed 06.12.2026), so the class says the path")
    VLLM_BEFORE = ("the vLLM venv of before (~/vllm-venv), its update job, its routes (/api/vllm, /api/fleet/vllm) and its panel on "
                   "/system: machines still run on it, and by the owner's word of 07.12.2026 the code serving them stays in the scout, "
                   "on the controller and on /system (#425, #426 and #432 closed as not needed)")
    PRISM_BEFORE = ("PrismML's runtime of before: the archive picked by platform, fetched at a cell's first start, the arguments checked "
                    "by its help — machines still run on it, and by the owner's word of 07.12.2026 the runtime stays in the scout and on "
                    "the controller (#425, #426 and #431 closed as not needed). The format gets no archive by platform: the owner closed "
                    "#423 without the field on 01.12.2026, because on the machine where PrismML of before still stood the install named "
                    "the same archive and the same sum as the package")
    VERSIONS_BY_ID = ("the scout's runtime finds its package's versions by the id, beside the install of before — the install of before "
                      "stays in the scout by the owner's word of 07.12.2026 (#425 closed as not needed)")
    PRISM_CRASH = ("a PrismML cell's crash is told from llama.cpp's, so that it does not mark a llama.cpp build suspect — it stays in "
                   "the scout with the suspect of a fresh build of before and PrismML's runtime of before, which stay by the owner's word "
                   "of 07.12.2026 (#425 closed as not needed)")
    HELP = ("each engine's help, asked its own way (llama.cpp's --help, `vllm serve --help`, `run_strata.sh --engine-help`, PrismML's "
            "runtime): the format gets no field for how to ask an engine for its help (#380 closed as not needed 06.12.2026)")
    # The names of the model library equal to engines' ids are gone from the code: the tables of models the program read under the
    # engine's name in #437 (one table format of the packages, `models.table`, read by one rule), the old keys of those tables in the
    # API's answers in #438. The library's rule itself stays one in code (#178), its vocabulary in the packages (docs/engine-packages.md
    # «Правило библиотеки»).
    MEMORY = ("an engine's own memory rule and devices, read off the id — Basalt's experts in the controller's RAM plan: the format "
              "gets no rule an engine's package would pick (#413 closed as not needed 06.12.2026), so the plan picks the rule by the id")
    FIELD_HELP = ("whisper: faster-whisper's model field (WHISPER_MODEL) and the recognizer suggested for Russian (MOONSHINE_MODEL) — "
                  "the words a package says of its own fields came with #443 (merged 06.12.2026), and whisper's and moonshine's own words "
                  "were closed as not needed (#445, 06.12.2026): these two sentences stay written in the controller's help of the fields")
    RUNNER_HELP = ("basalt: the archive example and the .basalt file format; "
                   "llama-server: the startup flags, slots and the window that restores a machine's build of before; "
                   "strata: the git example's placeholder and the strata-dsv41 binary, Strata's own engine for DeepSeek; "
                   "whisper: comparisons of recognizers and help for the faster-whisper models. "
                   "The package's own words for its help and examples came with plan #387 (#443 and #447 merged 06.12.2026), and the rest "
                   "of that wave closed as not needed the same day (#445, #446, #449): these lines stay in the dictionaries, the restore "
                   "window with the board's crash banner (#431 closed as not needed 07.12.2026).")
    METRICS = ("the Prometheus names a server exports itself (vllm:…, strata:…), read for a cell's figures: the format gets no field "
               "naming a server's metrics (#380 closed as not needed 06.12.2026)")
    STRATA_COPIES = ("Strata's working copies and drafts — the SSD cache's folder .strata, the `strata` key of the clean-up's answer, "
                     "the drafts Strata pairs with a model: named when only Strata had them, and they stay: the format gets no field "
                     "naming them and none is opened (#384 closed as not needed 06.12.2026)")
    GUIDE = (FOREVER + " a guide's worked example is a package of the catalog, and the guide's pictures (static/img/engine-add-*.webp, "
             "engine-update-*.webp) show that package: the add-by-link guide one package for each way of installing (basalt's archive, "
             "strata's git, strata-ds frozen at its tag, moonshine's pip), the update guide basalt's newer version. Read from the catalog, "
             "the words would stop matching the pictures")
    API = ("the description of the routes a client reads: the routes of the vLLM venv of before and words about the runners — both "
           "stay: the routes with the code of before, which stays by the owner's word of 07.12.2026 (#425 and #426 closed as not "
           "needed), and the words about the runners, which no [start] line took over (#398 merged 02.12.2026, #404 closed as not "
           "needed 06.12.2026)")


STILL_NAMED = [
    StillNamed("rust/crates/admin/src/config/field_help.json", "whisper", Why.FIELD_HELP,
               at=('"WHISPER_MODEL":', '"MOONSHINE_MODEL":')),
    StillNamed("rust/crates/admin/src/domain/param_entries.rs", "llama-server",
               "the help of llama.cpp's pinned server, read for the flags the controller writes (LlamaArgs): LlamaArgs stays, and the "
               "format gets no field for how to ask an engine for its help (#380 closed as not needed 06.12.2026)",
               at=("contract/llama-server-help.txt",)),
    StillNamed("rust/crates/admin/src/domain/runner/engines.rs", "voice-clone",
               "the registry takes this package's row by its id to keep the engine's tab in the form: #400 (merged 06.12.2026) moved "
               "the start line to the package's [start], and no class is left — the model checks the class made are the package's own; "
               "the format has no field for a tab's place (#382 closed as not needed 06.12.2026)"),
    StillNamed("rust/crates/admin/src/domain/runner/launcher.rs", "inferssd lfm-audio minicpm-omni personaplex qwen3-omni qwen3-tts "
               "step-audio2", "the launcher family takes its packages' rows by their ids, in the order of their tabs in the form: the "
               "format has no field for a tab's place (#382 closed as not needed 06.12.2026)"),
    StillNamed("rust/crates/admin/src/domain/runner/mod.rs", "basalt gr00t llama-server prism strata strata-ds vllm", Why.REGISTRY),
    StillNamed("rust/crates/admin/src/domain/runner/package_runner/speech_tabs.rs", "seamless transcribe",
               "the speech tabs keep their positions: the format gets no field for a tab's place (#382 closed as not needed 06.12.2026)",
               was="rust/crates/admin/src/domain/runner/speech.rs"),
    StillNamed("rust/crates/admin/src/domain/runner/strata.rs", "strata", Why.RULES_LINE),
    StillNamed("rust/crates/admin/src/domain/runner/strata_ds.rs", "strata", Why.RULES_LINE),
    StillNamed("rust/crates/admin/src/domain/runner/vllm.rs", "vllm",
               Why.RULES_LINE + ", and the venv of before stays picked by the class (by the owner's word of 07.12.2026, #426 closed as "
               "not needed)"),
    StillNamed("rust/crates/admin/src/fleet/cell_words.rs", "vllm",
               "vLLM's own words in its log, read for the stage of a cell's start: the format gets no field naming a server's log "
               "lines, so the words stay where they are read (#380 closed as not needed 06.12.2026)",
               at=('"starting vllm api server"', '"provisioning vllm venv"')),
    StillNamed("rust/crates/admin/src/fleet/llama_node.rs", "vllm", Why.VLLM_BEFORE),
    StillNamed("rust/crates/admin/src/fleet/load_failures.rs", "llama-server", Why.LLAMA_BEFORE,
               at=('if engine == "llama-server"',)),
    StillNamed("rust/crates/admin/src/fleet/ram_plan.rs", "basalt", Why.MEMORY, at=('row.id == "basalt"',)),
    StillNamed("rust/crates/admin/src/fleet/start.rs", "prism", Why.PRISM_BEFORE, at=('row.id == "prism"',)),
    StillNamed("rust/crates/admin/src/models/gc.rs", "strata", Why.STRATA_COPIES),
    StillNamed("rust/crates/admin/src/models/gguf_header.rs", "strata",
               "the GGUF metadata key Strata's packed MTP is marked with — named when only Strata packed it, and it stays: the format "
               "gets no field naming it (#384 closed as not needed 06.12.2026)",
               at=('"caravan.strata_packed_mtp"',)),
    StillNamed("rust/crates/admin/src/models/listing/sisters.rs", "strata", Why.STRATA_COPIES),
    StillNamed("rust/crates/admin/src/proxies/output_placeholder_retired.rs", "llama-server",
               "the made-up output stored until #114, kept field for field so that the start can find it and take it out — leaves with "
               "that retirement", at=("llama-server:8080",)),
    StillNamed("rust/crates/admin/src/routes/fleet.rs", "vllm", Why.VLLM_BEFORE, at=('"/api/fleet/vllm',)),
    StillNamed("rust/crates/admin/src/routes/openapi.json", "llama-server strata strata-ds translate vllm whisper", Why.API),
    StillNamed("rust/crates/admin/src/topology/server/live.rs", "vllm",
               "the figures of a vLLM cell on its node, read from vLLM's own metrics (vllmStats): the format gets no field naming a "
               "server's metrics (#380 closed as not needed 06.12.2026)", at=('runner_id(config) == "vllm"',)),
    StillNamed("rust/crates/rules/src/llama_tree.rs", "llama-server", Why.LLAMA_TREE),
    StillNamed("rust/crates/rules/src/model_name.rs", "moonshine whisper",
               "the runners whose model is a size or a language rather than a file (whisper, moonshine) — the names of the model library (#386)",
               at=('("whisper", "WHISPER_MODEL"), ("moonshine", "MOONSHINE_MODEL")',)),
    StillNamed("rust/crates/scout/install.sh", "whisper",
               "the installer's flag of before, kept to say that it does nothing now — it stays with the installer's code of before, "
               "which stays in the scout by the owner's word of 07.12.2026 (#425 closed as not needed)",
               at=("--skip-whisper",)),
    StillNamed("rust/crates/scout/scripts/update-llama.sh", "llama-server", Why.LLAMA_BEFORE),
    StillNamed("rust/crates/scout/src/api/handlers.rs", "vllm", Why.VLLM_BEFORE, at=('("/api/vllm',)),
    StillNamed("rust/crates/scout/src/cells/mod.rs", "prism", Why.PRISM_BEFORE),
    StillNamed("rust/crates/scout/src/cells/probe.rs", "strata vllm", Why.METRICS),
    StillNamed("rust/crates/scout/src/cells/watchdog.rs", "prism", Why.PRISM_CRASH, at=('!= Some("prism")',)),
    StillNamed("rust/crates/scout/src/entry/machine_models.rs", "llama-server", Why.DEFAULT,
               at=('DEFAULT_RUNNER: &\'static str = "llama-server"',)),
    StillNamed("rust/crates/scout/src/models/shelf.rs", "strata", Why.STRATA_COPIES, at=('.join(".strata")',)),
    StillNamed("rust/crates/scout/src/process/cell_process.rs", "prism", Why.PRISM_CRASH, at=('Some("prism")', 'json!("prism")')),
    StillNamed("rust/crates/scout/src/process/log.rs", "strata",
               "the progress line of Strata's wrapper, taken out of a cell's log as noise — the words of an engine's log stay where "
               "they are read (#380 closed as not needed 06.12.2026)",
               at=("still starting",)),
    StillNamed("rust/crates/scout/src/report.rs", "prism", Why.PRISM_BEFORE, at=("self.cells.prism.facts()",)),
    StillNamed("rust/crates/scout/src/routes.json", "llama-server prism strata vllm whisper", Why.API),
    StillNamed("rust/crates/scout/src/runtimes/build_flags.rs", "prism strata strata-ds vllm", Why.HELP),
    StillNamed("rust/crates/scout/src/runtimes/installs/needs.rs", "prism",
               "the reading of a machine's CUDA version lives in PrismML's runtime of before, and the installer borrows it — the "
               "runtime stays in the scout by the owner's word of 07.12.2026 (#425 closed as not needed)",
               at=("runtimes::prism::PrismRuntime",)),
    StillNamed("rust/crates/scout/src/runtimes/llama_servers.rs", "llama-server", Why.VERSIONS_BY_ID,
               at=('ENGINE: &\'static str = "llama-server"',)),
    StillNamed("rust/crates/scout/src/runtimes/mod.rs", "prism", Why.PRISM_BEFORE, at=("pub mod prism;",)),
    StillNamed("rust/crates/scout/src/runtimes/mod.rs", "vllm", Why.VLLM_BEFORE, at=("pub mod vllm;",)),
    StillNamed("rust/crates/scout/src/runtimes/prism.rs", "prism", Why.PRISM_BEFORE),
    StillNamed("rust/crates/scout/src/runtimes/prism_versions.rs", "prism", Why.VERSIONS_BY_ID, at=('ENGINE: &\'static str = "prism"',)),
    StillNamed("rust/crates/scout/src/runtimes/trials/caches.rs", "vllm whisper",
               "the caches the engines' own tools fill under their names (~/.cache/whisper, ~/.cache/vllm), measured by a trial: the "
               "format cannot name an engine's caches (#386)", at=('"whisper",', '"vllm",')),
    StillNamed("rust/crates/scout/src/runtimes/vllm.rs", "vllm", Why.VLLM_BEFORE),
    StillNamed("rust/crates/scout/src/scout.rs", "prism vllm",
               "the scout's parts: the vLLM venv of before and PrismML's runtime of before are parts of their own, and they stay in the "
               "scout by the owner's word of 07.12.2026 (#425 closed as not needed)"),
    StillNamed("rust/crates/scout/src/starts/assets.rs", "moonshine transcribe whisper",
               "a launcher's runner the scout falls back to: the controller's manifest names it from the packages' [assets] "
               "(`fleet/cell_assets.rs`, its `groups()`), and the scout asks the manifest first (`runner_from_manifest`); the scout's "
               "own table is the last resort and may leave with any release of the scout",
               at=('[("moonshine", "moonshine"), ("whisper", "whisper")',)),
    StillNamed("rust/crates/scout/src/starts/llama.rs", "prism",
               "a llama.cpp or PrismML start: PrismML's version or its runtime of before — the path stays said by the class, and the "
               "runtime stays in the scout by the owner's word of 07.12.2026 (#404 closed as not needed 06.12.2026, #425 likewise)"),
    StillNamed("static/js/cell-config.js", "strata", Why.FORM),
    StillNamed("static/js/engine-add-guide.js", "basalt moonshine strata strata-ds", Why.GUIDE),
    StillNamed("static/js/engine-standing.js", "llama-server", Why.LLAMA_BEFORE, at=('BUILD_RUNNER = "llama-server"',)),
    StillNamed("static/js/engine-standing.js", "prism", Why.PRISM_BEFORE, at=('RUNTIMES = { prism: "prismRuntime" }',)),
    StillNamed("static/js/engine-update-guide.js", "basalt", Why.GUIDE, at=('static EXAMPLE = { engine: "basalt"',)),
    StillNamed("static/js/form.js", "llama-server strata transcribe vllm", Why.FORM),
    StillNamed("static/js/i18n/ar.js", "basalt", Why.RUNNER_HELP,
               at=(" pmImageInputHelp:", " runnerBasaltMinus:", " runnerNeedsBasalt:")),
    StillNamed("static/js/i18n/ar.js", "llama-server", Why.RUNNER_HELP,
               at=(" advancedHint:", " restoreBuildText:", " splitUnknown:", " topologyClientGpuStartBtn:",
                   " topologyPolicySlotsAuto:", " RUNNER:", " EXTRA_ARGS:")),
    StillNamed("static/js/i18n/ar.js", "strata", Why.RUNNER_HELP,
               at=(" runnerStrataDsBenefits:", " strataDsFilesNote:")),
    StillNamed("static/js/i18n/ar.js", "whisper", Why.RUNNER_HELP,
               at=(" runnerMoonshineMinus:", " runnerTranscribeBenefits:", " runnerWhisperBenefits:", " runnerSeamlessMinus:",
                   " runnerNeedsWhisperSize:", " WHISPER_MODEL:")),
    StillNamed("static/js/i18n/de.js", "basalt", Why.RUNNER_HELP,
               at=(" pmImageInputHelp:", " runnerBasaltMinus:", " runnerNeedsBasalt:")),
    StillNamed("static/js/i18n/de.js", "llama-server", Why.RUNNER_HELP,
               at=(" advancedHint:", " restoreBuildText:", " splitUnknown:", " topologyClientGpuStartBtn:",
                   " topologyPolicySlotsAuto:", " RUNNER:", " EXTRA_ARGS:")),
    StillNamed("static/js/i18n/de.js", "strata", Why.RUNNER_HELP,
               at=(" runnerStrataDsBenefits:", " strataDsFilesNote:")),
    StillNamed("static/js/i18n/de.js", "whisper", Why.RUNNER_HELP,
               at=(" runnerMoonshineMinus:", " runnerTranscribeBenefits:", " runnerWhisperBenefits:", " runnerSeamlessMinus:",
                   " runnerNeedsWhisperSize:", " WHISPER_MODEL:")),
    StillNamed("static/js/i18n/en.js", "basalt", Why.RUNNER_HELP,
               at=(" pmImageInputHelp:", " runnerBasaltMinus:", " runnerNeedsBasalt:")),
    StillNamed("static/js/i18n/en.js", "llama-server", Why.RUNNER_HELP,
               at=(" advancedHint:", " restoreBuildText:", " splitUnknown:", " topologyClientGpuStartBtn:",
                   " topologyPolicySlotsAuto:", " RUNNER:", " EXTRA_ARGS:")),
    StillNamed("static/js/i18n/en.js", "strata", Why.RUNNER_HELP,
               at=(" runnerStrataDsBenefits:", " strataDsFilesNote:")),
    StillNamed("static/js/i18n/en.js", "voice-clone",
               Why.RUNNER_HELP + " voice-clone: which assemblies can use a stored voice; belongs with the package's help on shared voices.",
               at=(" voiceClonePanelNote:",)),
    StillNamed("static/js/i18n/en.js", "whisper", Why.RUNNER_HELP,
               at=(" runnerMoonshineMinus:", " runnerTranscribeBenefits:", " runnerWhisperBenefits:", " runnerSeamlessMinus:",
                   " runnerNeedsWhisperSize:", " WHISPER_MODEL:")),
    StillNamed("static/js/i18n/es.js", "basalt", Why.RUNNER_HELP,
               at=(" pmImageInputHelp:", " runnerBasaltMinus:", " runnerNeedsBasalt:")),
    StillNamed("static/js/i18n/es.js", "llama-server", Why.RUNNER_HELP,
               at=(" advancedHint:", " restoreBuildText:", " splitUnknown:", " topologyClientGpuStartBtn:",
                   " topologyPolicySlotsAuto:", " RUNNER:", " EXTRA_ARGS:")),
    StillNamed("static/js/i18n/es.js", "strata", Why.RUNNER_HELP,
               at=(" runnerStrataDsBenefits:", " strataDsFilesNote:")),
    StillNamed("static/js/i18n/es.js", "whisper", Why.RUNNER_HELP,
               at=(" runnerMoonshineMinus:", " runnerTranscribeBenefits:", " runnerWhisperBenefits:", " runnerSeamlessMinus:",
                   " runnerNeedsWhisperSize:", " WHISPER_MODEL:")),
    StillNamed("static/js/i18n/ru.js", "basalt", Why.RUNNER_HELP,
               at=(" pmImageInputHelp:", " runnerBasaltMinus:", " runnerNeedsBasalt:")),
    StillNamed("static/js/i18n/ru.js", "llama-server", Why.RUNNER_HELP,
               at=(" advancedHint:", " restoreBuildText:", " splitUnknown:", " topologyClientGpuStartBtn:",
                   " topologyPolicySlotsAuto:", " RUNNER:", " EXTRA_ARGS:")),
    StillNamed("static/js/i18n/ru.js", "strata", Why.RUNNER_HELP,
               at=(" runnerStrataDsBenefits:", " strataDsFilesNote:")),
    StillNamed("static/js/i18n/ru.js", "whisper", Why.RUNNER_HELP,
               at=(" runnerMoonshineMinus:", " runnerTranscribeBenefits:", " runnerWhisperBenefits:", " runnerSeamlessMinus:",
                   " runnerNeedsWhisperSize:", " WHISPER_MODEL:")),
    StillNamed("static/js/i18n/zh.js", "basalt", Why.RUNNER_HELP,
               at=(" pmImageInputHelp:", " runnerBasaltMinus:", " runnerNeedsBasalt:")),
    StillNamed("static/js/i18n/zh.js", "llama-server", Why.RUNNER_HELP,
               at=(" advancedHint:", " restoreBuildText:", " splitUnknown:", " topologyClientGpuStartBtn:",
                   " topologyPolicySlotsAuto:", " RUNNER:", " EXTRA_ARGS:")),
    StillNamed("static/js/i18n/zh.js", "strata", Why.RUNNER_HELP,
               at=(" runnerStrataDsBenefits:", " strataDsFilesNote:")),
    StillNamed("static/js/i18n/zh.js", "whisper", Why.RUNNER_HELP,
               at=(" runnerMoonshineMinus:", " runnerTranscribeBenefits:", " runnerWhisperBenefits:", " runnerSeamlessMinus:",
                   " runnerNeedsWhisperSize:", " WHISPER_MODEL:")),
    StillNamed("static/js/launch-config.js", "strata", Why.STRATA_COPIES, at=('runner === "strata" && values.SPEC_DRAFT_MODEL_FILE',)),
    StillNamed("static/js/llama-edit.js", "basalt gr00t llama-server prism seamless strata strata-ds transcribe translate vllm "
               "voice-clone", Why.FORM),
    StillNamed("static/js/model-disk.js", "strata", Why.STRATA_COPIES, at=('data-t="node-strata"',)),
    StillNamed("static/js/model-jobs.js", "llama-server", Why.DEFAULT, at=('? "custom" : "llama-server"',)),
    StillNamed("static/js/models-page.js", "strata", Why.STRATA_COPIES, at=("res.strata",)),
    StillNamed("static/js/system-panels.js", "vllm", Why.VLLM_BEFORE),
    # The card of a cell was one function of topology-nodes.js (#687): its engine words stand in one class, `BoardEngines`, and the files of the card ask it.
    StillNamed("static/js/board-engines.js", "llama-server prism seamless translate vllm", Why.NODE, was="static/js/topology-nodes.js"),
]

#: The job `translate` is said in the job vocabulary and in what reads it; see 5. in the docstring.
JOB = "the job translate (contract/model_jobs.json), not the engine"

HOMONYMS = [
    Homonym("rust/crates/admin/src/cloud/catalog.rs", "transcribe whisper",
            "the names of a cloud provider's models (OpenAI's whisper-1, gpt-4o-transcribe), read to tell a chat model from the others",
            at=("(tts|whisper|embed",)),
    Homonym("rust/crates/admin/src/common/model_jobs.rs", "translate", JOB,
            at=('"tts", "translate", "speech-translate"', '("translate", "translate"),')),
    Homonym("rust/crates/rules/src/engine_trial/ask.rs", "translate", JOB,
            at=('"tts", "translate"]', '"translate" => Some("translate")', '"translate" => Self {', 'path: "/v1/translate"')),
    Homonym("rust/crates/rules/src/model_kind.rs", "translate", JOB, at=('Work { job: "translate"',)),
    Homonym("static/js/form.js", "translate", JOB, at=('translate: "model-job-translate"',)),
    Homonym("static/js/i18n.js", "translate", "the page's function translate (i18n-data.js), imported by its name",
            at=("storedLanguage, translate }",)),
    Homonym("static/js/model-jobs.js", "translate", JOB, at=('job: "translate"', 'translate: "translate",')),
    Homonym("static/js/river-water.js", "basalt", "the rock the brook's shader colours its stones as", at=("// basalt",)),
    Homonym("static/js/cell-chips.js", "translate", JOB, at=('translate: "cell-job-translate"',), was="static/js/topology-nodes.js"),
    Homonym("static/js/voice-live.js", "minicpm-omni",
            "the live-talk protocol minicpm-omni: a word of the package format (live.protocol), which any engine that speaks it says",
            at=('LIVE_PROTOCOLS = { "minicpm-omni"',)),
]


class Hit(NamedTuple):
    """One id named in code: where, which, and the line it is on."""

    path: str
    line: int
    engine: str
    text: str


class EngineIds:
    """The ids of the catalog's packages, and the rule that finds one in a word of code (1.–5. of the docstring)."""

    CATALOG = ROOT / "engines"
    JOBS = ROOT / "contract" / "model_jobs.json"

    def __init__(self):
        self.ids = sorted(folder.name for folder in self.CATALOG.iterdir() if (folder / "engine.toml").is_file()) if self.CATALOG.is_dir() else []
        # The longest id first: at one place `strata-ds` wins over `strata`.
        spelled = "|".join("[-_]".join(re.escape(part) for part in engine.split("-")) for engine in sorted(self.ids, key=len, reverse=True))
        self.pattern = re.compile(rf"(?<![A-Za-z0-9])(?:{spelled})(?![A-Za-z0-9(])") if self.ids else None
        jobs = json.loads(self.JOBS.read_text(encoding="utf-8"))["jobs"]
        compound = [job for job in jobs if "-" in job and self.pattern is not None and self.pattern.search(job)]
        self.compound = re.compile("|".join(rf"(?<![A-Za-z0-9]){re.escape(job)}(?![A-Za-z0-9])" for job in compound)) if compound else None

    def named_in(self, kind, text):
        """(id, where in `text` it starts) for each id a word of code names, in their order."""
        if self.pattern is None or kind == "call":
            return []
        if kind == "name":
            return [(self.engine_of(text), 0)] if self.engine_of(text) in self.ids else []
        if self.compound is not None:
            text = self.compound.sub(lambda found: " " * len(found.group()), text)
        return [(self.engine_of(found.group()), found.start()) for found in self.pattern.finditer(text)]

    @staticmethod
    def engine_of(spelled):
        return spelled.replace("_", "-")

    def may_name(self, text):
        """Whether `text` holds any id's first part at all: a file that does not cannot name one, and is not read word by word."""
        return any(engine.split("-")[0] in text for engine in self.ids)


class Sources:
    """The files of the three trees: tracked, and new ones git does not ignore — or, in a copy of the tree without git, every file there;
    tests and fixtures left out (6. of the docstring)."""

    #: A test module its parent names: `#[cfg(test)]`, maybe a `#[path = "…"]`, then `mod name;`.
    TEST_MODULE = re.compile(r"#\[cfg\(test\)\]\s*(?:#\[path\s*=\s*\"([^\"]+)\"\]\s*)?(?:pub(?:\([a-z]+\))?\s+)?mod\s+([a-z_0-9]+)\s*;")
    #: Folders of tests and of the data they read: a crate's integration tests, benches and test tables, and fixtures anywhere.
    TEST_FOLDERS = re.compile(r"^rust/crates/[^/]+/(?:tests|benches|tables)/|/fixtures/")

    def __init__(self):
        if (ROOT / ".git").exists():
            listed = subprocess.run(["git", "ls-files", "-c", "-o", "--exclude-standard", *TREES], cwd=ROOT, capture_output=True,
                                    text=True, check=True).stdout.splitlines()
        else:
            listed = [path.relative_to(ROOT).as_posix() for tree in TREES for path in (ROOT / tree).rglob("*")
                      if path.is_file() and "__pycache__" not in path.parts]
        self.files = sorted({rel for rel in listed if rel and (ROOT / rel).is_file()})
        self.tests = self.test_modules()

    def test_modules(self):
        """The Rust files that are all tests: a tests.rs, and every file a `#[cfg(test)]` module declaration names."""
        tests = set()
        for rel in self.files:
            if not rel.endswith(".rs"):
                continue
            path = ROOT / rel
            if path.name == "tests.rs":
                tests.add(rel)
            for found in self.TEST_MODULE.finditer(path.read_text(encoding="utf-8")):
                said, name = found.groups()
                folder = path.parent if said or path.name in ("mod.rs", "lib.rs", "main.rs") else path.parent / path.stem
                for named in ([folder / said] if said else [folder / f"{name}.rs", folder / name / "mod.rs"]):
                    if named.is_file():
                        tests.add(named.resolve().relative_to(ROOT.resolve()).as_posix())
        return tests

    def read(self):
        """The paths of the files the guard reads: every file of the trees but tests and fixtures."""
        return [rel for rel in self.files if rel not in self.tests and not self.TEST_FOLDERS.search(rel)]

    @staticmethod
    def code(rel):
        """The file's code: a Rust file up to its block of tests, cut where scripts/_rust_source.py cuts it."""
        text = (ROOT / rel).read_text(encoding="utf-8", errors="replace")
        if rel.endswith(".rs"):
            text = "\n".join(text.split("\n")[:len(RustSource.code_lines(text))])
        return text


class Excuses:
    """Both lists against the hits: which hit each entry excuses, and what each entry no longer finds."""

    def __init__(self, still_named, homonyms):
        self.still_named, self.homonyms = still_named, homonyms
        #: (entry's index, id) and (entry's index, piece) that excused at least one hit.
        self.used, self.homonyms_used = set(), set()

    def excuse(self, hit):
        """Whether one of the lists excuses `hit`; a homonym first, for a homonym is no engine at all."""
        for index, homonym in enumerate(self.homonyms):
            if homonym.path == hit.path and hit.engine in homonym.words.split():
                piece = next((piece for piece in homonym.at if piece in hit.text), None)
                if piece is not None:
                    self.homonyms_used.add((index, piece))
                    return True
        for index, entry in enumerate(self.still_named):
            if entry.path != hit.path or hit.engine not in entry.engines.split():
                continue
            if not entry.at:
                self.used.add((index, hit.engine))
                return True
            piece = next((piece for piece in entry.at if piece in hit.text), None)
            if piece is not None:
                self.used.update({(index, hit.engine), (index, piece)})
                return True
        return False

    def stale(self):
        """What the lists say and the code no longer does: each is the ratchet's turn — the entry, its id or its piece goes."""
        out = []
        for index, entry in enumerate(self.still_named):
            for engine in entry.engines.split():
                if (index, engine) not in self.used:
                    out.append(f"{entry.path}: «{engine}» больше не названо в коде — уберите его из записи STILL_NAMED (храповик)")
            for piece in entry.at:
                if (index, piece) not in self.used:
                    out.append(f"{entry.path}: кусок строки «{piece}» записи STILL_NAMED больше не находит id движка — уберите его")
        for index, homonym in enumerate(self.homonyms):
            for piece in homonym.at:
                if (index, piece) not in self.homonyms_used:
                    out.append(f"{homonym.path}: кусок строки «{piece}» записи HOMONYMS больше не находит слова — уберите его")
        return out


class Exceptions:
    """The exceptions a list makes (STILL_NAMED or HOMONYMS): for each (file, id) pair, whether the whole file is excused, and on how
    many pieces of lines when not. One rule for the lists in the tree and the base's, so the two are counted alike."""

    def __init__(self, entries):
        self.entries = list(entries)
        #: (file, id) → (whole file, pieces of lines).
        self.scope = {}
        for entry in self.entries:
            for engine in entry.ids():
                whole, pieces = self.scope.get((entry.path, engine), (False, 0))
                self.scope[(entry.path, engine)] = (whole or not entry.at, pieces + len(entry.at))

    def __len__(self):
        return len(self.scope)

    def wider(self, key, base):
        """How the pair `key` is excused more widely than `base` ((whole, pieces) of the base), in words; empty when it is not."""
        whole, pieces = self.scope[key]
        base_whole, base_pieces = base
        if whole and not base_whole:
            return "прощено во всём файле, а в базе — только на своих строках"
        if not whole and not base_whole and pieces > base_pieces:
            return f"прощено на {pieces} кусках строк, а в базе — на {base_pieces}"
        return ""


class BaseList:
    """STILL_NAMED and HOMONYMS as the change found them: this file at the base of the change, read as text and never run. `lists` is
    None when there is nothing to hold the lists to, and `said` tells why, or where the base came from."""

    GUARD = "scripts/check_engine_names.py"
    #: The lists the ratchet holds, and how an entry of each is read: its class and the order of its fields.
    LISTS = {"STILL_NAMED": (StillNamed, ("path", "engines", "why", "at", "was")),
             "HOMONYMS": (Homonym, ("path", "words", "means", "at", "was"))}

    def __init__(self, base_file=None):
        self.lists, self.said, self.unreadable = None, "", ""
        if base_file is not None:
            self.read(Path(base_file).read_text(encoding="utf-8"), f"файл {base_file}")
            return
        if not (ROOT / ".git").exists():
            self.said = "дерево не в git"
            return
        asked = os.environ.get("CI_MERGE_REQUEST_DIFF_BASE_SHA", "").strip()
        if asked:
            text = self.git("show", f"{asked}:{self.GUARD}")
            if text is None:
                # The merge request's own base, given by GitLab, and the guard cannot read it: the ratchet would go unchecked in the
                # one run where a new exception lands — red, not a quiet pass.
                self.unreadable = (f"{self.GUARD} в базе merge request {asked[:12]} не читается из git (клон слишком мелкий? "
                                   "глубина git в CI проекта) — храповик с базой не сверен")
                return
            self.read(text, f"база merge request {asked[:12]}")
            return
        if os.environ.get("GITLAB_CI") and os.environ.get("CI_COMMIT_BRANCH"):
            # A branch pipeline, e.g. after restoring main runs during rollback. The fork point from origin/main is HEAD itself there, and the list held to
            # itself is always equal: a check that measures nothing. The commit before is the first parent, the main the merge landed
            # on; two merge requests green each on its own base are held to each other here.
            text = self.git("show", f"HEAD^1:{self.GUARD}")
            if text is None:
                self.unreadable = (f"{self.GUARD} в первом родителе HEAD не читается из git (клон слишком мелкий? глубина git в CI "
                                   "проекта) — храповик с базой не сверен")
                return
            self.read(text, f"первый родитель HEAD {self.git('rev-parse', '--short=12', 'HEAD^1').strip()}")
            return
        fork = self.git("merge-base", "HEAD", "origin/main")
        if fork is None:
            self.said = "нет origin/main, сверять не с чем"
            return
        text = self.git("show", f"{fork.strip()}:{self.GUARD}")
        if text is None:
            self.said = f"в базе {fork.strip()[:12]} ещё нет {self.GUARD}"
            return
        self.read(text, f"точка ответвления от origin/main {fork.strip()[:12]}")

    @staticmethod
    def git(*args):
        proc = subprocess.run(["git", *args], cwd=ROOT, capture_output=True, text=True)
        return proc.stdout if proc.returncode == 0 else None

    def read(self, text, where):
        try:
            self.lists = self.parse(text)
        except (SyntaxError, ValueError) as refusal:
            self.unreadable = f"списки базы ({where}) не читаются ({refusal}) — научите BaseList.parse их виду"
            return
        self.said = where

    @classmethod
    def parse(cls, text):
        """Each list of LISTS in `text`, its entries' literals read; the reasons and meanings are not needed to count, and are left
        empty."""
        found = {}
        for node in ast.parse(text).body:
            names = [target.id for target in getattr(node, "targets", []) if isinstance(target, ast.Name)]
            for name in names:
                if name in cls.LISTS:
                    found[name] = cls.entries(name, node.value)
        missing = sorted(set(cls.LISTS) - set(found))
        if missing:
            raise ValueError(f"нет {', '.join(missing)}")
        return found

    @classmethod
    def entries(cls, name, value):
        kind, fields = cls.LISTS[name]
        if not isinstance(value, ast.List):
            raise ValueError(f"{name} — не список")
        out = []
        for call in value.elts:
            if not (isinstance(call, ast.Call) and isinstance(call.func, ast.Name) and call.func.id == kind.__name__):
                raise ValueError(f"строка {call.lineno}: не {kind.__name__}(…)")
            said = dict(zip(fields, call.args))
            said.update({keyword.arg: keyword.value for keyword in call.keywords})
            path, ids, _, at, was = fields
            out.append(kind(ast.literal_eval(said[path]), ast.literal_eval(said[ids]), "",
                            tuple(ast.literal_eval(said[at])) if at in said else (),
                            ast.literal_eval(said[was]) if was in said else ""))
        return out


class Ratchet:
    """Both lists in the tree against the base's: no exception the base did not make, none wider than the base made it."""

    #: What to do instead of a new entry, by list.
    INSTEAD = {"STILL_NAMED": "уберите имя из кода (движок говорит о себе в engines/<id>/engine.toml)",
               "HOMONYMS": ("не пишите слово заново: работу берите из словаря работ (contract/model_jobs.json) или из места, где он уже "
                            "прочитан; ветка по движку среди омонимов не прячется")}

    def __init__(self, current, base):
        #: list's name → its exceptions in the tree.
        self.current = {name: Exceptions(entries) for name, entries in current.items()}
        self.base = base

    def problems(self):
        if self.base.unreadable:
            return [self.base.unreadable]
        if self.base.lists is None:
            return []
        out = []
        for name, current in self.current.items():
            base = Exceptions(self.base.lists[name])
            moved = {entry.path: entry.was for entry in current.entries if entry.was}
            for key in sorted(current.scope):
                path, engine = key
                came = key if key in base.scope else (moved.get(path), engine)
                if came not in base.scope:
                    out.append(f"{path}: «{engine}» — новое исключение {name}: в базе ({self.base.said}) его нет. Храповик: список "
                               f"только тает. Вместо записи {self.INSTEAD[name]}; перенос файла с именами — поле `was`")
                    continue
                wider = current.wider(key, base.scope[came])
                if wider:
                    out.append(f"{path}: «{engine}» — исключение {name} шире, чем в базе ({self.base.said}): {wider}. Храповик: "
                               "список только тает")
        return out

    def told(self):
        """The ratchet's half of the guard's line: what it was held to, or why it was not."""
        if self.base.lists is None:
            return f"с базой не сверен: {self.base.said}"
        counts = ", ".join(f"{name} {len(Exceptions(self.base.lists[name]))} → {len(current)}" for name, current in self.current.items())
        return f"сверен с базой ({self.base.said}): {counts}"


class EngineNamesGuard:
    """The catalog's ids, the code of the three trees, and both lists: every item of the module's docstring."""

    def __init__(self, base_file=None):
        self.ids = EngineIds()
        self.sources = Sources()
        self.still_named, self.homonyms = STILL_NAMED, HOMONYMS
        self.ratchet = Ratchet({"STILL_NAMED": self.still_named, "HOMONYMS": self.homonyms}, BaseList(base_file))
        self.problems, self.hits = [], []

    def run(self):
        if not self.ids.ids:
            self.problems.append("engines/: в каталоге нет ни одного пакета — гварду нечего искать")
            return self.problems
        read = self.sources.read()
        if not read:
            self.problems.append(f"{', '.join(TREES)}: ни одного файла — гвард смотрит ни на что")
            return self.problems
        self.lists(set(read))
        for rel in read:
            self.scan(rel)
        excuses = Excuses(self.still_named, self.homonyms)
        for hit in self.hits:
            if not excuses.excuse(hit):
                self.problems.append(f"{hit.path}:{hit.line}: id движка «{hit.engine}» в коде каравана — движок говорит о себе в "
                                     f"engines/{hit.engine}/engine.toml; если иначе пока нельзя, запись в STILL_NAMED с причиной "
                                     f"(строка: {hit.text.strip()[:100]})")
        self.problems.extend(excuses.stale())
        self.problems.extend(self.ratchet.problems())
        return self.problems

    def counted(self):
        """(working, permanent): the pairs STILL_NAMED excuses, a pair permanent only where every entry that excuses it is (FOREVER)."""
        working = Exceptions([entry for entry in self.still_named if not entry.forever()])
        permanent = Exceptions([entry for entry in self.still_named if entry.forever()])
        forever = set(permanent.scope) - set(working.scope)
        return len(working), len(forever)

    def scan(self, rel):
        path = Path(rel)
        if not CodeWords.reads(path):
            self.problems.append(f"{rel}: файл такого вида гвард не читает — имя движка в нём прошло бы незамеченным; научите "
                                 "scripts/_code_words.py его читать")
            return
        text = self.sources.code(rel)
        if not self.ids.may_name(text):
            return
        try:
            words = CodeWords.of(path, text)
        except (SyntaxError, ValueError) as refusal:
            self.problems.append(f"{rel}: файл не читается как код своего вида ({refusal}) — гвард не видит, что в нём названо")
            return
        lines = text.split("\n")
        for word in words:
            for engine, offset in self.ids.named_in(word.kind, word.text):
                number = word.line + word.text.count("\n", 0, offset)
                self.hits.append(Hit(rel, number, engine, lines[number - 1] if number <= len(lines) else ""))

    @staticmethod
    def moved_whole(entry, entries):
        """Whether the names of the file `entry.was` names moved wholly to `entry.path`, though that file is still in the tree (a class
        cut out of a file takes the words with it): no other entry of the list excuses that file or says the same `was`. A file that
        keeps an exception, or one cut in two files that both say `was`, is one more exception, and red."""
        return not any(other is not entry and (other.path == entry.was or other.was == entry.was) for other in entries)

    def lists(self, read):
        """Each entry of both lists says something the guard can hold it to: a file it reads, ids of the catalog, a reason, and a file
        excused whole stands in one entry alone."""
        whole = {entry.path for entry in self.still_named if not entry.at}
        seen = set()
        for entry in self.still_named:
            if entry.path not in read:
                self.problems.append(f"{entry.path}: запись STILL_NAMED называет файл, которого гвард не читает (его нет, или это тест)")
            for engine in entry.engines.split():
                if engine not in self.ids.ids:
                    self.problems.append(f"{entry.path}: запись STILL_NAMED называет «{engine}», а такого пакета в engines/ нет")
            if not entry.why.strip():
                self.problems.append(f"{entry.path}: у записи STILL_NAMED нет причины — почему имя ещё здесь и что его уберёт")
            if entry.forever() and not entry.why[len(FOREVER):].strip():
                self.problems.append(f"{entry.path}: причина «{FOREVER}» без слов после него — почему имя здесь навсегда, не сказано")
            if entry.path in whole and (entry.at or entry.path in seen):
                self.problems.append(f"{entry.path}: файл прощён целиком и ещё раз — одна запись на файл, прощённый целиком")
            if entry.was and (entry.was in read or (ROOT / entry.was).exists()) and not self.moved_whole(entry, self.still_named):
                self.problems.append(f"{entry.path}: `was` записи STILL_NAMED называет {entry.was}, а этот файл ещё есть — файл не "
                                     "переехал, это новое исключение")
            seen.add(entry.path)
        for homonym in self.homonyms:
            if homonym.path not in read:
                self.problems.append(f"{homonym.path}: запись HOMONYMS называет файл, которого гвард не читает")
            if homonym.was and (homonym.was in read or (ROOT / homonym.was).exists()) and not self.moved_whole(homonym, self.homonyms):
                self.problems.append(f"{homonym.path}: `was` записи HOMONYMS называет {homonym.was}, а этот файл ещё есть — файл не "
                                     "переехал, это новый омоним")
            if not homonym.at or not homonym.means.strip():
                self.problems.append(f"{homonym.path}: запись HOMONYMS без строк или без смысла слова — омоним называется строкой и смыслом")
            for word in homonym.words.split():
                if word not in self.ids.ids:
                    self.problems.append(f"{homonym.path}: запись HOMONYMS называет «{word}», а это не id пакета")


def main():
    parser = argparse.ArgumentParser(description="An engine's id in the caravan's own code (#231).")
    parser.add_argument("--base-file", help="a copy of this file whose STILL_NAMED the list is held to, in place of git's base")
    guard = EngineNamesGuard(parser.parse_args().base_file)
    problems = guard.run()
    if problems:
        print("engine names: FAILED", file=sys.stderr)
        for problem in problems:
            print(f"  - {problem}", file=sys.stderr)
        print("\n  правило и оба списка — в докстроке scripts/check_engine_names.py; формат пакета — docs/engine-packages.md", file=sys.stderr)
        return 1
    files = len({entry.path for entry in guard.still_named})
    working, permanent = guard.counted()
    print(f"engine names OK: {len(guard.ids.ids)} id каталога, {len(guard.sources.read())} файлов кода; движки ещё названы в {files} "
          f"файлах ({len(guard.ratchet.current['STILL_NAMED'])} исключений (файл, id) в {len(guard.still_named)} записях STILL_NAMED: "
          f"{working} рабочих, {permanent} навсегда), "
          f"{len(guard.ratchet.current['HOMONYMS'])} омонимов (файл, слово) в {len(guard.homonyms)} записях HOMONYMS; храповик "
          f"{guard.ratchet.told()}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
