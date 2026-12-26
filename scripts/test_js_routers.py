#!/usr/bin/env python3
"""The Routing card on the main board."""
import json
import os
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(Path(__file__).resolve().parent))
from _node import find_node, node_search_paths, probe_args  # noqa: E402
from _js_pins import emit  # noqa: E402

STUBS = ("polling,topology-dnd,topology-render,topology-modals,topology-nodes,charts,cables,cloud,history,"
         "dialogs,favorites,config-locator,onboarding,usage-stats,dialog-llamas,"
         "models-page,system-page,onboarding-tours,memory,command-preview,llama-edit,remote-cells")

PREAMBLE = r"""
import "./_js_globals.mjs";
import { IconSnapshot } from "./_icon_snapshot.mjs";
IconSnapshot.useNames();
import { pathToFileURL } from "node:url";
const st = await import(pathToFileURL(process.env.JS_ROOT + "/state.js").href);
st.setState({ config: {} });
st.setTopology({ proxies: [], clients: [], routers: [], assignments: {} });
Date.now = () => 1_700_000_100_000;
const m = await import(pathToFileURL(process.env.JS_ROOT + "/routers.js").href);
const en = (await import(pathToFileURL(process.env.JS_ROOT + "/i18n/en.js").href)).default;
const fill = (s, v) => String(s).replace(/\{(\w+)\}/g, (_, k) => v[k]);
// Тост — то, что видит оператор: третий след действия рядом с проводом и
// состоянием. Без элемента настоящий toast() падает на null, и харнесс выдавал
// бы свой артефакт за поведение модуля.
const toastEl = () => ({ textContent: "", classList: { add() {}, remove() {} } });
const toastText = () => globalThis.__fields.toast.textContent;
const reset = () => { st.setState({ config: {} });
  st.setTopology({ proxies: [], clients: [], routers: [], assignments: {} });
  st.ui.latestSystemMonitor = null; globalThis.__fields = { toast: toastEl() };
  globalThis.__fetchCalls.length = 0; globalThis.__fetchReply = {}; };
reset();
const calls = () => globalThis.__fetchCalls.map((c) => ({ path: c.path, method: c.method, body: c.body }));
// A model of a machine's entry as the controller makes its output (rust/crates/admin/src/fleet/machine_models.rs): on the
// scout's address and port, named by the model, the ports its running copies leased beside it. A cell is no output of its own
// since 2026-11-07: it holds a port only while it runs.
const MM = (id, model, extra = {}) => ({ id, label: model, upstreamHost: "10.0.0.5", upstreamPort: 8092, upstreamType: "machine", providerId: "",
  upstreamModel: model, hostId: "m-ctl", copyPorts: [], ...extra });
const ROUTER = (extra = {}) => ({ id: "router:default", name: "default", outputs: [
  MM("mm:qwen-emb", "Qwen3-Embedding-0.6B", { upstreamHost: "127.0.0.1" }),
  { id: "cb:terra", label: "☁ gpt-5.6-terra", upstreamHost: "", upstreamPort: 0, upstreamType: "cloud", providerId: "gpt-5-6-terra" },
], ...extra });
// A pool is one output, cb:<pool id> (rust/crates/admin/src/proxies/config.rs, pool_output).
const STEP = (id, accountId, model, extra = {}) => ({ id, accountId, model, enabled: true, switchAt: {}, ...extra });
const CLOUD = (pool = {}) => ({ cloudAccounts: [{ id: "openai-subscription", type: "openai", name: "OpenAI (ChatGPT Plus)" }, { id: "or", type: "openrouter", name: "OpenRouter" }],
  pools: [{ id: "gpt-5-6-terra", name: "Terra", ports: [], steps: [STEP("s1", "openai-subscription", "gpt-5.6-terra"), STEP("s2", "or", "vendor/terra")], ...pool }] });
const MON = (items, id = "ctl:proxy:23001") => ({ latest: { agentProxies: { agents: { [id]: { routeId: id, active: items.active || [], recent: items.recent || [] } } } } });
const out = {};
"""

PINS = [
    ("card_counts_the_clients_and_the_pools",
     'st.setTopology({ ...st.topology, ...CLOUD(), routers: [ROUTER()], proxies: ['
     ' { id: "ctl:proxy:23001", kind: "consumer", label: "Hermes", deny: [] }, { id: "ctl:proxy:23002", kind: "consumer", label: "Bot", deny: ["pool:terra"] },'
     ' { id: "ctl:proxy:23003", kind: "consumer", label: "Zed", deny: [] },'
     ' { id: "ctl:proxy:23050", label: "old agent" }] });',
     '(h => [h.includes(`${en.topologyClientsSection} 3 · ${en.topologyLlamaServersSection} ${st.topology.pools.length}`),'
     ' st.topology.pools.some((p) => h.includes(`data-t-id="${p.id}"`) || h.includes(String(p.name || p.id))), ["router-pool-name", "board-routing-pool", "router-outputs"].some((x) => h.includes(x)),'
     ' h.includes(\'data-t="board-routing-card"\'), h.includes(`title="${en.rtTitleOpenRouting}"`), h.includes("data-topology-router-input"), h.includes("data-topology-router-output"), h.includes(" out "),'
     ' h.includes("/3")])'
     '(m.renderTopologyRouterCard(st.topology.routers[0]))',
     '[true,false,false,true,true,true,true,false,false]',
     "карточка Маршрутизации маленькая (владелец, 2026-10-13: «без перечисления всего внутри»): имя и две цифры — сколько клиентов (каждый идёт в "
     "Маршрутизацию с 1.3.675: видит все пулы и модели, и тот, кому что-то запрещено) и сколько пулов; щелчок открывает Маршрутизацию; вход для канатов "
     "клиентов и выход к машинам и провайдерам, которых ведут пулы (владелец, 2026-10-12); negative: имён пулов на ней нет, ни чипов, ни списка; "
     "счётчиков графа (in · out) нет; агент старого вида — не клиент входа; дроби «с канатом из всех» больше нет — все с канатом"),
    ("card_counts_the_builtin_client",
     'st.setTopology({ ...st.topology, ...CLOUD(), routers: [ROUTER()], proxies: ['
     ' { id: "ctl:proxy:23001", kind: "consumer", label: "Hermes", deny: [] },'
     ' { id: "ctl:proxy:23005", kind: "consumer", label: "Open WebUI", builtin: "open-webui", deny: [] },'
     ' { id: "ctl:proxy:23002", kind: "consumer", label: "Bot", deny: [] },'
     ' { id: "ctl:proxy:23003", kind: "consumer", label: "openwebui", deny: [] }] });',
     '(h => [h.includes(`${en.topologyClientsSection} 4 ·`), h.includes(`${en.topologyClientsSection} 2 ·`)])(m.renderTopologyRouterCard(st.topology.routers[0]))',
     '[true,false]',
     "встроенный Open WebUI считается, как любой клиент (живая доска 2026-10-27 писала «5/6» при всех шести с канатами — так было, пока счёт шёл по наборам); "
     "negative: счёт не по наборам и не по полю builtin"),
    ("card_without_pools_says_zero",
     'st.setTopology({ ...st.topology, pools: [], routers: [ROUTER()] });',
     '(h => [h.includes(`${en.topologyLlamaServersSection} 0`), h.includes("router-output-row"), h.includes(en.rtNoPools), h.includes("router-pool-name")])(m.renderTopologyRouterCard(st.topology.routers[0]))',
     '[true,false,false,false]',
     "пулов нет — карточка так и говорит цифрой «0»; negative: ни строки «пулов нет», ни имён, ни пустого списка"),
    # Issue #769: "Clients 0 · Pools 0" over files nobody read is a count of nothing that was counted.
    ("card_of_lists_nobody_read_counts_none",
     'globalThis.__card = (known, names) => { st.setTopology({ ...st.topology, ...CLOUD(), proxies: [{ id: "client-a", kind: "consumer", label: "Hermes", deny: [] }], routers: [ROUTER({ outputs: [], inputs: [] })], entryModels: ["gpt-5.6-terra"],'
     ' unreadLists: Object.fromEntries(names.map((name) => [name, { known, params: { file: "x.json", why: "y" } }])) }); const h = m.renderTopologyRouterCard(st.topology.routers[0]);'
     ' return [h.match(/data-t="board-routing-counts" data-t-state="([\\w-]+)">([^<]*)</)].map((found) => [found[1], found[2]])[0]; };',
     '(() => { try { return [__card(false, ["clients", "pools"]), __card(false, ["clients"]), __card(true, ["clients", "pools"])]; } finally { delete globalThis.__card; st.setTopology({ ...st.topology, unreadLists: undefined }); } })()',
     json.dumps([["counted", "Clients ? · Pools ?"], ["counted", "Clients ? · Pools 1"], ["none", "Clients 1 · no outputs"]]),
     "файл клиентов или пулов не прочитан ни разу: вместо счёта «?», и «нет выходов» не говорится — о маршрутизаторе ничего не известно; negative: файл испортился на ходу — "
     "последний прочитанный список считается как раньше"),
    ("card_without_outputs_says_so_in_words",
     'st.setTopology({ ...st.topology, pools: [], entryModels: [], routers: [ROUTER({ outputs: [], rules: { default: "", schedule: [], bySource: [] } })],'
     ' proxies: [{ id: "client-a", kind: "consumer", label: "Hermes", deny: [] }] });',
     '(() => { const card = () => m.renderTopologyRouterCard(st.topology.routers[0]);'
     ' const said = (h) => [h.match(/data-t="board-routing-counts" data-t-state="([\\w-]+)"/)?.[1] || null,'
     '  h.includes(`${en.topologyClientsSection} 1 · ${en.rtNoOutputsNowhere}</span>`), h.includes(`${en.topologyClientsSection} 1 · ${en.rtNoOutputs}</span>`),'
     '  h.includes(`${en.topologyClientsSection} 1 · ${en.topologyLlamaServersSection} 0</span>`), h.includes(\'class="router-meta no-outputs"\')];'
     ' const nowhere = card(); st.setTopology({ ...st.topology, entryModels: ["gpt-5.6-terra"] }); const subscription = card();'
     ' st.setTopology({ ...st.topology, entryModels: undefined }); const unread = card();'
     ' st.setTopology({ ...st.topology, routers: [ROUTER()] }); const outputs = card();'
     ' return [said(nowhere), said(subscription), said(unread), said(outputs), m.routerOutputsState({}), m.routerOutputsState({ outputs: "x" })]; })()',
     '[["nowhere",true,false,false,true],["none",false,true,false,true],["none",false,true,false,true],["counted",false,false,true,false],"counted","counted"]',
     "issue #114: у Маршрутизации нет выходов — ни пула, ни модели на машине — и карточка говорит это словами вместо счёта пулов "
     "(контроллер до того хранил выдуманный выход «llama :8080»): вход не зовёт ничего (его список прочитан и пуст) — «запросы некуда "
     "отправить»; вход ещё зовёт модель подписки или его список не прочитан — только «нет выходов»; слова могут перенестись на узкой "
     "карточке (класс no-outputs), а не вылезти за край; negative: у Маршрутизации есть выходы — стоит прежний счёт пулов в одну строку, "
     "без этого класса; список выходов не прочитан или не список — молчит, как раньше, ничего не утверждая"),
    ("card_lights_with_a_client",
     'st.setTopology({ ...st.topology, ...CLOUD(), routers: [ROUTER()], proxies: [{ id: "ctl:proxy:23001", kind: "consumer", label: "Hermes", deny: [] },'
     ' { id: "ctl:proxy:23002", kind: "consumer", label: "Bot", deny: ["pool:terra"] }, { id: "ctl:proxy:23050", label: "old agent" }] });'
     ' st.ui.latestSystemMonitor = MON({ active: [{ phase: "running", routeId: "ctl:proxy:23001" }] });',
     '(() => { const lit = m.renderTopologyRouterCard(st.topology.routers[0]).includes("activity-active");'
     ' st.ui.latestSystemMonitor = MON({ active: [{ phase: "running", routeId: "ctl:proxy:23002" }] }, "ctl:proxy:23002"); const bot = m.renderTopologyRouterCard(st.topology.routers[0]).includes("activity-active");'
     ' st.ui.latestSystemMonitor = MON({ active: [{ phase: "running", routeId: "ctl:proxy:23050" }] }, "ctl:proxy:23050");'
     ' return [lit, bot, m.renderTopologyRouterCard(st.topology.routers[0]).includes("activity-active")]; })()',
     '[true,true,false]',
     "карточка горит, пока идёт запрос любого клиента входа (1.3.675: канат к ней у каждого, и у того, кому что-то запрещено); "
     "negative: запрос агента старого вида, которого нет во входах Маршрутизации, её не зажигает"),
    ("card_is_red_while_a_clients_failure_is_in_the_window",
     'st.setTopology({ ...st.topology, ...CLOUD(), routers: [ROUTER()], proxies: [{ id: "ctl:proxy:23001", kind: "consumer", label: "Hermes", deny: [] }] }); st.ui.latestSystemMonitor = MON({ recent: [{ status: "500", startedAt: 1699999000, finishedAt: 1699999501, durationMs: 1000 }] });',
     '(h => [h.includes("activity-error"), h.includes("health-failed")])(m.renderTopologyRouterCard(st.topology.routers[0]))',
     '[true,true]',
     "карточка Маршрутизации красная, пока отказ клиента с набором (599 с назад) в окне монитора"),
    ("card_is_calm_after_the_alarm_is_over",
     'st.setTopology({ ...st.topology, ...CLOUD(), routers: [ROUTER()], proxies: [{ id: "ctl:proxy:23001", kind: "consumer", label: "Hermes", deny: [] }] }); st.ui.latestSystemMonitor = MON({ recent: [{ status: "500", startedAt: 1699999000, finishedAt: 1699999499, durationMs: 1000 }] });',
     '(h => [h.includes("activity-error"), h.includes("health-failed"), h.includes("activity-recent health-ok")])(m.renderTopologyRouterCard(st.topology.routers[0]))',
     '[false,false,true]',
     "тот же отказ 601 с назад — карточка Маршрутизации не красная: activity-recent health-ok, как после любого старого запроса"),
]

_fail = []


def check(cond, msg):
    print(("  ok  " if cond else " FAIL ") + msg)
    if not cond:
        _fail.append(msg)


def main():
    if len(PINS) < 8:
        print(f"js routers FAILED: всего {len(PINS)} пинов — снимок урезан")
        return 1
    node = find_node()
    if node is None:
        print("js routers: SKIPPED — node не найден: " + ", ".join(node_search_paths()))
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
    path = ROOT / "scripts" / ".probe_js_routers.tmp.mjs"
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
        print(f"js routers FAILED: node вышел с кодом {run.returncode}")
        return 1
    both = json.loads(run.stdout.strip().splitlines()[-1])
    got, rev = both["out"], both["rev"]
    print("Карточка Маршрутизации")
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
    print(f"js routers OK: настоящий модуль в node, {len(PINS)} пинов маршрутизации значениями")
    return 0


if __name__ == "__main__":
    sys.exit(main())
