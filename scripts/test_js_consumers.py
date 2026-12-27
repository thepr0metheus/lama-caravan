#!/usr/bin/env python3
"""Snapshot of static/js/consumers.js — the consumers of the entry on the board (2026-10-11).

A consumer's card says its name, its key's last four characters and its
requests, and carries the handle its one cable to Routing leaves from (since
1.3.675 every client has it: each sees every pool and every model that runs, but
what is blocked for it). ＋ asks a name, makes the consumer and shows its key once
beside the address and the models it sees (`models`, the controller's reading); a
new key says first that the old one stops working; rename and delete go through
the route's own doors. A refusal is said, not swallowed; a cancelled window sends nothing.

Pinned by value, with the module loaded for real (scripts/_js_harness.mjs);
dialogs and the board's render are stubbed, the controller, the clipboard and
the entry's desk are stand-ins passed to the class. Strings come from en.js.

Run: python3 scripts/test_js_consumers.py
"""
import json
import os
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(Path(__file__).resolve().parent))
from _node import find_node, node_search_paths, probe_args  # noqa: E402
from _js_pins import emit  # noqa: E402

STUBS = ("dialogs,topology-render,consumer-access,polling,remote-cells,topology-dnd,charts,cables,history,"
         "favorites,config-locator,onboarding,onboarding-tours,dialog-llamas,models-page,system-page,"
         "memory,command-preview,llama-edit,topology-nodes,topology-modals,topology-activity,topology-proxies,routers,cloud")

PREAMBLE = r"""
import "./_js_globals.mjs";
import { IconSnapshot } from "./_icon_snapshot.mjs";
IconSnapshot.useNames();
import { pathToFileURL } from "node:url";
const st = await import(pathToFileURL(process.env.JS_ROOT + "/state.js").href);
const m = await import(pathToFileURL(process.env.JS_ROOT + "/consumers.js").href);
const en = (await import(pathToFileURL(process.env.JS_ROOT + "/i18n/en.js").href)).default;
const { escapeHtml: esc } = await import(pathToFileURL(process.env.JS_ROOT + "/utils.js").href);
const fill = (s, v) => String(s).replace(/\{(\w+)\}/g, (_, k) => v[k]);
const ENTRY = { url: "https://caravan-api.example/v1", port: 23999 };
// What each client sees (`models`) against what a client blocked for nothing sees (`entryModels`, 1.3.675): Hermes all, Zed all
// but a pool, Bot nothing — every pool and model is blocked for it; Odd is a client the controller said nothing of.
const TOPO = () => ({ proxies: [
    { id: "c23003", label: "Zed", kind: "consumer", keyTail: "zz99", deny: ["pool:std"], models: ["Econom", "qwen-x", "small"], mode: "paused" },
    { id: "c23001", label: "Hermes", kind: "consumer", keyTail: "a1b2", deny: [], models: ["Standart", "Econom", "qwen-x", "small"] },
    { id: "c23002", label: "Bot", kind: "consumer", keyTail: "c3d4", deny: ["pool:std", "pool:eco", "model:mm:aaa", "account:r"], models: [] },
    { id: "c23004", label: "Odd", kind: "consumer", keyTail: "e5f6" },
    { id: "c8022", label: "promie-ui", keyTail: "9f3c", apiKey: "lcv1_legacy" }],
  pools: [{ id: "std", name: "Standart" }, { id: "eco", name: "Econom" }], entryModels: ["Standart", "Econom", "qwen-x", "small"],
  entry: { ...ENTRY }, clients: [], routers: [], assignments: {} });
const desk = (over = {}) => {
  const log = { asks: [], shown: [], calls: [], notes: [], applied: [], copied: [], prompts: [], setups: 0 };
  const answers = [...(over.answers || [true, true])];
  const typed = [...(over.prompts || [])];
  const access = {
    seenHtml: () => "", entryHtml: (entry) => `ENTRY(${entry?.url || "off"})`,
    setupEntry: async () => { log.setups++; if (over.entryOn) st.setTopology({ ...st.topology, entry: { ...ENTRY } }); return over.entryOn ? { port: 23999 } : null; },
    copyEntry: async () => { log.calls.push(["copyEntry"]); return true; },
    turnOffEntry: async () => { log.calls.push(["turnOffEntry"]); return true; },
  };
  const d = new m.ConsumerCards({
    confirm: async (text, opts) => { log.asks.push([text, opts]); return answers.length ? answers.shift() : true; },
    ask: async (text, opts) => { log.prompts.push([text, opts]); return typed.length ? typed.shift() : null; },
    give: async (text, opts) => { log.shown.push([text, opts]); return false; },
    call: async (path, o) => {
      log.calls.push(o ? [path, JSON.parse(o.body)] : [path]);
      if (over.fail) throw new Error("controller is down");
      if (path === "/api/topology") return over.top || { marker: "fresh" };
      return "res" in over ? over.res : { ok: true };
    },
    notify: (x) => log.notes.push(x), copy: async (x) => { log.copied.push(x); return true; },
    access, apply: (top) => { log.applied.push(top); if (over.adopt) st.setTopology(top); } });
  return [d, log];
};
const B = (over = {}) => ({ id: "c23009", label: "Open WebUI", kind: "consumer", builtin: "open-webui", keyTail: "b0b0", deny: [],
  models: ["Standart", "Econom", "qwen-x", "small"], lastRequestAt: 0, ...over });
// A client made before #786 for OpenCode: its record still says so, and the board draws it as any other.
const OC = (over = {}) => ({ id: "c23003", label: "opencode", kind: "consumer", builtin: "opencode", keyTail: "c0c0", deny: [],
  models: ["Standart", "Econom", "qwen-x", "small"], ...over });
// What the built-in card reads besides its client: the entry, and what a client blocked for nothing sees.
const TOP = { entry: ENTRY, entryModels: ["Standart", "Econom", "qwen-x", "small"] };
const reset = () => { st.setTopology(TOPO()); st.ui.accountRole = "admin"; };
reset();
const out = {};
"""

PINS = [
    ("consumers_by_name",
     '',
     'm.ConsumerCards.of(st.topology).map((p) => p.label)',
     '["Bot","Hermes","Odd","Zed"]',
     "клиенты входа по имени; negative: порт старого вида (без kind) — не клиент входа"),
    ("consumers_in_the_operators_order",
     '',
     '(() => { const of = (layout) => m.ConsumerCards.of({ ...st.topology, layout }).map((p) => p.label);'
     ' const old = m.ConsumerCards.of({ proxies: [{ id: "c23001", label: "A", kind: "consumer" }, { id: "c23005", label: "S", kind: "consumer" }], layout: { clientOrder: [23005] } }).map((p) => p.label);'
     ' return [of({ clientOrder: ["c23003", "c23001"] }), of({ clientOrder: ["c23004", "c9999", "c23003"] }), of({ clientOrder: [] }), of({}), of(undefined), old]; })()',
     '[["Zed","Hermes","Bot","Odd"],["Odd","Zed","Bot","Hermes"],["Bot","Hermes","Odd","Zed"],["Bot","Hermes","Odd","Zed"],["Bot","Hermes","Odd","Zed"],["A","S"]]',
     "порядок оператора (1.3.503, перенос карточки в Маршрутизации) — по id клиентов (2026-11-07): названные — первыми, в его порядке, остальные — по имени; "
     "negative: id без клиента ничего не рисует, пустой или несказанный порядок — по имени, как раньше; старый номер в порядке не значит ничего"),
    ("card_parts",
     '',
     '(() => { const [d] = desk(); const h = d.cardHtml(st.topology.proxies[1]); const z = d.cardHtml(st.topology.proxies[0]);'
     ' return [h.includes(\'data-t="board-consumer-card" data-t-id="c23001"\'), h.includes(">Hermes<"), h.includes("⟦key⟧ …a1b2"),'
     ' ["key", "rename", "delete", "models"].map((a) => h.includes(`data-consumer-${a}="c23001"`)), h.includes(">" + en.consumerNewKey + "<"),'
     ' h.includes("lcv1_"), h.includes(" paused"), z.includes("consumer-card paused")]; })()',
     '[true,true,true,[true,true,true,false],true,false,false,true]',
     "карточка: имя, четыре знака ключа, кнопки ключа, имени и удаления; negative: кнопки выбора моделей нет — набор даёт канат "
     "в Маршрутизации; ключа целиком нет; клиент на паузе — блеклый"),
    # 2026-10-11 (the owner: a client's activity on the cables, as the agents' was): the card lights
    # with its client's request and carries the handle its cable leaves from (cables.js).
    ("card_lights_and_carries_its_cable_handle",
     '',
     '(() => { const R = globalThis.__stubReturns = globalThis.__stubReturns || {};'
     ' R["topology-activity.topologyProxyActivity"] = (p) => ({ state: p.id === "c23001" ? "active" : "idle" });'
     ' R["topology-activity.topologyStateHealthClasses"] = (a) => (a?.state === "active" ? "activity-active health-ok" : "");'
     ' try { const [d] = desk(); const [zz, hh, bb, oo] = st.topology.proxies.slice(0, 4).map((p) => d.cardHtml({ ...p, id: p.id }));'
     ' const handle = (id) => `data-topology-proxy-output="1" data-proxy-id="${id}"`;'
     ' return [hh.includes(\'class="topology-card consumer-card activity-active health-ok"\'), hh.includes(\'data-topology-proxy="1" data-proxy-id="c23001"\'),'
     ' hh.includes(handle("c23001")), zz.includes(handle("c23003")), zz.includes("activity-"), bb.includes(handle("c23002")),'
     ' oo.includes(handle("c23004"))]; }'
     ' finally { delete R["topology-activity.topologyProxyActivity"]; delete R["topology-activity.topologyStateHealthClasses"]; } })()',
     '[true,true,true,true,false,true,true]',
     "карточка горит, пока идёт запрос её клиента, и у каждого клиента гнездо, откуда выходит его канат к Маршрутизации (1.3.675: каждый видит все пулы и "
     "модели — и тот, кому запрещено всё, и тот, о ком контроллер молчит: его запросы идут туда же); negative: тихая карточка не горит"),
    # 2026-10-12, the owner: the set's name off the card (Routing names the sets), the
    # client's requests on it — the strip under the clients moved onto them (charts.js draws it).
    ("card_on_one_line_with_quiet_actions",
     '',
     '(() => { const [d] = desk(); const h = d.cardHtml({ ...st.topology.proxies[1], lastRequestAt: 0 });'
     ' const head = h.slice(h.indexOf(\'<div class="consumer-head">\'), h.indexOf("</div>", h.indexOf(\'<div class="consumer-head">\')));'
     ' const acts = head.slice(head.indexOf(\'<span class="consumer-acts">\'));'
     ' return [head.includes(">Hermes<") && head.includes("⟦key⟧ …a1b2"), ["key", "rename", "delete"].map((a) => acts.includes(`data-consumer-${a}="c23001"`)),'
     ' (h.match(/class="consumer-line"/g) || []).length]; })()',
     '[true,[true,true,true],0]',
     "карточка клиента в одну строку (владелец, 2026-10-12: чище, как в Маршрутизации): имя, четыре знака ключа и в конце строки "
     "три действия — новый ключ, имя, удаление — тихие, пока на карточку не навели; negative: второй строки с ключом нет, "
     "у клиента с канатом под строкой только его запросы"),
    # 2026-10-12, the owner: the client's requests on its card — the strip under the clients moved onto them (charts.js draws it).
    ("card_shows_its_requests",
     '',
     '(() => { const [d] = desk(); const cards = st.topology.proxies.slice(0, 4).map((p) => d.cardHtml(p)); const h = cards[1];'
     ' return [h.includes(\'data-consumer-activity="Hermes" data-open-route-activity data-t="consumer-activity" data-t-id="c23001"\'),'
     ' h.includes(`title="${en.consumerActivityTitle.replaceAll("\'", "&#39;")}"`), cards.every((x) => x.includes("consumer-activity")),'
     ' cards.some((x) => x.includes("consumer-set") || x.includes("consumer-models"))]; })()',
     '[true,true,true,false]',
     "на карточке каждого клиента — строка его запросов, по имени, и подсказка, что откроет щелчок; negative: строки набора нет ни у кого (наборов нет с 1.3.675)"),
    ("lane_entry_then_cards",
     '',
     '(() => { const [d] = desk(); const h = d.laneHtml(st.topology); const at = (n) => h.indexOf(`>${n}<`);'
     ' return [h.startsWith(\'<div class="consumer-entry">ENTRY(https://caravan-api.example/v1)</div>\'), at("Bot") < at("Hermes") && at("Hermes") < at("Odd") && at("Odd") < at("Zed"), h.includes("promie-ui")]; })()',
     '[true,true,false]',
     "полоса: сверху адрес входа, под ним карточки по имени; negative: порт старого вида здесь не рисуется"),
    ("create_name_then_key",
     '',
     'await (async () => { const top = { ...TOPO(), proxies: [...TOPO().proxies, { id: "c23005", label: "Hermes 2", kind: "consumer", keyTail: "e000", deny: [], models: [] }] };'
     ' const [d, log] = desk({ prompts: ["  Hermes 2 "], adopt: true,'
     ' res: { ok: true, routeId: "c23005", name: "Hermes 2", key: "lcv1_new", entryUrl: ENTRY.url, topology: top } });'
     ' const r = await d.create();'
     ' return [log.prompts[0][0] === en.consumerNameAsk && log.prompts[0][1].text === en.consumerNameText,'
     ' log.calls, log.applied.length,'
     ' log.shown[0][0] === fill(en.consumerKeyShownText, { name: "Hermes 2", key: "lcv1_new", address: ENTRY.url, model: en.consumerNoModels }),'
     ' [log.shown[0][1].title === fill(en.consumerKeyShownTitle, { name: "Hermes 2" }), log.shown[0][1].cancelLabel === en.consumerDone, log.shown.length, log.asks.length], r.routeId]; })()',
     '[true,[["/api/consumers/create",{"name":"Hermes 2"}]],1,true,[true,true,1,0],"c23005"]',
     "＋: имя (пробелы срезаны), и клиент сделан — без выбора моделей: он видит всё сразу (владелец, 2026-10-27); ключ показан один раз с адресом, а вместо "
     "модели сказано, что ни одна ещё не работает"),
    ("key_window_gives_the_key_and_the_opencode_setting",
     'globalThis.__gives = async (client, res = {}) => { st.setTopology({ ...TOPO(), entry: { ...ENTRY }, proxies: [...TOPO().proxies, B(), ...(client ? [client] : [])], ...(res.top || {}) }); const [d, log] = desk();'
     ' await d.showKey({ routeId: client?.id || "c23001", name: "Hermes", key: "lcv1_k", ...res }); const [, opts] = log.shown[0]; const out = opts.copies.map((c) => [c.label, c.said]); return { opts, out, log, d }; };',
     'await (async () => { try { const all = [["lcv1_k", en.consumerCopyKey, en.consumerKeyCopied], [en.consumerCopyOpencode, en.consumerOpencodeCopied]];'
     ' const two = (g) => [g.opts.copies[0].text, g.out[0][0] === all[0][1], g.out[0][1] === all[0][2], g.out[1]?.[0] === all[1][0], g.out[1]?.[1] === all[1][1], g.opts.note === en.consumerOpencodeNote];'
     ' const any = await __gives(null), opencode = await __gives(OC({ id: "c23003" })), unknown = await __gives(null, { routeId: "c9" });'
     ' const own = await __gives(B({ id: "c23009" })), off = await __gives(null, { top: { entry: { url: "" } } });'
     ' await any.opts.copy("x"); return [two(any), two(opencode), two(unknown), any.log.copied, any.log.notes,'
     ' [own.opts.copies.length, own.opts.note], [off.opts.copies.length, off.opts.note]]; } finally { delete globalThis.__gives; } })()',
     '[["lcv1_k",true,true,true,true,true],["lcv1_k",true,true,true,true,true],["lcv1_k",true,true,true,true,true],["x"],[],[1,""],[1,""]]',
     "окно ключа (#786): ключ — главной кнопкой, настройка OpenCode — второй, у любого клиента: караван не знает, какой программе дают ключ; под кнопками — куда её положить; "
     "negative: у Open WebUI и пока у входа нет адреса второй кнопки и строки нет; тоста нет — о скопированном говорит само окно"),
    ("opencode_setting",
     '',
     'await (async () => { const [d, log] = desk(); await d.showKey({ routeId: "c23001", name: "Hermes", key: "lcv1_k", entryUrl: "https://other.example/v1" }); const text = log.shown[0][1].copies[1].text;'
     ' return [JSON.parse(text), text.includes("\\n  "), text.includes("lcv1_"), log.shown[0][0].includes("https://other.example/v1")]; })()',
     json.dumps([{"$schema": "https://opencode.ai/config.json", "providers": {"caravan": {"name": "Caravan", "package": "@opencode/ai/providers/openai-compatible",
                 "settings": {"baseURL": "https://other.example/v1"}, "discovery": {"format": "openrouter", "path": "/v1/models?show=accepted"}, "models": {"Standart": {}, "Econom": {}}}}}, True, False, True]),
     "настройка OpenCode: провайдер прежнего имени `caravan`, адрес тот же, что показывает окно, и просьба читать список у каравана в формате, где OpenCode берёт и окно модели, и "
     "картинки; список спрашивается словами `show=accepted` — по обычному OpenCode не шлёт картинку пулу и не даёт уровней размышления; пулы клиента названы одними именами; "
     "negative: ключа в ней нет, отдельных моделей (qwen-x, small) тоже"),
    ("opencode_setting_names_the_pools_that_may_hold_a_chat",
     'globalThis.__named = async (models, over = {}) => { const pools = [["Coder / main one", { jobs: ["llm"], inputs: ["text"] }], ["Nobody said", null], ["Rows differ", { mixed: true }], ["Search", { jobs: ["embed"] }], ["Ears", { jobs: ["asr"], languages: ["ru"] }],'
     ' ["Closed", { jobs: ["llm"], inputs: ["text"] }], ["Talks and hears", { jobs: ["llm", "asr"], inputs: ["text", "audio"] }]].map(([name, kind], at) => ({ id: `p${at}`, name, kind })); st.setTopology({ ...TOPO(), pools, proxies: [{ id: "c1", label: "C", kind: "consumer", deny: ["pool:p5"], models }], ...over }); const [d, log] = desk();'
     ' await d.showKey({ routeId: "c1", name: "C", key: "lcv1_k" }); return JSON.parse(log.shown[0][1].copies[1].text).providers.caravan.models ?? "no field"; };',
     'await (async () => { try { const all = ["Coder / main one", "Nobody said", "Rows differ", "Search", "Ears", "Talks and hears", "qwen-x"];'
     ' return [await __named(all), await __named(["Search", "qwen-x"]), await __named([]), await __named(undefined), await __named(all, { pools: null }), await __named(all, { proxies: [] })]; } finally { delete globalThis.__named; } })()',
     json.dumps([{"Coder / main one": {}, "Nobody said": {}, "Rows differ": {}, "Talks and hears": {}}, *["no field"] * 5], ensure_ascii=False),
     "в настройке — пулы, которые зовёт ключ и которые могут вести разговор (#786): без имени в файле OpenCode уходит с выбранного пула, пока караван молчит "
     "или ключ неверен, и молча начинает разговор со своей облачной моделью; о работе пула никто не сказал или его строки заняты разным — вход отвечает и на разговор, имя стоит; пул, который ведёт разговор и слышит речь, назван тоже; negative: пул поиска и пул речи не названы — OpenCode "
     "показала бы их среди собеседников, закрытый клиенту — тоже, работающая модель — тоже: её даёт список; нет таких пулов, список клиента, пулы или сам клиент не прочитаны — поля нет"),
    ("opencode_setting_of_an_address_without_v1",
     '',
     'await (async () => { const got = []; for (const entryUrl of ["https://other.example", "https://other.example:8443//", "https://other.example/v1/", "https://other.example/door/v1", "http://[fd00::1]:27039//v1"]) {'
     ' const [d, log] = desk(); await d.showKey({ routeId: "c23001", name: "Hermes", key: "lcv1_k", entryUrl }); const { settings, discovery } = JSON.parse(log.shown[0][1].copies[1].text).providers.caravan;'
     ' got.push([settings.baseURL, discovery.path.split("?")[0]]); } return got; })()',
     json.dumps([["https://other.example/v1", "/v1/models"], ["https://other.example:8443/v1", "/v1/models"], ["https://other.example/v1/", "/v1/models"], ["https://other.example/door/v1", "/door/v1/models"],
                 ["http://[fd00::1]:27039//v1", "/v1/models"]]),
     "адрес входа записан без пути: сервер такой берёт, вопросы через него идут, а список моделей вход отдаёт только на /v1/models — настройка дописывает /v1; путь списка OpenCode "
     "считает от корня хоста, поэтому собирается из этого же адреса; negative: адрес с путём она не меняет"),
    ("plus_over_a_file_nobody_read_sets_no_second_entry",
     'globalThis.__plus = async (part, known) => { st.setTopology({ ...TOPO(), entry: { url: "" }, unreadLists: { [part]: { known, params: { file: "x.json", why: "a comma too many" } } } }); const [d, log] = desk();'
     ' const made = await d.create(); return [made, log.calls, log.prompts, log.setups, log.notes.map((said) => said === fill(en.listUnread, { file: "x.json", why: "a comma too many" }))]; };',
     'await (async () => { try { return [await __plus("clients", false), (await __plus("pools", false))[3]]; } finally { delete globalThis.__plus; } })()',
     '[[null,[],[],0,[true]],1]',
     "файл клиентов не прочитан ни разу: настроен ли вход, записано в нём, поэтому «＋» говорит, что файл не читается, и второго входа не заводит (#769); negative: не читается "
     "другой файл — про вход известно, он выключен, и открывается его настройка"),
    ("the_last_of_a_kind_stays",
     '',
     '(() => { const [d] = desk(); const has = (h) => h.includes(\'data-consumer-delete="c23009"\'); const others = (...p) => ({ ...TOP, proxies: p });'
     ' return [has(d.builtinHtml(B(), others(B(), B({ id: "c23010" })))), has(d.builtinHtml(B(), others(B(), OC()))), has(d.builtinHtml(B(), others(B())))]; })()',
     '[true,false,false]',
     "✕ у Open WebUI, пока есть второй; negative: клиент OpenCode рядом не считается, а последний остаётся: караван сделал бы его снова"),
    ("key_window_names_what_the_client_sees",
     '',
     'await (async () => { const [d, log] = desk(); await d.showKey({ routeId: "c23001", name: "Hermes", key: "lcv1_k", entryUrl: ENTRY.url });'
     ' return log.shown[0][0] === fill(en.consumerKeyShownText, { name: "Hermes", key: "lcv1_k", address: ENTRY.url, model: "Standart, Econom, qwen-x, small" }); })()',
     'true',
     "окно ключа называет модели, которые клиент видит, — все пулы и работающие модели, кроме запрещённых"),
    ("create_cancelled_or_refused",
     '',
     'await (async () => { const [a, la] = desk({ prompts: [null] }); await a.create(); const [b, lb] = desk({ prompts: ["   "] }); await b.create();'
     ' const [e, le] = desk({ prompts: ["X"], fail: true }); const re = await e.create();'
     ' return [la.calls.length, lb.calls.length, le.calls, le.notes, le.asks.length, re]; })()',
     '[0,0,[["/api/consumers/create",{"name":"X"}]],["controller is down"],0,null]',
     "negative: отмена имени и имя из пробелов — ничего не шлётся; отказ контроллера — тост с причиной, окна с ключом нет"),
    ("create_entry_first",
     '',
     'await (async () => { st.setTopology({ ...TOPO(), entry: { url: "", port: null } }); const [a, la] = desk(); const ra = await a.create();'
     ' st.setTopology({ ...TOPO(), entry: { url: "", port: null } }); const [b, lb] = desk({ entryOn: true, prompts: [null] }); await b.create();'
     ' return [ra, la.notes, la.setups, la.prompts.length, lb.setups, lb.prompts.length]; })()',
     '[null,["A key works only through the entry: set up the entry first"],1,0,1,1]',
     "вход выключен: сначала «Настроить вход»; negative: его отменили — имя не спрашивается; включили — дальше имя"),
    ("new_key_warns_first",
     '',
     'await (async () => { const [d, log] = desk({ answers: [true], res: { ok: true, routeId: "c23001", name: "Hermes", key: "lcv1_fresh", entryUrl: ENTRY.url, topology: { marker: 3 } } });'
     ' await d.newKey("c23001"); const [c, lc] = desk({ answers: [false] }); await c.newKey("c23001");'
     ' return [log.asks[0][0] === fill(en.consumerNewKeyText, { name: "Hermes" }) && log.asks[0][1].danger && log.asks[0][1].confirmLabel === en.consumerNewKey,'
     ' log.calls, log.applied, log.shown[0][0] === fill(en.consumerKeyShownText, { name: "Hermes", key: "lcv1_fresh", address: ENTRY.url, model: "Standart, Econom, qwen-x, small" }),'
     ' log.shown[0][1].copies.length, log.copied, lc.calls.length, lc.shown.length]; })()',
     '[true,[["/api/consumers/key",{"routeId":"c23001"}]],[{"marker":3}],true,2,[],0,0]',
     "новый ключ: сначала сказано, что старый перестанет работать; новый показан один раз тем же окном, с моделями, которые видит клиент; само окно ничего не копирует; "
     "negative: отмена — ничего"),
    ("rename_and_delete",
     '',
     'await (async () => { const [d, log] = desk({ prompts: [" Hermes the 2nd "], top: { marker: "t" } }); await d.rename("c23001");'
     ' const [s, ls] = desk({ prompts: ["Hermes"] }); await s.rename("c23001"); const [b, lb] = desk({ prompts: ["  "] }); await b.rename("c23001");'
     ' const [x, lx] = desk({ answers: [true], res: { ok: true, topology: { marker: "gone" } } }); await x.remove("c23001"); const [y, ly] = desk({ answers: [false] }); await y.remove("c23001");'
     ' return [log.prompts[0][1].value, log.calls, log.applied, log.notes, ls.calls.length + lb.calls.length,'
     ' lx.asks[0][0] === fill(en.consumerDeleteText, { name: "Hermes" }) && lx.asks[0][1].danger, lx.calls, lx.applied, lx.notes, ly.calls.length]; })()',
     '["Hermes",[["/api/agent-proxies/route-policy",{"routeId":"c23001","label":"Hermes the 2nd"}],["/api/topology"]],[{"marker":"t"}],["Renamed: Hermes the 2nd"],0,'
     'true,[["/api/agent-proxies/route-delete",{"routeId":"c23001"}]],[{"marker":"gone"}],["Deleted: Hermes"],0]',
     "имя — дверью маршрута, доска перечитана; удаление — после вопроса; negative: то же имя, пустое имя, отмена удаления — ничего не шлётся"),
    ("lane_buttons_bound_once",
     '',
     'await (async () => { const [d, log] = desk({ answers: [false] }); const seen = []; d.newKey = (p) => seen.push(["key", p]); d.rename = (p) => seen.push(["rename", p]);'
     ' d.remove = (p) => seen.push(["delete", p]); d.toggleHowto = (p) => seen.push(["howto", p]);'
     ' const handlers = []; const lane = { dataset: {}, addEventListener: (type, fn) => handlers.push([type, fn]) }; d.bind(lane); d.bind(lane);'
     ' const btn = (ds, attr = "") => ({ dataset: ds, hasAttribute: (a) => a === attr }); const click = (target) => handlers[0][1]({ target: { closest: () => target }, stopPropagation() {} });'
     ' click(btn({ consumerKey: "c23001" })); click(btn({ consumerRename: "c23002" })); click(btn({ consumerDelete: "c23004" })); click(btn({ consumerHowto: "c23003" }));'
     ' click(btn({}, "data-cv-entry-setup")); click(btn({}, "data-cv-entry-copy")); click(btn({}, "data-cv-entry-off"));'
     ' handlers[0][1]({ target: { closest: () => null }, stopPropagation() {} });'
     ' return [handlers.length, handlers[0][0], seen, log.setups, log.calls]; })()',
     '[1,"click",[["key","c23001"],["rename","c23002"],["delete","c23004"],["howto","c23003"]],1,[["copyEntry"],["turnOffEntry"]]]',
     "кнопки полосы ловит один слушатель, повторная привязка его не множит; кнопки входа (✎, ⧉, ✕) и «как подключить» — тоже здесь; negative: щелчок мимо кнопок — ничего"),
    # #787, Б26: a viewer saw every button of the clients and was refused after the press.
    ("a_viewer_meets_no_button_the_caravan_would_refuse",
     'st.setTopology({ ...TOPO(), proxies: [...TOPO().proxies, B(), B({ id: "c23010", label: "Open WebUI 2" })] });',
     '(() => { const seen = (role) => { st.ui.accountRole = role; const told = []; const d = new m.ConsumerCards({ access: { seenHtml: () => "", entryHtml: (e, o) => { told.push(o.admin); return ""; } } }); d.howto.add("c23009");'
     ' const h = d.laneHtml(st.topology), count = (x) => h.split(x).length - 1;'
     ' return [["key", "rename", "delete", "first-key"].map((a) => count(` data-consumer-${a}="`)), count(\'class="consumer-acts"\'), count(\'data-t="board-consumer-card"\'), count(\'data-t="consumer-key"\'),'
     ' count(" data-consumer-howto="), count(" data-consumer-activity="), told]; }; return ["admin", "viewer", "", undefined].map(seen); })()',
     '[[[6,6,6,1],6,6,6,2,4,[true]],[[0,0,0,0],0,6,6,2,4,[false]],[[0,0,0,0],0,6,6,2,4,[false]],[[0,0,0,0],0,6,6,2,4,[false]]]',
     "гость с правом просмотра (#787): у каждой карточки, и у встроенной, остались имя, конец ключа, запросы и «как подключить», а ключа, ✎, ✕ и «выдать ключ» нет, "
     "и вход рисуется для того, кто его не меняет; пока Караван не сказал, кто смотрит, — то же; negative: у администратора все на месте"),
    ("a_viewer_is_told_of_no_button_he_has_not",
     'st.setTopology({ ...TOPO(), proxies: [B()] });',
     '(() => { const seen = (role) => { st.ui.accountRole = role; const [d] = desk(); const steps = (url) => { const h = d.connectHtml(B(), { url }); return [h.includes(">" + en.consumerConnectKey + "<"), h.includes("data-consumer-first-key"),'
     ' h.includes(en.consumerConnectOnce), h.includes(">" + en.consumerConnectAsk + "<"), h.includes("data-cv-entry-copy"), h.includes(en.consumerConnectNoEntry), h.includes(en.consumerEntryOff)]; };'
     ' const none = d.laneHtml(st.topology); return [steps(ENTRY.url), steps(""), none.includes("⟦add⟧"), none.includes(`>${en.consumerNoneYet}<`)]; }; return ["admin", "viewer"].map(seen); })()',
     '[[[true,true,true,false,true,false,false],[true,true,true,false,false,true,false],true,false],[[true,false,false,true,true,false,false],[true,false,false,true,false,false,true],false,true]]',
     "гостю не говорят о кнопках, которых у него нет (#787): шаг ключа — без «выдать ключ», и сказано, у кого ключ взять, закрытый вход просто закрыт, а не «откройте строкой выше», и пустой список чужих клиентов — «пока нет», а не «＋ выше»; "
     "negative: администратору сказано как раньше"),
    # The owner, 2026-10-27: Open WebUI is the caravan's own client — first, under it a line, then the clients with sets; no set,
    # no ✕; it sees every model that runs (`catalog`, the controller's reading); until its first request its card says how to connect it.
    ("builtin_stands_first",
     'st.setTopology({ ...TOPO(), proxies: [...TOPO().proxies, B()], layout: { clientOrder: ["c23003", "c23001"] } });',
     '[m.ConsumerCards.of(st.topology).map((p) => p.label),'
     ' m.ConsumerCards.of({ proxies: [{ id: "c1", label: "Open WebUI", kind: "consumer" }, { id: "c2", label: "Alpha", kind: "consumer" }] }).map((p) => p.label)]',
     '[["Open WebUI","Zed","Hermes","Bot","Odd"],["Alpha","Open WebUI"]]',
     "встроенный клиент — первым, что бы ни говорил порядок оператора; negative: клиент с именем Open WebUI без поля builtin стоит по имени"),
    ("lane_with_builtin",
     'st.setTopology({ ...TOPO(), proxies: [...TOPO().proxies, B()] });',
     '(() => { const d = new m.ConsumerCards({ access: { seenHtml: () => "", entryHtml: (e, o) => `ENTRY(${e?.url || "off"},${o?.stays})` } });'
     ' const h = d.laneHtml(st.topology); const at = (x) => h.indexOf(x); const plain = d.laneHtml(TOPO());'
     ' return [h.startsWith("<div class=\\"consumer-entry\\">ENTRY(https://caravan-api.example/v1,true)"), at(\'data-t-state="builtin"\') < at(\'data-t="consumer-divider"\'),'
     ' at(\'data-t="consumer-divider"\') < at(\'data-t-id="c23001"\'), h.includes(">" + en.consumerOthers + "<"), h.includes("consumer-empty"),'
     ' plain.startsWith("<div class=\\"consumer-entry\\">ENTRY(https://caravan-api.example/v1,false)"), plain.includes("consumer-divider")]; })()',
     '[true,true,true,true,false,true,false]',
     "адрес входа — без ✕ (встроенный не удаляют, вход остаётся), под ним встроенный, черта «другие клиенты», остальные; "
     "negative: без встроенного — ни черты, ни запрета ✕"),
    ("builtin_card_parts",
     '',
     '(() => { const [d] = desk(); const closed = d.builtinHtml(B(), TOP); d.howto.add("c23009"); const h = d.builtinHtml(B(), TOP);'
     ' const used = d.builtinHtml(B({ lastRequestAt: 1793000000 }), TOP);'
     ' return [["key", "rename", "delete"].map((a) => h.includes(`data-consumer-${a}="c23009"`)),'
     ' h.includes(\'data-topology-proxy-output="1" data-proxy-id="c23009"\'), h.includes(\'data-t="consumer-live" data-t-state="all"\'),'
     ' h.includes(">" + fill(en.pbClientSeesAll, { all: "4" }) + "<"),'
     ' (h.match(/class="consumer-step"/g) || []).length, h.includes(\'data-consumer-first-key="c23009"\'), h.includes(">https://caravan-api.example/v1<"),'
     ' h.includes("consumer-adopt"),'
     ' used.includes("consumer-connect"), used.includes(\'data-consumer-activity="Open WebUI"\'), h.includes("data-consumer-activity"),'
     ' closed.includes("consumer-connect"), closed.includes(\'data-consumer-howto="c23009"\'), closed.includes(\'aria-expanded="false"\'), h.includes(\'aria-expanded="true"\'), used.includes("data-consumer-howto")]; })()',
     '[[true,true,false],true,true,true,3,true,true,false,false,true,false,false,true,true,true,false]',
     "строка клиента: новый ключ и имя, ✕ нет; канат идёт, как у всех; сколько моделей он видит — словами Маршрутизации; пока не звонил — кнопка «как подключить», "
     "шаги закрыты (занимали 315 px у клиента, которого никто не подключал) и открываются по кнопке: три шага с адресом и «выдать ключ»; переноса старого клиента больше нет; "
     "клиент с именем open-webui предложен первым, но не выбран за оператора без такого имени; после первого запроса — его запросы, кнопки и шагов нет"),
    ("builtin_live_states",
     '',
     '(() => { const all = TOP.entryModels; const words = (p, seen = all) => [m.ConsumerCards.liveHtml(p, seen).includes(en.consumerLiveUnknown),'
     ' m.ConsumerCards.liveHtml(p, seen).includes(en.consumerLiveNone), m.ConsumerCards.seesText(p, seen)];'
     ' return [words(B({ models: undefined })), words(B(), null), words(B({ models: [] })), words(B({ models: ["Standart"] })), words(B())]; })()',
     json.dumps([[True, False, "Models: not known"], [True, False, "Models: not known"], [False, True, "Sees 0 of 4"],
                 [False, False, "Sees 1 of 4"], [False, False, "Sees all 4"]]),
     "что видит встроенный: не прочитано — «не известно» (и когда не прочитано, что видит клиент, которому ничего не запрещено: сравнить не с чем); "
     "ничего — «моделей пока нет, запустите или подключите облако», а счёт — «видит 0 из 4»; часть — «видит 1 из 4»; всё — «видит все 4»; "
     "negative: не прочитано — не «нет моделей»; не видит ничего — не «видит все»"),
    ("builtin_connect_without_entry",
     '',
     '(() => { const [d] = desk(); const h = d.connectHtml(B(), { url: "" });'
     ' return [h.includes(en.consumerConnectNoEntry), h.includes("data-cv-entry-copy")]; })()',
     '[true,false]',
     "вход закрыт — шаг адреса говорит это, копировать нечего"),
    ("lane_only_builtin",
     'st.setTopology({ ...TOPO(), proxies: [B()] });',
     '(() => { const [d] = desk(); return [d.laneHtml(st.topology).includes(en.consumerOthersNone.replace("[[add|+]]", "⟦add⟧")), d.laneHtml(st.topology, { others: true }).includes(en.consumerOthersNone.replace("[[add|+]]", "⟦add⟧"))]; })()',
     '[true,false]',
     "под чертой никого — сказано, для кого это место; negative: ниже стоят клиенты старого вида — подсказки нет"),
    # The owner, #786: "opencode's clients are ordinary ones"; OpenCode reads the entry's models by itself, so its block, its file and its own ＋ are gone.
    ("an_opencode_client_is_drawn_as_any_other",
     '',
     '(() => { const [d] = desk(); const plain = ({ builtin, ...p }) => p; const hermes = { id: "c23001", label: "Hermes", kind: "consumer", keyTail: "a1b2" };'
     ' const lane = (...clients) => d.laneHtml({ ...TOP, proxies: [B(), ...clients] }); const h = lane(OC(), hermes, OC({ id: "c23008", label: "opencode m1", lastRequestAt: 1793000000 }));'
     ' const [own, rest] = h.split(\'data-t="consumer-divider"\'); const count = (s, x) => s.split(x).length - 1;'
     ' return [h === lane(plain(OC()), hermes, plain(OC({ id: "c23008", label: "opencode m1", lastRequestAt: 1793000000 }))), count(h, \'data-t="consumer-block"\'), own.includes("opencode"),'
     ' count(own, \'data-t="board-consumer-card"\'), count(rest, \'data-t="board-consumer-card"\'), ["key", "rename", "delete"].map((a) => rest.includes(`data-consumer-${a}="c23003"`)), rest.includes(\'data-consumer-activity="opencode"\'),'
     ' h.includes("⟦add⟧"), h.includes("opencode.json"), d.laneHtml({ ...TOP, proxies: [OC()] }).includes("consumer-block")]; })()',
     '[true,1,false,1,3,[true,true,true],true,false,false,false]',
     "клиент OpenCode, сделанный раньше (#786), — такая же карточка под чертой, буква в букву как у клиента без прежней пометки: ключ, имя, ✕ (и у последнего), его запросы; "
     "negative: блок на странице один, Open WebUI; второй «＋» и opencode.json в полосе нет; один клиент OpenCode — блока нет"),
    ("an_opencode_client_stands_where_the_order_puts_it",
     '',
     '(() => { const of = (...order) => m.ConsumerCards.of({ proxies: [OC(), { id: "c23001", label: "Alpha", kind: "consumer" }, { id: "c23007", label: "Zed", kind: "consumer" }, B()],'
     ' layout: { clientOrder: order } }).map((p) => p.label); return [of("c23007", "c23003"), of("c23003"), of()]; })()',
     '[["Open WebUI","Zed","opencode","Alpha"],["Open WebUI","opencode","Alpha","Zed"],["Open WebUI","Alpha","opencode","Zed"]]',
     "порядок клиента OpenCode — общий: сначала порядок «Маршрутизации», без него — по имени; negative: впереди всех стоит только Open WebUI"),
    ("a_block_says_on_its_rows_what_they_do_not_share",
     '',
     '(() => { const [d] = desk(); const one = B(), two = B({ id: "c23010", label: "Open WebUI 2" }), less = { ...two, models: ["qwen-x"] }; const parts = (...clients) => {'
     ' const h = d.laneHtml({ ...TOP, proxies: clients }); const [head, ...rows] = h.split("</div>\\n      <article"); return [head, rows.join("")].map((s) => s.split(\'data-t="consumer-live"\').length - 1); };'
     ' return [parts(one), parts(one, two), parts(one, less)]; })()',
     '[[1,0],[1,0],[0,2]]',
     "сколько моделей видит Open WebUI — один раз, в шапке блока; два клиента Open WebUI видят разное — на строке каждого, а в шапке не сказано"),
    ("how_to_connect_opens_and_closes",
     'st.setTopology({ ...TOPO(), entry: { ...ENTRY }, proxies: [B()] });',
     '(() => { const [d, log] = desk(); d.toggleHowto("c23009"); const open = d.howto.has("c23009"); d.toggleHowto("c23009"); return [open, d.howto.has("c23009"), log.applied.length]; })()',
     '[true,false,2]',
     "«как подключить» открывается и закрывается по кнопке, и доска рисуется заново"),
    ("builtin_first_key",
     'st.setTopology({ ...TOPO(), proxies: [...TOPO().proxies, B()] });',
     'await (async () => { const [k, lk] = desk({ res: { routeId: "c23009", name: "Open WebUI", key: "lcv1_new" } }); await k.firstKey("c23009");'
     ' return [lk.calls, lk.asks.length, lk.shown[0][1].copies.map((c) => c.text),'
     ' ["consumerAdoptTextNoSet", "consumerOcAdoptTextNoSet", "consumerAdoptedDropped", "consumerAdoptedKept", "consumerMoveHere", "consumerAdoptAction", "consumerJoined"].filter((k) => k in en)]; })()',
     '[[["/api/consumers/key",{"routeId":"c23009"}]],0,["lcv1_new"],[]]',
     "первый ключ — без вопроса «старый перестанет работать» (его никто не видел), сразу окно ключа, с одной кнопкой «Скопировать ключ»; "
     "negative: ни набора, ни переноса старого клиента в словах больше нет (1.3.675; владелец, 2026-11-02)"),
]

_fail = []


def check(cond, msg):
    print(("  ok  " if cond else " FAIL ") + msg)
    if not cond:
        _fail.append(msg)


def main():
    node = find_node()
    if node is None:
        print("js consumers: SKIPPED — node не найден: " + ", ".join(node_search_paths()))
        return 0

    def blocks(pins, sink):
        return [f"try {{ reset(); {setup}\n  {sink}[{json.dumps(pid)}] = {expr}; }} "
                f"catch (e) {{ {sink}[{json.dumps(pid)}] = {{ __threw: String(e && e.message || e) }}; }}"
                for pid, setup, expr, _exp, _msg in pins]

    probe = (PREAMBLE + "\n".join(blocks(PINS, "out")) + "\nconst rev = {};\n"
             + "\n".join(blocks(list(reversed(PINS)), "rev"))
             + emit("{ out, rev }"))
    harness = ROOT / "scripts" / "_js_harness.mjs"
    path = ROOT / "scripts" / ".probe_js_consumers.tmp.mjs"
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
        print(f"js consumers FAILED: node вышел с кодом {run.returncode}")
        return 1
    both = json.loads(run.stdout.strip().splitlines()[-1])
    got, rev = both["out"], both["rev"]
    print("клиенты входа на доске: карточка, ＋, ключ, пул:")
    static = ROOT / "static"
    words = re.findall(r"^\s*(consumer\w*):", (static / "js/i18n/en.js").read_text(encoding="utf-8"), re.M)
    page = "\n".join(file.read_text(encoding="utf-8") for file in static.rglob("*") if file.suffix in (".js", ".html") and "i18n" not in file.parts)
    unsaid = [word for word in words if not re.search(rf"\b{word}\b", page)]
    check(words and not unsaid, "каждое слово о клиентах из словаря страница говорит (#786)" + (f"; никто не говорит: {', '.join(unsaid)}" if unsaid else ""))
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
    print(f"js consumers OK: настоящий модуль в node, {len(PINS)} пинов значениями")
    return 0


if __name__ == "__main__":
    sys.exit(main())
