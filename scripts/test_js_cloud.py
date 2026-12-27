#!/usr/bin/env python3
"""Snapshot of static/js/cloud.js — the accounts the pools' rows stand on, the write paths.

The accounts behind the rows: the provider picker, the account
window and the sign-in by a one-time code. What's worth pinning by VALUE here: an account's id is
derived from its name as a slug with a counted suffix; a new account is saved before its key, and
a key the provider refuses stops the chain without a second account on the next Save; the
account window says what the key's provider says of it.

The module is loaded FOR REAL (scripts/_js_harness.mjs). `usage-stats`, `pools`
and `subscription-resets` are real too: they export Map caches and classes, and
the harness's stub turns any export into a function. DOM-heavy neighbours are stubbed:
polling, remote-cells, topology-render, dialogs (`appConfirm`), and others.

Run: python3 scripts/test_js_cloud.py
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

STUBS = ("polling,remote-cells,topology-render,dialogs,topology-dnd,charts,cables,history,favorites,"
         "config-locator,onboarding,onboarding-tours,dialog-llamas,models-page,system-page,memory,"
         "command-preview,llama-edit,topology-nodes,topology-modals,topology-activity,topology-proxies,routers")

PREAMBLE = r"""
import "./_js_globals.mjs";
import { IconSnapshot } from "./_icon_snapshot.mjs";
IconSnapshot.useNames();
import { pathToFileURL } from "node:url";
const st = await import(pathToFileURL(process.env.JS_ROOT + "/state.js").href);
st.setState({ config: {} });
st.setTopology({ proxies: [], clients: [], routers: [], assignments: {} });
const m = await import(pathToFileURL(process.env.JS_ROOT + "/cloud.js").href);
const us = await import(pathToFileURL(process.env.JS_ROOT + "/usage-stats.js").href);
const { BOARD_CLOCK } = await import(pathToFileURL(process.env.JS_ROOT + "/board-clock.js").href);
globalThis.location.hostname = "ctl";
// Форма модала читается через document.querySelector(selector): словарь по селектору,
// чего нет — null, как в браузере.
globalThis.__q = {};
document.querySelector = (s) => (Object.prototype.hasOwnProperty.call(globalThis.__q, s) ? globalThis.__q[s] : null);
globalThis.__opened = []; globalThis.open = (u) => { globalThis.__opened.push(String(u)); };
// Таймеры записываются с меткой источника: повторный опрос OAuth отличим от
// таймера тоста, который ставит utils.toast.
globalThis.__timers = []; globalThis.setTimeout = (fn, ms) => { const s = String(fn); globalThis.__timers.push((s.includes("pollCloudOauth") ? "poll:" : s.includes("pollCloudCabinetPair") ? "cpoll:" : "other:") + (Number(ms) || 0)); return 0; };
const toastEl = () => ({ textContent: "", classList: { add() {}, remove() {} } });
const toastText = () => globalThis.__fields.toast.textContent;
const calls = () => globalThis.__fetchCalls.map((c) => ({ path: c.path, method: c.method, body: c.body === null ? null : JSON.parse(c.body) }));
const PRESETS = () => [
  { type: "openai", name: "OpenAI", baseUrl: "https://api.openai.com/v1", authModes: ["apiKey"] },
  { type: "openai-subscription", name: "ChatGPT Plus", baseUrl: "https://chatgpt.com/backend-api", authModes: ["oauth"], accountType: "openai-subscription", oauth: { clientId: "cid" }, deviceLogin: true },
  { type: "custom", name: "Custom", authModes: ["apiKey", "noKey"] },
];
const ACCOUNTS = () => [
  { id: "openai-subscription", type: "openai", name: "OpenAI (ChatGPT Plus)", baseUrl: "https://chatgpt.com/backend-api", accountType: "openai-subscription", subscription: true, authMode: "oauth", hasCredential: true, credentialKind: "oauth", deviceLogin: true,
    usedIn: [{ poolId: "work", poolName: "Work", stepId: "openai-subscription" }] },
  { id: "ollama", type: "ollama", name: "Ollama cloud", baseUrl: "https://ollama.com", authMode: "apiKey", hasCredential: true, credentialKind: "apiKey", keyLast4: "ab12",
    usedIn: [{ poolId: "work", poolName: "Work", stepId: "ollama" }, { poolId: "night", poolName: "Night", stepId: "ollama" }] },
  { id: "bare", type: "custom", name: "Bare", baseUrl: "http://10.0.0.9:8000/v1", authMode: "apiKey", hasCredential: false, usedIn: [] },
];
// The accounts with the credit the operator typed on two of them (ollama: 200, counted from 2027-01-15; zero: used up); `bare` has none.
const CREDITED = () => [...ACCOUNTS().map((a) => (a.id === "ollama" ? { ...a, creditUsd: 200, creditAsOf: 1800000000 } : a)),
  { id: "zero", type: "ollama", name: "Spent", baseUrl: "https://ollama.com", authMode: "apiKey", hasCredential: true, credentialKind: "apiKey", keyLast4: "zz00", usedIn: [], creditUsd: 0, creditAsOf: 1800000000 }];
const STEP = (id, accountId, model, extra = {}) => ({ id, accountId, model, enabled: true, switchAt: {}, stopAt: {}, ...extra });
const POOLS = () => [
  { id: "work", name: "Work", contextAuto: true, ports: [23009], switchMax: 90,
    steps: [STEP("openai-subscription", "openai-subscription", "gpt-5.6-terra", { switchAt: { "18000": 30, "604800": 20 }, stopAt: { "18000": 10, "604800": 20 }, usageAccountId: "openai-subscription", switchReached: null }),
      STEP("ollama", "ollama", "deepseek-v4-flash")] },
  { id: "night", name: "Night", contextAuto: false, ports: [], switchMax: 90,
    steps: [STEP("ollama", "ollama", "qwen3")] },
];
const TOPO = (extra = {}) => ({ proxies: [], clients: [], routers: [], assignments: {}, cloudProviderPresets: PRESETS(), cloudAccounts: ACCOUNTS(), pools: POOLS(),
  poolsRuntime: { available: true, pools: {}, events: [] }, ...extra });
const reset = () => {
  st.setState({ config: {} }); st.setTopology(TOPO());
  m.closeCloudProviderModal();
  us.subscriptionUsageCache.clear(); us.apiCostsCache.clear(); us.openrouterLimitsCache.clear(); us.deepseekBalanceCache.clear(); us.cabinetCreditsCache.clear();
  globalThis.__fields = { toast: toastEl() }; globalThis.__q = {};
  globalThis.__fetchCalls.length = 0; globalThis.__fetchReply = {}; globalThis.__opened.length = 0; globalThis.__timers.length = 0;
  globalThis.__stubReturns = { "dialogs.appConfirm": async () => true };
};
reset();
// api() = fetch → response.json() → then: несколько микротиков; setImmediate не
// подменён и даёт настоящий макротик, за который всё это оседает.
const settle = async () => { for (let i = 0; i < 3; i++) await new Promise((r) => setImmediate(r)); };
const polls = () => globalThis.__timers.filter((x) => x.startsWith("poll:"));
const cpolls = () => globalThis.__timers.filter((x) => x.startsWith("cpoll:"));
// The QwenCloud cabinet: an account that has one, its credits reading and the public night listing. ONE night fixture for
// every cabinet pin: the listing is asked at most once a minute and its reading outlives reset(), so every pin must
// answer it the same — then the order the pins run in cannot change what is drawn.
const QWEN = (extra = {}) => ({ id: "qwen", type: "qwen-token", name: "QwenCloud Token Plan", baseUrl: "https://token-plan.maas.qwencloudapi.com/compatible-mode/v1", authMode: "apiKey", hasCredential: true, plan: true, cabinet: true, cabinetSignedIn: false, usedIn: [], ...extra });
const CABINET_READING = { ok: true, limits: [{ label: "Monthly credits", remainingPct: 99.71, remaining: 199420, total: 200000, resetsAt: "2026-12-11T16:00:00Z" }], session: { email: "owner@icloud.com", expiresAt: 1800000600 } };
const NIGHT = { ok: true, tzOffsetHours: 8, models: [{ id: "qwen3.8-max", name: "Qwen3.8-Max", percent: 50, allDay: false, window: { start: 1320, end: 480 } }, { id: "qwen3-coder", name: "Qwen3-Coder", percent: 80, allDay: true }] };
const cabReply = () => { globalThis.__fetchReply["/api/cloud-accounts/cabinet-credits?id=qwen"] = CABINET_READING; globalThis.__fetchReply["/api/cloud-accounts/qwen-night"] = NIGHT; };
const cabFigures = (h) => h.includes("199,420 / 200,000") || h.includes("199420 / 200000");
// Строки для ожиданий — из настоящей языковой таблицы, не по памяти.
const en = (await import(pathToFileURL(process.env.JS_ROOT + "/i18n/en.js").href)).default;
const fill = (s, v) => String(s).replace(/\{(\w+)\}/g, (_, k) => v[k]);
const esc = (s) => String(s).replaceAll("&", "&amp;").replaceAll("<", "&lt;").replaceAll(">", "&gt;").replaceAll('"', "&quot;").replaceAll("'", "&#39;");
const out = {};
"""

#: The window of the account `bare`, opened with one address. `of` is the board that tells another one there, WHOLE the one the account has.
OLDER_TOLD = ('const T = TOPO(), of = (baseUrl) => TOPO({ cloudAccounts: T.cloudAccounts.map((a) => (a.id === "bare" ? { ...a, baseUrl } : a)) }), WHOLE = "http://10.0.0.9:8000/base/v1";'
              ' st.setTopology(of("http://10.0.0.9:8000")); m.openCloudAccountModal("bare");')

PINS = [
    ("slug_from_display_name", '', 'm.topologyCloudSlug("OpenAI (ChatGPT Plus)")', '"openai-chatgpt-plus"',
     "слаг: строчные, всё лишнее — в дефис, края обрезаны"),
    ("slug_empty_is_acct", '', '[m.topologyCloudSlug(""), m.topologyCloudSlug("!!!")]', '["acct","acct"]',
     "negative: пустое имя и имя из одних знаков — «acct», а не пустой id"),
    ("slug_cut_to_40", '', 'm.topologyCloudSlug("a".repeat(60)).length', '40', "boundary: слаг режется до 40 символов"),
    ("unique_id_counts_up", '', '[m.topologyCloudUniqueId("x", ["x", "x-2"]), m.topologyCloudUniqueId("x", [])]', '["x-3","x"]',
     "занятый id получает суффикс -2, -3…; свободный остаётся как есть"),
    ("preset_by_type", '', '[m.topologyCloudPresetByType("openai")?.name, m.topologyCloudPresetByType("nope")]', '["OpenAI",null]',
     "пресет по типу; неизвестный тип — null, не {}"),
    # 2026-10-17, the owner: the Anthropic block must look good. Its sign was a triangle with a bar: a warning.
    ("provider_icons_are_distinct", '',
     '(() => { const icons = ["openai-subscription", "kimi-code", "glm-coding", "minimax-plan", "qwen-token", "opencode-go", "openai", "anthropic", "deepseek", "openrouter", "ollama", "custom"].map((k) => m.cloudPickerTileIcon(k)); const a = m.cloudPickerTileIcon("anthropic");'
     ' return [new Set(icons).size, icons.every((x) => x.startsWith("<svg") && x.endsWith("</svg>")), a.includes("M12 2L2 19.5h20L12 2z"), (a.match(/M/g) || []).length, m.cloudPickerTileIcon("nope") === m.cloudPickerTileIcon("")]; })()',
     '[12,true,false,4,true]',
     "у двенадцати провайдеров двенадцать разных знаков; знак Anthropic — искра из четырёх лучей (4 штриха), а не треугольник с чертой, который читался предупреждением; negative: неизвестный провайдер — общий знак"),
    # ── account window: opening ──
    ("select_type_fills_form_from_preset", '',
     '(() => { m.selectCloudProviderType("openai-subscription"); const f = st.ui.topologyCloudForm; return [f.isNew, f.name, f.baseUrl, f.authMode, f.oauthConfig.clientId, st.ui.topologyCloudModalOpen, st.ui.topologyCloudPickerOpen]; })()',
     '[true,"ChatGPT subscription 2","https://chatgpt.com/backend-api","oauth","cid",true,false]',
     "выбор типа: форма из пресета; подписка названа как её блок, по счёту («ChatGPT subscription 2» — одна уже есть; до 1.3.494 «OpenAI subscription 2»), две одноимённые делали «у какой кончился лимит» догадкой; пикер закрыт, модал открыт"),
    ("select_key_type_named_by_provider", '',
     '(() => { m.selectCloudProviderType("openai"); return st.ui.topologyCloudForm.name === en.cloudNameOpenai; })()',
     'true', "учётка с ключом названа словами провайдера из языковой таблицы"),
    ("select_unknown_type_defaults", '',
     '(() => { m.selectCloudProviderType("weird"); const f = st.ui.topologyCloudForm; return [f.type, f.name, f.authMode, f.baseUrl]; })()',
     '["weird","weird","apiKey",""]',
     "negative: тип без пресета — apiKey по умолчанию; имя — сам тип, а не пустота"),
    ("open_account_modal_unknown_is_noop", '',
     '(() => { m.openCloudAccountModal("ghost"); return [st.ui.topologyCloudModalOpen, st.ui.topologyCloudForm]; })()',
     '[false,null]', "negative: неизвестный аккаунт модал не открывает"),
    ("open_account_modal_edit", '',
     '(() => { m.openCloudAccountModal("ollama"); const f = st.ui.topologyCloudForm; return [f.isNew, f.accountId, f.type, f.name, f.authMode, f.apiKey]; })()',
     '[false,"ollama","ollama","Ollama cloud","apiKey",""]',
     "редактирование: форма из аккаунта, ключ никогда не подставляется"),
    ("close_provider_modal_resets", '',
     '(() => { m.openCloudAccountModal("ollama"); m.closeCloudProviderModal(); return [st.ui.topologyCloudModalOpen, st.ui.topologyCloudPickerOpen, st.ui.topologyCloudForm, m.topologyCloudBusy]; })()',
     '[false,false,null,false]', "закрытие снимает всё, включая busy"),
    ("picker_opens_in_place_of_the_account_window", '',
     '(() => { m.openCloudAccountModal("ollama"); m.openCloudPicker(); return [st.ui.topologyCloudPickerOpen, st.ui.topologyCloudModalOpen, st.ui.topologyCloudForm]; })()',
     '[true,false,null]', "выбор провайдера открывается вместо окна учётки и её форму не держит"),
    # ── picker and modals: HTML ──
    ("picker_closed_is_empty", '', 'm.renderTopologyCloudPicker()', '""', "negative: закрытый пикер — пустая строка"),
    ("picker_two_groups",
     'st.ui.topologyCloudPickerOpen = true;',
     '(h => { const sub = h.indexOf(en.cloudPickerSubscription), key = h.indexOf(en.cloudPickerApiKey), tileSub = h.indexOf(\'data-pick-type="openai-subscription"\'), tileKey = h.indexOf(\'data-pick-type="openai"\'); return [(h.match(/data-pick-type="/g) || []).length, sub >= 0 && sub < tileSub && tileSub < key && key < tileKey, h.includes(">" + en.cloudNameSubscription + "<"), h.includes(">" + en.cloudDescSubscription + "<"), h.includes("ChatGPT Plus · OAuth")]; })(m.renderTopologyCloudPicker())',
     '[3,true,true,true,false]', "выбор провайдера: подписка отдельной группой над провайдерами с ключом; имена и описания из языковой таблицы; negative: английской строки, вшитой в код, нет"),
    ("window_new_key_account",
     'm.selectCloudProviderType("openai");',
     '(h => [m.cloudAccountWindowState(st.ui.topologyCloudForm, null), h.includes(">" + fill(en.cloudAddTitle, { name: en.cloudNameOpenai }) + "<"), h.includes(\'data-cloud-field="apiKey"\'), h.includes("data-cloud-delete-account"), h.includes(\'data-cloud-field="baseUrl"\'), h.includes("data-cloud-save")])(m.renderTopologyCloudAccountModal())',
     '["newKey",true,true,false,false,true]', "новая учётка с ключом: «Добавить: OpenAI API», поле ключа, Save; negative: ни удаления, ни адреса у большого провайдера"),
    ("window_new_custom_has_address_and_auth",
     'm.selectCloudProviderType("custom");',
     '(h => [h.includes(\'data-cloud-field="baseUrl"\'), h.includes(\'data-cloud-field="authMode"\')])(m.renderTopologyCloudAccountModal())',
     '[true,true]', "свой адрес: поле адреса и выбор «ключ / без ключа»"),
    ("window_connect_subscription",
     'm.selectCloudProviderType("openai-subscription");',
     '(h => [m.cloudAccountWindowState(st.ui.topologyCloudForm, null), h.includes(">" + fill(en.cloudConnectTitle, { name: en.cloudNameSubscription }) + "<"), h.includes(">" + en.cloudSignInChatgpt + "<"), h.includes(\'data-cloud-field="apiKey"\'), h.includes(\'data-cloud-field="baseUrl"\'), h.includes("data-cloud-save"), h.includes("localhost")])(m.renderTopologyCloudAccountModal())',
     '["connect",true,true,false,false,false,false]', "подписка до входа: «Подключить», одна кнопка входа через ChatGPT; negative: ни ключа, ни адреса, ни Save, ни localhost"),
    ("window_key_account_with_key",
     'm.openCloudAccountModal("ollama");',
     '(h => [m.cloudAccountWindowState(st.ui.topologyCloudForm, st.topology.cloudAccounts[1]), h.includes("<strong>Ollama cloud</strong>"), h.includes("⟦done⟧ " + fill(en.cloudKeyShort, { last4: "ab12" })), h.includes("data-cloud-delete-account"), h.includes(\'data-cloud-field="apiKey"\'), h.includes(\'data-cloud-field="baseUrl"\'), h.includes("data-cloud-picker-change")])(m.renderTopologyCloudAccountModal())',
     '["keyAccount",true,true,true,true,true,false]', "учётка с ключом: имя в заголовке, «✓ Ключ ••••ab12», удаление, поле нового ключа, адрес у Ollama; negative: смены типа нет"),
    ("window_key_account_without_key",
     'm.openCloudAccountModal("bare");',
     '(h => [h.includes(\'data-t-state="no-key"\'), h.includes(">" + en.cloudNoKeyYet + "<")])(m.renderTopologyCloudAccountModal())',
     '[true,true]', "учётка без ключа: «Ключа пока нет», предупреждением"),
    ("window_subscription_signed_in",
     'm.openCloudAccountModal("openai-subscription");',
     '(h => [m.cloudAccountWindowState(st.ui.topologyCloudForm, st.topology.cloudAccounts[0]), h.includes("⟦done⟧ " + en.cloudSignedIn), h.includes(">" + en.cloudSignInAgain + "<"), h.includes(\'data-cloud-field="apiKey"\'), h.includes("needs key"), h.includes("data-cloud-delete-account")])(m.renderTopologyCloudAccountModal())',
     '["subscription",true,true,false,false,true]', "подписка со входом: «✓ Вход выполнен», «Войти заново»; negative: ни поля ключа, ни «needs key»"),
    ("window_subscription_signed_out",
     'st.setTopology(TOPO({ cloudAccounts: ACCOUNTS().map((a) => a.id === "openai-subscription" ? { ...a, hasCredential: false } : a) })); m.openCloudAccountModal("openai-subscription");',
     '(h => [h.includes(\'data-t-state="signed-out"\'), h.includes(">" + en.cloudNotSignedIn + "<"), h.includes(">" + en.cloudSignInChatgpt + "<")])(m.renderTopologyCloudAccountModal())',
     '[true,true,true]', "подписка без входа: «Вход не выполнен» и кнопка входа — а не «needs key»"),
    # #769: the keys' file has not read, and nobody knows whether the account holds one.
    ("window_of_keys_nobody_read",
     'st.setTopology(TOPO({ cloudAccounts: ACCOUNTS().map((a) => ({ ...a, hasCredential: false, credentialUnread: true })) }));',
     '(() => { const line = (id) => { m.openCloudAccountModal(id); return (m.renderTopologyCloudAccountModal().match(/data-t="cloud-account-status" data-t-state="[a-z-]+">([^<]*)</) || [])[1]; };'
     ' return [line("openai-subscription"), line("ollama")]; })()',
     '["Keys not read","Keys not read"]', "файл ключей не прочитан: окно подписки и окно учётки с ключом говорят «ключи не прочитаны», а не «вход не выполнен» и не «ключа нет»"),
    ("window_says_its_pools", '',
     '(() => { const line = (id) => { m.openCloudAccountModal(id); const h = m.renderTopologyCloudAccountModal(); return (h.match(/data-t="cloud-account-pools">([^<]*)</) || [])[1] || null; };'
     ' return [line("ollama") === fill(en.cloudInPools, { pools: "Work, Night" }), line("openai-subscription") === fill(en.cloudInPools, { pools: "Work" }), line("bare") === en.cloudInNoPool]; })()',
     '[true,true,true]', "окно учётки называет пулы, где стоят её шаги, — каждый раз один (два шага в одном пуле — одно имя); negative: шагов нет — «пока ни в одном пуле»"),
    ("account_modal_closed_is_empty", '', 'm.renderTopologyCloudAccountModal()', '""', "negative: закрытый модал аккаунта — пустая строка"),
    # ── the providers on the main board (the owner, 2026-10-12) ──
    ("picker_marks_what_is_on_board",
     'st.setTopology(TOPO({ boardProviders: [{ kind: "openai-subscription", accounts: ["openai-subscription"] }] })); st.ui.topologyCloudPickerOpen = true;',
     '''(() => { const tile = (h, type) => { const at = h.indexOf(`data-pick-type="${type}"`); return h.slice(h.lastIndexOf("<button", at), h.indexOf("</button>", at)); };
       const board = m.renderTopologyCloudPicker(); const sub = tile(board, "openai-subscription"), key = tile(board, "openai");
       return [sub.includes("on-board") && sub.includes(" disabled") && sub.includes(">" + esc(en.cloudPickerOnBoard) + "<"), key.includes("disabled"),
         key.includes(">" + esc(en.cloudDescOpenai) + "<"), board.includes(">" + esc(en.cloudPickerTitle) + "<")]; })()''',
     '[true,false,true,true]',
     "провайдер, который уже на доске, — бледная плитка, её не нажать: «уже на доске»; остальные говорят, что дают; заголовок — «добавить провайдера»"),
    ("pick_puts_a_provider_on_the_board",
     '',
     '''await (async () => { st.ui.topologyCloudPickerOpen = true;
       globalThis.__fetchReply["/api/board-providers/add"] = { ok: true, providers: [], topology: TOPO({ boardProviders: [{ kind: "openai", accounts: [] }] }) };
       await m.addBoardProvider("openai");
       const mine = () => calls().filter((c) => c.path.startsWith("/api/board-providers"));
       return [mine(), st.ui.topologyCloudPickerOpen, st.ui.topologyCloudModalOpen, (st.topology.boardProviders || []).map((p) => p.kind)]; })()''',
     '[[{"path":"/api/board-providers/add","method":"POST","body":{"kind":"openai"}}],false,false,["openai"]]',
     "плитка ставит провайдера на доску — пустым блоком; окно выбора закрыто, доска нарисована по ответу"),
    ("remove_provider_and_its_refusal",
     '',
     '''await (async () => { globalThis.__fetchReply["/api/board-providers/remove"] = { ok: true, providers: [], topology: TOPO({ boardProviders: [] }) };
       const ok = await m.removeBoardProvider("anthropic"); const sent = calls().filter((c) => c.path.startsWith("/api/board-providers"));
       globalThis.__fetchReply["/api/board-providers/remove"] = { __status: 409, error: "openai-subscription: 1 account(s) stand under it — delete them first" };
       const refused = await m.removeBoardProvider("openai-subscription"); await settle();
       return [ok, sent, refused, toastText().includes("delete them first")]; })()''',
     '[true,[{"path":"/api/board-providers/remove","method":"POST","body":{"kind":"anthropic"}}],false,true]',
     "✕ пустого провайдера — один запрос; negative: провайдер с аккаунтами — отказ контроллера сказан тостом, и ничего не меняется"),
    ("connect_account_from_a_block",
     '',
     '''await (async () => { globalThis.__fetchReply["/api/cloud-accounts/save"] = { ok: true, topology: TOPO() };
       globalThis.__fetchReply["/api/cloud-accounts/oauth/device-start"] = { ok: true, userCode: "AB-CD", state: "s1", verifyUrl: "https://auth.openai.com/codex/device", expiresAt: 9999999999 };
       await m.connectAccount("openai-subscription"); await settle();
       const sub = [m.cloudAccountWindowState(st.ui.topologyCloudForm, null), calls().map((c) => c.path).slice(0, 2), st.ui.topologyCloudForm.name === en.cloudNameSubscription + " 2"];
       m.closeCloudProviderModal(); globalThis.__fetchCalls.length = 0;
       await m.connectAccount("openai"); const key = [m.cloudAccountWindowState(st.ui.topologyCloudForm, null), calls().length];
       return [sub, key]; })()''',
     '[["waiting",["/api/cloud-accounts/save","/api/cloud-accounts/oauth/device-start"],true],["newKey",0]]',
     "«＋ подписка» в блоке сразу ведёт к коду входа: учётка сохранена, код запрошен, окно ждёт код; имя — как у блока и плитки, "
     "«ChatGPT subscription 2» рядом с первой (до 1.3.494 — «OpenAI subscription 2»); "
     "«＋ ключ» открывает окно нового ключа; negative: для ключа ничего не сохранено и не запрошено до Save"),
    # #769: the block's press is not awaited, and a refusal went to nobody: the window stood open and said nothing.
    ("a_refused_connect_is_said", 'globalThis.__fetchReply["/api/cloud-accounts/save"] = { __status: 409, error: "the settings are not read" };',
     '''await (async () => { await m.connectAccount("openai-subscription"); await settle();
       return [toastText(), calls().map((c) => c.path), m.cloudAccountWindowState(st.ui.topologyCloudForm, null) === "waiting"]; })()''',
     '["the settings are not read",["/api/cloud-accounts/save"],false]',
     "«＋ подписка» отказано — видны слова отказа, код не запрошен, и окно его не ждёт"),
    ("window_says_plan_and_provider_word",
     '',
     '''(() => { us.subscriptionUsageCache.set("openai-subscription", { data: { ok: true, limits: [], planType: "plus" }, fetchedAt: 1, loading: false });
       m.openCloudAccountModal("openai-subscription"); const sub = m.renderTopologyCloudAccountModal(); m.closeCloudProviderModal();
       us.subscriptionUsageCache.set("openai-subscription", { data: null, fetchedAt: Date.now(), loading: false, error: "x" });
       m.openCloudAccountModal("openai-subscription"); const unknown = m.renderTopologyCloudAccountModal(); m.closeCloudProviderModal();
       st.setTopology(TOPO({ cloudAccounts: [...ACCOUNTS(), { id: "or", type: "openrouter", name: "Router", baseUrl: "https://openrouter.ai/api/v1", authMode: "apiKey", hasCredential: true, keyLast4: "zz99", usedIn: [] }] }));
       m.openCloudAccountModal("or"); const key = m.renderTopologyCloudAccountModal(); m.closeCloudProviderModal();
       m.openCloudAccountModal("ollama"); const other = m.renderTopologyCloudAccountModal();
       return [sub.includes('data-t="cloud-account-plan">Plus</span>'), unknown.includes("cloud-account-plan"), key.includes('data-t="cloud-provider-word"'), other.includes("cloud-provider-word")]; })()''',
     '[true,false,true,false]',
     "окно подписки называет план, который назвало последнее чтение лимитов (Plus); окно ключа OpenRouter — слово провайдера "
     "(до 2026-10-12 оно было под ⋯ Маршрутизации); negative: план не прочитан — слова нет, а не догадка; у Ollama слова провайдера нет"),
    ("window_says_what_its_provider_says",
     'const at = (id, type, baseUrl, more = {}) => ({ id, type, name: id, baseUrl, authMode: "apiKey", hasCredential: true, usedIn: [], ...more });'
     ' st.setTopology(TOPO({ cloudAccounts: [...ACCOUNTS(), at("or", "openrouter", "https://openrouter.ai/api/v1"), at("api", "openai", "https://api.openai.com/v1"), at("ds", "deepseek", "https://api.deepseek.com"),'
     ' at("hand", "custom", "https://api.deepseek.com/"), at("dry", "deepseek", "https://api.deepseek.com", { hasCredential: false })] }));',
     """await (async () => { const said = [];
       for (const id of ["or", "api", "ds", "hand", "dry", "ollama"]) {
         globalThis.__fetchCalls.length = 0; m.openCloudAccountModal(id); const h = m.renderTopologyCloudAccountModal(); m.closeCloudProviderModal();
         said.push([id, calls().map((c) => c.path).filter((path) => path.includes("?id=")).map((path) => path.split("/").pop()), (h.match(/data-[a-z-]+-refresh/g) || []).join()]);
       } await settle(); return said; })()""",
     '[["or",["openrouter-limits?id=or"],"data-or-limits-refresh"],["api",["api-costs?id=api"],"data-api-costs-refresh"],["ds",["deepseek-balance?id=ds"],"data-ds-balance-refresh"],'
     '["hand",["deepseek-balance?id=hand"],"data-ds-balance-refresh"],["dry",[],""],["ollama",[],""]]',
     "окно учётки с ключом: OpenRouter — лимиты ключа, OpenAI API — расход, DeepSeek — баланс, и учётка «свой адрес» на адресе DeepSeek тоже; "
     "negative: без ключа и у остальных (Ollama) ничего не спрашивается и не рисуется"),
    # #772: the window is drawn with the page, and nothing drew the page when a reading landed: it said «loading limits…» until something else moved.
    ("a_reading_that_lands_is_shown_in_the_open_window",
     'globalThis.__drawn = 0; globalThis.__held = 0; globalThis.__inHand = false; Object.assign(globalThis.__stubReturns, { "topology-render.renderTopology": () => { globalThis.__drawn += 1; },'
     ' "topology-render.markTopologyRenderPending": () => { globalThis.__held += 1; }, "topology-render.topologyInteractionActive": () => globalThis.__inHand });'
     ' st.setTopology(TOPO({ cloudAccounts: [...ACCOUNTS(), { id: "or", type: "openrouter", name: "Router", baseUrl: "https://openrouter.ai/api/v1", authMode: "apiKey", hasCredential: true, usedIn: [] }] }));'
     ' globalThis.__fetchReply["/api/cloud-accounts/openrouter-limits?id=or"] = { ok: true, usage: 1, limit: 10, limitRemaining: 9 };',
     """await (async () => { const count = () => { const was = [globalThis.__drawn, globalThis.__held]; globalThis.__drawn = 0; globalThis.__held = 0; return was; };
       m.openCloudAccountModal("or"); count(); const first = m.renderTopologyCloudAccountModal(); await settle(); const landed = count(), then = m.renderTopologyCloudAccountModal();
       globalThis.__inHand = true; us.refreshUsageReading("openrouter", "or"); await settle(); const held = count(); globalThis.__inHand = false;
       m.closeCloudProviderModal(); count(); us.refreshUsageReading("openrouter", "or"); await settle();
       return [first.includes(en.usLoadingLimits), landed, then.includes(en.usLoadingLimits), then.includes("data-or-limits-refresh"), held, count()]; })()""",
     '[true,[1,0],false,true,[0,2],[0,0]]',
     "окно учётки открыто, и ответ провайдера пришёл — страница рисуется, и окно показывает его; поле в руках — рисование ждёт; negative: окно закрыто — рисовать нечего"),
    ("retry_of_a_tripped_endpoint",
     'globalThis.__fetchReply["/api/cloud-api-health/retry"] = { ok: true, topology: { of: "retry" } };',
     """await (async () => { await m.retryCloudApi("or:chat"); const taken = [calls(), st.topology.of, toastText()];
       globalThis.__fetchReply["/api/cloud-api-health/retry"] = { __status: 409, error: "not now" }; await m.retryCloudApi("or:chat"); return [taken, st.topology.of, toastText()]; })()""",
     '[[[{"path":"/api/cloud-api-health/retry","method":"POST","body":{"key":"or:chat"}}],"retry",""],"retry","not now"]',
     "«Повторить» просит Караван снова звать адрес, и доска рисуется по ответу; negative: отказ сказан, доска прежняя"),
    ("deepseek_new_key_forgets_the_balance",
     'const T = TOPO(); st.setTopology({ ...T, cloudProviderPresets: [...(T.cloudProviderPresets || []), { type: "deepseek", name: "DeepSeek", baseUrl: "https://api.deepseek.com", model: "deepseek-flash", authModes: ["apiKey"] }] });'
     ' m.openCloudPicker(); m.selectCloudProviderType("deepseek"); st.ui.topologyCloudForm.name = "DS"; st.ui.topologyCloudForm.apiKey = "sk-x"; globalThis.__fetchReply["/api/cloud-accounts/key"] = { ok: true };',
     'await (async () => { us.deepseekBalanceCache.set("ds", { data: { ok: false, authError: true }, fetchedAt: 123 }); await m.saveCloudAccount(); const c = calls(); return [c[0].body.account.type, c[0].body.account.baseUrl, c[0].body.account.authMode, us.deepseekBalanceCache.has("ds")]; })()',
     '["deepseek","https://api.deepseek.com","apiKey",false]',
     "учётка DeepSeek: адрес из пресета, вход по ключу; новый ключ забывает прочитанный баланс: «ключ отвергнут» старого ключа не остаётся на экране"),
    ("plans_stand_in_a_group_of_their_own",
     '',
     '(() => { st.setTopology(TOPO({ cloudProviderPresets: ["openai-subscription", "kimi-code", "glm-coding", "minimax-plan", "qwen-token", "opencode-go", "openai", "deepseek"].map((type) => ({ type, name: type })), boardProviders: [] }));'
     ' st.ui.topologyCloudPickerOpen = true; const h = m.renderTopologyCloudPicker(); st.ui.topologyCloudPickerOpen = false;'
     ' const parts = h.split(`class="cloud-picker-group"`).slice(1).map((p) => [p.slice(1, p.indexOf("</p>")), [...p.matchAll(/data-pick-type="([^"]+)"/g)].map((x) => x[1])]);'
     ' return [parts, [en.cloudPickerSubscription, en.cloudPickerPlan, en.cloudPickerApiKey]]; })()',
     '[[["Subscription — sign in, no API key",["openai-subscription"]],["Subscription with a key — a flat monthly price",["kimi-code","glm-coding","minimax-plan","qwen-token","opencode-go"]],["API key — pay per use",["openai","deepseek"]]],'
     '["Subscription — sign in, no API key","Subscription with a key — a flat monthly price","API key — pay per use"]]',
     "окно выбора: вход в аккаунт, подписки с ключом, оплата за токены — три группы; negative: подписка с ключом не под заголовком «войти, без ключа»"),
    ("a_plans_terms_come_before_its_key",
     'const T = TOPO(); st.setTopology({ ...T, cloudProviderPresets: [{ type: "glm-coding", name: "GLM", baseUrl: "https://api.z.ai/api/coding/paas/v4", authModes: ["apiKey"] }, { type: "qwen-token", name: "Qwen", baseUrl: "https://token-plan.example/v1", authModes: ["apiKey"] }, { type: "openai", name: "OpenAI", baseUrl: "https://api.openai.com/v1", authModes: ["apiKey"] }] });',
     '(() => { const window = (type) => { m.openCloudPicker(); m.selectCloudProviderType(type); const h = m.renderTopologyCloudAccountModal(); m.closeCloudProviderModal(); return h; };'
     ' const glm = window("glm-coding"), qwen = window("qwen-token"), key = window("openai"); const note = \'data-t="cloud-provider-note"\';'
     ' return [glm.includes(note) && glm.includes(esc(en.cloudNoteGlm)), glm.indexOf(note) < glm.indexOf(\'data-cloud-field="apiKey"\'), glm.includes(\'href="https://z.ai/manage-apikey/subscription">\'), glm.includes(\'data-cloud-field="baseUrl"\'),'
     ' qwen.includes(note), qwen.includes(\'data-cloud-field="baseUrl"\'), key.includes(note)]; })()',
     '[true,true,true,true,true,true,false]',
     "условия плана сказаны до ключа; адрес QwenCloud или прежнего Token Plan можно сохранить и поправить; negative: обычный ключ условий плана не несёт"),
    ("a_plan_has_no_dollar_credit",
     'st.setTopology(TOPO({ cloudAccounts: [...ACCOUNTS(), { id: "kimi", type: "kimi-code", name: "Kimi", baseUrl: "https://api.kimi.ai/coding/v1", authMode: "apiKey", hasCredential: true, credentialKind: "apiKey", keyLast4: "ab12", plan: true, usedIn: [] },'
     ' { id: "pay", type: "deepseek", name: "Pay", baseUrl: "https://api.deepseek.com", authMode: "apiKey", hasCredential: true, credentialKind: "apiKey", keyLast4: "cd34", plan: false, usedIn: [] }] }));',
     '(() => { const window = (id) => { m.openCloudAccountModal(id); const h = m.renderTopologyCloudAccountModal(); m.closeCloudProviderModal(); return h; }; const plan = window("kimi"), pay = window("pay");'
     ' return [plan.includes(\'data-cloud-field="creditUsd"\'), pay.includes(\'data-cloud-field="creditUsd"\'), plan.includes(\'data-t="cloud-provider-note"\'), pay.includes(\'data-t="cloud-provider-note"\')]; })()',
     '[false,true,true,false]',
     "у плана цена фиксированная: долларового кредита не спрашиваем, а условия остаются и после ключа; negative: у учётки с оплатой за токены кредит есть, условий плана нет"),
    ("deepseek_in_the_picker",
     '',
     '(() => { const words = [m.CLOUD_PICKER_META.deepseek.group, m.cloudProviderName("deepseek")]; st.setTopology(TOPO({ cloudProviderPresets: [{ type: "openai-subscription", name: "Sub" }, { type: "deepseek", name: "DeepSeek" }], boardProviders: [] }));'
     ' st.ui.topologyCloudPickerOpen = true; const h = m.renderTopologyCloudPicker(); st.ui.topologyCloudPickerOpen = false; const at = h.indexOf("DeepSeek");'
     ' return [words, at > 0, h.includes(en.cloudDescDeepseek)]; })()',
     '[["key","DeepSeek"],true,true]',
     "DeepSeek — плитка окна выбора, с именем и строкой о том, что это; negative: среди провайдеров по ключу: подписки у него нет"),
    ("codex_version_under_the_gear",
     'st.setTopology(TOPO({ cloudApiHealth: { codexClientVersion: { value: "0.160.0", source: "floor" } } }));',
     '(() => { const line = (h) => (h.match(/cloud-api-version"[^>]*>([^<]*)</) || [])[1] || null;'
     ' m.openCloudAccountModal("openai-subscription"); const sub = line(m.renderTopologyCloudAccountModal()); m.closeCloudProviderModal();'
     ' m.openCloudAccountModal("ollama"); const other = line(m.renderTopologyCloudAccountModal()); m.closeCloudProviderModal();'
     ' st.setTopology(TOPO()); m.openCloudAccountModal("openai-subscription"); const none = line(m.renderTopologyCloudAccountModal()); m.closeCloudProviderModal();'
     ' st.setTopology(TOPO({ cloudApiHealth: { codexClientVersion: { value: "0.161.0" } } })); m.openCloudAccountModal("openai-subscription");'
     ' const noSource = line(m.renderTopologyCloudAccountModal()); m.closeCloudProviderModal();'
     ' return [sub, other, none, noSource, m.isSubscriptionAccount({ baseUrl: "https://chatgpt.com/backend-api" }),'
     ' m.isSubscriptionAccount({ accountType: "openai-subscription" }), m.isSubscriptionAccount({ accountType: "openai", baseUrl: "https://api.openai.com/v1" }),'
     ' m.isSubscriptionAccount(null)]; })()',
     '["codex client_version: 0.160.0 · floor",null,null,"codex client_version: 0.161.0",true,true,false,false]',
     "версия Codex — под ⚙, в окне аккаунта подписки (решение оператора, вариант A); "
     "negative: у другого провайдера её нет; версия неизвестна — строки нет (а не «undefined»); без источника — без « · »"),
    # ── saveCloudAccount ──
    ("save_account_rejects_bad_url",
     'm.selectCloudProviderType("custom"); st.ui.topologyCloudForm.name = "Local"; st.ui.topologyCloudForm.baseUrl = "10.0.0.9:8000";',
     'await (async () => { await m.saveCloudAccount(); return [calls().length, toastText(), m.topologyCloudBusy, st.ui.topologyCloudModalOpen]; })()',
     '[0,"base URL must be http(s)",false,true]', "negative: URL без схемы — ни одного запроса, модал остаётся открытым"),
    ("save_account_new_chain",
     'm.selectCloudProviderType("openai"); st.ui.topologyCloudForm.name = "OpenAI (ChatGPT Plus)"; st.ui.topologyCloudForm.apiKey = " sk-x ";'
     ' globalThis.__fetchReply["/api/cloud-accounts/key"] = { ok: true };',
     'await (async () => { await m.saveCloudAccount(); const c = calls(); return [c.map((x) => x.path), c[0].body.account.id, c[0].body.account.baseUrl, c[0].body.account.authMode, c[1].body.apiKey, toastText() === en.cloudAccountSaved, st.ui.topologyCloudModalOpen]; })()',
     '[["/api/cloud-accounts/save","/api/cloud-accounts/key"],"openai-chatgpt-plus","https://api.openai.com/v1","apiKey","sk-x",true,false]',
     "новая учётка: save → key (обрезан); id — слаг имени; baseUrl из пресета, когда поле пустое; окно закрыто; negative: моделей сама не создаёт — модель выбирает шаг"),
    ("save_account_key_rejected_stops_chain",
     'm.selectCloudProviderType("openai"); st.ui.topologyCloudForm.name = "Fresh"; st.ui.topologyCloudForm.apiKey = "bad";'
     ' globalThis.__fetchReply["/api/cloud-accounts/key"] = { ok: false, test: { error: "401" } };'
     ' globalThis.__fetchReply["/api/cloud-accounts/save"] = { ok: true, topology: TOPO({ cloudAccounts: [...ACCOUNTS(), { id: "fresh", type: "openai", name: "Fresh", baseUrl: "https://api.openai.com/v1", authMode: "apiKey", usedIn: [] }] }) };',
     'await (async () => { await m.saveCloudAccount(); const first = [calls().map((x) => x.path), toastText(), m.topologyCloudBusy, st.ui.topologyCloudModalOpen, st.ui.topologyCloudForm.isNew, st.ui.topologyCloudForm.accountId];'
     ' globalThis.__fetchCalls.length = 0; await m.saveCloudAccount(); return [...first, calls().map((x) => x.path)]; })()',
     '[["/api/cloud-accounts/save","/api/cloud-accounts/key"],"key rejected: 401",false,true,false,"fresh",["/api/cloud-accounts/key"]]',
     "отказ ключа: окно открыто, busy снят, причина сказана; учётка уже сохранена — окно правит её, и второй Save шлёт только ключ (раньше делал вторую учётку)"),
    ("save_account_edit_without_key_sends_nothing",
     'm.openCloudAccountModal("ollama");',
     'await (async () => { await m.saveCloudAccount(); return [calls().length, toastText() === en.cloudAccountSaved, st.ui.topologyCloudModalOpen]; })()',
     '[0,true,false]', "правка без нового ключа: на провод ничего, модал закрыт"),
    ("save_account_edit_rename_saves",
     'm.openCloudAccountModal("ollama"); st.ui.topologyCloudForm.name = "Ollama (home)"; globalThis.__fetchReply["/api/cloud-accounts/save"] = { ok: true };',
     'await (async () => { await m.saveCloudAccount(); const c = calls(); return [c.map((x) => x.path), c[0].body.account, toastText() === en.cloudAccountSaved, st.ui.topologyCloudModalOpen]; })()',
     '[["/api/cloud-accounts/save"],{"id":"ollama","type":"ollama","name":"Ollama (home)","authMode":"apiKey"},true,false]',
     "defect-history: правка имени уходит на сервер — раньше правка существующего аккаунта не отправляла ничего и всё равно говорила «saved»; "
     "адрес, которого человек не менял, не уходит: контроллер оставляет свой"),
    ("save_account_edit_keeps_an_address_told_in_part",
     'const T = TOPO(), of = (baseUrl) => TOPO({ cloudAccounts: T.cloudAccounts.map((a) => (a.id === "bare" ? { ...a, baseUrl } : a)) });'
     ' st.ui.accountRole = "viewer"; st.setTopology(of("http://10.0.0.9:8000")); m.openCloudAccountModal("bare"); st.ui.accountRole = "admin"; st.ui.topologyCloudForm.name = "Home"; st.setTopology(of("http://user:example@10.0.0.9:8000/v1"));'
     ' globalThis.__fetchReply["/api/cloud-accounts/save"] = { ok: true }; globalThis.__fetchReply["/api/topology"] = of("http://user:example@10.0.0.9:8000/v1");',
     'await (async () => { await m.saveCloudAccount(); const said = [calls().map((x) => x.body.account)]; globalThis.__fetchCalls.length = 0;'
     ' m.openCloudAccountModal("bare"); st.ui.topologyCloudForm.baseUrl = "http://10.0.0.9:9000/v1"; await m.saveCloudAccount(); return [...said, calls().map((x) => [x.path, x.body?.account])]; })()',
     '[[{"id":"bare","type":"custom","name":"Home","authMode":"apiKey"}],[["/api/topology",null],["/api/cloud-accounts/save",{"id":"bare","type":"custom","name":"Bare","baseUrl":"http://10.0.0.9:9000/v1","authMode":"apiKey"}]]]',
     "окно открыто, пока вкладка читала как зритель, и адрес показан без конца: правка имени адрес не трогает; negative: набранный адрес уходит"),
    ("account_window_shows_the_address_the_caravan_tells_now",
     OLDER_TOLD + ' const field = () => m.renderTopologyCloudAccountModal().match(/data-cloud-field="baseUrl"[^>]*value="([^"]*)"/)?.[1] ?? m.renderTopologyCloudAccountModal().match(/value="([^"]*)"[^>]*data-cloud-field="baseUrl"/)?.[1];',
     '(() => { const before = field(); st.setTopology(of(WHOLE)); const now = field(); st.ui.topologyCloudForm.baseUrl = WHOLE + "/typed"; st.setTopology(of("http://10.0.0.9:7000")); return [before, now, field()]; })()',
     '["http://10.0.0.9:8000","http://10.0.0.9:8000/base/v1","http://10.0.0.9:8000/base/v1/typed"]',
     "окно стоит открытым, а Караван называет другой адрес: поле показывает его; negative: набранное человеком новый доклад не стирает"),
    ("account_window_saves_no_address_typed_over_another_one",
     OLDER_TOLD + ' globalThis.__fetchReply["/api/cloud-accounts/save"] = { ok: true }; globalThis.__fetchReply["/api/topology"] = of(WHOLE);',
     'await (async () => { const f = st.ui.topologyCloudForm; f.baseUrl = f.baseUrl + "/v2"; await m.saveCloudAccount(); const first = [calls().map((x) => x.path), f.baseUrl, toastText() === en.staleCopyNotSaved, m.topologyCloudBusy, st.ui.topologyCloudModalOpen];'
     ' globalThis.__fetchCalls.length = 0; f.baseUrl = WHOLE.replace("v1", "v2"); await m.saveCloudAccount(); return [...first, calls().map((x) => [x.path, x.body?.account.baseUrl ?? null]), st.ui.topologyCloudModalOpen]; })()',
     '[["/api/topology"],"http://10.0.0.9:8000/base/v1",true,false,true,[["/api/topology",null],["/api/cloud-accounts/save","http://10.0.0.9:8000/base/v2"]],false]',
     "адрес набран поверх того, которого у счёта уже нет: окно показывает нынешний, говорит об этом и ничего не сохраняет; набранный поверх нынешнего уходит"),
    ("account_window_saves_no_address_it_could_not_compare",
     OLDER_TOLD + ' globalThis.__fetchReply["/api/topology"] = { __status: 503, error: "not now" };',
     'await (async () => { const f = st.ui.topologyCloudForm; f.baseUrl = "http://10.0.0.9:8000/v2"; await m.saveCloudAccount(); return [calls().map((x) => x.path), f.baseUrl, toastText(), m.topologyCloudBusy, st.ui.topologyCloudModalOpen]; })()',
     '[["/api/topology"],"http://10.0.0.9:8000/v2","not now",false,true]',
     "нынешний адрес не прочитался: ничего не сохранено, набранное осталось, причина сказана"),
    ("save_account_edit_rename_and_key",
     'm.openCloudAccountModal("ollama"); st.ui.topologyCloudForm.name = "Ollama (home)"; st.ui.topologyCloudForm.apiKey = "k3";'
     ' globalThis.__fetchReply["/api/cloud-accounts/save"] = { ok: true }; globalThis.__fetchReply["/api/cloud-accounts/key"] = { ok: true };',
     'await (async () => { await m.saveCloudAccount(); return calls().map((x) => x.path); })()',
     '["/api/cloud-accounts/save","/api/cloud-accounts/key"]', "имя и ключ вместе: сначала учётка, потом ключ"),
    ("save_account_edit_bad_url",
     'm.openCloudAccountModal("bare"); st.ui.topologyCloudForm.baseUrl = "10.0.0.9:9000";',
     'await (async () => { await m.saveCloudAccount(); return [calls().length, toastText(), m.topologyCloudBusy, st.ui.topologyCloudModalOpen]; })()',
     '[0,"base URL must be http(s)",false,true]', "negative: правка адреса без схемы — ни запроса, модал открыт"),
    ("save_account_edit_with_key_only_key",
     'm.openCloudAccountModal("ollama"); st.ui.topologyCloudForm.apiKey = "k2"; globalThis.__fetchReply["/api/cloud-accounts/key"] = { ok: true };',
     'await (async () => { await m.saveCloudAccount(); const c = calls(); return [c.map((x) => x.path), c[0].body]; })()',
     '[["/api/cloud-accounts/key"],{"id":"ollama","apiKey":"k2"}]', "правка с ключом: только /key, без save и автосоздания"),
    # ── the credit left of a key (credit-left.js; the owner, 2026-10-17: "why can't I see how much money is left on this API?") ──
    ("credit_window_carries_the_figure",
     'st.setTopology(TOPO({ cloudAccounts: CREDITED() }));',
     '(() => { m.openCloudAccountModal("ollama"); const typed = st.ui.topologyCloudForm.creditUsd; m.openCloudAccountModal("bare"); const none = st.ui.topologyCloudForm.creditUsd;'
     ' m.openCloudAccountModal("zero"); const zero = st.ui.topologyCloudForm.creditUsd; return [typed, none, zero]; })()',
     '["200","","0"]',
     "окно ключа открывается с суммой, как её вписали (строкой); у ключа без суммы — пустое поле, а не «0»; «0» — израсходованный кредит, он остаётся «0»"),
    ("credit_field_stands_in_a_keys_window_only",
     'st.setTopology(TOPO({ cloudAccounts: CREDITED() }));',
     '(() => { const win = (open) => { open(); const h = m.renderTopologyCloudAccountModal(); m.closeCloudProviderModal(); return h; };'
     ' const key = win(() => m.openCloudAccountModal("ollama")); const noKey = win(() => m.openCloudAccountModal("bare"));'
     ' const sub = win(() => m.openCloudAccountModal("openai-subscription")); const fresh = win(() => m.selectCloudProviderType("openai"));'
     ' const has = (h) => h.includes(\'data-cloud-field="creditUsd"\');'
     ' return [has(key), key.includes(\'value="200"\') && key.includes(\'inputmode="decimal"\') && key.includes(">" + en.creditField) && key.includes(esc(en.creditHint)), has(noKey), has(sub), has(fresh)]; })()',
     '[true,true,false,false,false]',
     "поле «кредит» — в окне аккаунта с ключом: с суммой, с десятичной клавиатурой, с подписью и словами, что провайдер остатка не отдаёт; "
     "negative: нет у ключа, которого ещё нет, у подписки (у неё лимиты) и у новой учётки (сумму вписывают, когда ключ уже есть)"),
    ("credit_meter_in_window_unread_then_known",
     'st.setTopology(TOPO({ cloudAccounts: CREDITED() })); globalThis.__fetchReply["/api/cloud-accounts/proxy-spend"] = { ok: true, spend: {} };',
     'await (async () => { await us.refreshProxySpend(); m.openCloudAccountModal("ollama"); const unread = m.renderTopologyCloudAccountModal();'
     ' globalThis.__fetchReply["/api/cloud-accounts/proxy-spend"] = { ok: true, spend: { ollama: { total: 99, requests: 9, sinceCredit: { asOf: 1800000000, total: 16.6, requests: 4, unpriced: 2, partial: false } } } };'
     ' await us.refreshProxySpend(); const known = m.renderTopologyCloudAccountModal();'
     ' globalThis.__fetchReply["/api/cloud-accounts/proxy-spend"] = { ok: true, spend: { ollama: { total: 99, requests: 9, sinceCredit: { asOf: 1799999999, total: 0, requests: 0, unpriced: 0, partial: false } } } };'
     ' await us.refreshProxySpend(); const stale = m.renderTopologyCloudAccountModal();'
     ' return [unread.includes(\'data-t-state="unread"\'), unread.includes("sub-meter"), known.includes(\'data-t-state="known"\'), known.includes(esc(fill(en.creditLeft, { left: "$183" }))),'
     ' known.includes(esc(fill(en.creditUnpriced, { n: "2" }))), stale.includes(\'data-t-state="unread"\')]; })()',
     '[true,false,true,true,true,true]',
     "в окне тот же счётчик, что на доске: пока расход не прочитан — «не прочитан», без полосы; прочитан — «≈ $183 left» и предупреждение о запросах без цены; "
     "negative: чтение, посчитанное с другой суммы (до того, как эту вписали), не считается — снова «не прочитан»"),
    ("credit_save_posts_the_typed_figure_and_reads_the_meter_again",
     'st.setTopology(TOPO({ cloudAccounts: ACCOUNTS() })); m.openCloudAccountModal("ollama"); st.ui.topologyCloudForm.creditUsd = " 200,5 ";'
     ' globalThis.__fetchReply["/api/cloud-accounts/save"] = { ok: true };',
     'await (async () => { await m.saveCloudAccount(); await settle(); const c = calls(); return [c.map((x) => x.path), c[0].body.account, toastText() === en.cloudAccountSaved, st.ui.topologyCloudModalOpen]; })()',
     '[["/api/cloud-accounts/save","/api/cloud-accounts/proxy-spend"],{"id":"ollama","type":"ollama","name":"Ollama cloud","authMode":"apiKey","creditUsd":"200,5"},true,false]',
     "сумма, вписанная в окно, уходит на сервер как набрана (обрезанной; запятую читает сервер) — одной правкой, без других полей; "
     "и расход читается заново сразу: чтение до этой суммы её не считает"),
    ("credit_save_unchanged_sends_nothing",
     'st.setTopology(TOPO({ cloudAccounts: CREDITED() })); m.openCloudAccountModal("ollama");',
     'await (async () => { await m.saveCloudAccount(); await settle(); return [calls().length, toastText() === en.cloudAccountSaved]; })()',
     '[0,true]', "negative: сумма та же, что сохранена, и ничего больше не менялось — на провод ничего (сервер хранит момент суммы, и лишний запрос его бы не сдвинул, но и не нужен)"),
    ("credit_save_blank_takes_it_away",
     'st.setTopology(TOPO({ cloudAccounts: CREDITED() })); m.openCloudAccountModal("ollama"); st.ui.topologyCloudForm.creditUsd = "  ";'
     ' globalThis.__fetchReply["/api/cloud-accounts/save"] = { ok: true };',
     'await (async () => { await m.saveCloudAccount(); await settle(); const c = calls(); return [c.map((x) => x.path), c[0].body.account.creditUsd]; })()',
     '[["/api/cloud-accounts/save","/api/cloud-accounts/proxy-spend"],""]', "пустое поле вместо сохранённой суммы — на сервер уходит пустая строка: кредит снимается"),
    ("credit_save_rename_sends_no_credit",
     'st.setTopology(TOPO({ cloudAccounts: CREDITED() })); m.openCloudAccountModal("ollama"); st.ui.topologyCloudForm.name = "Ollama (home)";'
     ' globalThis.__fetchReply["/api/cloud-accounts/save"] = { ok: true };',
     'await (async () => { await m.saveCloudAccount(); await settle(); const c = calls(); return [c.map((x) => x.path), Object.keys(c[0].body.account)]; })()',
     '[["/api/cloud-accounts/save"],["id","type","name","authMode"]]',
     "negative: правка имени при той же сумме не шлёт суммы (иначе сервер сдвинул бы её момент) и не перечитывает расход"),
    ("credit_save_subscription_has_no_credit_to_send",
     'm.openCloudAccountModal("openai-subscription"); st.ui.topologyCloudForm.name = "Plus";'
     ' globalThis.__fetchReply["/api/cloud-accounts/save"] = { ok: true };',
     'await (async () => { await m.saveCloudAccount(); const c = calls(); return [c.map((x) => x.path), Object.keys(c[0].body.account)]; })()',
     '[["/api/cloud-accounts/save"],["id","type","name","authMode"]]',
     "negative: у подписки суммы нет — её правка имени не шлёт поля «кредит» (сервер отказал бы: у подписки лимиты)"),
    ("credit_save_refused_keeps_the_window",
     'st.setTopology(TOPO({ cloudAccounts: ACCOUNTS() })); m.openCloudAccountModal("ollama"); st.ui.topologyCloudForm.creditUsd = "lots";'
     ' globalThis.__fetchReply["/api/cloud-accounts/save"] = { ok: false, error: "credit must be a number of dollars", __status: 400 };',
     'await (async () => { await m.saveCloudAccount(); await settle(); return [calls().map((x) => x.path), toastText(), m.topologyCloudBusy, st.ui.topologyCloudModalOpen, st.ui.topologyCloudForm.creditUsd]; })()',
     '[["/api/cloud-accounts/save"],"credit must be a number of dollars",false,true,"lots"]',
     "negative: сервер не принял сумму — причина сказана тостом, окно открыто с тем, что вписано, расход не перечитывается, busy снят"),
    ("save_account_no_form_is_noop", '', 'await (async () => { await m.saveCloudAccount(); return calls().length; })()', '0', "negative: без формы — ничего"),
    ("delete_account_posts_and_closes",
     'm.openCloudAccountModal("bare");',
     'await (async () => { await m.deleteCloudAccount(); const c = calls(); return [c[0].path, c[0].body, st.ui.topologyCloudModalOpen]; })()',
     '["/api/cloud-accounts/delete",{"id":"bare"},false]', "удаление аккаунта: один POST, модал закрыт"),
    ("delete_account_without_form_is_noop", '', 'await (async () => { await m.deleteCloudAccount(); return calls().length; })()', '0', "negative: без формы — ничего"),
    # ── signing in: by a one-time code only (the return to localhost is gone) ──
    # A pin that starts a login settles before it returns: the first status
    # reply resolves a turn later and would land its timer in the next pin.
    ("device_start_saves_then_device_start_then_polls",
     'm.selectCloudProviderType("openai-subscription"); st.ui.topologyCloudForm.name = "Plus"; globalThis.__fetchReply["/api/cloud-accounts/oauth/device-start"] = { ok: true, state: "d1", userCode: "ABCD-12345", verifyUrl: "https://auth.openai.com/codex/device", expiresAt: 1800000600, interval: 5 };',
     'await (async () => { await m.startCloudOauthLogin(); await settle(); const c = calls(); const f = st.ui.topologyCloudForm; return [c.map((x) => x.path), c[0].body.account.authMode, c[0].body.account.oauthConfig.clientId, c[1].body, f.isNew, f.connecting, f.createdForSignIn, f.deviceLogin, [...globalThis.__opened]]; })()',
     '[["/api/cloud-accounts/save","/api/cloud-accounts/oauth/device-start","/api/cloud-accounts/oauth/status?state=d1"],"oauth","cid",{"id":"plus"},false,true,true,{"state":"d1","userCode":"ABCD-12345","verifyUrl":"https://auth.openai.com/codex/device","expiresAt":1800000600},[]]',
     "вход по коду: учётка сохранена сразу — код принадлежит учётке, — код получен, опрос пошёл; окно само ничего не открывает (это не клик); negative: ни в какой пул она сама не встаёт — пул называет её шагом"),
    ("device_start_without_code_stops",
     'm.openCloudAccountModal("openai-subscription"); globalThis.__fetchReply["/api/cloud-accounts/oauth/device-start"] = { ok: true };',
     'await (async () => { await m.startCloudOauthLogin(); return [calls().map((x) => x.path), toastText(), st.ui.topologyCloudForm.deviceLogin || null, polls().length]; })()',
     '[["/api/cloud-accounts/oauth/device-start"],"device sign-in failed",null,0]', "negative: ответ без кода — тост, опроса нет"),
    ("window_waiting_shows_code_and_one_way_on",
     'm.selectCloudProviderType("openai-subscription"); Object.assign(st.ui.topologyCloudForm, { isNew: false, connecting: true, accountId: "openai-subscription", deviceLogin: { state: "d1", userCode: "ABCD-12345", verifyUrl: "https://auth.openai.com/codex/device", expiresAt: 1800000600 } });',
     '(h => [m.cloudAccountWindowState(st.ui.topologyCloudForm, null), h.includes(">" + fill(en.cloudConnectTitle, { name: en.cloudNameSubscription }) + "<"), h.includes(`<code class="cloud-device-code" role="button" tabindex="0" title="${en.cloudCodeCopyTip}" data-cloud-device-code data-t="cloud-device-code">ABCD-12345</code>`), h.includes(`<a class="primary-mini-action cloud-open" href="https://auth.openai.com/codex/device" data-cloud-device-open data-t="cloud-device-open">${en.cloudCopyAndOpen}</a>`), /<a [^>]*cloud-open[^>]*target=/.test(h), /⟦external⟧/.test(h), h.includes(fill(en.cloudWaitingUntil, { time: "08:10 AM" })), h.includes(">" + en.cloudNewCode + "<"), h.includes("Device code authorization"), h.includes(en.cloudSignInChatgpt), h.includes("data-cloud-save")])(m.renderTopologyCloudAccountModal())',
     '["waiting",true,true,true,false,false,true,true,true,false,false]', "ждём код: заголовок «Подключить» не сменился на правку; код — кнопка «скопировать» с подсказкой, одна кнопка «скопировать и открыть» — обычная ссылка на страницу OpenAI, срок по часам, ссылка «новый код»; negative: у ссылки нет target и нет стрелки ↗ (страница идёт в этой же вкладке, 2026-10-17), ни второй кнопки входа, ни Save"),
    ("window_endings_say_why",
     'm.openCloudAccountModal("openai-subscription");',
     '(() => { const f = st.ui.topologyCloudForm; const say = (ended) => { f.loginEnded = ended; const h = m.renderTopologyCloudAccountModal(); return [m.cloudAccountWindowState(f, null), h.includes(\'data-t-state="\' + (ended.reason || "failed") + \'"\'), h.includes("data-cloud-oauth-login")]; }; return [say({ reason: "replaced" }), say({ reason: "expired" }), say({ reason: "unknown" }), say({ reason: "removed" }), say({ reason: "", error: "OpenAI refused the sign-in (HTTP 400 x)" }), m.renderTopologyCloudAccountModal().includes(fill(en.cloudSignInFailed, { error: "OpenAI refused the sign-in (HTTP 400 x)" }))]; })()',
     '[["ended",true,true],["ended",true,true],["ended",true,true],["ended",true,false],["ended",true,true],true]', "вход кончился без входа — сказано почему; новый код, где старый просто пропал; negative: учётку удалили — кнопки нет"),
    ("window_connected_then_done",
     'm.openCloudAccountModal("openai-subscription"); Object.assign(st.ui.topologyCloudForm, { connecting: true, connected: { email: "me@x" } });',
     '(() => { const words = () => { const h = m.renderTopologyCloudAccountModal(); return [h.includes(fill(en.cloudConnectedAs, { email: "me@x" })), h.includes(en.cloudConnectedAddStep)]; };'
     ' const h = m.renderTopologyCloudAccountModal();'
     ' return [m.cloudAccountWindowState(st.ui.topologyCloudForm, null), words(), h.includes("data-cloud-done"), h.includes("data-cloud-cancel"), h.includes("data-cloud-save")]; })()',
     '["connected",[true,true],true,false,false]',
     "вошли: «Подключено: почта» и что дальше — «добавьте его модель в пул»; одна кнопка «Готово»; negative: ни Cancel, ни Save"),
    ("what_comes_after_a_sign_in_names_the_page_by_its_head",
     '',
     'await Promise.all(["ru", "en", "de", "es", "zh", "ar"].map(async (l) => { const d = (await import(pathToFileURL(process.env.JS_ROOT + `/i18n/${l}.js`).href)).default;'
     ' return [d.cloudConnectedAddStep.includes(d.topologyRouterTitle), /[+＋]/.test(d.cloudConnectedAddStep)]; }))',
     '[[true,false],[true,false],[true,false],[true,false],[true,false],[true,false]]',
     "что дальше: названа страница, где модель ставят в пул, её же заголовком, на шести языках (#787); negative: кнопки «+ Добавить шаг», которой нет с октября, в словах нет"),
    ("delete_words_say_what_the_delete_does",
     '',
     '(() => { const a = { id: "a", name: "Plus", signOutOnDelete: true, usedIn: [{ poolId: "w", poolName: "Work" }, { poolId: "w", poolName: "Work" }, { poolId: "n", poolName: "Night" }] };'
     ' return [m.cloudDeleteWords(a) === fill(en.accountDeleteSteps, { name: "Plus", pools: "Work, Night", count: "3" }) + " " + en.cloudDeleteSignsOut,'
     ' m.cloudDeleteWords({ ...a, signOutOnDelete: false }) === fill(en.accountDeleteSteps, { name: "Plus", pools: "Work, Night", count: "3" }),'
     ' m.cloudDeleteWords({ id: "k", name: "Ollama", usedIn: [] }) === fill(en.accountDeleteText, { name: "Ollama" }),'
     ' m.cloudDeleteWords({ id: "k" }) === fill(en.accountDeleteText, { name: "k" })]; })()',
     '[true,true,true,true]', "слова удаления: шаги учётки уходят из её пулов (пул назван один раз, шагов — сколько есть), пулы остаются; выход у OpenAI — только где его обещает сервер; negative: шагов нет — просто «удалить?»; без имени — по id"),
    ("device_poll_done_connects",
     'm.openCloudAccountModal("openai-subscription"); st.ui.topologyCloudForm.deviceLogin = { state: "d1", userCode: "X" }; globalThis.__fetchReply["/api/cloud-accounts/oauth/status?state=d1"] = { state: "done", email: "me@x", topology: TOPO({ cloudAccounts: [] }) };',
     'await (async () => { m.pollCloudOauth("d1"); await settle(); const f = st.ui.topologyCloudForm; return [f.deviceLogin, f.connected, st.topology.cloudAccounts.length, polls().length, toastText()]; })()',
     '[null,{"email":"me@x"},0,0,""]', "вход состоялся: код убран, окно «подключено», доска применена, опрос кончился; тоста нет — говорит окно"),
    ("device_poll_pending_reschedules_2s",
     'm.openCloudAccountModal("openai-subscription"); st.ui.topologyCloudForm.deviceLogin = { state: "d1", userCode: "X" }; globalThis.__fetchReply["/api/cloud-accounts/oauth/status?state=d1"] = { state: "pending" };',
     'await (async () => { m.pollCloudOauth("d1"); await settle(); return polls(); })()',
     '["poll:2000"]', "ждём: следующий опрос через 2 с"),
    ("device_poll_replaced_ends_with_reason",
     'm.openCloudAccountModal("openai-subscription"); st.ui.topologyCloudForm.deviceLogin = { state: "d1", userCode: "X" }; globalThis.__fetchReply["/api/cloud-accounts/oauth/status?state=d1"] = { state: "error", reason: "replaced", error: "a newer sign-in replaced this code" };',
     'await (async () => { m.pollCloudOauth("d1"); await settle(); const f = st.ui.topologyCloudForm; return [f.deviceLogin, f.loginEnded, polls().length]; })()',
     '[null,{"reason":"replaced","error":"a newer sign-in replaced this code"},0]', "код заменён в другом окне — окно знает это и не ждёт 15 минут (2026-10-07)"),
    ("device_poll_unknown_current_ends",
     'm.openCloudAccountModal("openai-subscription"); st.ui.topologyCloudForm.deviceLogin = { state: "d1", userCode: "X" }; globalThis.__fetchReply["/api/cloud-accounts/oauth/status?state=d1"] = { state: "unknown" };',
     'await (async () => { m.pollCloudOauth("d1"); await settle(); return [st.ui.topologyCloudForm.loginEnded, st.ui.topologyCloudForm.deviceLogin, polls().length]; })()',
     '[{"reason":"unknown","error":""},null,0]', "контроллер забыл текущий код (перезапуск) — конец с причиной, а не 15 минут опроса"),
    ("device_poll_stale_stops_quietly",
     'm.openCloudAccountModal("openai-subscription"); st.ui.topologyCloudForm.deviceLogin = { state: "d2", userCode: "X" }; globalThis.__fetchReply["/api/cloud-accounts/oauth/status?state=d1"] = { state: "error", reason: "replaced" };',
     'await (async () => { m.pollCloudOauth("d1"); await settle(); return [st.ui.topologyCloudForm.loginEnded || null, st.ui.topologyCloudForm.deviceLogin.state, calls().length, polls().length]; })()',
     '[null,"d2",0,0]', "negative: опрос старого кода в этом окне молча кончается — новый код не тронут, запроса нет"),
    ("device_poll_closed_modal_does_nothing", '',
     '(() => { m.pollCloudOauth("d1"); return calls().length; })()', '0', "negative: окно закрыто — опроса нет"),
    ("device_poll_long_limit",
     'm.openCloudAccountModal("openai-subscription"); st.ui.topologyCloudForm.deviceLogin = { state: "d1", userCode: "X" }; globalThis.__fetchReply["/api/cloud-accounts/oauth/status?state=d1"] = { state: "pending" };',
     # The timers are run by hand here: the limit must travel with every repeat, not only the first call.
     'await (async () => { const keep = globalThis.setTimeout; const due = []; globalThis.setTimeout = (fn) => { due.push(fn); return 0; }; try { m.pollCloudOauth("d1", 459); await settle(); due.shift()(); await settle(); const asked = calls().length; due.shift()(); await settle(); return [m.DEVICE_LOGIN_POLLS, asked, calls().length, st.ui.topologyCloudForm.loginEnded, st.ui.topologyCloudForm.deviceLogin]; } finally { globalThis.setTimeout = keep; } })()',
     '[460,2,2,{"reason":"expired"},null]', "boundary: код живёт 15 минут — 459-я и 460-я попытки спрашивают, 461-я — «код истёк» без запроса"),
    ("cancel_takes_back_a_half_made_account",
     'st.setTopology(TOPO({ cloudAccounts: ACCOUNTS().map((a) => a.id === "openai-subscription" ? { ...a, hasCredential: false } : a) })); m.openCloudAccountModal("openai-subscription"); Object.assign(st.ui.topologyCloudForm, { connecting: true, createdForSignIn: true, deviceLogin: { state: "d1", userCode: "X" } });',
     'await (async () => { await m.cancelCloudAccountWindow(); const c = calls(); return [c.map((x) => x.path), c[0] && c[0].body, st.ui.topologyCloudModalOpen]; })()',
     '[["/api/cloud-accounts/delete"],{"id":"openai-subscription"},false]', "Cancel посреди первого входа забирает назад учётку, сделанную для него — без входа она висела бы на доске"),
    ("cancel_keeps_a_signed_in_or_older_account",
     'm.openCloudAccountModal("openai-subscription"); st.ui.topologyCloudForm.createdForSignIn = true;',
     'await (async () => { await m.cancelCloudAccountWindow(); const signedIn = calls().length; m.openCloudAccountModal("bare"); await m.cancelCloudAccountWindow(); return [signedIn, calls().length, st.ui.topologyCloudModalOpen]; })()',
     '[0,0,false]', "negative: учётка уже вошла — не удаляется; учётку открыли, а не сделали в этом окне — тоже; окно закрыто"),
    ("delete_says_how_the_sign_out_went",
     'm.openCloudAccountModal("openai-subscription");',
     'await (async () => { const said = []; for (const signOut of [{ ok: true, error: "" }, { ok: false, error: "HTTP 400 invalid_request" }, undefined]) { m.openCloudAccountModal("openai-subscription"); globalThis.__fields.toast.textContent = ""; globalThis.__fetchReply["/api/cloud-accounts/delete"] = { ok: true, ...(signOut ? { signOut } : {}) }; await m.deleteCloudAccount(); said.push(toastText()); } return [said[0] === en.cloudSignedOut, said[1] === fill(en.cloudSignOutFailed, { error: "HTTP 400 invalid_request" }), said[2], st.ui.topologyCloudModalOpen]; })()',
     '[true,true,"",false]', "удаление говорит, чем кончился выход у OpenAI: завершён / не подтверждён с причиной; negative: учётка без своего входа — молча, как раньше"),
    ("device_copy_code",
     'm.openCloudAccountModal("openai-subscription"); st.ui.topologyCloudForm.deviceLogin = { state: "d1", userCode: "ABCD-12345" }; globalThis.__copied = []; Object.defineProperty(globalThis.navigator, "clipboard", { value: { writeText: async (s) => { globalThis.__copied.push(s); } }, configurable: true });',
     'await (async () => { const ok = await m.copyCloudDeviceCode(); st.ui.topologyCloudForm.deviceLogin = null; globalThis.__fields.toast.textContent = ""; const none = await m.copyCloudDeviceCode(); return [ok, [...globalThis.__copied], none, toastText()]; })()',
     '[true,["ABCD-12345"],false,""]', "код копируется в буфер; negative: нет кода — нечего копировать, тоста нет"),
    ("device_copy_says_how_it_went",
     'm.openCloudAccountModal("openai-subscription"); st.ui.topologyCloudForm.deviceLogin = { state: "d1", userCode: "ABCD-12345" };',
     'await (async () => { const doc = { createElement: document.createElement, body: document.body, execCommand: document.execCommand }; const said = []; const results = []; '
     'document.createElement = () => ({ style: {}, select() {}, remove() {} }); document.body = { appendChild() {} }; '
     'for (const [writeText, legacy] of [[async () => {}, false], [async () => { throw new Error("denied"); }, false], [async () => { throw new Error("denied"); }, true]]) { '
     'Object.defineProperty(globalThis.navigator, "clipboard", { value: { writeText }, configurable: true }); document.execCommand = () => legacy; '
     'globalThis.__fields.toast.textContent = ""; results.push(await m.copyCloudDeviceCode()); said.push(toastText()); } '
     'Object.assign(document, doc); return [results, said[0] === en.deviceLoginCopied, said[1] === en.cloudCodeNotCopied, said[2] === en.deviceLoginCopied]; })()',
     '[[true,false,true],true,true,true]', "тост говорит, чем кончилось копирование: скопирован; буфер отказал — «код не скопирован, выделите и нажмите Ctrl+C» (раньше молчал, и оператор вставлял старое содержимое буфера); запасной путь для http скопировал — «скопирован»"),
    # ── the QwenCloud cabinet: the sign-in the plan's credits need, and the night discounts that need none ──
    ("cabinet_modal_signed_out",
     'st.setTopology(TOPO({ cloudAccounts: [...ACCOUNTS(), QWEN()] })); m.openCloudAccountModal("qwen"); cabReply();',
     'await (async () => { m.renderTopologyCloudAccountModal(); await settle(); const h = m.renderTopologyCloudAccountModal(); return ['
     'h.includes(\'data-t="cabinet-status" data-t-state="signed-out"\'), h.includes(esc(en.cabinetNotSignedIn)),'
     'h.includes(\'data-cloud-cabinet-pair data-t="cabinet-pair-start"\'), h.includes(">" + esc(en.cabinetPairButton) + "<"),'
     'h.includes(\'data-t="cabinet-paste"\'), h.includes(\'data-cloud-field="cabinetPaste"\'), h.includes("data-cloud-cabinet-paste-submit"),'
     'h.includes("data-cloud-cabinet-signout"), h.includes(\'data-cloud-field="creditUsd"\'),'
     'h.includes(\'data-t="cloud-provider-word"\'), h.includes(\'data-t="sub-meters"\') && cabFigures(h),'
     'h.includes(\'data-t="qwen-night"\') && h.includes("−50%")]; })()',
     '[true,true,true,true,true,true,true,false,false,true,true,true]',
     "окно кабинета: вход не выполнен — сказано, кнопка входа и запасная вставка куки на месте, выхода нет; кредиты плана рисуются цифрами провайдера, ночные скидки — рядом; поле «свой кредит» не показывается: план не считает кредит вручную"),
    ("cabinet_modal_signed_in",
     'st.setTopology(TOPO({ cloudAccounts: [...ACCOUNTS(), QWEN({ cabinetSignedIn: true, cabinetEmail: "owner@icloud.com" })] })); m.openCloudAccountModal("qwen"); cabReply();',
     'await (async () => { m.renderTopologyCloudAccountModal(); await settle(); const h = m.renderTopologyCloudAccountModal(); return ['
     'h.includes(\'data-t="cabinet-status" data-t-state="signed-in"\'), h.includes(esc(fill(en.cabinetSignedInAs, { email: "owner@icloud.com" }))),'
     'h.includes("data-cloud-cabinet-signout"), h.includes(">" + esc(en.cabinetSignOut) + "<"),'
     'h.includes(\'class="ghost-action" type="button" data-cloud-cabinet-pair\')]; })()',
     '[true,true,true,true,true]',
     "вход выполнен: почта названа, выход есть, повторный вход — тихая кнопка, не главная"),
    ("cabinet_modal_no_flag_no_block",
     'm.openCloudAccountModal("ollama");',
     '(h => [h.includes("data-cloud-cabinet-pair"), h.includes(\'data-t="cabinet-paste"\'), h.includes(\'data-t="cabinet-status"\')])(m.renderTopologyCloudAccountModal())',
     '[false,false,false]', "negative: учётка без кабинета — блока кабинета нет"),
    ("cabinet_pair_start",
     'st.setTopology(TOPO({ cloudAccounts: [...ACCOUNTS(), QWEN()] })); m.openCloudAccountModal("qwen"); cabReply(); globalThis.__fetchReply["/api/cloud-accounts/cabinet-pair"] = { ok: true, state: "C-123", expiresAt: 1800000600 }; globalThis.__fetchReply["/api/cloud-accounts/cabinet-pair-status?state=C-123"] = { state: "pending" };',
     'await (async () => { await m.startCloudCabinetPair(); await settle(); const f = st.ui.topologyCloudForm; const c = calls(); const h = m.renderTopologyCloudAccountModal(); return ['
     'c.filter((x) => x.path.startsWith("/api/cloud-accounts/cabinet-")).map((x) => [x.path, x.method, x.body]),'
     'f.cabinetPair, f.cabinetEnded || null,'
     'h.includes(\'data-cloud-cabinet-code data-t="cabinet-code">C-123</code>\'),'
     'h.includes(esc(fill(en.cabinetPairWaiting, { time: "08:10 AM" }))),'
     'h.includes(`href="${m.CLOUD_PICKER_META["qwen-token"].console}" data-t="cabinet-open"`),'
     '/<a [^>]*data-t="cabinet-open"[^>]*target=/.test(h),'
     'h.includes(">" + esc(en.cabinetPairStepExtension) + "<"), h.includes(">" + esc(en.cabinetPairStepSignIn) + "<"), h.includes(">" + esc(en.cabinetPairStepBack) + "<"),'
     'h.includes(\'data-cloud-cabinet-pair data-t="cabinet-new-code"\'), cpolls()]; })()',
     '[[["/api/cloud-accounts/cabinet-pair","POST",{"id":"qwen"}],["/api/cloud-accounts/cabinet-pair-status?state=C-123","GET",null]],{"state":"C-123","expiresAt":1800000600},null,true,true,true,false,true,true,true,true,["cpoll:2000"]]',
     "вход в кабинет: код запрошен у контроллера, окно ждёт с кодом (копируется кликом), шагами и ссылкой на QwenCloud В ЭТОЙ вкладке; опрос каждые 2 с"),
    ("cabinet_pair_poll_done",
     'st.setTopology(TOPO({ cloudAccounts: [...ACCOUNTS(), QWEN()] })); m.openCloudAccountModal("qwen"); cabReply(); st.ui.topologyCloudForm.cabinetPair = { state: "C-1", expiresAt: 1800000600 }; globalThis.__fetchReply["/api/cloud-accounts/cabinet-pair-status?state=C-1"] = { state: "done", email: "owner@icloud.com", topology: TOPO({ cloudAccounts: [...ACCOUNTS(), QWEN({ cabinetSignedIn: true, cabinetEmail: "owner@icloud.com" })] }) };',
     'await (async () => { m.pollCloudCabinetPair("C-1"); await settle(); const f = st.ui.topologyCloudForm; const acct = st.topology.cloudAccounts.find((a) => a.id === "qwen"); return ['
     'f.cabinetPair || null, f.cabinetEnded || null, acct.cabinetSignedIn,'
     'toastText() === fill(en.cabinetPairOk, { email: "owner@icloud.com" }), cpolls().length,'
     'calls().some((x) => x.path === "/api/cloud-accounts/cabinet-credits?id=qwen")]; })()',
     '[null,null,true,true,0,true]',
     "мост забрал код: топология обновлена, ожидание снято, тост с почтой; кредиты перечитаны сразу — чтение до входа ничего не считает"),
    ("cabinet_pair_poll_pending",
     'st.setTopology(TOPO({ cloudAccounts: [...ACCOUNTS(), QWEN()] })); m.openCloudAccountModal("qwen"); st.ui.topologyCloudForm.cabinetPair = { state: "C-1", expiresAt: 1800000600 }; globalThis.__fetchReply["/api/cloud-accounts/cabinet-pair-status?state=C-1"] = { state: "pending" };',
     'await (async () => { m.pollCloudCabinetPair("C-1"); await settle(); return [st.ui.topologyCloudForm.cabinetPair, cpolls()]; })()',
     '[{"state":"C-1","expiresAt":1800000600},["cpoll:2000"]]',
     "код ещё ждут: опрос переназначен через 2 с"),
    ("cabinet_pair_poll_unknown_expired",
     'st.setTopology(TOPO({ cloudAccounts: [...ACCOUNTS(), QWEN()] })); m.openCloudAccountModal("qwen"); cabReply(); st.ui.topologyCloudForm.cabinetPair = { state: "C-1", expiresAt: 1 }; globalThis.__fetchReply["/api/cloud-accounts/cabinet-pair-status?state=C-1"] = { state: "unknown" };',
     'await (async () => { m.pollCloudCabinetPair("C-1"); await settle(); const f = st.ui.topologyCloudForm; const h = m.renderTopologyCloudAccountModal(); return ['
     'f.cabinetPair || null, f.cabinetEnded, cpolls().length,'
     'h.includes(\'data-t="cabinet-pair-ended" data-t-state="expired"\'), h.includes(esc(en.cabinetPairExpired)), h.includes(">" + esc(en.cabinetNewCode) + "<")]; })()',
     '[null,{"reason":"expired"},0,true,true,true]',
     "код истёк (срок вышел): ожидание снято, сказано «истёк», один путь дальше — новый код"),
    ("cabinet_pair_poll_unknown_restart",
     'st.setTopology(TOPO({ cloudAccounts: [...ACCOUNTS(), QWEN()] })); m.openCloudAccountModal("qwen"); cabReply(); st.ui.topologyCloudForm.cabinetPair = { state: "C-1", expiresAt: 1800000600 }; globalThis.__fetchReply["/api/cloud-accounts/cabinet-pair-status?state=C-1"] = { state: "unknown" };',
     'await (async () => { m.pollCloudCabinetPair("C-1"); await settle(); const f = st.ui.topologyCloudForm; const h = m.renderTopologyCloudAccountModal(); return ['
     'f.cabinetPair || null, f.cabinetEnded, cpolls().length,'
     'h.includes(\'data-t="cabinet-pair-ended" data-t-state="unknown"\'), h.includes(esc(en.cabinetPairUnknown)), h.includes(">" + esc(en.cabinetNewCode) + "<")]; })()',
     '[null,{"reason":"unknown"},0,true,true,true]',
     "срок кода ещё не вышел, а контроллер его не знает — он перезапустился; слова другие, чем у истёкшего"),
    ("cabinet_pair_end_by_the_caravans_clock",
     'const ended = async (left, heard) => { st.setTopology(TOPO({ cloudAccounts: [...ACCOUNTS(), QWEN()] })); m.openCloudAccountModal("qwen"); BOARD_CLOCK.hear(heard);'
     ' st.ui.topologyCloudForm.cabinetPair = { state: "C-1", ...(left === null ? {} : { expiresAt: heard + left }) }; globalThis.__fetchReply["/api/cloud-accounts/cabinet-pair-status?state=C-1"] = { state: "unknown" };'
     ' m.pollCloudCabinetPair("C-1"); await settle(); return st.ui.topologyCloudForm.cabinetEnded.reason; };',
     'await (async () => { const said = []; try { for (const heard of [1500000000, 2500000000]) for (const left of [300, 0, -300, null]) said.push(await ended(left, heard)); } finally { BOARD_CLOCK.offset = 0; } return said; })()',
     json.dumps(["unknown", "expired", "expired", "expired"] * 2, separators=(",", ":")),
     "the end of a code is the caravan's moment (#787): with five minutes left the caravan forgot it, whatever the page's own calendar says; negative: at its end, after it and with no end known it expired"),
    ("cabinet_pair_poll_stale_stops",
     'st.setTopology(TOPO({ cloudAccounts: [...ACCOUNTS(), QWEN()] })); m.openCloudAccountModal("qwen"); st.ui.topologyCloudForm.cabinetPair = { state: "C-2", expiresAt: 1800000600 }; globalThis.__fetchReply["/api/cloud-accounts/cabinet-pair-status?state=C-1"] = { state: "done", email: "x@y", topology: TOPO() };',
     'await (async () => { m.pollCloudCabinetPair("C-1"); await settle(); return [calls().length, cpolls().length, st.ui.topologyCloudForm.cabinetPair.state]; })()',
     '[0,0,"C-2"]',
     "negative: новый код взял место старого в этом окне — ответы старого не наши: ни запроса, ни опроса"),
    ("cabinet_pair_poll_closed", '',
     '(() => { m.pollCloudCabinetPair("C-1"); return calls().length; })()', '0',
     "negative: окно закрыто — опроса нет"),
    ("cabinet_pair_poll_limit",
     'st.setTopology(TOPO({ cloudAccounts: [...ACCOUNTS(), QWEN()] })); m.openCloudAccountModal("qwen"); st.ui.topologyCloudForm.cabinetPair = { state: "C-1", expiresAt: 1800000600 };',
     'await (async () => { m.pollCloudCabinetPair("C-1", m.CABINET_PAIR_POLLS + 1); await settle(); return [m.CABINET_PAIR_POLLS, st.ui.topologyCloudForm.cabinetPair || null, st.ui.topologyCloudForm.cabinetEnded, calls().length]; })()',
     '[320,null,{"reason":"expired"},0]',
     "boundary: опросов больше предела — ожидание снято как истёкшее, запроса нет"),
    ("cabinet_paste_submit",
     'st.setTopology(TOPO({ cloudAccounts: [...ACCOUNTS(), QWEN()] })); m.openCloudAccountModal("qwen"); cabReply(); st.ui.topologyCloudForm.cabinetPaste = "login_aliyunid_ticket=abc; cna=xyz"; globalThis.__fetchReply["/api/cloud-accounts/cabinet-session"] = { ok: true, email: "owner@icloud.com", topology: TOPO({ cloudAccounts: [...ACCOUNTS(), QWEN({ cabinetSignedIn: true, cabinetEmail: "owner@icloud.com" })] }) };',
     'await (async () => { await m.submitCloudCabinetPaste(); await settle(); const f = st.ui.topologyCloudForm; const sent = calls().find((x) => x.path === "/api/cloud-accounts/cabinet-session"); const acct = st.topology.cloudAccounts.find((a) => a.id === "qwen"); return ['
     'sent && [sent.method, sent.body], f.cabinetPaste, acct.cabinetSignedIn,'
     'toastText() === fill(en.cabinetPasteOk, { email: "owner@icloud.com" }), calls().some((x) => x.path === "/api/cloud-accounts/cabinet-credits?id=qwen")]; })()',
     '[["POST",{"id":"qwen","cookie":"login_aliyunid_ticket=abc; cna=xyz"}],"",true,true,true]',
     "запасной путь: куки ушли на контроллер как есть, поле очищено, топология обновлена, кредиты перечитаны"),
    ("cabinet_paste_empty_noop",
     'st.setTopology(TOPO({ cloudAccounts: [...ACCOUNTS(), QWEN()] })); m.openCloudAccountModal("qwen"); st.ui.topologyCloudForm.cabinetPaste = "   ";',
     'await (async () => { await m.submitCloudCabinetPaste(); return calls().length; })()', '0',
     "negative: пустая вставка (одни пробелы) — запроса нет"),
    ("cabinet_signout",
     'st.setTopology(TOPO({ cloudAccounts: [...ACCOUNTS(), QWEN({ cabinetSignedIn: true, cabinetEmail: "owner@icloud.com" })] })); m.openCloudAccountModal("qwen"); cabReply(); us.cabinetCreditsCache.set("qwen", { data: { ok: true, limits: [] }, fetchedAt: 1 }); globalThis.__fetchReply["/api/cloud-accounts/cabinet-session-delete"] = { ok: true, topology: TOPO({ cloudAccounts: [...ACCOUNTS(), QWEN()] }) };',
     'await (async () => { await m.signOutCloudCabinet(); await settle(); const acct = st.topology.cloudAccounts.find((a) => a.id === "qwen"); const sent = calls().find((x) => x.path === "/api/cloud-accounts/cabinet-session-delete"); return ['
     'sent && [sent.method, sent.body], us.cabinetCreditsCache.has("qwen"), acct.cabinetSignedIn, toastText() === en.cabinetSignedOut]; })()',
     '[["POST",{"id":"qwen"}],false,false,true]',
     "выход из кабинета: сессия удалена на контроллере, кэш кредитов сброшен, учётка и ключ остаются"),
    ("cabinet_copy_code",
     'st.setTopology(TOPO({ cloudAccounts: [...ACCOUNTS(), QWEN()] })); m.openCloudAccountModal("qwen"); st.ui.topologyCloudForm.cabinetPair = { state: "C-9", expiresAt: 1800000600 }; globalThis.__copied = []; Object.defineProperty(globalThis.navigator, "clipboard", { value: { writeText: async (s) => { globalThis.__copied.push(s); } }, configurable: true });',
     'await (async () => { const ok = await m.copyCloudCabinetCode(); const said = toastText(); st.ui.topologyCloudForm.cabinetPair = null; const none = await m.copyCloudCabinetCode(); return [ok, [...globalThis.__copied], none, said === en.deviceLoginCopied]; })()',
     '[true,["C-9"],false,true]',
     "код копируется кликом (как код устройства); кода нет — нечего копировать"),
    ("cabinet_report_without_key",
     'st.setTopology(TOPO({ cloudAccounts: [...ACCOUNTS(), QWEN({ hasCredential: false })] })); m.openCloudAccountModal("qwen"); cabReply();',
     'await (async () => { m.renderTopologyCloudAccountModal(); await settle(); const h = m.renderTopologyCloudAccountModal(); return ['
     'h.includes(\'data-t="cloud-provider-word"\'), h.includes(\'data-t="sub-meters"\') && cabFigures(h),'
     'h.includes(\'data-t="qwen-night"\') && h.includes("−50%"), h.includes(\'data-t-state="no-key"\')]; })()',
     '[true,true,true,true]',
     "кредиты кабинета читаются и без API-ключа: вход в кабинет — не ключ; скидки стоят рядом"),
    ("cabinet_no_report_without_key_for_others",
     'st.setTopology(TOPO({ cloudAccounts: ACCOUNTS().map((a) => a.id === "ollama" ? { ...a, hasCredential: false } : a) })); m.openCloudAccountModal("ollama");',
     'await (async () => { m.renderTopologyCloudAccountModal(); await settle(); return m.renderTopologyCloudAccountModal().includes(\'data-t="cloud-provider-word"\'); })()',
     'false',
     "negative: остальным провайдерам без ключа отчёт не читается — как и раньше"),
]


_fail = []


def check(cond, msg):
    print(("  ok  " if cond else " FAIL ") + msg)
    if not cond:
        _fail.append(msg)


def main():
    if len(PINS) < 40:
        print(f"js cloud FAILED: всего {len(PINS)} пинов — снимок урезан")
        return 1
    node = find_node()
    if node is None:
        print("js cloud: SKIPPED — node не найден: " + ", ".join(node_search_paths()))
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
    path = ROOT / "scripts" / ".probe_js_cloud.tmp.mjs"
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
        print(f"js cloud FAILED: node вышел с кодом {run.returncode}")
        return 1
    both = json.loads(run.stdout.strip().splitlines()[-1])
    got, rev = both["out"], both["rev"]
    print("облако: учётки строк и пути записи:")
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
    print(f"js cloud OK: настоящий модуль в node, {len(PINS)} пинов облака значениями")
    return 0


if __name__ == "__main__":
    sys.exit(main())
