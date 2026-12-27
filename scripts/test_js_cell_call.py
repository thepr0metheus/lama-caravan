#!/usr/bin/env python3
"""Snapshot of static/js/cell-call.js — what a cell answers now, for the rack of its machine's page.

The owner, 2026-11-08, picked from the mockup (Papyrus caravan-machine-page-call): while a cell answers a request the board's drops run
along its blocks, and its dot in the list beside the rack gets the ring of a cable's dot with the line «1 request · 1 waiting · 42 t/s».
The owner, 2026-11-18 (issue #182), shown a model reading a long prompt: the line stood silent — «в работе 1» with no figure, while the
journal said «read pp=176062/176339 8t/s» — and asked for the stage to be signed, its rate shown, and the batch sizes shown while it reads.
What is pinned here is the reading those stand on, loaded FOR REAL with cell-speed.js and model-queue.js (utils is a stub, i18n answers with
the board's own English table):

  CellCall — a cell answers while its server says a count above 0 (CellSpeed's rule, the one the list's "what it is doing" goes by); a
    count not told, 0, text, a fraction or a negative is no call, and a held speed is no work; the stage and its rate are the server's, read
    by CellSpeed; the waiting are its model's queue's, not told (null) while the monitor has not said — not 0; the sizes it reads in are its
    settings' — a whole number above 0, and nothing else is a size ("", text, 0, a fraction are not said, not 0 and not the engine's default);
  the line's words — how many requests, how many wait, the stage signed with the rate of that stage, and while it reads the sizes short
    («×4 2048/512», the hover spelling them out); a rate that cannot be had is said as its reason (no metrics, or nothing measured yet),
    not as silence; nothing at all for a cell that answers none;
  CellCalls — the cells of a machine that answer now, each once, with the requests waiting in the queue of the model each is a copy of:
    a request on a pool's row is on the row's model, one routed straight on the model's output, one on a subscription's row on no queue
    of the caravan's (ModelQueue.keyOf, the rule Routing reads by too); two copies of one model say the same number; a request already in
    a slot is no waiting one; a cell no model reaches has no queue (0 when the monitor said, null when it did not).

Run: python3 scripts/test_js_cell_call.py
"""
import json
import os
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(Path(__file__).resolve().parent))
from _node import find_node, node_search_paths, probe_args  # noqa: E402
from _js_pins import emit  # noqa: E402

# llama.cpp's row as the controller tells the page (contract/controller.json): the fields it keeps each role in, by which the sizes of a build
# on values are read (#651 step 5).
LLAMA_ROW = json.dumps(next(row for row in json.loads((ROOT / "contract" / "controller.json").read_text(encoding="utf-8"))["runners"]
                            if row["id"] == "llama-server"))

PREAMBLE = r"""
import "./_js_globals.mjs";
import { pathToFileURL } from "node:url";
// The line's words are pinned as the board's own English writes them: a reworded string goes red here, not only in the browser.
const en = (await import("../static/js/i18n/en.js")).default;
globalThis.__stubReturns = { "i18n.t": (key, vars = {}) => String(en[key] ?? `?${key}`).replace(/\{(\w+)\}/g, (_, n) => (vars[n] === undefined ? `{${n}}` : vars[n])) };
const { CellCall, CellCalls } = await import(pathToFileURL(process.env.JS_ROOT + "/cell-call.js").href);
const { ModelQueue } = await import(pathToFileURL(process.env.JS_ROOT + "/model-queue.js").href);
const NOW = 1700000000000;   // ms
const s = NOW / 1000;        // the proxy says its times in seconds
const plain = (call) => ({ requests: call.requests, waiting: call.waiting, stage: call.stage, tps: call.tps, calling: call.calling });
const all = (calls) => Object.fromEntries([...calls].map(([id, call]) => [id, plain(call)]));
// Two copies of one model (c1, c2), a cell of another that holds its last speed (c3), one that says no count (c4), one no model reaches (c5).
const SERVERS = [
  { cellId: "c1", requestsProcessing: 2, genTps: 41.5 },
  { cellId: "c2", requestsProcessing: 1, genTps: 30 },
  { cellId: "c3", requestsProcessing: 0, genTps: 55 },
  { cellId: "c4", genTps: 12 },
  { cellId: "c5", requestsProcessing: 1, genTps: 9 },
];
const OUTS = { c1: { id: "mm:qwen" }, c2: { id: "mm:qwen" }, c3: { id: "mm:gemma" }, c4: { id: "mm:gemma" } };
const outputOf = (id) => OUTS[id] || null;
const POOLS = [{ id: "p", steps: [{ id: "r1", kind: "output", output: "mm:qwen" }, { id: "sub", kind: "account", accountId: "a", model: "m" }] }];
const LLAMA_ROW = """ + LLAMA_ROW + r""";
// The monitor's rows: one served, two waiting for qwen (by a pool's row and straight), one on a subscription's row, one in a slot already.
const AGENTS = { "23001": { active: [
  { id: "a", phase: "streaming", routedOutputId: "mm:qwen", slotAt: s - 3 },
  { id: "b", phase: "queued", cloudPoolId: "p", poolStepId: "r1", queue: { since: s - 2 } },
  { id: "c", phase: "queued", routedOutputId: "mm:qwen", queue: { since: s - 1 } },
  { id: "d", phase: "queued", cloudPoolId: "p", poolStepId: "sub", routedOutputId: "mm:qwen", queue: { since: s - 1 } },
  { id: "e", phase: "queued", routedOutputId: "mm:gemma", slotAt: s - 1, queue: { since: s - 4 } } ] } };
const out = {};
"""

PINS = [
    ("a_cell_that_answers", '',
     'plain(CellCall.of({ requestsProcessing: 2, genTps: 41.5 }, 3))',
     '{"requests":2,"waiting":3,"stage":"decode","tps":41.5,"calling":true}',
     "ячейка отвечает, пока её сервер называет число запросов выше 0: число, ждущие в очереди её модели, стадия ответа и скорость этой стадии"),
    ("no_call_without_a_count", '',
     '[{ requestsProcessing: 0, genTps: 55 }, { genTps: 12 }, { requestsProcessing: null }, { requestsProcessing: "2" }, { requestsProcessing: 1.5 }, '
     '{ requestsProcessing: -1 }, null].map((server) => CellCall.of(server, 4) === CellCall.NONE)',
     '[true,true,true,true,true,true,true]',
     "negative: 0, несказанное число, текст, дробь, отрицательное, нет сервера — не вызов: держимая скорость не работа, а «не сказано» — не 0 и не 1"),
    ("none_is_quiet", '',
     'plain(CellCall.NONE)',
     '{"requests":0,"waiting":null,"stage":"","tps":0,"calling":false}',
     "ничего не отвечающая ячейка: ни запросов, ни стадии, ни скорости, ждущие не сказаны"),
    ("waiting_is_told_or_not", '',
     '[new CellCall({ requests: 1, waiting: 0 }).waiting, new CellCall({ requests: 1 }).waiting, new CellCall({ requests: 1, waiting: -2 }).waiting, '
     'new CellCall({ requests: 1, waiting: 1.5 }).waiting, new CellCall({ requests: 1, waiting: "3" }).waiting]',
     '[0,null,null,null,null]',
     "ждущих 0 — это сказано; negative: не сказанное, отрицательное, дробь, текст — null, не 0"),
    # ── the stage of the answer and the figure of that stage (issue #182) ──
    ("the_stage_and_its_figure", '',
     '[CellCall.of({ requestsProcessing: 1, promptTps: 8.4, slotConfig: { PARALLEL: "4", BATCH_SIZE: "2048", UBATCH_SIZE: "512" } }), '
     'CellCall.of({ requestsProcessing: 2, genTps: 41.6 }), CellCall.of({ requestsProcessing: 1 })]'
     '.map((c) => [c.stage, c.tps, c.slots, c.batch, c.ubatch])',
     '[["prefill",8.4,4,2048,512],["decode",41.6,null,null,null],["",0,null,null,null]]',
     "стадия ответа и её скорость — по правилам CellSpeed: чтение, пока сервер читает промпт, генерация, пока пишет ответ; размеры, в которые "
     "ячейка читает, — из её настроек запуска"),
    ("a_size_is_a_whole_number", '',
     '[CellCall.size("2048"), CellCall.size(512), CellCall.size(" 4 "), CellCall.size("2048.0"), '
     '[CellCall.size(undefined), CellCall.size(null), CellCall.size(""), CellCall.size("0"), CellCall.size("-8"), CellCall.size("1.5"), CellCall.size("auto")].every((v) => v === null)]',
     '[2048,512,4,2048,true]',
     "размер — целое число выше 0, текстом или числом; negative: не сказанное, 0, отрицательное, дробь, слово — null, не 0 и не размер по умолчанию"),
    ("sizes_are_said_only_while_reading", '',
     '[CellCall.of({ requestsProcessing: 1, promptTps: 8, slotConfig: { PARALLEL: "4", BATCH_SIZE: "2048", UBATCH_SIZE: "512" } }).batchWords, '
     'CellCall.of({ requestsProcessing: 1, promptTps: 8, slotConfig: { BATCH_SIZE: "2048" } }).batchWords, '
     'CellCall.of({ requestsProcessing: 1, promptTps: 8 }).batchWords, '
     'CellCall.of({ requestsProcessing: 1, genTps: 41, slotConfig: { PARALLEL: "4", BATCH_SIZE: "2048", UBATCH_SIZE: "512" } }).batchWords]',
     '["×4 2048/512","2048","",""]',
     "размеры пишутся в стадии чтения, которую они и режут: без одного — только второй, без обоих — пусто; negative: в генерации — пусто, "
     "хоть настройки и те же"),
    ("the_sizes_of_a_build_on_values_are_its_words", '',
     '[{ parallel: "2", batch: "1024", ubatch: null }, {}, undefined]'
     '.map((words) => CellCall.of({ requestsProcessing: 1, promptTps: 8, slotConfig: { PARALLEL: "4", BATCH_SIZE: "2048", UBATCH_SIZE: "512",'
     ' ...(words ? { roleWords: words } : {}) } }, null, LLAMA_ROW)).map((c) => [c.slots, c.batch, c.ubatch, c.batchWords])'
     '.concat([[...CellCalls.of([{ cellId: "c9", requestsProcessing: 1, promptTps: 8, slotConfig: { PARALLEL: "4", roleWords: { parallel: "3" } } }],'
     ' { agents: null, outputOf, now: NOW, rowOf: () => LLAMA_ROW })].map(([id, call]) => [id, call.slots])])',
     '[[2,1024,null,"×2 1024"],[null,null,null,""],[4,2048,512,"×4 2048/512"]]'.replace("]]", "],[[\"c9\",3]]]"),
     "#651 шаг 5: размеры сборки на значениях — слова её значений по строке реестра её движка: 2 слота, пакет 1024, микропакета роль "
     "пуста — его нет; negative: поля, что оставил перенос (4, 2048, 512), не читаются ни при пустых ролях, ни при ролях без держателя; "
     "сборка на полях с той же строкой читает свои поля; вызовы машины берут строку у вызывающего"),
    ("the_hover_spells_the_sizes_out", '',
     '[CellCall.of({ requestsProcessing: 1, promptTps: 8, slotConfig: { PARALLEL: "4", BATCH_SIZE: "2048", UBATCH_SIZE: "512" } }).batchHint, '
     'CellCall.of({ requestsProcessing: 1, promptTps: 8, slotConfig: { UBATCH_SIZE: "512" } }).batchHint, '
     'CellCall.of({ requestsProcessing: 1, genTps: 41, slotConfig: { PARALLEL: "4" } }).batchHint]',
     '["Slots 4 · Batch / micro-batch 2048 / 512","Batch / micro-batch 512",""]',
     "наведение разбирает запись: «Slots 4 · Batch / micro-batch 2048 / 512»; negative: размеры генерации не подписываются — и в наведении"),
    ("the_line_signed_by_stage", '',
     '[CellCall.of({ requestsProcessing: 1, promptTps: 8.4, slotConfig: { PARALLEL: "4", BATCH_SIZE: "2048", UBATCH_SIZE: "512" } }).words(), '
     'CellCall.of({ requestsProcessing: 2, genTps: 41.6 }, 3).words(), CellCall.of({ requestsProcessing: 2, genTps: 59.4 }).words(), '
     'CellCall.of({ requestsProcessing: 1, noMetrics: true }).words(), CellCall.of({ requestsProcessing: 1 }).words(), CellCall.NONE.words()]',
     '["1 request · reading the prompt 8\u00a0t/s · ×4 2048/512","2 requests · 3 waiting · generating 42\u00a0t/s",'
     '"2 requests · generating 59\u00a0t/s","1 request · not measured: the assembly\'s server keeps no metrics",'
     '"1 request · no request measured yet",""]',
     "строка подписывает стадию и её скорость: чтение — своей, генерация — своей, пока модель отвечает она не молчит; числа целые, как их "
     "говорит колонка списка; negative: нет цифры — названа её причина (сервер не отдаёт метрик, либо ни один запрос ещё не измерен), "
     "а не молчание; не отвечающая ячейка — пустая строка"),
    ("the_machines_calls", '',
     'all(CellCalls.of(SERVERS, { agents: AGENTS, pools: POOLS, outputOf, now: NOW }))',
     '{"c1":{"requests":2,"waiting":2,"stage":"decode","tps":41.5,"calling":true},"c2":{"requests":1,"waiting":2,"stage":"decode","tps":30,"calling":true},'
     '"c5":{"requests":1,"waiting":0,"stage":"decode","tps":9,"calling":true}}',
     "вызовы машины: только отвечающие ячейки; две копии одной модели называют одну её очередь — ждут двое: со строки пула и напрямую; "
     "negative: запрос на строке подписки и запрос, уже занявший место, не ждут; держимая скорость и несказанное число — не вызов; "
     "ячейка, к которой не ведёт ни одна модель, — без очереди, 0"),
    ("the_monitor_has_not_said", '',
     'all(CellCalls.of(SERVERS, { agents: null, pools: POOLS, outputOf, now: NOW }))',
     '{"c1":{"requests":2,"waiting":null,"stage":"decode","tps":41.5,"calling":true},"c2":{"requests":1,"waiting":null,"stage":"decode","tps":30,"calling":true},'
     '"c5":{"requests":1,"waiting":null,"stage":"decode","tps":9,"calling":true}}',
     "negative: монитор ещё не сказал — ячейки отвечают по своему счёту, а ждущих не знают (null, не 0)"),
    ("each_cell_once", '',
     '[...CellCalls.of([{ cellId: "c1", requestsProcessing: 1 }, { cellId: "c1", requestsProcessing: 3 }, { requestsProcessing: 2 }, null, '
     '{ cellId: "", requestsProcessing: 1 }], { agents: {}, outputOf, now: NOW })].map(([id, call]) => [id, call.requests])',
     '[["c1",1]]',
     "каждая ячейка — один раз, первая запись; negative: строка без имени ячейки и пустая — не ячейки"),
    ("no_servers", '',
     '[CellCalls.of(undefined).size, CellCalls.of([]).size, CellCalls.of(SERVERS).size]',
     '[0,0,3]',
     "boundary: без ячеек — пусто; без монитора, пулов и выходов — отвечающие всё равно названы"),
    # ── the rule of which model a request is on (model-queue.js ModelQueue.keyOf, Routing's PoolBoard.queueKey reads it too) ──
    ("queue_key_rule", '',
     '[ModelQueue.keyOf({ cloudPoolId: "p", poolStepId: "r1", routedOutputId: "mm:lost" }, POOLS), '
     'ModelQueue.keyOf({ cloudPoolId: "p", poolStepId: "sub", routedOutputId: "mm:qwen" }, POOLS), '
     'ModelQueue.keyOf({ routedOutputId: "mm:gemma" }, POOLS), ModelQueue.keyOf({ cloudPoolId: "gone", poolStepId: "r1", routedOutputId: "mm:big" }, POOLS), '
     'ModelQueue.keyOf({ cloudPoolId: "p", poolStepId: "r9" }, POOLS), ModelQueue.keyOf({}, POOLS), ModelQueue.keyOf({ routedOutputId: "mm:x" }), ModelQueue.keyOf(null, POOLS)]',
     '["out:mm:qwen","","out:mm:gemma","out:mm:big","","","out:mm:x",""]',
     "модель запроса — по строке пула, на которой он сейчас, а не по выходу, которым шёл; пришедший напрямую — по выходу модели; "
     "negative: строка подписки и строка, которой у пула нет, — ни одной очереди; запрос без адреса — ни одной"),
    ("output_key", '',
     '[ModelQueue.outputKey("mm:qwen"), ModelQueue.outputKey(""), ModelQueue.outputKey(undefined), ModelQueue.outputKey(null)]',
     '["out:mm:qwen","","",""]',
     "ключ модели по её выходу — одно правило для Маршрутизации и страницы машины; negative: нет выхода — нет ключа"),
]

_fail = []


def check(cond, msg):
    print(("  ok  " if cond else " FAIL ") + msg)
    if not cond:
        _fail.append(msg)


def main():
    if len(PINS) < 10:
        print(f"js cell-call FAILED: всего {len(PINS)} пинов — снимок урезан")
        return 1
    node = find_node()
    if node is None:
        print("js cell-call: SKIPPED — node не найден: " + ", ".join(node_search_paths()))
        return 0

    def blocks(pins, sink):
        return [f"try {{ {setup}\n  {sink}[{json.dumps(pid)}] = {expr}; }} "
                f"catch (e) {{ {sink}[{json.dumps(pid)}] = {{ __threw: String(e && e.message || e) }}; }}"
                for pid, setup, expr, _exp, _msg in pins]

    # Pins don't depend on each other: the same set run in reverse order must give the same values.
    probe = (PREAMBLE + "\n".join(blocks(PINS, "out")) + "\nconst rev = {};\n"
             + "\n".join(blocks(list(reversed(PINS)), "rev"))
             + emit("{ out, rev }"))
    harness = ROOT / "scripts" / "_js_harness.mjs"
    path = ROOT / "scripts" / ".probe_js_cell_call.tmp.mjs"
    path.write_text(probe)
    try:
        env = {**os.environ, "JS_ROOT": str(ROOT / "static" / "js"), "JS_STUBS": "i18n,utils",
               "LANG": "en_US.UTF-8", "LC_ALL": "en_US.UTF-8", "TZ": "UTC"}
        run = subprocess.run(
            probe_args(node, harness, path), capture_output=True, text=True, env=env, cwd=ROOT, timeout=120)
    finally:
        path.unlink(missing_ok=True)
    if run.returncode != 0:
        print(run.stdout)
        print(run.stderr)
        print(f"js cell-call FAILED: node вышел с кодом {run.returncode}")
        return 1
    both = json.loads(run.stdout.strip().splitlines()[-1])
    got, rev = both["out"], both["rev"]
    print("вызов ячейки: сколько запросов она считает, сколько ждут её модели, скорость:")
    for pid, _s, _e, expected, msg in PINS:
        want, have = json.loads(expected), got.get(pid, "\0missing")
        check(have == want, msg if have == want else
              f"{msg}\n        ожидалось {json.dumps(want, ensure_ascii=False)[:300]}"
              f"\n        получено  {json.dumps(have, ensure_ascii=False)[:300]}")
        if have != rev.get(pid, "\0missing"):
            _fail.append(f"пин {pid} зависит от порядка")
    print()
    if _fail:
        print(f"FAILED ({len(_fail)}):")
        for m in _fail:
            print("  - " + m.splitlines()[0])
        return 1
    print(f"js cell-call OK: настоящие модули в node, {len(PINS)} пинов значениями")
    return 0


if __name__ == "__main__":
    sys.exit(main())
