#!/usr/bin/env python3
"""Value snapshot: the page and the one rule of what makes two cell configs one assembly (issue #110, #122).

The owner, 2026-11-15: the operator sees one word, an assembly, and a machine keeps no second copy of one. Whether a config is an assembly a
machine keeps is the controller's to say, by the rule its save refuses a second copy with (rust/crates/admin/src/domain/assembly.rs,
contract/assembly.json — the controller's half: rust/crates/admin/tests/contract.rs). The page held a copy of that rule until issue #122
and compared the config the hidden cell form made: switches a set never had came out of the form as "0", and Power on the set of one assembly
started another. It holds none now: it asks the controller (launch-target.js), of the very config a start keeps (MachineBuild.kept).

Pinned by value, each claim with its negative:
  * the builder's split of a config (MachineBuild.setting: NOT_A_SETTING, the model's files, the map's fields) names exactly the table's
    groups — the fields a set takes from an assembly are the settings the controller compares;
  * the page holds no copy of the rule: none of assemblyOf, sameAssembly, sameOf, knows, MODEL_KEYS is left, and no module of static/js
    names them;
  * MachineBuild.kept: a launch of exact settings (a set taken from an assembly) keeps the set's settings and no other — a switch the set
    leaves to the engine stays "", the form's "0" and its defaults do not stand in — while its model, name and place are the form's;
    negative: any other launch keeps the form's config as it came.

The module is loaded FOR REAL with the i18n stub.

Run: python3 scripts/test_js_assembly.py
"""
import json
import os
import re
import subprocess
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from _contract import Contract  # noqa: E402
from _node import find_node, node_search_paths, probe_args  # noqa: E402
from _js_pins import emit  # noqa: E402

ROOT = Path(__file__).resolve().parent.parent

PROBE = r'''
import "./_js_globals.mjs";
import assert from "node:assert/strict";
globalThis.__stubReturns = { "i18n.t": (key) => key };
const { MachineBuild } = await import("../static/js/machine-build.js");
const { CellFit } = await import("../static/js/machine-head.js");
const { modelFields } = await import("../static/js/constants.js");
const table = __TABLE__;
const pass = [];
const pin = (cond, why) => { assert.ok(cond, why); pass.push(why); };
const eq = (got, want, why) => { assert.deepEqual(got, want, why + ` (got ${JSON.stringify(got)})`); pass.push(why); };

// The builder's split is the table's.
const groups = Object.values(table.fields).flat();
const builder = [...MachineBuild.NOT_A_SETTING, ...modelFields, ...CellFit.FIELDS];
eq([...new Set(builder)].sort(), [...groups].sort(), "the builder's fields that are no setting are exactly the table's five groups");
eq(groups.length, new Set(groups).size, "no field stands in two groups");
pin(groups.every((key) => !MachineBuild.setting(key)) && MachineBuild.setting("CTX_SIZE") && MachineBuild.setting("CACHE_PROMPT"),
    "a grouped field is no setting, and any other field is one");
pin(table.fields.place.includes("PLACE_THREADS") && !MachineBuild.setting("PLACE_THREADS")
    && MachineBuild.setting("THREADS") && MachineBuild.setting("THREADS_BATCH"),
    "issue #127: the threads a place gives are where it lies, no setting a set takes; the threads the operator sets are settings");

// No copy of the rule.
eq(["assemblyOf", "sameAssembly", "sameOf", "knows", "MODEL_KEYS"].filter((name) => name in MachineBuild), [],
   "negative: the page holds no rule of what makes two configs one assembly — the controller says it");

// What a start keeps of a launch: the issue's set, an assembly whose switches the engine decided, and what the hidden form made of it.
const form = { RUNNER: "llama-server", MODEL_FILE: "acme/gemma-GGUF/Q5_K_M/gemma-Q5_K_M.gguf", MMPROJ_FILE: "acme/gemma-GGUF/mmproj.gguf",
               ALIAS: "gemma", MODEL_NAME: "", ENV: "", N_GPU_LAYERS: "999", CTX_SIZE: "5000", PARALLEL: "3", ENABLE_FLASH_ATTN: "1",
               ENABLE_THINKING: "0", CACHE_PROMPT: "0", MMAP: "0", WARMUP: "0", CPU_STRICT: "0", CACHE_TYPE_K: "q8_0", BATCH_SIZE: "1024" };
const set = { CTX_SIZE: "5000", PARALLEL: "3", ENABLE_FLASH_ATTN: "1", ENABLE_THINKING: "", CACHE_PROMPT: "", MMAP: "", WARMUP: "", CPU_STRICT: "",
              BATCH_SIZE: "2048", OLD_FLAG: "x" };
const exact = MachineBuild.kept(form, { fields: set, exact: true });
eq([exact.ENABLE_THINKING, exact.CACHE_PROMPT, exact.MMAP, exact.WARMUP, exact.CPU_STRICT], ["", "", "", "", ""],
   "a switch the set leaves to the engine stays no value — not the \"0\" the form wrote for it (issue #122)");
eq([exact.CTX_SIZE, exact.PARALLEL, exact.ENABLE_FLASH_ATTN, exact.BATCH_SIZE, exact.OLD_FLAG], ["5000", "3", "1", "2048", "x"],
   "what the set says stands, a field the form does not have too: the config is the assembly's settings");
eq(exact.CACHE_TYPE_K, "", "a setting the set does not carry is no value: the form's default does not stand in for it");
eq([exact.RUNNER, exact.MODEL_FILE, exact.MMPROJ_FILE, exact.ALIAS, exact.N_GPU_LAYERS, exact.ENV],
   [form.RUNNER, form.MODEL_FILE, form.MMPROJ_FILE, form.ALIAS, form.N_GPU_LAYERS, form.ENV],
   "the engine, the files, the name and the place are the form's: no part of a set");
eq(MachineBuild.kept(form, { fields: set, exact: false }), form, "negative: a launch over the caravan's defaults keeps the form's config as it came");
eq(MachineBuild.kept(form, null), form, "negative: no launch, nothing changed");

''' + emit("{ pass: pass.length }")


def main():
    node = find_node()
    if node is None:
        print("js assembly: SKIPPED — node не найден ни в PATH, ни у менеджеров версий: " + ", ".join(node_search_paths()))
        return 0
    gone = re.compile(r"\b(assemblyOf|sameAssembly|sameOf|MODEL_KEYS)\b|MachineBuild\.knows\b")
    named = [f"{path.name}:{number}" for path in sorted((ROOT / "static" / "js").glob("*.js"))
             for number, line in enumerate(path.read_text(encoding="utf-8").splitlines(), 1) if gone.search(line)]
    if named:
        print("js assembly: FAILED — the page names a copy of the rule of one assembly again: " + ", ".join(named))
        return 1
    probe = ROOT / "scripts" / ".probe_assembly.tmp.mjs"
    probe.write_text(PROBE.replace("__TABLE__", json.dumps(Contract.table("assembly"), ensure_ascii=False)), encoding="utf-8")
    try:
        env = {**os.environ, "JS_ROOT": str(ROOT / "static/js"), "JS_STUBS": "i18n", "LANG": "en_US.UTF-8", "LC_ALL": "en_US.UTF-8", "TZ": "UTC"}
        proc = subprocess.run(probe_args(node, ROOT / "scripts" / "_js_harness.mjs", probe), capture_output=True, text=True, cwd=ROOT,
                              env=env, timeout=90)
    finally:
        probe.unlink(missing_ok=True)
    if proc.returncode != 0:
        print("js assembly: FAILED — харнесс не отработал")
        print(proc.stderr.strip()[:2000])
        return 1
    count = json.loads(proc.stdout.strip().splitlines()[-1])["pass"]
    print(f"js assembly OK: {count} pins — the page holds no rule of one assembly and keeps a set taken from an assembly as that assembly's "
          "settings, so the controller's rule (contract/assembly.json) compares what the card shows")
    return 0


if __name__ == "__main__":
    sys.exit(main())
