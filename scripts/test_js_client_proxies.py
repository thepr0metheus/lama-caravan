#!/usr/bin/env python3
"""Snapshot of static/js/topology-proxies.js — whose version of an assignment wins.

The same agent has TWO versions of its routes: the one saved on the
controller (what the operator set) and the live one from the scout's report
(where the agent is actually calling). The board merges them, and today the
LIVE one wins by role. This has already cost one fix: an empty proxyId on
the live report used to win the merge, and the cable simply wasn't drawn.

For moving management onto the page, this is the central question: a setting
placed on the saved route disappears from view under this merge — the live
report doesn't carry it and never will. The pins lock in the current
per-role rule, and which fields already make it through from the saved
version and which don't.

The module is loaded FOR REAL (scripts/_js_harness.mjs).

Run: python3 scripts/test_js_client_proxies.py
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

STUBS = ("topology-render,topology-nodes,topology-modals,cables,routers,charts,remote-cells,cloud,history,dialogs,"
         "llama-edit,form,favorites,config-locator,onboarding,topology-dnd,"
         "usage-stats,dialog-llamas,models-page,system-page,onboarding-tours,memory,command-preview,model-meta,polling")

PREAMBLE = r"""
import "./_js_globals.mjs";
import { IconSnapshot } from "./_icon_snapshot.mjs";
IconSnapshot.useNames();
import { pathToFileURL } from "node:url";
const st = await import(pathToFileURL(process.env.JS_ROOT + "/state.js").href);
st.setState({ config: {} });
st.setTopology({ proxies: [], clients: [], routers: [], assignments: {} });
Date.now = () => 1_700_000_100_000;
const m = await import(pathToFileURL(process.env.JS_ROOT + "/topology-proxies.js").href);
const cf = await import(pathToFileURL(process.env.JS_ROOT + "/card-fold.js").href);
const { BOARD_CLOCK } = await import(pathToFileURL(process.env.JS_ROOT + "/board-clock.js").href);
// The caravan's clock less the page's, seconds (#787): the page's is right, three hours late, three hours fast. `heard(off)` makes the page hear such a clock and gives its moment now.
const CLOCKS = [0, 10800, -10800];
const heard = (off) => { BOARD_CLOCK.hear(1700000100 + off); return 1700000100 + off; };
const reset = () => { BOARD_CLOCK.offset = 0; st.setState({ config: {} });
  st.setTopology({ proxies: [], clients: [], routers: [], assignments: {} });
  cf.CARD_FOLD.pinned.clear(); cf.CARD_FOLD.densities = {}; cf.CARD_FOLD.peekKey = ""; st.ui.latestSystemMonitor = null; st.ui.accountRole = "admin"; globalThis.__stubReturns = {}; };
// Один агент, две версии его маршрутов.
const STORED = (extra = {}) => ({ c1: { agentUrl: "", assignments: [
  { agentId: "a1", routes: [{ role: "primary", proxyId: "client-23001",
                              endpoint: "http://h:23001/v1", ...extra }] } ] } });
const LIVE = (routes) => [{ id: "c1", name: "C", assignments: [{ agentId: "a1", routes }] }];
const PROXIES = [{ id: "client-23001", port: 23001, label: "p1", routerId: "r" },
                 { id: "client-23002", port: 23002, label: "p2", routerId: "r" }];
const out = {};
"""

PINS = [
    ("routing_clients_come_from_the_board",
     'st.setTopology({ ...st.topology, clients: [{ id: "c1", manual: true, agents: [{ id: "a1" }] }],'
     ' assignments: { c1: { assignments: [{ agentId: "a1", routes: [{ role: "primary",'
     ' proxyId: "client-23001", endpoint: "e" }] }] } } });',
     '(r => [r.rows.map((x) => x.key), r.unclaimed.map((p) => p.port)])'
     '(m.agentChartClients([{ id: "client-23001", port: 23001, label: "p1" }]))',
     '[["c1::a1"],[]]',
     "клиенты Маршрутизации берутся с главной: раньше он перечислял ПОРТЫ и показывал строки, которых на главной нет"),
    ("routing_shows_a_contested_port_once",
     'st.setTopology({ ...st.topology, clients: [{ id: "c1", manual: true, agents: [{ id: "a1" }] },'
     ' { id: "c2", manual: true, agents: [{ id: "a2" }] }],'
     ' assignments: { c1: { assignments: [{ agentId: "a1", routes: [{ role: "primary",'
     ' proxyId: "client-23001", endpoint: "e" }] }] },'
     ' c2: { assignments: [{ agentId: "a2", routes: [{ role: "primary",'
     ' proxyId: "client-23001", endpoint: "e" }] }] } } });',
     '(r => [r.rows.map((x) => x.key), r.rows.map((x) => x.proxies.length)])'
     '(m.agentChartClients([{ id: "client-23001", port: 23001 }]))',
     '[["c1::a1"],[1]]',
     "boundary: один порт назвали два назначения — в Маршрутизации он ОДИН раз, у первого; иначе одна очередь рисуется как две"),
    ("routing_names_a_port_no_client_owns",
     'st.setTopology({ ...st.topology, clients: [], assignments: {} });',
     '(r => [r.rows.length, r.unclaimed.map((p) => p.port)])'
     '(m.agentChartClients([{ id: "client-8022", port: 8022, label: "proton" }]))',
     '[0,[8022]]',
     "порт без владельца НЕ прячется: молча выкинуть заведённый в маршрутизацию вход — отсутствие, нарисованное нормой"),
    ("routing_pairs_primary_and_fallback_in_one_row",
     'st.setTopology({ ...st.topology, clients: [{ id: "c1", manual: true, agents: [{ id: "a1" }] }],'
     ' assignments: { c1: { assignments: [{ agentId: "a1", routes: [{ role: "primary",'
     ' proxyId: "client-23001", endpoint: "e" }, { role: "fallback",'
     ' proxyId: "client-23002", endpoint: "e2" }] }] } } });',
     '(r => [r.rows.length, r.rows[0].proxies.map((p) => p.port), r.unclaimed.length])'
     '(m.agentChartClients([{ id: "client-23001", port: 23001 }, { id: "client-23002", port: 23002 }]))',
     '[1,[23001,23002],0]',
     "пара ролей одного агента — одна строка, как и было"),
    ("routing_rows_alphabetical_by_client_then_agent",
     'st.setTopology({ ...st.topology, clients: [{ id: "zeta", manual: true, agents: [{ id: "z1" }] },'
     ' { id: "mid", name: "Alpha", manual: true, agents: [{ id: "beta" }, { id: "alpha" }] }],'
     ' assignments: { zeta: { assignments: [{ agentId: "z1", routes: [{ role: "primary", proxyId: "client-23001", endpoint: "e" }] }] },'
     ' mid: { assignments: [{ agentId: "beta", routes: [{ role: "primary", proxyId: "client-23003", endpoint: "e" }] },'
     ' { agentId: "alpha", routes: [{ role: "primary", proxyId: "client-23005", endpoint: "e" }] }] } } });',
     '(r => r.rows.map((x) => x.key))'
     '(m.agentChartClients([{ id: "client-23001", port: 23001 }, { id: "client-23003", port: 23003 }, { id: "client-23005", port: 23005 }]))',
     '["mid::alpha","mid::beta","zeta::z1"]',
     "строки Маршрутизации — в порядке главной: клиенты по алфавиту ПОКАЗАННЫХ имён (Alpha раньше zeta, хоть id «mid»), внутри клиента агенты по алфавиту — а не в порядке хранения"),
    ("routing_ignores_a_client_whose_ports_are_not_wired",
     'st.setTopology({ ...st.topology, clients: [{ id: "c1", manual: true, agents: [{ id: "a1" }] }],'
     ' assignments: { c1: { assignments: [{ agentId: "a1", routes: [{ role: "primary",'
     ' proxyId: "client-29999", endpoint: "e" }] }] } } });',
     '(r => [r.rows.length, r.unclaimed.length])'
     '(m.agentChartClients([{ id: "client-23001", port: 23001 }]))',
     '[0,1]',
     "negative: клиент есть, но его порт в этот роутер не заведён — строки нет, а чужой порт назван непринадлежащим"),
    ("idle_hours_from_the_freshest_route",
     'st.setTopology({ ...st.topology, proxies: [{ id: "client-23001", port: 23001, lastRequestAt: 1700000100 - 3600 * 20 },'
     ' { id: "client-23002", port: 23002, lastRequestAt: 1700000100 - 3600 * 2 }] });',
     'm.agentIdleHours([{ proxyId: "client-23001" }, { proxyId: "client-23002" }])',
     '2',
     "простой считается по САМОМУ СВЕЖЕМУ запросу среди всех ролей агента: фолбэк ходил два часа назад — агент не простаивает"),
    ("idle_when_older_than_the_threshold",
     'st.setTopology({ ...st.topology, proxies: [{ id: "client-23001", port: 23001, lastRequestAt: 1700000100 - 3600 * 13 }] });',
     '[m.agentIsIdle([{ proxyId: "client-23001" }]), m.AGENT_IDLE_HOURS]',
     '[true,12]',
     "13 часов без трафика — простаивает; порог 12 задан одним числом, а не размазан по коду"),
    ("not_idle_just_under_the_threshold",
     'st.setTopology({ ...st.topology, proxies: [{ id: "client-23001", port: 23001, lastRequestAt: 1700000100 - 3600 * 11.9 }] });',
     'm.agentIsIdle([{ proxyId: "client-23001" }])',
     'false',
     "boundary: 11.9 часа — ещё не простой; рамка не появляется раньше порога"),
    ("never_seen_is_infinity_not_zero",
     'st.setTopology({ ...st.topology, proxies: [{ id: "client-23001", port: 23001, lastRequestAt: 0 }] });',
     '[m.agentIdleHours([{ proxyId: "client-23001" }]) === Infinity, m.agentIsIdle([{ proxyId: "client-23001" }])]',
     '[true,true]',
     "defect-class: «ни одного запроса за окно» — Infinity, а не ноль; ноль часов означал бы «только что», то есть отсутствие, нарисованное нормой"),
    ("no_routes_is_idle",
     'st.setTopology({ ...st.topology, proxies: [] });',
     '[m.agentIsIdle([]), m.agentIsIdle(null)]',
     '[true,true]',
     "negative: агент без маршрутов трафика не возит — простаивает, и без исключения"),
    ("client_is_live_when_one_agent_has_fresh_traffic",
     'st.setTopology({ ...st.topology, proxies: [{ id: "client-23001", port: 23001, lastRequestAt: 1700000100 - 3600 * 13 }, { id: "client-23002", port: 23002, lastRequestAt: 1700000100 - 60 }],'
     ' clients: [{ id: "c1", manual: true, agents: [{ id: "a1" }, { id: "a2" }] }],'
     ' assignments: { c1: { assignments: [{ agentId: "a1", routes: [{ role: "primary", proxyId: "client-23001" }] }, { agentId: "a2", routes: [{ role: "primary", proxyId: "client-23002" }] }] } } });',
     'm.clientIsLive(st.topology.clients[0])',
     'true',
     "клиент живой, если ХОТЬ ОДИН его агент возил трафик за 12 часов — второй агент молчит 13 часов, а первый ходил минуту назад"),
    ("client_is_quiet_when_all_agents_idle_or_absent",
     'st.setTopology({ ...st.topology, proxies: [{ id: "client-23001", port: 23001, lastRequestAt: 1700000100 - 3600 * 13 }],'
     ' clients: [{ id: "c1", manual: true, agents: [{ id: "a1" }] }, { id: "c2", manual: true, agents: [] }, { id: "c3", manual: true, agents: [{ id: "a3" }] }],'
     ' assignments: { c1: { assignments: [{ agentId: "a1", routes: [{ role: "primary", proxyId: "client-23001" }] }] } } });',
     'st.topology.clients.map((c) => m.clientIsLive(c))',
     '[false,false,false]',
     "negative: все агенты простаивают, агентов нет, назначений нет — клиент тихий; тот же порог 12 ч, что у жёлтой рамки"),
    ("clock_a_quiet_client_is_quiet_by_the_caravans_clock",
     'const called = (hours, now) => st.setTopology({ ...st.topology, proxies: [{ id: "client-23001" }, { id: "client-23002", lastRequestAt: hours === null ? undefined : now - 3600 * hours }],'
     ' clients: [{ id: "c0", manual: true, agents: [] }, { id: "c1", manual: true, agents: [{ id: "a1" }] }],'
     ' assignments: { c1: { assignments: [{ agentId: "a1", routes: [{ role: "primary", proxyId: "client-23001" }, { role: "fallback", proxyId: "client-23002" }] }] } } });'
     ' const ROUTES = [{ proxyId: "client-23001" }, { proxyId: "client-23002" }];',
     'CLOCKS.map((off) => { const now = heard(off); return [11, 13, null].map((hours) => { called(hours, now);'
     ' const h = m.agentIdleHours(ROUTES); return [h === Infinity ? "never" : Math.round(h), m.agentIsIdle(ROUTES), st.topology.clients.map((c) => m.clientIsLive(c))]; }); })',
     json.dumps([[[11, False, [False, True]], [13, True, [False, False]], ["never", True, [False, False]]]] * 3, separators=(",", ":")),
     "a call is a moment of the caravan's (#787): 11 h ago is live and 13 h ago is quiet on a page whose own clock is right, three hours late or three hours fast; the call came by the second"
     " route of the second client; negative: no moment is «never», a client with no agents is not live"),
    ("routing_rows_put_live_agents_first",
     'st.setTopology({ ...st.topology, proxies: [{ id: "client-23001", port: 23001, lastRequestAt: 1700000100 - 3600 * 13 }, { id: "client-23003", port: 23003, lastRequestAt: 1700000100 - 60 }, { id: "client-23005", port: 23005, lastRequestAt: 1700000100 - 120 }],'
     ' clients: [{ id: "alpha", manual: true, agents: [{ id: "a1" }] }, { id: "host", manual: true, agents: [{ id: "argus" }, { id: "orion" }] }],'
     ' assignments: { alpha: { assignments: [{ agentId: "a1", routes: [{ role: "primary", proxyId: "client-23003" }] }] }, host: { assignments: [{ agentId: "argus", routes: [{ role: "primary", proxyId: "client-23001" }] }, { agentId: "orion", routes: [{ role: "primary", proxyId: "client-23005" }] }] } } });',
     '(r => [r.rows.map((x) => x.key), r.rows.map((x) => x.live)])(m.agentChartClients([{ id: "client-23001", port: 23001 }, { id: "client-23003", port: 23003 }, { id: "client-23005", port: 23005 }]))',
     '[["alpha::a1","host::orion","host::argus"],[true,true,false]]',
     "строки Маршрутизации — как карточки главной: живые агенты (a1, orion) раньше тихого argus, даже когда он из того же клиента и первый по алфавиту; внутри групп по имени"),
    ("agent_card_carries_its_name",
     'st.setTopology({ ...st.topology, proxies: [], clients: [{ id: "c1", manual: true, agents: [{ id: "a1", name: "Alice" }, { id: "a2" }] }] });',
     'm.clientLaneAgentCards(st.topology.clients[0], []).map((c) => c.name)',
     '["a2","Alice"]',
     "карточка агента несёт имя для сортировки лейна: имя агента, иначе id"),
    ("agent_card_carries_the_idle_flag",
     'st.setTopology({ ...st.topology, proxies: [{ id: "client-23001", port: 23001, lastRequestAt: 1700000100 - 60 }],'
     ' clients: [{ id: "c1", manual: true, agents: [{ id: "a1" }, { id: "a2" }] }] });',
     '(cards => cards.map((c) => [c.agentId, c.idle]))'
     '(m.clientLaneAgentCards(st.topology.clients[0], [{ agentId: "a1", routes: [{ role: "primary", proxyId: "client-23001", endpoint: "e" }] }, { agentId: "a2", routes: [] }]))',
     '[["a1",false],["a2",true]]',
     "positive: у карточки есть флаг простоя — тот, чей порт ходил минуту назад, живой; тот, у кого нет маршрутов, простаивает"),
    ("caption_when_the_agent_card_cannot_hold_the_controls",
     '',
     '[m.clientNeedsCaption(0), m.clientNeedsCaption(1), m.clientNeedsCaption(2), m.clientNeedsCaption(10)]',
     '[true,false,true,true]',
     'boundary: один агент — управление уходит в его карточку; ноль или несколько — строка-заголовок, иначе «удалить клиента» повторится на каждом агенте'),
    ("sole_agent_owns_a_client_that_shares_a_scout_machine",
     'st.setTopology({ ...st.topology, proxies: PROXIES,'
     ' clients: [{ id: "c1", agentUrl: "http://h:8092", lastSeen: 111, agents: [{ id: "a1" }] }] });',
     '(cards => [cards.length, cards[0].html.includes("data-agent-rename"), cards[0].html.includes("data-client-agent-add")])'
     '(m.clientLaneAgentCards(st.topology.clients[0], []))',
     '[1,true,false]',
     'defect-history: у клиента с тем же id, что у машины со скаутом, управление держала карточка хоста — '
     'её нет (docs/scout-split.md): одна карточка с ✎, как у любого клиента, и без ＋'),
    ("single_agent_card_takes_the_client_controls",
     'st.setTopology({ ...st.topology, proxies: PROXIES,'
     ' clients: [{ id: "c1", manual: true, agents: [{ id: "a1" }] }] });',
     '(cards => [cards.length, cards[0].html.includes("data-client-agent-add"), cards[0].html.includes("data-client-delete"),'
     ' (cards[0].html.match(/data-t="agent-remove"/g) || []).length])'
     '(m.clientLaneAgentCards(st.topology.clients[0], []))',
     '[1,false,false,1]',
     'defect-history: у карточки нет ＋ «добавить агента» (второй агент того же клиента — пережиток: клиент — одна карточка, 2026-09-24); был и второй, красный ✕ «удалить клиента» рядом со своим × — '
     'на клиенте с десятью агентами одно нажатие унесло всех десятерых; теперь у карточки один × — её собственный'),
    ("several_agent_cards_do_not_repeat_the_client_controls",
     'st.setTopology({ ...st.topology, proxies: PROXIES,'
     ' clients: [{ id: "c1", manual: true, agents: [{ id: "a1" }, { id: "a2" }] }] });',
     'm.clientLaneAgentCards(st.topology.clients[0], []).filter((c) => c.html.includes("data-client-agent-add")).length',
     '0',
     'negative: агентов несколько — ни на одной карточке нет ＋ «добавить агента»: клиент — одна карточка, новая '
     'делается ＋ ленты'),
    ("manual_client_gets_a_card_per_agent",
     'st.setTopology({ ...st.topology, proxies: PROXIES,'
     ' clients: [{ id: "c1", manual: true, agents: [{ id: "a1" }, { id: "a2" }, { id: "a3" }] }] });',
     'm.clientLaneAgentCards(st.topology.clients[0], []).length',
     '3',
     "каждый агент — свой блок: слепленные в одну карточку читаются как одна сущность, хотя это разные потребители с разными портами"),
    ("a_scout_machines_agents_get_cards_too",
     'st.setTopology({ ...st.topology, proxies: PROXIES,'
     ' clients: [{ id: "c1", agentUrl: "http://h:8092", lastSeen: 111, agents: [{ id: "a1" }, { id: "a2" }] }] });',
     'm.clientLaneAgentCards(st.topology.clients[0], []).length',
     '2',
     "positive: у машины со скаутом и без пометки «ручной» агенты — тоже отдельные блоки: каждый клиент заведён руками, "
     "а раскладка HOST/VMS/DOCKER пересказывала слово скаута об агентах, которого больше нет"),
    ("manual_client_without_agents_gets_no_cards",
     'st.setTopology({ ...st.topology, proxies: PROXIES,'
     ' clients: [{ id: "c1", manual: true, agents: [] }] });',
     'm.clientLaneAgentCards(st.topology.clients[0], []).length',
     '0',
     "negative: агентов нет — и блоков нет, пустых рамок не появляется"),
    ("agent_cards_carry_their_own_routes",
     'st.setTopology({ ...st.topology, proxies: PROXIES,'
     ' clients: [{ id: "c1", manual: true, agents: [{ id: "a1" }, { id: "a2" }] }] });',
     '(cards => [cards[0].html.includes("a1"), cards[0].html.includes("a2"), cards[1].html.includes("a2")])'
     '(m.clientLaneAgentCards(st.topology.clients[0], [{ agentId: "a1", routes: [{ role: "primary",'
     ' proxyId: "client-23001", endpoint: "e" }] }, { agentId: "a2", routes: [] }]))',
     '[true,false,true]',
     "boundary: блок агента несёт СВОИ маршруты, а не соседские"),
    # ── a whole list of ports from an old copy (ProxyRevisions on the controller, 2026-10-08) ──
    ("a_leftover_live_report_is_ignored",
     "st.setTopology({ ...st.topology, assignments: STORED(), proxies: PROXIES, clients: LIVE([{ role: \"primary\", proxyId: \"client-23002\", endpoint: \"http://h:23002/v1\" }]) });",
     "[m.topologyBoardAssignmentsForHost(\"c1\")[0].routes.map((r) => [r.role, r.proxyId]), m.topologyAssignmentsForHost(\"c1\")[0].routes.map((r) => r.proxyId)]",
     "[[[\"primary\",\"client-23001\"]],[\"client-23001\"]]",
     "negative: живой отчёт, оставшийся в записи от старого скаута, ничего не решает — доска и простой читатель берут сохранённое; раньше отчёт побеждал по роли"),
    ("board_draws_the_stored_rows_as_they_are",
     "st.setTopology({ ...st.topology, proxies: PROXIES, clients: [{ id: \"c1\", name: \"C\" }], assignments: { c1: { assignments: [{ agentId: \"a1\", routes: [   { role: \"fallback\", proxyId: \"client-23002\", endpoint: \"http://h:23002/v1\" },   { role: \"primary\", proxyId: \"client-23001\", endpoint: \"http://h:23001/v1\", contextLength: 8192 }] }] } } });",
     "(b => [b.map((r) => r.routes.map((x) => [x.role, x.proxyId, x.contextLength ?? null])), JSON.stringify(b) === JSON.stringify(m.topologyAssignmentsForHost(\"c1\"))])(m.topologyBoardAssignmentsForHost(\"c1\"))",
     "[[[[\"fallback\",\"client-23002\",null],[\"primary\",\"client-23001\",8192]]],true]",
     "positive: доска рисует ровно сохранённые строки — все роли в их порядке, с настройками; один читатель, два имени, второго правила нет"),
    ("stored_only",
     'st.setTopology({ ...st.topology, assignments: STORED(), proxies: PROXIES });',
     'm.topologyBoardAssignmentsForHost("c1")[0].routes.map((r) => [r.role, r.proxyId])',
     '[["primary","client-23001"]]',
     "positive: без живого отчёта берётся сохранённая версия"),
    ("stored_setting_survives_without_live",
     'st.setTopology({ ...st.topology, assignments: STORED({ contextLength: 131072 }), proxies: PROXIES });',
     'm.topologyBoardAssignmentsForHost("c1")[0].routes.map((r) => r.contextLength ?? null)',
     '[131072]',
     "positive: та же настройка доходит и когда живого отчёта нет вовсе"),
    ("plain_reader_falls_back",
     'st.setTopology({ ...st.topology, assignments: STORED(), proxies: PROXIES, clients: [{ id: "c1", name: "C" }] });',
     'm.topologyAssignmentsForHost("c1")[0].routes.map((r) => r.proxyId)',
     '["client-23001"]',
     "negative: клиент без поля assignments — читается сохранённая версия"),
    ("unknown_host_empty",
     '',
     'm.topologyAssignmentsForHost("nope").length + m.topologyBoardAssignmentsForHost("nope").length',
     '0',
     "negative: незнакомый хост — пусто с обеих сторон, без исключения"),
    # ── fold: an agent folded into its line (card-fold.js, card-rows.js) ──
    ("agent_fold_line",
     "st.setTopology({ ...st.topology, proxies: PROXIES, clients: [{ id: \"c1\", manual: true, agents: [{ id: \"a1\", name: \"hotel\" }] }] });",
     "(h => [(h.match(/data-fold-mode=\"([a-z]+)\"/) || [])[1] || (h.trim().startsWith(\"<div class=\\\"topology-agent\") ? \"card\" : \"?\"), (h.match(/data-topology-route-handle/g) || []).length, h.indexOf(\"data-topology-route-handle\") < h.indexOf(\"<div class=\\\"topology-agent \"), h.includes('data-t=\"agent-row\"'), h.includes('<span class=\"ar-kind\">manual</span>'), (h.match(/<span class=\"ar-role\"[^>]*>([^<]*)</) || [])[1]])(m.clientLaneAgentCards(st.topology.clients[0], [{ agentId: \"a1\", routes: [{ role: \"primary\", proxyId: \"client-23001\", endpoint: \"http://h:23001/v1\", modelName: \"hemi-proxy\", contextLength: 256000 }] }])[0].html)",
     "[\"line\",1,true,true,true,\"primary\"]",
     "positive: агент с маршрутом в свёрнутой ленте — строка; ручка каната одна и стоит на строке, карточка за ней без ручки; маршрут назван ролью — номера у него нет (2026-11-07)"),
    ("agent_fold_line_shows_only_what_is_set",
     "st.setTopology({ ...st.topology, proxies: [{ ...PROXIES[0], clientTimeoutSeconds: 1800 }, PROXIES[1]], clients: [{ id: \"c1\", manual: true, agents: [{ id: \"a1\", name: \"hotel\" }] }] });",
     "(h => { const line = (h.match(/<div class=\"fold-row agent-row\".*?<\\/div><\\/div>/s) || [\"\"])[0]; return [line.includes(\"hemi-proxy\"), />[^<]*—[^<]*</.test(line), line.includes(\"fallback\"), line.includes('<span class=\"ar-meta\">⟦queue⟧ 1800s</span>'), line.includes('<span class=\"ar-meta\">⟦context-limit⟧ 256000</span>')]; })(m.clientLaneAgentCards(st.topology.clients[0], [{ agentId: \"a1\", routes: [{ role: \"primary\", proxyId: \"client-23001\", endpoint: \"http://h:23001/v1\", modelName: \"hemi-proxy\", contextLength: 256000 }] }])[0].html)",
     "[true,false,false,true,true]",
     "positive: в строке только заданное — модель, ⏳ ожидание с порта и 📏 окно маршрута теми же словами, что чипы; прочерков в тексте и пустого fallback нет"),
    ("agent_fold_two_routes_two_handles",
     "st.setTopology({ ...st.topology, proxies: PROXIES, clients: [{ id: \"c1\", manual: true, agents: [{ id: \"a1\", name: \"hotel\" }] }] });",
     "(h => [(h.match(/data-fold-mode=\"([a-z]+)\"/) || [])[1] || (h.trim().startsWith(\"<div class=\\\"topology-agent\") ? \"card\" : \"?\"), (h.match(/data-topology-route-handle/g) || []).length, h.includes(\">⟦failover⟧ fallback<\"), />[^<]*:2300/.test(h)])(m.clientLaneAgentCards(st.topology.clients[0], [{ agentId: \"a1\", routes: [{ role: \"primary\", proxyId: \"client-23001\", endpoint: \"http://h:23001/v1\" }, { role: \"fallback\", proxyId: \"client-23002\", endpoint: \"http://h:23002/v1\" }] }])[0].html)",
     "[\"line\",2,true,false]",
     "positive: основной и запасной — две строки маршрута, ровно две ручки на всю карточку; negative: номеров в тексте строки нет"),
    ("agent_no_route_stays_full_and_says_so",
     "st.setTopology({ ...st.topology, proxies: PROXIES, clients: [{ id: \"c1\", manual: true, agents: [{ id: \"a1\", name: \"hotel\" }] }] });",
     "(h => [(h.match(/data-fold-mode=\"([a-z]+)\"/) || [])[1] || (h.trim().startsWith(\"<div class=\\\"topology-agent\") ? \"card\" : \"?\"), h.includes('data-t=\"agent-no-route\"'), h.includes(\"No route — this agent goes nowhere\")])(m.clientLaneAgentCards(st.topology.clients[0], [])[0].html)",
     "[\"card\",true,true]",
     "negative: агент без маршрута не сворачивается и говорит вслух, что никуда не ходит (раньше — две тихие пустые рамки)"),
    ("agent_fold_pinned",
     "st.setTopology({ ...st.topology, proxies: PROXIES, clients: [{ id: \"c1\", manual: true, agents: [{ id: \"a1\", name: \"hotel\" }] }] }); cf.CARD_FOLD.pinned.add(\"agent:c1:a1\");",
     "(h => [(h.match(/data-fold-mode=\"([a-z]+)\"/) || [])[1] || (h.trim().startsWith(\"<div class=\\\"topology-agent\") ? \"card\" : \"?\"), (h.match(/data-topology-route-handle/g) || []).length, h.includes(\"agent-row\"), h.includes('data-t=\"fold-unpin\"')])(m.clientLaneAgentCards(st.topology.clients[0], [{ agentId: \"a1\", routes: [{ role: \"primary\", proxyId: \"client-23001\", endpoint: \"http://h:23001/v1\", modelName: \"hemi-proxy\", contextLength: 256000 }] }])[0].html)",
     "[\"pinned\",1,false,true]",
     "positive: закреплённый — полная карточка на месте со своей ручкой, строки нет, есть ▴"),
    ("agent_fold_full_lane",
     "st.setTopology({ ...st.topology, proxies: PROXIES, clients: [{ id: \"c1\", manual: true, agents: [{ id: \"a1\", name: \"hotel\" }] }] }); cf.CARD_FOLD.densities = { clients: \"full\" };",
     "(h => [(h.match(/data-fold-mode=\"([a-z]+)\"/) || [])[1] || (h.trim().startsWith(\"<div class=\\\"topology-agent\") ? \"card\" : \"?\"), (h.match(/data-topology-route-handle/g) || []).length])(m.clientLaneAgentCards(st.topology.clients[0], [{ agentId: \"a1\", routes: [{ role: \"primary\", proxyId: \"client-23001\", endpoint: \"http://h:23001/v1\", modelName: \"hemi-proxy\", contextLength: 256000 }] }])[0].html)",
     "[\"card\",1]",
     "positive: лента клиентов «full» — карточка как раньше"),
    ("agent_fold_cells_lane_does_not_touch_clients",
     "st.setTopology({ ...st.topology, proxies: PROXIES, clients: [{ id: \"c1\", manual: true, agents: [{ id: \"a1\", name: \"hotel\" }] }] }); cf.CARD_FOLD.densities = { cells: \"full\" };",
     "(h => (h.match(/data-fold-mode=\"([a-z]+)\"/) || [])[1] || (h.trim().startsWith(\"<div class=\\\"topology-agent\") ? \"card\" : \"?\"))(m.clientLaneAgentCards(st.topology.clients[0], [{ agentId: \"a1\", routes: [{ role: \"primary\", proxyId: \"client-23001\", endpoint: \"http://h:23001/v1\", modelName: \"hemi-proxy\", contextLength: 256000 }] }])[0].html)",
     "\"line\"",
     "negative: «full» у ячеек не разворачивает клиентов"),
    ("agent_incident_stays_full",
     "st.setTopology({ ...st.topology, proxies: PROXIES, clients: [{ id: \"c1\", manual: true, agents: [{ id: \"a1\", name: \"hotel\" }] }] }); st.ui.latestSystemMonitor = { latest: { correlatedActivity: { byProxy: { p1: { port: 23001, last: { status: \"500\", error: \"boom\", label: \"p1\", startedAt: 1700000000, durationMs: 1000 } } } } } };",
     "(h => [(h.match(/data-fold-mode=\"([a-z]+)\"/) || [])[1] || (h.trim().startsWith(\"<div class=\\\"topology-agent\") ? \"card\" : \"?\"), h.includes(\"topology-incident-line\")])(m.clientLaneAgentCards(st.topology.clients[0], [{ agentId: \"a1\", routes: [{ role: \"primary\", proxyId: \"client-23001\", endpoint: \"http://h:23001/v1\" }] }])[0].html)",
     "[\"card\",true]",
     "negative: на маршруте инцидент (последний запрос упал 500) — карточка не сворачивается, строка инцидента видна"),
    # ── no one may call an agent dead; anyone may remove it ──
    ("every_agent_can_be_removed",
     "st.setTopology({ ...st.topology, proxies: PROXIES, clients: [{ id: \"c1\", manual: true, state: \"online\", lastSeen: 1, agents: [{ id: \"a1\", name: \"one\", runtimeDetected: true }, { id: \"a2\", name: \"two\" }] }] });",
     "(cards => cards.map((c) => [c.agentId, /data-t=\"agent-remove\"/.test(c.html) && c.html.includes(`data-agent-delete-id=\"${c.agentId}\"`), c.html.includes(\"agent-stale\")]).sort())(m.clientLaneAgentCards(st.topology.clients[0], [{ agentId: \"a1\", routes: [{ role: \"primary\", proxyId: \"client-23001\", endpoint: \"http://h:23001/v1\" }] }, { agentId: \"a2\", routes: [{ role: \"primary\", proxyId: \"client-23002\", endpoint: \"http://h:23002/v1\" }] }]))",
     "[[\"a1\",true,false],[\"a2\",true,false]]",
     "positive: у каждого агента свой ✕ — запись оператора удаляется руками; раньше крестик был только у агентов из отчёта скаута"),
    ("a_viewer_s_card_has_no_button_the_caravan_would_refuse",
     "st.setTopology({ ...st.topology, proxies: PROXIES, clients: [{ id: \"c1\", manual: true, state: \"online\", lastSeen: 1, agents: [{ id: \"a1\", name: \"one\" }, { id: \"a2\", name: \"two\" }] }] });",
     """(() => { const routes = [{ agentId: "a1", routes: [{ role: "primary", proxyId: "client-23001", endpoint: "e", modelName: "main-model", contextLength: 4096 }] }];
       const HANDS = ["data-agent-delete-client", "data-agent-rename=", 'data-route-model="1"', 'data-route-model-lock="1"', 'data-route-ctx="1"', 'data-route-ctx-prefer="1"'];
       const seen = (role) => { st.ui.accountRole = role; const cards = m.clientLaneAgentCards(st.topology.clients[0], routes).map((card) => card.html), free = (html, hand) => [...html.matchAll(/<(?:button|input)[^>]*>/g)].some(([tag]) => tag.includes(hand) && !/ disabled/.test(tag));
         return [HANDS.map((hand) => cards.map((html) => free(html, hand))), ["one", "main-model", "4096", 'data-route-model-card="1"'].map((word) => cards[0].includes(word)), cards[1].includes("two")]; };
       return ["admin", "viewer", ""].map(seen); })()""",
     json.dumps([[[[True, True], [True, True], [True, False], [True, False], [True, False], [True, False]], [True] * 4, True],
                 *[[[[False, False]] * 6, [True] * 4, True]] * 2]),
     "карточка агента прежнего вида у гостя (#787): ✕ и ✎ нет, имя модели, замок, предел и «от модели» видны, но не нажимаются, а карточка модели открывается — это чтение; "
     "пока не сказано, кто смотрит, — то же; negative: у администратора всё нажимается"),
    ("no_report_word_changes_a_card",
     "st.setTopology({ ...st.topology, proxies: PROXIES, clients: [{ id: \"c1\", manual: true, state: \"online\", lastSeen: 1, agents: [{ id: \"a1\", name: \"one\", runtimeDetected: true }, { id: \"a2\", name: \"two\" }] }] });",
     "(() => { const routes = [{ agentId: \"a1\", routes: [{ role: \"primary\", proxyId: \"client-23001\", endpoint: \"http://h:23001/v1\" }] }, { agentId: \"a2\", routes: [{ role: \"primary\", proxyId: \"client-23002\", endpoint: \"http://h:23002/v1\" }] }]; const c = st.topology.clients[0]; const a = m.clientLaneAgentCards(c, routes).map((x) => x.html); const bare = { ...c, state: \"stale\", agents: c.agents.map(({ runtimeDetected, ...x }) => x) }; const b = m.clientLaneAgentCards(bare, routes).map((x) => x.html); return [a.length, JSON.stringify(a) === JSON.stringify(b)]; })()",
     "[2,true]",
     "negative: слово отчёта «запущен / нет» и живость машины ничего не меняют в карточке агента — ни ☠, ни свёртки, ни крестика"),
]

_fail = []


def check(cond, msg):
    print(("  ok  " if cond else " FAIL ") + msg)
    if not cond:
        _fail.append(msg)


def main():
    if len(PINS) < 14:
        print(f"js client-proxies FAILED: всего {len(PINS)} пинов — снимок урезан")
        return 1
    node = find_node()
    if node is None:
        print("js client-proxies: SKIPPED — node не найден: " + ", ".join(node_search_paths()))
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
    path = ROOT / "scripts" / ".probe_js_client_proxies.tmp.mjs"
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
        print(f"js client-proxies FAILED: node вышел с кодом {run.returncode}")
        return 1
    both = json.loads(run.stdout.strip().splitlines()[-1])
    got, rev = both["out"], both["rev"]
    print("слияние сохранённого и живого:")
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
    print(f"js client-proxies OK: настоящий модуль в node, {len(PINS)} пинов слияния значениями")
    return 0


if __name__ == "__main__":
    sys.exit(main())
