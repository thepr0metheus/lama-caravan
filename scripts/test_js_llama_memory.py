#!/usr/bin/env python3
"""Snapshot of the browser's copy of "what a llama.cpp start will hold of its machine's memory" (static/js/cell-plan.js, LlamaMemory).

The rule is the program's (rust/crates/rules/src/llama_memory.rs): the controller works the parts out and sends them in the start
(`ram.need`), and the scout sizes the cell's scope by them (issue #189 — a Basalt assembly held 42.4 GiB under the 42.3 GiB its
scope had been given, its ceiling sized by weights alone). The browser draws the same figures into the estimate's chips, and the
operator reads those chips before starting the cell. Two copies run ONE table of cases, contract/llama_memory.json: the KV cache
of the window the cell asks for, the compute buffers of its batches, and what its draft holds in memory — each in MiB, and null
where the rule has nothing to go on. A case the copies answer differently turns this red or
rust/crates/admin/tests/contract.rs red. A build on values (#651 step 5) is a case too: the words of its values laid on its config,
which both copies read in place of the fields its move left — the page by the registry row of llama.cpp (`roleFields`), the program by
its words (`LlamaRoleFields::words`).

Run: python3 scripts/test_js_llama_memory.py
"""
import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from _js_pins import run  # noqa: E402

CONTRACT = Path(__file__).resolve().parent.parent / "contract"
TABLE = json.loads((CONTRACT / "llama_memory.json").read_text(encoding="utf-8"))
CASES = TABLE["cases"]
# llama.cpp's row of the registry as the controller sends it: the fields it keeps each role in (`roleFields`), by which the page reads a
# build on values' words.
LLAMA_ROW = next(row for row in json.loads((CONTRACT / "controller.json").read_text(encoding="utf-8"))["runners"]
                 if row["id"] == "llama-server")

# One reading of a row, both figures of it: `null` is the rule saying nothing, and the same word in the table — 0 would be a
# figure for what nobody weighed, which is the mistake the scope ceiling of issue #189 was made of.
PREAMBLE = r"""
import "./_js_globals.mjs";
import { pathToFileURL } from "node:url";
const P = await import(pathToFileURL(process.env.JS_ROOT + "/cell-plan.js").href);
const CASES = """ + json.dumps(CASES) + r""";
const EXPERT_CASES = """ + json.dumps(TABLE["expertCases"]) + r""";
const LLAMA_ROW = """ + json.dumps(LLAMA_ROW) + r""";
const near = (got, want) => (got === null || want === null ? got === want : Math.abs(got - want) <= Math.max(1e-9, Math.abs(want) * 1e-9));
const parts = (c) => {
  const fields = P.CellFields.ofConfig(c.config, {}, LLAMA_ROW);
  return [P.LlamaMemory.kvCacheMiB(c.meta, fields), P.LlamaMemory.buffersMiB(c.meta, fields), P.LlamaMemory.draftMiB(fields, c.draftRow)];
};
const of = (c) => parts(c).map((got, i) => [got, [c.kvCacheMiB, c.buffersMiB, c.draftMiB][i]]);
const wrong = (c) => of(c).some(([got, want]) => !near(got, want));
const reset = () => {};
"""

PINS = [
    ("expert_weights_in_ram", "",
     r"""EXPERT_CASES.filter((c) =>
       !near(P.LlamaMemory.expertMiB(c.meta, { nCpuMoe: c.config.N_CPU_MOE, cpuMoe: c.config.CPU_MOE }, c.hostLayers), c.expertMiB)
     ).map((c) => c.say)""",
     "[]",
     "доля экспертных весов в RAM совпадает с Rust для всех экспертов, части слоёв и плотной модели"),
    ("the_table_of_cases", "",
     r"""CASES.filter(wrong).map((c) => [c.say, parts(c)])""",
     "[]",
     "таблица случаев — та же, что у программы: кэш, буферы и черновик каждой ячейки сошлись (названы только расхождения)"),

    ("the_table_holds_both_answers", "",
     r"""[CASES.filter((c) => c.kvCacheMiB === null).length, CASES.filter((c) => c.kvCacheMiB !== null).length,
            CASES.filter((c) => c.draftMiB === null).length, CASES.filter((c) => typeof c.draftMiB === "number" && c.draftMiB > 0).length]""",
     "[" + str(len([c for c in CASES if c["kvCacheMiB"] is None])) + "," +
     str(len([c for c in CASES if c["kvCacheMiB"] is not None])) + "," +
     str(len([c for c in CASES if c["draftMiB"] is None])) + "," +
     str(len([c for c in CASES if isinstance(c["draftMiB"], (int, float)) and c["draftMiB"] > 0])) + "]",
     "в таблице есть и измеренное, и «неизвестно», и черновик, что весит, и черновик, чего не взять: таблица из нулей ничего не держит"),

    ("a_window_of_its_own",
     r"""const m = { blockCount: 80, headCount: 64, headCountKv: 8, keyLength: 128, embeddingLength: 8192, contextLength: 131072 };
        const at = (ctx) => P.LlamaMemory.kvCacheMiB(m, P.CellFields.ofConfig({ CTX_SIZE: ctx }, {}));""",
     r"""[at("262144") / at("32768"), at(""), at("0")]""",
     "[8,40960,40960]",
     "defect-history (#189): кэш растёт вместе с окном, которое просит ячейка: 262144 токенов — восемь раз по 32768; пустое окно и «0» — "
     "окно обучения модели, а не ноль"),

    ("nothing_measured_is_nothing_drawn", "",
     r"""[P.LlamaMemory.kvCacheMiB({}, P.CellFields.ofConfig({ CTX_SIZE: "4096" }, {})),
            P.LlamaMemory.buffersMiB({ blockCount: 80 }, P.CellFields.ofConfig({ BATCH_SIZE: "2048" }, {})),
            P.LlamaMemory.draftMiB(P.CellFields.ofConfig({}, {}))]""",
     "[null,null,0]",
     "negative: заголовок без слоёв и без ширины не рисует ни кэша, ни буферов; ячейка без черновика — известный ноль, а не неизвестно"),
]


if __name__ == "__main__":
    sys.exit(run("js llama-memory", ".probe_js_llama_memory.tmp.mjs", PREAMBLE, PINS))
