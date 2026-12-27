#!/usr/bin/env python3
"""Snapshot of static/js/topology-modals.js — a row of the request log in words, the queue's thresholds, a client's own name.

Log: a row in one line and its parsed details. Thresholds: the answer of the recalculation is kept, and a refusal
leaves what was known. Write paths: a client is stopped by its id, a client's name goes trimmed, an empty one
gives the machine's name back.

Run: python3 scripts/test_js_topology_modals.py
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

STUBS = ("polling,topology-dnd,topology-render,dialogs,charts,cables,cloud,history,favorites,config-locator,"
         "onboarding,onboarding-tours,usage-stats,dialog-llamas,models-page,system-page,memory,"
         "command-preview,llama-edit,remote-cells,topology-nodes")

PREAMBLE = r"""
import "./_js_globals.mjs";
import { IconSnapshot } from "./_icon_snapshot.mjs";
IconSnapshot.useNames();
import { pathToFileURL } from "node:url";
const st = await import(pathToFileURL(process.env.JS_ROOT + "/state.js").href);
st.setState({ config: {} });
st.setTopology({ proxies: [], clients: [], routers: [], assignments: {} });
const m = await import(pathToFileURL(process.env.JS_ROOT + "/topology-modals.js").href);
const toastEl = () => ({ textContent: "", classList: { add() {}, remove() {} } });
const toastText = () => globalThis.__fields.toast.textContent;
const calls = () => globalThis.__fetchCalls.map((c) => ({ path: c.path, method: c.method, body: c.body === null ? null : JSON.parse(c.body) }));
const TOPO = (extra = {}) => ({ proxies: [{ id: "ctl:proxy:23001", label: "hotel" }], clients: [{ id: "box-a", name: "Box A", agents: [{ id: "hotel", name: "Hotel" }] }], routers: [], assignments: {}, ...extra });
const reset = () => {
  st.setState({ config: {} }); st.setTopology(TOPO());
  globalThis.__stubReturns = { "dialogs.appPrompt": async () => null };
  globalThis.__fields = { toast: toastEl() };
  globalThis.__fetchCalls.length = 0; globalThis.__fetchReply = {};
};
reset();
const out = {};
"""

PINS = [
    # ── the queue's thresholds ──
    ("thresholds_kept_from_the_answer",
     'globalThis.__fetchReply["/api/queue-thresholds/recalc"] = { thresholds: { proxies: [{ id: "ctl:proxy:23001", effectiveAbortPct: 70 }] } };',
     'await (async () => { await m.recalcQueueThresholds(); const kept = m.queueThresholds.proxies[0].effectiveAbortPct;'
     ' globalThis.__fetchReply["/api/queue-thresholds/recalc"] = { __status: 500, error: "nope" }; await m.recalcQueueThresholds();'
     ' return [kept, m.queueThresholds.proxies[0].effectiveAbortPct, calls().map((c) => `${c.method} ${c.path}`), toastText()]; })()',
     '[70,70,["POST /api/queue-thresholds/recalc","POST /api/queue-thresholds/recalc"],""]',
     "пороги очереди: ответ пересчёта запомнен; negative: отказ оставляет прежние и ничего не говорит"),
    # ── write paths ──
    ("stop_unknown_proxy_noop", '', 'await (async () => { await m.stopTopologyProxy("ctl:proxy:29999"); return calls().length; })()', '0', "negative: неизвестный прокси — ни запроса"),
    ("stop_proxy", '', 'await (async () => { await m.stopTopologyProxy("ctl:proxy:23001"); return [calls()[0].path, calls()[0].body, toastText()]; })()', '["/api/agent-proxies/stop",{"routeId":"ctl:proxy:23001"},"stop requested"]', "остановка клиента: его id на провод, тост"),
    ("alias_saved_trimmed", 'globalThis.__stubReturns["dialogs.appPrompt"] = async () => "  Box Alpha "; globalThis.__fetchReply["/api/topology/client-alias"] = { ok: true, topology: TOPO({ clients: [] }) };',
     'await (async () => { await m.editTopologyClientAlias("box-a", "Box A"); return [calls()[0].path, calls()[0].body, toastText(), st.topology.clients.length]; })()',
     '["/api/topology/client-alias",{"hostId":"box-a","name":"Box Alpha"},"client name saved",0]', "псевдоним: обрезан, topology из ответа применена"),
    ("alias_empty_resets_cancel_sends_nothing", 'globalThis.__stubReturns["dialogs.appPrompt"] = async () => "   ";',
     'await (async () => { await m.editTopologyClientAlias("box-a", "Box A"); const a = [calls()[0].body.name, toastText()]; globalThis.__stubReturns["dialogs.appPrompt"] = async () => null; await m.editTopologyClientAlias("box-a", "Box A"); return [...a, calls().length]; })()',
     '["","client name reset",1]', "пустое имя — сброс; отмена — ни запроса"),
    # ── logs ──
    ("log_summary", '', 'm.topologyLogSummary({ timeIso: "10:00", event: "proxy", item: { route: "hotel", port: 23001, status: 502, error: "upstream down" } })', '"10:00 · proxy · hotel · status 502 · upstream down"', "сводка строки лога — поля через «·», пустые пропущены; negative: номер клиента из старой строки не показан"),
    ("log_summary_empty", '', 'm.topologyLogSummary({})', '""', "negative: пустая строка лога — пусто"),
    ("log_detail_sections", '', '(h => [h.includes("Upstream error body"), h.includes("&quot;code&quot;: 400"), h.includes("model: gpt-5.6"), h.includes("<td>1234 ms</td>"), h.includes("waited: 800 m"), h.includes("Raw JSON"), h.includes("log-detail-value")])(m.renderTopologyLogDetail({ upstreamErrorBody: "{\\"code\\":400}", cloudMeta: { model: "gpt-5.6", toolCount: 2 }, item: { status: 400, error: "bad", durationMs: 1234, queue: { queuedMs: 800 } } }))',
     '[true,true,true,true,true,true,false]', "детали: тело ошибки красиво, пилюли облака, таблица полей, очередь, raw; отдельная строка ошибки не дублируется при теле"),
    ("controller_modals_gone", '', '["renderTopologyGpuModal", "renderTopologyLlamaDetail"].filter((k) => k in m)', '[]',
     "negative: модалов «GPU — логи и сырой API» и «детали модели» одиночного сервера контроллера больше нет (шаг 6.9)"),
]


_fail = []


def check(cond, msg):
    print(("  ok  " if cond else " FAIL ") + msg)
    if not cond:
        _fail.append(msg)


def main():
    if len(PINS) < 9:
        print(f"js topology-modals FAILED: всего {len(PINS)} пинов — снимок урезан")
        return 1
    node = find_node()
    if node is None:
        print("js topology-modals: SKIPPED — node не найден: " + ", ".join(node_search_paths()))
        return 0

    def blocks(pins, sink):
        return [f"try {{ reset(); {setup}\n  {sink}[{json.dumps(pid)}] = {expr}; }} "
                f"catch (e) {{ {sink}[{json.dumps(pid)}] = {{ __threw: String(e && e.message || e) }}; }}"
                for pid, setup, expr, _exp, _msg in pins]

    # Pins don't depend on each other: the same set run in reverse order
    # must give the same values.
    probe = (PREAMBLE + "\n".join(blocks(PINS, "out")) + "\nconst rev = {};\n"
             + "\n".join(blocks(list(reversed(PINS)), "rev"))
             + emit("{ out, rev }"))
    harness = ROOT / "scripts" / "_js_harness.mjs"
    path = ROOT / "scripts" / ".probe_js_topology_modals.tmp.mjs"
    path.write_text(probe)
    try:
        env = {**os.environ, "JS_ROOT": str(ROOT / "static" / "js"), "JS_STUBS": STUBS,
               "LANG": "en_US.UTF-8", "LC_ALL": "en_US.UTF-8", "TZ": "UTC"}
        run = subprocess.run(
            probe_args(node, harness, path), capture_output=True, text=True, env=env, cwd=ROOT, timeout=120)
    finally:
        path.unlink(missing_ok=True)
    if run.returncode != 0:
        print(run.stdout); print(run.stderr)
        print(f"js topology-modals FAILED: node вышел с кодом {run.returncode}")
        return 1
    both = json.loads(run.stdout.strip().splitlines()[-1])
    got, rev = both["out"], both["rev"]
    print("строка журнала, пороги очереди, имя клиента:")
    for pid, _s, _e, expected, msg in PINS:
        want, have = json.loads(expected), got.get(pid, "\0missing")
        check(have == want, msg if have == want else
              f"{msg}\n        ожидалось {json.dumps(want, ensure_ascii=False)[:200]}"
              f"\n        получено  {json.dumps(have, ensure_ascii=False)[:200]}")
        if have != rev.get(pid, "\0missing"):
            _fail.append(f"пин {pid} зависит от порядка")
    print(f"порядок: {len(PINS)} пинов дают те же значения в обратном порядке" if not _fail else "")
    print()
    if _fail:
        print(f"FAILED ({len(_fail)}):")
        for m in _fail:
            print("  - " + m.splitlines()[0])
        return 1
    print(f"js topology-modals OK: настоящий модуль в node, {len(PINS)} пинов значениями")
    return 0


if __name__ == "__main__":
    sys.exit(main())
