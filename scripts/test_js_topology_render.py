#!/usr/bin/env python3
"""Snapshot of static/js/topology-render.js — what makes the board redraw.

The board decides to redraw based on a structural FINGERPRINT: as long as it
hasn't changed, a cheap in-place edit runs instead. That means anything
missing from the fingerprint doesn't appear on the board until the page
reloads — and looks exactly like "didn't save".

That's exactly what happened: an agent created by hand landed in the record
and didn't show up until the page was reloaded. The fingerprint counted a
client's ASSIGNMENTS and didn't count its agents. The context-window chip
failed to update for the same reason.

This module had never been loaded by a single snapshot until now — it's
stubbed out in every harness. That's also how syntax that `node --check`
doesn't catch shipped to production inside it. Now it's loaded for real.

Run: python3 scripts/test_js_topology_render.py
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

STUBS = ("topology-modals,cables,routers,charts,cloud,history,dialogs,"
         "llama-edit,form,favorites,config-locator,onboarding,topology-dnd,"
         "usage-stats,dialog-llamas,models-page,system-page,onboarding-tours,memory,command-preview,model-meta,"
         "polling,charts,hf,models,settings,auth,onboarding-strings")

PREAMBLE = r"""
import "./_js_globals.mjs";
import { pathToFileURL } from "node:url";
const st = await import(pathToFileURL(process.env.JS_ROOT + "/state.js").href);
st.setState({ config: {} });
st.setTopology({ proxies: [], clients: [], routers: [], assignments: {} });
Date.now = () => 1_700_000_100_000;
const m = await import(pathToFileURL(process.env.JS_ROOT + "/topology-render.js").href);
const reset = () => { st.setState({ config: {} });
  st.setTopology({ proxies: [], clients: [], routers: [], assignments: {} }); };
const CLIENT = (extra = {}) => ({ id: "c1", name: "C", state: "stale", gpus: [], ...extra });
const ROW = (routes) => ({ c1: { assignments: [{ agentId: "a1", routes }] } });
const out = {};
"""

PINS = [
    ("phase_default_is_stopped_for_any_cell",
     '',
     '[m.topologyServerPhase({}), m.topologyServerPhase({ isController: true }), m.topologyServerPhase({ status: { phase: "loading" } }), m.topologyServerPhase({ phase: "running", status: { phase: "loading" } })]',
     '["stopped","stopped","loading","running"]',
     "фаза ячейки без поля — «stopped», и для флага isController тоже (раньше ячейка контроллера без фазы считалась работающей; её нет с шага 6.9); status.phase — запасной, собственная фаза важнее"),
    ("fingerprint_sees_a_new_agent",
     'st.setTopology({ ...st.topology, clients: [CLIENT({ agents: [] })] });'
     ' globalThis.__fp0 = m.topologyStructureFingerprint();'
     ' st.setTopology({ ...st.topology, clients: [CLIENT({ agents: [{ id: "a1" }] })] });',
     'm.topologyStructureFingerprint() !== globalThis.__fp0',
     'true',
     "defect-history: агент, заведённый руками, ложился в запись и не показывался до перезагрузки"),
    ("fingerprint_sees_a_driver_warning",
     'const W = (w) => ({ id: "h1", online: true, scoutVersion: "2.19.0", driverWarnings: w });'
     ' st.setTopology({ ...st.topology, nodes: [W([])] }); globalThis.__fpd0 = m.topologyStructureFingerprint();'
     ' st.setTopology({ ...st.topology, nodes: [W([{ kind: "nextBootNoDriver", reason: "missing", kernel: "7.0.0-35-generic" }])] });'
     ' globalThis.__fpd1 = m.topologyStructureFingerprint();'
     ' st.setTopology({ ...st.topology, nodes: [W([{ kind: "nextBootNoDriver", reason: "missing", kernel: "7.0.0-35-generic" }])] });'
     ' globalThis.__fpd2 = m.topologyStructureFingerprint();'
     ' st.setTopology({ ...st.topology, nodes: [W([{ kind: "rebootForDriver", installed: "2.0", loaded: "1.0" }])] });',
     '[globalThis.__fpd1 !== globalThis.__fpd0, globalThis.__fpd2 === globalThis.__fpd1, m.topologyStructureFingerprint() !== globalThis.__fpd1]',
     '[true, true, true]',
     "предупреждение о драйвере появилось или сменилось — карточка перерисовывается; negative: то же самое на следующем "
     "опросе — не перерисовывается"),
    ("fingerprint_sees_a_changed_window",
     'st.setTopology({ ...st.topology, clients: [CLIENT({ agents: [{ id: "a1" }] })],'
     ' assignments: ROW([{ role: "primary", proxyId: "skynet:proxy:23001", endpoint: "e" }]) });'
     ' globalThis.__fp1 = m.topologyStructureFingerprint();'
     ' st.setTopology({ ...st.topology, assignments: ROW([{ role: "primary", proxyId: "skynet:proxy:23001",'
     ' endpoint: "e", contextLength: 8192 }]) });',
     'm.topologyStructureFingerprint() !== globalThis.__fp1',
     'true',
     "defect-history: чип окна контекста не перерисовывался — настройки в отпечатке не было"),
    ("fingerprint_sees_the_switch",
     'st.setTopology({ ...st.topology, clients: [CLIENT({ agents: [{ id: "a1" }] })],'
     ' assignments: ROW([{ role: "primary", proxyId: "skynet:proxy:23001", endpoint: "e" }]) });'
     ' globalThis.__fp2 = m.topologyStructureFingerprint();'
     ' st.setTopology({ ...st.topology, assignments: ROW([{ role: "primary", proxyId: "skynet:proxy:23001",'
     ' endpoint: "e", contextAuto: true }]) });',
     'm.topologyStructureFingerprint() !== globalThis.__fp2',
     'true',
     "boundary: галка «от модели» — тоже изменение, которое обязано доехать до глаз"),
    ("fingerprint_sees_a_changed_name",
     'st.setTopology({ ...st.topology, clients: [CLIENT({ agents: [{ id: "a1" }] })],'
     ' assignments: ROW([{ role: "primary", proxyId: "skynet:proxy:23001", endpoint: "e" }]) });'
     ' globalThis.__fpN = m.topologyStructureFingerprint();'
     ' st.setTopology({ ...st.topology, assignments: ROW([{ role: "primary", proxyId: "skynet:proxy:23001",'
     ' endpoint: "e", modelName: "main-model" }]) });',
     'm.topologyStructureFingerprint() !== globalThis.__fpN',
     'true',
     "defect-history: имя, под которым порт объявляет модель, в отпечатке не стояло — сохранённое имя доска показывала только после перезагрузки"),
    ("fingerprint_sees_the_lock",
     'st.setTopology({ ...st.topology, clients: [CLIENT({ agents: [{ id: "a1" }] })],'
     ' assignments: ROW([{ role: "primary", proxyId: "skynet:proxy:23001", endpoint: "e",'
     ' modelName: "main-model" }]) });'
     ' globalThis.__fpL = m.topologyStructureFingerprint();'
     ' st.setTopology({ ...st.topology, assignments: ROW([{ role: "primary", proxyId: "skynet:proxy:23001",'
     ' endpoint: "e", modelName: "main-model", modelNameAuto: true }]) });',
     'm.topologyStructureFingerprint() !== globalThis.__fpL',
     'true',
     "boundary: замок у имени — то же самое изменение записи, и оно обязано доехать до глаз без перезагрузки"),
    ("fingerprint_sees_a_port_join_a_routing",
     'st.setTopology({ ...st.topology, proxies: [{ id: "skynet:proxy:23010", port: 23010, label: "alpha", routerId: "" }] });'
     ' globalThis.__fpR0 = m.topologyStructureFingerprint();'
     ' st.setTopology({ ...st.topology, proxies: [{ id: "skynet:proxy:23010", port: 23010, label: "alpha", routerId: "" }] });'
     ' globalThis.__fpR1 = m.topologyStructureFingerprint();'
     ' st.setTopology({ ...st.topology, proxies: [{ id: "skynet:proxy:23010", port: 23010, label: "alpha", routerId: "router:default" }] });',
     '[globalThis.__fpR1 === globalThis.__fpR0, m.topologyStructureFingerprint() !== globalThis.__fpR1]',
     '[true,true]',
     "defect-history (2026-10-04): порт, привязанный из списка «unassigned», менял только routerId — Маршрутизация оставалась "
     "со старыми клиентами и старым значком; negative: та же Маршрутизация на следующем опросе — отпечаток тот же"),
    ("fingerprint_steady_when_nothing_changed",
     'st.setTopology({ ...st.topology, clients: [CLIENT({ agents: [{ id: "a1" }] })],'
     ' assignments: ROW([{ role: "primary", proxyId: "skynet:proxy:23001", endpoint: "e",'
     ' contextLength: 8192 }]) });'
     ' globalThis.__fp3 = m.topologyStructureFingerprint();',
     'm.topologyStructureFingerprint() === globalThis.__fp3',
     'true',
     "negative: ничего не менялось — отпечаток тот же, иначе доска перерисовывалась бы на каждом тике"),
    ("fingerprint_sees_an_engine_model_loading",
     'const E = (models, extra = {}) => ({ kind: "ollama", label: "Ollama", port: 11434, listen: "network", state: "ok", version: "0.12.3", models, pids: [5100], ramBytes: 100, ...extra });'
     ' st.setTopology({ ...st.topology, nodes: [{ id: "h1", role: "host", online: true, engines: [E([{ name: "qwen3:8b", loaded: false }])] }] });'
     ' globalThis.__fpE1 = m.topologyStructureFingerprint();'
     ' st.setTopology({ ...st.topology, nodes: [{ id: "h1", role: "host", online: true, engines: [E([{ name: "qwen3:8b", loaded: true, contextLength: 4096 }])] }] });',
     'm.topologyStructureFingerprint() !== globalThis.__fpE1',
     'true',
     "positive: модель движка рядом с ячейками загрузилась — структура: его карточка перестраивается (scout 2.12+)"),
    ("fingerprint_sees_an_engine_state",
     'const E = (models, extra = {}) => ({ kind: "ollama", label: "Ollama", port: 11434, listen: "network", state: "ok", version: "0.12.3", models, pids: [5100], ramBytes: 100, ...extra });'
     ' st.setTopology({ ...st.topology, nodes: [{ id: "h1", role: "host", online: true, engines: [E([])] }] });'
     ' globalThis.__fpE2 = m.topologyStructureFingerprint();'
     ' st.setTopology({ ...st.topology, nodes: [{ id: "h1", role: "host", online: true, engines: [E(null, { state: "auth" })] }] });',
     'm.topologyStructureFingerprint() !== globalThis.__fpE2',
     'true',
     "positive: движок стал просить токен — структура"),
    ("fingerprint_sees_a_model_made_an_output",
     'const E = (models, extra = {}) => ({ kind: "ollama", label: "Ollama", port: 11434, listen: "network", state: "ok", version: "0.12.3", models, pids: [5100], ramBytes: 100, ...extra });'
     ' st.setTopology({ ...st.topology, nodes: [{ id: "h1", role: "host", online: true, engines: [E([{ name: "a", exposed: false }])] }] });'
     ' globalThis.__fpE4 = m.topologyStructureFingerprint();'
     ' st.setTopology({ ...st.topology, nodes: [{ id: "h1", role: "host", online: true, engines: [E([{ name: "a", exposed: true }])] }] });',
     'm.topologyStructureFingerprint() !== globalThis.__fpE4',
     'true',
     "positive: модель стала выходом роутера — структура: у строки появляется якорь кабеля и нажатый переключатель"),
    ("fingerprint_sees_a_firewall_close",
     'const E = (models, extra = {}) => ({ kind: "ollama", label: "Ollama", port: 11434, listen: "network", state: "ok", version: "0.12.3", models, pids: [5100], ramBytes: 100, ...extra });'
     ' st.setTopology({ ...st.topology, nodes: [{ id: "h1", role: "host", online: true, engines: [E([], { firewall: { state: "open", allowedFrom: [] }, blockedBy: "", reachable: true })] }] });'
     ' globalThis.__fpE5 = m.topologyStructureFingerprint();'
     ' st.setTopology({ ...st.topology, nodes: [{ id: "h1", role: "host", online: true, engines: [E([], { firewall: { state: "restricted", allowedFrom: ["10.0.0.0/24"] }, blockedBy: "", reachable: true })] }] });',
     'm.topologyStructureFingerprint() !== globalThis.__fpE5',
     'true',
     "positive: файрвол порта движка сменился (открыт → только сеть контроллера) при той же достижимости — структура: бейдж перерисовывается (скаут 2.13)"),
    ("fingerprint_sees_an_act_start_and_fail",
     'const E = (models, extra = {}) => ({ kind: "ollama", label: "Ollama", port: 11434, listen: "network", state: "ok", version: "0.12.3", models, pids: [5100], ramBytes: 100, ...extra });'
     ' st.setTopology({ ...st.topology, nodes: [{ id: "h1", role: "host", online: true, engines: [E([{ name: "a", loaded: false }], { controls: ["load", "unload"] })] }] });'
     ' const f0 = m.topologyStructureFingerprint();'
     ' st.setTopology({ ...st.topology, nodes: [{ id: "h1", role: "host", online: true, engines: [E([{ name: "a", loaded: false, action: { op: "load", since: 1 } }], { controls: ["load", "unload"] })] }] });'
     ' const f1 = m.topologyStructureFingerprint();'
     ' st.setTopology({ ...st.topology, nodes: [{ id: "h1", role: "host", online: true, engines: [E([{ name: "a", loaded: false, actionError: { op: "load", error: "e", at: 2 } }], { controls: ["load", "unload"] })] }] });'
     ' const f2 = m.topologyStructureFingerprint();'
     ' st.setTopology({ ...st.topology, nodes: [{ id: "h1", role: "host", online: true, engines: [E([{ name: "a", loaded: false }], { controls: [] })] }] });'
     ' globalThis.__fpA = [f0, f1, f2, m.topologyStructureFingerprint()];',
     'new Set(globalThis.__fpA).size',
     '4',
     "positive: действие началось, упало, движок перестал его предлагать — каждое перестраивает карточку (кнопка, «loading…», ошибка)"),
    ("fingerprint_sees_the_server",
     'const E = (extra = {}) => ({ kind: "ollama", label: "Ollama", port: 11434, listen: "loopback", state: "ok", version: "0.34.4", models: [], pids: [7], ramBytes: 100, controls: ["load", "unload", "stop"], ...extra });'
     ' const fp = (e) => { st.setTopology({ ...st.topology, nodes: [{ id: "h1", role: "host", online: true, engines: [e] }] }); return m.topologyStructureFingerprint(); };'
     ' globalThis.__fpC = [fp(E()), fp(E({ runBy: "user" })), fp(E({ runBy: "other" })), fp(E({ autostart: true })),'
     ' fp(E({ serverAction: { op: "stop", since: 1 } })), fp(E({ serverError: { op: "start", error: "x", at: 2 } })),'
     ' fp(E({ state: "stopped", models: null, controls: ["start"] }))];',
     'new Set(globalThis.__fpC).size',
     '7',
     "positive: кто запускает сервер, «с машиной», пуск/остановка идёт или упали, «остановлен» (скаут 2.16) — каждое перестраивает карточку"),
    ("fingerprint_sees_a_download_not_its_bytes",
     'const E = (extra = {}) => ({ kind: "ollama", label: "Ollama", port: 11434, listen: "loopback", state: "ok", version: "0.34.4", models: [], pids: [7], ramBytes: 100, controls: ["load", "unload", "delete", "pull"], ...extra });'
     ' const fp = (e) => { st.setTopology({ ...st.topology, nodes: [{ id: "h1", role: "host", online: true, engines: [e] }] }); return m.topologyStructureFingerprint(); };'
     ' globalThis.__fpD = [fp(E()), fp(E({ downloading: { model: "qwen3:4b", since: 1, doneBytes: 1, totalBytes: 10 } })),'
     ' fp(E({ downloading: { model: "qwen3:4b", since: 1, doneBytes: 9, totalBytes: 10 } })), fp(E({ downloadError: { model: "q", error: "x", at: 3 } }))];',
     '[new Set(globalThis.__fpD).size, globalThis.__fpD[1] === globalThis.__fpD[2]]',
     '[3, true]',
     "скачивание началось, кончилось отказом — перестраивают карточку; negative: пришли ещё байты — нет (строку обновляет живой патч)"),
    ("fingerprint_sees_hold_and_stays",
     'const E = (models, extra = {}) => ({ kind: "lmstudio", label: "LM Studio", port: 1234, listen: "loopback", state: "ok", version: "", models, pids: [7], ramBytes: 100, controls: ["load", "unload"], ...extra });'
     ' const fp = (e) => { st.setTopology({ ...st.topology, nodes: [{ id: "h1", role: "host", online: true, engines: [e] }] }); return m.topologyStructureFingerprint(); };'
     ' globalThis.__fpB = [fp(E([{ name: "a", loaded: true }])), fp(E([{ name: "a", loaded: true, staysLoaded: true }])),'
     ' fp(E([{ name: "a", loaded: true }], { holds: true })), fp(E([{ name: "a", loaded: true, staysLoaded: false }]))];',
     '[new Set(globalThis.__fpB).size, globalThis.__fpB[0] === globalThis.__fpB[3]]',
     '[3, true]',
     "positive: «держит, пока не выгрузят» и «можно сказать срок» (скаут 2.15) перестраивают карточку; negative: staysLoaded false — как не сказано: текст строки тот же"),
    ("fingerprint_ignores_engine_memory",
     'const E = (models, extra = {}) => ({ kind: "ollama", label: "Ollama", port: 11434, listen: "network", state: "ok", version: "0.12.3", models, pids: [5100], ramBytes: 100, ...extra });'
     ' st.setTopology({ ...st.topology, nodes: [{ id: "h1", role: "host", online: true, engines: [E([{ name: "a", loaded: true }])] }] });'
     ' globalThis.__fpE3 = m.topologyStructureFingerprint();'
     ' st.setTopology({ ...st.topology, nodes: [{ id: "h1", role: "host", online: true, engines: [E([{ name: "a", loaded: true }], { ramBytes: 999999 })] }] });',
     'm.topologyStructureFingerprint() === globalThis.__fpE3',
     'true',
     "negative: память процессов движка — не структура, её пишет живой патчер; иначе перестройка на каждом отчёте"),
    ("fingerprint_ignores_liveness_age",
     'st.setTopology({ ...st.topology, nodes: [{ id: "h1", role: "host", online: false, lastSeen: 1_700_000_095 }] });'
     ' globalThis.__fp4 = m.topologyStructureFingerprint();'
     ' st.setTopology({ ...st.topology, nodes: [{ id: "h1", role: "host", online: false, lastSeen: 1_699_999_200 }] });',
     'm.topologyStructureFingerprint() === globalThis.__fp4',
     'true',
     "negative: возраст отчёта скаута — не структура, его двигает живой патчер; иначе полный ререндер каждые пару секунд"),
    ("fingerprint_sees_stored_change_under_a_live_report",
     'st.setTopology({ ...st.topology, clients: [CLIENT({ agents: [{ id: "a1" }],'
     ' assignments: [{ agentId: "a1", routes: [{ role: "primary", proxyId: "skynet:proxy:23001",'
     ' endpoint: "e" }] }] })],'
     ' assignments: ROW([{ role: "primary", proxyId: "skynet:proxy:23001", endpoint: "e" }]) });'
     ' globalThis.__fp9 = m.topologyStructureFingerprint();'
     ' st.setTopology({ ...st.topology, assignments: { c1: { assignments: [{ agentId: "a1",'
     ' manual: true, routes: [{ role: "primary", proxyId: "skynet:proxy:23001", endpoint: "e",'
     ' contextLength: 8192 }] }] } } });',
     'm.topologyStructureFingerprint() !== globalThis.__fp9',
     'true',
     "defect-history: у клиента, о котором есть ЖИВОЙ отчёт, отпечаток читал только его — и правка сохранённой записи (окно, флаг «руками») на доску не доезжала до перезагрузки"),
    ("fingerprint_sees_a_new_client",
     'st.setTopology({ ...st.topology, clients: [CLIENT()] });'
     ' globalThis.__fp5 = m.topologyStructureFingerprint();'
     ' st.setTopology({ ...st.topology, clients: [CLIENT(), { id: "c2", name: "D", state: "stale", gpus: [] }] });',
     'm.topologyStructureFingerprint() !== globalThis.__fp5',
     'true',
     "positive: новый клиент — структура, как и было"),
    ("fingerprint_sees_state_change",
     'st.setTopology({ ...st.topology, nodes: [{ id: "h1", role: "host", online: true }] });'
     ' globalThis.__fp6 = m.topologyStructureFingerprint();'
     ' st.setTopology({ ...st.topology, nodes: [{ id: "h1", role: "host", online: false }] });',
     'm.topologyStructureFingerprint() !== globalThis.__fp6',
     'true',
     "positive: скаут замолчал или отозвался — структура: у узла появляется или уходит баннер с ✕"),
    ("fingerprint_sees_a_new_host",
     'st.setTopology({ ...st.topology, nodes: [] });'
     ' globalThis.__fpH = m.topologyStructureFingerprint();'
     ' st.setTopology({ ...st.topology, nodes: [{ id: "h1", role: "host", online: true, gpus: [], servers: [] }] });',
     'm.topologyStructureFingerprint() !== globalThis.__fpH',
     'true',
     "positive: появилась машина без видеокарт и ячеек — структура: её id несут строка хостов и строка сборок llama.cpp"),
    ("fingerprint_sees_a_scout_name_its_version",
     'st.setTopology({ ...st.topology, nodes: [{ id: "h1", role: "host", online: true }] });'
     ' globalThis.__fpV = m.topologyStructureFingerprint();'
     ' st.setTopology({ ...st.topology, nodes: [{ id: "h1", role: "host", online: true, scoutVersion: "2.0.0" }] });',
     'm.topologyStructureFingerprint() !== globalThis.__fpV',
     'true',
     "positive: скаут обновился и назвал версию — плашка «обновите» уходит без перезагрузки"),
    ("fingerprint_ignores_a_client_rows_liveness",
     'st.setTopology({ ...st.topology, clients: [CLIENT({ state: "stale", gpus: [] })] });'
     ' globalThis.__fpC = m.topologyStructureFingerprint();'
     ' st.setTopology({ ...st.topology, clients: [CLIENT({ state: "online", gpus: [{ name: "RTX" }] })] });',
     'm.topologyStructureFingerprint() === globalThis.__fpC',
     'true',
     "negative: у клиента нет своей живости и железа — это поля машины; в строке клиента они больше не структура"),
    ("fingerprint_sees_a_new_assignment",
     'st.setTopology({ ...st.topology, clients: [CLIENT()], assignments: {} });'
     ' globalThis.__fp7 = m.topologyStructureFingerprint();'
     ' st.setTopology({ ...st.topology, assignments: ROW([]) });',
     'm.topologyStructureFingerprint() !== globalThis.__fp7',
     'true',
     "as-is: назначение считалось и раньше — эту половину не сломали"),
    ("fingerprint_sees_a_new_proxy",
     'st.setTopology({ ...st.topology, clients: [CLIENT()], proxies: [] });'
     ' globalThis.__fp8 = m.topologyStructureFingerprint();'
     ' st.setTopology({ ...st.topology, proxies: [{ port: 23001, label: "p", upstreamHost: "h",'
     ' upstreamPort: 8080, upstreamType: "llama" }] });',
     'm.topologyStructureFingerprint() !== globalThis.__fp8',
     'true',
     "as-is: новый порт — структура"),
]




def _en(key):
    """A string the pins expect, read out of static/js/i18n/en.js."""
    text = (ROOT / "static" / "js" / "i18n" / "en.js").read_text(encoding="utf-8")
    m = re.search(r'^\s*' + re.escape(key) + r':\s*(".*"),\s*$', text, re.M)
    return json.loads(m.group(1))


PINS += [
    ("fingerprint_sees_autostart",
     'const cell = (on) => ({ id: "slot:c22021", cellId: "c22021", port: null, model: "m", phase: "stopped", bootSupported: true, bootEnabled: on });'
     ' st.setTopology({ ...st.topology, nodes: [{ id: "h1", role: "host", servers: [cell(false)] }] }); globalThis.__fpA = m.topologyStructureFingerprint();'
     ' st.setTopology({ ...st.topology, nodes: [{ id: "h1", role: "host", servers: [cell(true)] }] }); globalThis.__fpB = m.topologyStructureFingerprint();'
     ' st.setTopology({ ...st.topology, server: { llamaServers: [cell(false)] } });',
     '[globalThis.__fpB !== globalThis.__fpA, m.topologyStructureFingerprint() === globalThis.__fpB]',
     '[true, true]',
     "defect-history: ↟ нажат, сервер включил автозапуск — отпечаток видит это на ячейке её машины, доска перерисовывается; без этого "
     "кнопка крутилась, пока не изменится что-то ещё; negative (issue #85): копию ячеек в server.llamaServers отпечаток не читает — её больше нет в ответе"),
    ("fingerprint_sees_autostart_support",
     'st.setTopology({ ...st.topology, nodes: [{ id: "h1", role: "host", servers: [{ cellId: "c22021", port: null, model: "m",'
     ' phase: "stopped" }] }] }); globalThis.__fpB = m.topologyStructureFingerprint();'
     ' st.setTopology({ ...st.topology, nodes: [{ id: "h1", role: "host", servers: [{ cellId: "c22021", port: null, model: "m",'
     ' phase: "stopped", bootSupported: true }] }] });',
     'm.topologyStructureFingerprint() !== globalThis.__fpB',
     'true',
     "скаут обновился до 2.4 — ↟ на его ячейках становится доступным без перезагрузки страницы"),
    # 2026-11-08: a cell is in the board's structure by its id, and its card's slots panel by its model's queue — not by the port its
    # run holds, which the board does not draw.
    ("fingerprint_follows_the_cells_queue_not_its_port",
     'const NODE = (port, outs) => ({ id: "h1", role: "host", servers: [{ cellId: "c3f9a02b1", port, model: "m", phase: "running" }],'
     ' entryModels: [{ id: "m", copies: [{ id: "c3f9a02b1", port, state: "running" }] }] });'
     ' const TOP = (port, outs) => ({ ...st.topology, nodes: [NODE(port)], routers: [{ id: "router:default", outputs: outs }] });'
     ' const OUT = { id: "mm:aaa", upstreamType: "machine", hostId: "h1", upstreamModel: "m", slotGroup: "10.0.0.5:8092/m" };'
     ' globalThis.__fpQ = (port, outs) => { st.setTopology(TOP(port, outs)); return m.topologyStructureFingerprint(); };',
     '[__fpQ(22011, []) !== __fpQ(22011, [OUT]), __fpQ(22011, [OUT]) === __fpQ(22044, [OUT]), __fpQ(22011, [OUT]).includes("c3f9a02b1>10.0.0.5:8092/m")]',
     '[true, true, true]',
     "positive: модель машины начала числить ячейку — у её карточки другая очередь слотов, доска перерисовывается; negative: прогон "
     "ячейки взял другой порт — для доски это не новая структура: порта она не рисует"),
]

# A machine's page drawn earlier, one downloading cell on it: its card and its line answer only to a lookup by the cell's id
# (data-cell-id="c3f9a02b1"), as the browser's DOM does — a lookup by anything else finds nothing. @ROW@ is the row of the next report.
_LIVE_COPY_SETUP = (
    'globalThis.CSS = { escape: (x) => x };'
    ' const el = () => ({ textContent: "", style: {}, dataset: {}, classList: { toggle: () => {} }, setAttribute: () => {}, removeAttribute: () => {} });'
    ' const strip = { bar: el(), words: Object.assign(el(), { dataset: { stripName: "a" } }) };'
    ' const card = { bar: el(), words: el() };'
    ' const line = { querySelector: (sel) => sel === "[data-live-rowdl]" ? strip.words : sel === ".fr-strip .msl-bar > span" ? strip.bar : sel === "[data-live-rowtps]" ? el() : null,'
    '   classList: { toggle: () => {} } };'
    ' const cardEl = { querySelector: (sel) => sel === "[data-live-dl]" ? card.words : null,'
    '   querySelectorAll: (sel) => sel.includes(".msl-bar:not(.indeterminate)") ? [card.bar] : [] };'
    ' const nodeEl = { querySelector: (sel) => sel === \'.node-server[data-cell-id="c3f9a02b1"]\' ? cardEl'
    '   : sel === \'.cell-row[data-cell-id="c3f9a02b1"]\' ? line : null };'
    ' globalThis.__live = { strip, card };'
    ' globalThis.__qs = document.querySelector;'
    ' document.querySelector = (sel) => sel.includes(\'data-node-id="h1"\') ? nodeEl : null;'
    ' st.setTopology({ ...st.topology, nodes: [{ id: "h1", role: "host", online: true, gpus: [], servers: [@ROW@] }] });')
_LIVE_COPY_RUN = ('(() => { try { m.syncTopologyLive(); const { strip, card } = globalThis.__live;'
                  ' return [strip.words.textContent, strip.bar.style.width ?? null, card.words.textContent, card.bar.style.width ?? null]; }'
                  ' finally { document.querySelector = globalThis.__qs; } })()')

PINS += [
    ("live_patch_moves_a_silent_hosts_age",
     'globalThis.CSS = { escape: (x) => x };'
     ' const age = { textContent: "" };'
     ' const nodeEl = { querySelector: (sel) => sel === "[data-live-hostage]" ? age : null };'
     ' globalThis.__age = age;'
     ' globalThis.__qs = document.querySelector;'
     ' document.querySelector = (sel) => sel.includes(\'data-node-id="h1"\') ? nodeEl : null;'
     ' st.setTopology({ ...st.topology, nodes: [{ id: "h1", role: "host", online: false, lastSeen: 1_699_999_200, gpus: [], servers: [] }] });',
     '(() => { try { m.syncTopologyLive(); return globalThis.__age.textContent; }'
     ' finally { document.querySelector = globalThis.__qs; } })()',
     json.dumps(_en("nodeScoutLastReport").replace("{ago}", "15m")),
     "positive: живой патчер двигает возраст молчащего скаута тем же текстом, что и узел (hostAgeText), — "
     "иначе починка текста держалась бы один тик опроса"),
    # Issue #82 (2026-11-14): the processor's row on a machine's card — its load, the RAM's own line — is written again on every tick by the
    # class that drew it (machine-cpu.js).
    ("live_patch_writes_the_cpu_row",
     'globalThis.CSS = { escape: (x) => x };'
     ' const el = (text = "") => ({ textContent: text, title: "", hidden: true, style: {} });'
     ' const row = { load: el("0.9%"), figures: el("49.6/60.5 GB"), line: el(), fill: el() };'
     ' const nodeEl = { querySelector: (sel) => ({ "[data-live-cpuload]": row.load, "[data-live-cpuram]": row.figures,'
     ' "[data-live-ramline]": row.line, "[data-live-cpurambar] > span": row.fill })[sel] ?? null };'
     ' globalThis.__row = row;'
     ' globalThis.__qs = document.querySelector;'
     ' document.querySelector = (sel) => sel.includes(\'data-node-id="h1"\') ? nodeEl : null;'
     ' st.setTopology({ ...st.topology, nodes: [{ id: "h1", role: "host", online: true, cpu: { loadPct: 12.5, ram: { usedGb: 30, totalGb: 60.5 } }, gpus: [], servers: [] }] });',
     '(() => { try { m.syncTopologyLive(); const r = globalThis.__row;'
     ' return [r.load.textContent, r.figures.textContent, r.line.title, r.fill.hidden, r.fill.style.width ?? null]; }'
     ' finally { document.querySelector = globalThis.__qs; } })()',
     json.dumps(["12.5%", "30/60.5 GB", _en("nodeRamTitle").replace("{unit}", "GB").replace("{used}", "30.0").replace("{total}", "60.5"), False, "50%"], ensure_ascii=False),
     "positive (issue #82): живой тик пишет строку процессора так же, как её нарисовал класс: загрузку в голове, цифры RAM в её строке, "
     "подсказку строки RAM и заливку полосы (30 из 60.5 GB → 50%), а прежде спрятанную заливку показывает"),
    # 2026-10-18: a cell that is being started stays a line, and the strip under its name carries the copy's figures; the card's own bar
    # followed `.remote-dl-bar`, a class the status line does not have, and stood where it was first drawn: "12 %" said, a sliver shown.
    ("live_patch_moves_the_copy_in_the_line_and_the_card",
     _LIVE_COPY_SETUP.replace("@ROW@", '{ cellId: "c3f9a02b1", port: 22001, isSlot: true, phase: "downloading",'
     ' downloadingFile: "a-Q4_K_M-00001-of-00002.gguf (1/2)", downloadedBytes: 1.5 * 2 ** 30, totalBytes: 3 * 2 ** 30 }'),
     _LIVE_COPY_RUN,
     json.dumps(["Q4_K_M-00001-of-00002.gguf (1/2) · 1.5/3.0 GB · 50%", "50%", "a-Q4_K_M-00001-of-00002.gguf (1/2) · 1.5/3.0 GB · 50%", "50%"]),
     "positive: живой тик двигает и полоску под строкой ячейки (слова без имени модели, ширина полосы), и полосу самой карточки — "
     "находя их по имени ячейки (data-cell-id); defect-history: полоса карточки искала `.remote-dl-bar` и не двигалась — слова росли, "
     "а полоса стояла там, где её нарисовали"),
    # 2026-11-08: a cell holds a port only while it runs, and the next run may lease another: the card is the cell's by its id.
    ("live_patch_finds_a_card_by_its_cell_not_its_port",
     _LIVE_COPY_SETUP.replace("@ROW@", '{ cellId: "c0000beef", port: 22001, isSlot: true, phase: "downloading",'
     ' downloadingFile: "b.gguf", downloadedBytes: 1, totalBytes: 2 }'),
     _LIVE_COPY_RUN,
     json.dumps(["", None, "", None]),
     "negative: в отчёте другая ячейка на том же порту, что держит прогон нарисованной — тик не трогает чужую карточку и строку: "
     "ячейку ищут по её имени, а не по порту (до 2026-11-08 нашли бы по data-llama-port)"),
    ("a_field_that_survives_render_does_not_hold_the_board",
     'globalThis.__ae = document.activeElement;'
     ' document.activeElement = { matches: () => true,'
     ' closest: (sel) => (sel === "[data-survives-render]" ? {} : null) };',
     '(() => { try { return m.topologyInteractionActive(); } finally { document.activeElement = globalThis.__ae; } })()',
     'false',
     "defect-history: фокус в поле «＋ Add scout» держал перерисовку доски — скаут, добавленный по Enter, "
     "не появлялся на доске, пока фокус не ушёл"),
    ("a_field_inside_the_board_holds_it",
     'globalThis.__ae = document.activeElement;'
     ' document.activeElement = { matches: () => true, closest: () => null };',
     '(() => { try { return m.topologyInteractionActive(); } finally { document.activeElement = globalThis.__ae; } })()',
     'true',
     "negative: поле внутри перестраиваемой доски (заметка ячейки, селект роутера) по-прежнему откладывает "
     "перерисовку — иначе она вырвала бы каретку из-под пальцев"),
    # Issue #752: a finger is put on a slider of the settings, and the keyboard is not there yet: it may be there to scroll the table.
    ("a_finger_on_a_slider_holds_the_board",
     'globalThis.__ae = document.activeElement; document.activeElement = null; const { SETTINGS_HANDS } = await import(pathToFileURL(process.env.JS_ROOT + "/settings-hands.js").href); globalThis.__hands = SETTINGS_HANDS;'
     ' globalThis.__slide = { value: "0", getAttribute: () => "0", closest: (sel) => (sel === "[data-setting-slide]" ? globalThis.__slide : { querySelector: () => ({ value: "" }) }) };',
     '(() => { const said = [], touch = { target: globalThis.__slide, pointerId: 1, pointerType: "touch", clientX: 0, clientY: 0 }; try { said.push(m.topologyInteractionActive()); globalThis.__hands.press(touch); said.push(m.topologyInteractionActive());'
     ' globalThis.__hands.release({ ...touch, type: "pointercancel" }); said.push(m.topologyInteractionActive()); return said; } finally { document.activeElement = globalThis.__ae; } })()',
     '[false, true, false]',
     "issue #752: палец на ползунке настройки держит перерисовку страницы, пока он там: иначе ползунок ушёл бы из-под пальца"),
    # 2026-12-23 (issue #746): the page puts the cursor into the conversation's field itself after every answer and gives it back after every
    # drawing. A drawing that waited for that cursor to leave waited for ever: a stopped assembly stood as «not stopped», its «Start» shut.
    ("the_field_of_a_conversation_does_not_hold_the_board",
     'globalThis.__ae = document.activeElement; const { CELL_CHAT } = await import(pathToFileURL(process.env.JS_ROOT + "/cell-chat.js").href);'
     ' globalThis.__field = { matches: () => true, closest: (sel) => (sel === "[data-cell-chat-view]" ? {} : null) }; document.activeElement = globalThis.__field;',
     '(() => { const said = []; const heard = new Map(); const page = CELL_CHAT.page; const doc = { createElement: () => ({ setAttribute() {} }), addEventListener: (type, fn) => heard.set(type, fn) };'
     ' try { page.bind(doc); said.push(m.topologyInteractionActive()); heard.get("compositionstart")({ target: globalThis.__field }); said.push(m.topologyInteractionActive());'
     ' heard.get("compositionend")({ target: globalThis.__field }); said.push(m.topologyInteractionActive()); return said; }'
     ' finally { Object.assign(page, { voice: null, doc: null }); document.activeElement = globalThis.__ae; } })()',
     '[false, true, false]',
     "issue #746: курсор в поле разговора с моделью не откладывает перерисовку страницы — страница сама вернула его туда после ответа и вернёт "
     "после перерисовки; negative: слово, которое набирают через метод ввода (китайский), перерисовка не рвёт — она ждёт его конца"),
    ("the_board_is_drawn_under_the_cursor_of_a_conversation",
     'globalThis.__ae = document.activeElement; const NODE = (phase) => ({ id: "h1", role: "host", online: true, servers: [{ cellId: "c1", port: null, model: "m", phase }] });'
     # The drawing is told by the first element it asks for: this page has none of them, and the drawing goes no further.
     ' globalThis.__drawn = (closest) => { document.activeElement = { matches: () => true, closest }; st.setTopology({ ...st.topology, nodes: [NODE("running")] });'
     ' const before = m.topologyStructureFingerprint(), find = document.getElementById, asked = []; st.setTopology({ ...st.topology, nodes: [NODE("stopped")] });'
     ' document.getElementById = (id) => { asked.push(id); return find(id); }; try { m.applyTopologyUpdate(); } catch {} finally { document.getElementById = find; }'
     ' return [m.topologyStructureFingerprint() !== before, asked.includes("topologyUpdated")]; };',
     '(() => { try { return { note: __drawn(() => null), talk: __drawn((sel) => (sel === "[data-cell-chat-view]" ? {} : null)) }; }'
     ' finally { document.activeElement = globalThis.__ae; delete globalThis.__drawn; } })()',
     '{"note": [true, false], "talk": [true, true]}',
     "сборку остановили в другом месте: с курсором в поле разговора страница рисуется со следующим отчётом, а не ждёт, пока курсор уйдёт; "
     "negative: с курсором в заметке — ждёт, как раньше"),
    # Issue #764: «Save note» was pressed with the caret in the note's field. The press took the caret, the drawing the field had held back landed 60 ms later, under
    # the press, and the button let go was another one: no click, and nothing saved.
    ("a_press_holds_the_board",
     'globalThis.__ae = document.activeElement; document.activeElement = null; globalThis.__find = document.querySelector; globalThis.__down = true;'
     ' document.querySelector = (one) => (one === ":active" && globalThis.__down ? {} : null);',
     '(() => { try { const down = m.topologyInteractionActive(); globalThis.event = { type: "click" }; const click = m.topologyInteractionActive(); delete globalThis.event;'
     ' globalThis.__down = false; return [down, click, m.topologyInteractionActive()]; } finally { delete globalThis.event; document.querySelector = globalThis.__find; document.activeElement = globalThis.__ae; } })()',
     '[true, false, false]',
     "issue #764: кнопка мыши или пробел нажаты — страница не перерисовывается: иначе отпустили бы уже другую кнопку и нажатие пропало; negative: сам щелчок — уже конец нажатия "
     "(палец держит его до конца щелчка), отпустили — рисуется"),
    ("a_drawing_held_by_a_press_lands_after_it",
     'globalThis.__ae = document.activeElement; document.activeElement = null; globalThis.__find = document.querySelector; globalThis.__down = false; globalThis.__later = [];'
     ' document.querySelector = (one) => (one === ":active" && globalThis.__down ? {} : null); const at = (phase) => st.setTopology({ ...st.topology, nodes: [{ id: "h1", role: "host", online: true,'
     ' servers: [{ cellId: "c1", port: null, model: "m", phase }] }] }); globalThis.__at = at; const timer = globalThis.setTimeout; globalThis.__timer = timer;'
     # The drawing is told by the first element it asks for, as in the pin above.
     ' globalThis.__drew = (act) => { const find = document.getElementById, asked = []; document.getElementById = (id) => { asked.push(id); return find(id); };'
     ' globalThis.setTimeout = (fn, ms) => { globalThis.__later.push([fn, ms]); }; try { act(); } catch {} finally { document.getElementById = find; globalThis.setTimeout = timer; } return asked.includes("topologyUpdated"); };',
     '(() => { try { __at("running"); __drew(() => { m.markTopologyRenderPending(); m.flushPendingTopologyRender(); }); __later.length = 0; __down = true; __at("stopped"); const under = __drew(() => m.applyTopologyUpdate()), waits = __later.map(([, ms]) => ms);'
     ' const next = __drew(() => m.applyTopologyUpdate()), one = __later.length; const still = __drew(() => __later.shift()[0]()), again = __later.length; __down = false;'
     ' const after = __drew(() => __later.shift()[0]()); return { under, waits, next, one, still, again, after, left: __later.length }; }'
     ' finally { document.querySelector = globalThis.__find; document.activeElement = globalThis.__ae; } })()',
     '{"under": false, "waits": [60], "next": false, "one": 1, "still": false, "again": 1, "after": true, "left": 0}',
     "issue #764: отчёт пришёл под нажатием — страница рисуется сразу после него, а не со следующим отчётом; ждёт один таймер, сколько бы отчётов ни пришло за это время"),
    # Issue #787: the caravan says who looks after the page is drawn, and five seconds later once it did not answer. The buttons of an administrator come with a whole
    # drawing, which waits for a press as every other does (the pins above) — and comes only where the role is a part of what is drawn.
    ("who_looks_is_a_part_of_what_is_drawn", '',
     '(() => { const who = st.ui.accountRole, print = (role) => { st.ui.accountRole = role; return m.topologyStructureFingerprint(); };'
     ' try { return [print("admin") !== print(""), print("viewer") !== print(""), print("admin") !== print("viewer"), print("viewer") !== print("viewer")]; } finally { st.ui.accountRole = who; } })()',
     '[true, true, true, false]',
     "issue #787: Караван сказал, кто смотрит, — страница рисуется заново, с его кнопками; negative: тот же ответ второй раз ничего не меняет"),
]

# The caravan's shelf lists the models the page holds; /api/state brought them
# once and the beat read only the topology (2026-09-26). The topology carries
# the list's stamp, the beat brings the rows in when it moved (model-list.js),
# and the fingerprint sees the new list. To look at the order without a DOM,
# the render is held back by a focused field whose getter writes down the
# stamp the page holds at the moment the update is decided (twice: the render's
# check, then the "new model" window's). The first
# refresh marks the page ready on document.body, so the body has a dataset.
_REFRESH_SETUP = (
    'document.body = { dataset: {}, setAttribute: () => undefined };'
    ' globalThis.__fetchCalls = [];'
    ' globalThis.__fetchReply["/api/topology"] = { proxies: [], clients: [], routers: [], assignments: {}, modelsStamp: "s2" };'
    ' globalThis.__fetchReply["/api/models/rows"] = { ok: true, models: [{ path: "new.gguf", kind: "model" }], stamp: "s2" };'
    ' globalThis.__seen = [];'
    ' Object.defineProperty(document, "activeElement", { configurable: true, get: () => {'
    ' globalThis.__seen.push(st.state?.modelsStamp); return { matches: () => true, closest: () => null }; } });')
_REFRESH_DONE = (
    ' finally { Object.defineProperty(document, "activeElement", { configurable: true, writable: true, value: undefined });'
    ' delete globalThis.__fetchReply["/api/topology"]; delete globalThis.__fetchReply["/api/models/rows"]; } })()')
_REFRESH_RUN = (
    'await (async () => { try { await m.refreshTopology();'
    ' return [globalThis.__fetchCalls.map((c) => c.path), (st.state.models || []).map((r) => r.path),'
    ' st.state.modelsStamp, globalThis.__seen]; }' + _REFRESH_DONE)
PINS += [
    ("fingerprint_sees_a_new_model_list",
     'st.setState({ config: {}, modelsStamp: "a" }); globalThis.__fpm0 = m.topologyStructureFingerprint();'
     ' st.setState({ config: {}, modelsStamp: "a" }); globalThis.__fpm1 = m.topologyStructureFingerprint();'
     ' st.setState({ config: {}, modelsStamp: "b" });',
     '[globalThis.__fpm1 === globalThis.__fpm0, m.topologyStructureFingerprint() !== globalThis.__fpm1]',
     '[true, true]',
     "defect-history: модель скачана при открытой доске — список страницы сменился, карточки перестраиваются, "
     "полка каравана её показывает; negative: тот же список на следующем опросе — не перестраиваются"),
    ("refresh_brings_the_models_before_the_render",
     'st.setState({ config: {}, models: [{ path: "old.gguf", kind: "model" }], modelsStamp: "s1" }); ' + _REFRESH_SETUP,
     _REFRESH_RUN,
     '[["/api/topology", "/api/models/rows"], ["new.gguf"], "s2", ["s2"]]',
     "defect-history: отпечаток списка в топологии сдвинулся — опрос дочитывает строки, и решение о перерисовке "
     "принимается уже над новым списком (иначе полка рисовала бы старый до следующего опроса)"),
    ("refresh_leaves_a_current_list_alone",
     'st.setState({ config: {}, models: [{ path: "old.gguf", kind: "model" }], modelsStamp: "s2" }); ' + _REFRESH_SETUP,
     _REFRESH_RUN,
     '[["/api/topology"], ["old.gguf"], "s2", ["s2"]]',
     "negative: отпечаток тот же — опрос не ходит за строками, список страницы как был"),
    ("a_reading_outdated_on_its_way_decides_nothing",
     'st.setState({ config: {}, models: [{ path: "old.gguf", kind: "model" }], modelsStamp: "s1" }); ' + _REFRESH_SETUP,
     'await (async () => { try { const way = m.refreshTopology(); st.setTopology({ of: "write" }); await way;'
     ' return [st.topology.of, globalThis.__fetchCalls.map((c) => c.path), (st.state.models || []).map((r) => r.path), globalThis.__seen]; }' + _REFRESH_DONE,
     '["write", ["/api/topology"], ["old.gguf"], []]',
     "negative (1.3.691): чтение вышло до ответа на запись и пришло после него — страница держит ответ, за строками не ходит и ничего не решает: "
     "иначе у Маршрутизации, что читает по такту, только что перенесённая строка прыгала бы назад до следующего такта"),
    # Issue #85, stage 3: the board asks with the version it holds; 304 keeps its copy (confirmed now), a new picture replaces it.
    ("refresh_asks_with_the_held_version",
     'st.setState({ config: {}, models: [], modelsStamp: "s2" }); ' + _REFRESH_SETUP +
     ' globalThis.__held = { proxies: [], clients: [], routers: [], assignments: {}, modelsStamp: "s2", stateVersion: "e-7", time: 5, nodes: [], hosts: [] };'
     ' st.setTopology(globalThis.__held); globalThis.__realFetch = globalThis.fetch; globalThis.__asked = []; globalThis.__answers = ['
     ' () => new Response(null, { status: 304 }),'
     ' () => new Response(JSON.stringify({ changesSince: "e-7", stateVersion: "e-8", time: 1_700_000_100, nodes: [], cells: {}, hosts: [], parts: { modelsStamp: "s2", proxies: [{ id: "p1" }] },'
     ' removedParts: [], order: { nodes: [], cells: {}, hosts: [] } }), { status: 200, headers: { "content-type": "application/json" } })];'
     ' globalThis.fetch = async (path, opts = {}) => { if (String(path).startsWith("/api/topology")) { globalThis.__asked.push(String(path) + "|" + ((opts.headers || {})["If-None-Match"] || ""));'
     ' return globalThis.__answers.shift()(); } return globalThis.__realFetch(path, opts); };',
     'await (async () => { try { await m.refreshTopology(); const kept = st.topology === globalThis.__held; const confirmed = st.topology.time > 5;'
     ' await m.refreshTopology();'
     ' return [globalThis.__asked, kept, confirmed, st.topology === globalThis.__held, st.topology.stateVersion, st.topology.modelsStamp, st.topology.proxies]; }'
     ' finally { globalThis.fetch = globalThis.__realFetch; Object.defineProperty(document, "activeElement", { configurable: true, writable: true, value: undefined });'
     ' delete globalThis.__fetchReply["/api/topology"]; delete globalThis.__fetchReply["/api/models/rows"]; } })()',
     '[["/api/topology?since=e-7|W/\\"e-7\\"", "/api/topology?since=e-7|W/\\"e-7\\""], true, true, false, "e-8", "s2", [{"id": "p1"}]]',
     "the board asks what changed since the version it holds (?since= and If-None-Match); 304 — the page keeps its copy, confirmed now; "
     "changes — the page's picture is its copy with them laid over (TopologyMerge), a new object with the new version"),
]

# Issue #377: the cell editor's aside says what the cell has saved from the cell's row of the board, and the board's reading is what moves that row
# — so the reading that landed tells the editor's form to follow it (CellForm.followBoard; what the form then draws is pinned in
# scripts/test_js_remote_cells.py). «Apply» is the moment the operator's hands are in the editor: a field of it may hold the focus, and a focused field
# holds the board's drawing back (topologyInteractionActive) — the aside is not the board, and follows all the same. So does the Settings tab (issue
# #652): what a process runs is known from the readings, and the line «saved, after the restart» goes with the process, drawing or no drawing. And so does the
# note of the assembly shown (issue #764): the caret in it holds the drawing back, and somebody else may have saved another one. The two pins below hold the
# drawing back the way the refresh pins above do, with a spy where each method stands.
_FOLLOW_SPY = (
    ' const rc = await import(pathToFileURL(process.env.JS_ROOT + "/remote-cells.js").href); globalThis.__followed = 0;'
    ' rc.CELL_FORM.followBoard = () => { globalThis.__followed += 1; return true; };'
    ' const cs = await import(pathToFileURL(process.env.JS_ROOT + "/cell-settings.js").href); globalThis.__settings = [];'
    ' cs.CELL_SETTINGS.followBoard = (doc) => { globalThis.__settings.push(doc === document); };'
    ' const cd = await import(pathToFileURL(process.env.JS_ROOT + "/cell-details-control.js").href); globalThis.__noted = [];'
    ' cd.CELL_DETAILS.followNote = (doc) => { globalThis.__noted.push(doc === document); };')
_FOLLOW_DONE = (
    ' finally { delete rc.CELL_FORM.followBoard; delete cs.CELL_SETTINGS.followBoard; delete cd.CELL_DETAILS.followNote; Object.defineProperty(document, "activeElement", { configurable: true, writable: true, value: undefined });'
    ' delete globalThis.__fetchReply["/api/topology"]; delete globalThis.__fetchReply["/api/models/rows"]; } })()')
PINS += [
    ("a_reading_that_landed_tells_the_cell_editor_to_follow_the_board",
     'st.setState({ config: {}, models: [], modelsStamp: "s2" }); ' + _REFRESH_SETUP + _FOLLOW_SPY,
     'await (async () => { try { await m.refreshTopology(); await m.refreshTopology(); return [globalThis.__followed, globalThis.__settings, globalThis.__noted]; }' + _FOLLOW_DONE,
     '[2, [true, true], [true, true]]',
     "defect-history #377: after «Apply» the «Current command» of a cell's window kept the old line until the page was reloaded — the board was read and the "
     "editor's form did not listen; now every reading that lands tells the form to follow the board, also while a focused field holds the board's "
     "drawing back (as in these pins); and it tells the Settings tab, which drops the line of what waits for a restart once another process runs (#652), and the "
     "note of the assembly shown, which says what somebody else has saved over the one being typed (#764)"),
    ("an_outdated_reading_is_not_followed",
     'st.setState({ config: {}, models: [], modelsStamp: "s1" }); ' + _REFRESH_SETUP + _FOLLOW_SPY,
     'await (async () => { try { const way = m.refreshTopology(); st.setTopology({ of: "write" }); await way;'
     ' return [globalThis.__followed, globalThis.__settings, globalThis.__noted, st.topology.of]; }' + _FOLLOW_DONE,
     '[0, [], [], "write"]',
     "negative: a reading left before the answer to a write and came after it — the page does not apply it, and the editor follows what the page holds, "
     "not that reading"),
]

# Issue #750: a part of a machine's page written in place leaves the settings' own fields (one node, moved and never copied) out of the page. What the writing
# is given puts them back before the list stands where it was scrolled to (machine-models.js `patchBuild`).
PINS += [
    ("a_part_of_the_machine_page_written_in_place_gets_the_settings_fields_back",
     'const mh = await import(pathToFileURL(process.env.JS_ROOT + "/machine-head.js").href); const cs = await import(pathToFileURL(process.env.JS_ROOT + "/cell-settings.js").href);'
     ' const card = { dataset: { nodeId: "box" } }, part = { querySelectorAll: () => [], querySelector: () => null }, was = document.querySelector; let back = 0;'
     ' st.setTopology({ ...st.topology, nodes: [{ id: "box", role: "host", gpus: [], servers: [] }] });'
     ' document.querySelector = (one) => (one === ".node-card.machine-page" ? card : null); cs.CELL_SETTINGS.mounted = () => { back += 1; };'
     ' mh.MACHINE_HEAD_LIVE.patch = (root, head, bind) => { const before = back; bind(part); globalThis.__given = [root === card, back - before]; };',
     '(() => { try { m.patchMachinePage(); return globalThis.__given; } finally { document.querySelector = was; delete cs.CELL_SETTINGS.mounted; delete mh.MACHINE_HEAD_LIVE.patch; } })()',
     '[true, 1]',
     "a plan laid between two readings writes a machine's page in place: the settings' fields, open in the second half, go back into the part that was written"),
]

PINS += [
    # 2026-10-12: Routing is the pools' board — what it draws is structure, moved from any page.
    ("fingerprint_follows_the_pools_board",
     'st.setTopology({ ...st.topology, proxies: [{ port: 23001, kind: "consumer", deny: [], models: ["S"] }],'
     ' entryModels: ["S"], denyChoices: { pools: [{ key: "pool:std", name: "S" }], models: [{ key: "model:srv:22008", name: "C", source: "host:h", runs: true }], sources: ["host:h"] },'
     ' liveCatalog: [{ id: "C", pool: "live:srv:22008", runs: true, output: "srv:22008" }], entryMove: null,'
     ' pools: [{ id: "std", name: "S", steps: [{ id: "r1", kind: "output", output: "srv:22008" }] }],'
     ' modelLevels: { set: {} }, poolsRuntime: { available: true, pools: { std: { selectedStepId: "r1", decidedAt: 1, steps: [] } } } });',
     '(() => { const fp = () => m.topologyStructureFingerprint(); const moved = (change) => { const before = fp(); change(); return fp() !== before; };'
     ' const top = st.topology; globalThis.ROUTER_STANDALONE = true;'
     ' try { return [moved(() => { top.proxies[0].deny = ["pool:std"]; }), moved(() => { top.proxies[0].models = ["S", "E"]; }),'
     ' moved(() => { top.entryModels = ["S", "C"]; }), moved(() => { top.liveCatalog[0].runs = false; }), moved(() => { top.denyChoices.models[0].runs = false; }),'
     ' moved(() => { top.entryMove = { clients: [], sets: [], sees: 2, twins: [{ id: "c", name: "C", where: "h" }] }; }), moved(() => { top.entryModels = null; }),'
     ' moved(() => { top.pools[0].steps[0].output = "srv:22009"; }),'
     ' moved(() => { top.modelLevels = { set: { sub: { m: { stopAt: { "18000": 20 } } } } }; }), moved(() => { top.addedModels = { sub: ["m"] }; }),'
     ' moved(() => { top.poolsRuntime.pools.std.selectedStepId = ""; }), moved(() => { top.poolsRuntime.pools.std.decidedAt = 99; }),'
     ' moved(() => { top.proxies[0].calls = [{ pool: "std", count: 5, last: 9 }]; }),'
     ' (() => { globalThis.ROUTER_STANDALONE = false; return moved(() => { top.poolsRuntime.pools.std.selectedStepId = "r1"; }); })()]; }'
     ' finally { delete globalThis.ROUTER_STANDALONE; } })()',
     '[true,true,true,true,true,true,true,true,true,true,true,false,false,false]',
     "Маршрутизация перерисовывается, когда клиенту запретили или разрешили что-то, у клиента сменились модели, сменилось то, что видит клиент без "
     "запретов, модель напрямую запустилась или встала, пришло окно переезда (1.3.675), чтение не сделано (не «пусто»), строка сменила выход, задан "
     "уровень модели, у аккаунта добавлена или убрана модель (2026-10-12), прокси выбрал другую строку; negative: время решения прокси меняется с "
     "каждым запросом — не структура; вызовы клиента за три дня тоже растут с каждым запросом — их читает закреплённый путь, а не перестройка "
     "страницы; на главной доске решение прокси не перестраивает страницу"),
    ("fingerprint_follows_a_clients_errors",
     'st.setTopology({ ...st.topology, proxies: [{ port: 23001, kind: "consumer", set: "chat" }] });',
     '(() => { const fp = () => m.topologyStructureFingerprint(); const moved = (change) => { const before = fp(); change(); return fp() !== before; };'
     ' const c = st.topology.proxies[0]; return [moved(() => { c.misses = { items: [], more: 0 }; }),'
     ' moved(() => { c.misses = { items: [{ method: "POST", path: "/api/show", status: 404, count: 1, last: 1 }], more: 0 }; }),'
     ' moved(() => { c.misses.items[0].count = 2; }), moved(() => { c.misses = { ...c.misses, more: 3 }; }),'
     ' moved(() => { c.misses = { items: [{ ...c.misses.items[0] }], more: 3 }; }), moved(() => { delete c.misses; })]; })()',
     '[true,true,true,true,false,true]',
     "Маршрутизация перерисовывает карточку клиента, когда у него новая ошибка, выросло число или пришли ещё (2026-10-12); "
     "нет чтения журнала — это не «ошибок нет»; negative: те же ошибки новым объектом — не новая структура"),
    ("fingerprint_follows_a_pools_window",
     'st.setTopology({ ...st.topology, pools: [{ id: "std", name: "S", steps: [] }] });',
     '(() => { const fp = () => m.topologyStructureFingerprint(); const moved = (change) => { const before = fp(); change(); return fp() !== before; };'
     ' const pool = st.topology.pools[0]; return [moved(() => { pool.window = null; }), moved(() => { pool.window = 272000; }),'
     ' moved(() => { pool.contextLength = "300000"; }), moved(() => { pool.contextAuto = true; }), moved(() => { pool.window = 272000; }),'
     ' moved(() => { delete pool.window; })]; })()',
     '[true,true,true,true,false,true]',
     "Маршрутизация перерисовывается, когда у пула сменилось окно в «Pool settings», переключатель или то, что пул называет клиентам "
     "(2026-10-12) — с этой страницы или с другой; ответа контроллера нет — это не «окна нет»; negative: то же значение — не новая структура"),
    ("fingerprint_follows_the_providers_on_the_board",
     'st.setTopology({ ...st.topology, cloudAccounts: [{ id: "sub", name: "Sub", hasCredential: true }],'
     ' boardProviders: [{ kind: "openai-subscription", accounts: ["sub"] }] });',
     '(() => { const part = () => m.topologyStructureParts().providers; const moved = (change) => { const before = part(); change(); return part() !== before; };'
     ' const top = st.topology; return [moved(() => { top.boardProviders = [...top.boardProviders, { kind: "anthropic", accounts: [] }]; }),'
     ' moved(() => { top.boardProviders = top.boardProviders.slice(0, 1); }), moved(() => { top.boardProviders[0].accounts = ["sub", "sub-2"]; }),'
     ' moved(() => { top.boardProviders = top.boardProviders.map((p) => ({ ...p })); })]; })()',
     '[true,true,true,false]',
     "главная доска перерисовывает облачных провайдеров, когда провайдера поставили на доску или убрали, когда в блок добавили аккаунт "
     "(2026-10-12) — с этой страницы или с другой; negative: тот же список новым объектом — не новая структура"),
    ("fingerprint_follows_the_words_on_the_cells_cards",
     'st.setTopology({ ...st.topology, cellNotes: { "h:1": "mine" }, cellModelNotes: { "h:1": "the model" } });',
     '(() => { const part = () => m.topologyStructureParts().notes; const moved = (change) => { const before = part(); change(); return part() !== before; };'
     ' const top = st.topology; return [moved(() => { top.cellModelNotes = { "h:1": "the model, reworded" }; }), moved(() => { top.cellModelNotes = { ...top.cellModelNotes, "h:2": "another" }; }),'
     ' moved(() => { top.cellModelNotes = {}; }), moved(() => { top.cellNotes = { "h:1": "mine, reworded" }; }), moved(() => { top.cellNotes = {}; }),'
     ' moved(() => { delete top.cellModelNotes; delete top.cellNotes; }), moved(() => { top.cellNotes = {}; top.cellModelNotes = {}; })]; })()',
     '[true,true,true,true,true,false,false]',
     "a comment written on /models (or a cell's note, from another page) redraws the cards that carry it at the next answer, instead of waiting for something "
     "else to rebuild them: reworded, added for another cell, taken away; negative: an answer with no such fields and one with empty ones are the same words (none)"),
    ("fingerprint_follows_the_marks_on_the_models",
     'st.setTopology({ ...st.topology, modelRatings: { a: "like" } });',
     '(() => { const part = () => m.topologyStructureParts().notes; const moved = (change) => { const before = part(); change(); return part() !== before; };'
     ' const top = st.topology; return [moved(() => { top.modelRatings = { a: "dislike" }; }), moved(() => { top.modelRatings = {}; }),'
     ' moved(() => { delete top.modelRatings; })]; })()',
     '[true,true,false]',
     "a like or a dislike set from another tab redraws the cards at the next answer; negative: no marks and an answer without the field are the same (none)"),
    ("fingerprint_follows_the_order_of_the_cards",
     'st.setTopology({ ...st.topology, layout: { clientOrder: ["one", "two"] }, pools: [{ id: "std", name: "Std" }, { id: "eco", name: "Eco" }], proxies: [{ id: "one", kind: "consumer" }, { id: "two", kind: "consumer" }] });',
     '(() => { const moved = (change) => { const before = m.topologyStructureParts(); change(); const now = m.topologyStructureParts(); return Object.keys(now).filter((part) => now[part] !== before[part]); };'
     ' const top = st.topology; return [moved(() => { top.layout = { clientOrder: ["two", "one"] }; }), moved(() => { top.pools = [...top.pools].reverse(); }),'
     ' moved(() => { top.proxies = [...top.proxies].reverse(); }), moved(() => { top.layout = { clientOrder: ["two", "one"] }; })]; })()',
     '[["order"],["order"],[],[]]',
     "#772: пулы или клиентов переставили в другом окне — доска рисуется заново: части отпечатка отсортированы, порядок стоит в нём отдельно; negative: порядок записей в файле "
     "клиентов карточек не двигает, и тот же порядок — та же доска"),
    ("fingerprint_parts_are_named_in_one_place",
     'st.setTopology({ ...st.topology, nodes: [{ id: "h1", online: true }] });',
     '[Object.keys(m.topologyStructureParts()),'
     ' Object.values(m.topologyStructureParts()).join("||") === m.topologyStructureFingerprint(),'
     ' (() => { const saved = st.topology; st.setTopology(null);'
     ' try { return [m.topologyStructureParts(), m.topologyStructureFingerprint()]; } finally { st.setTopology(saved); } })()]',
     '[["clients", "hosts", "nodeSrv", "gpus", "engines", "prox", "entry", "cloud", "levels", "providers", "decided", "llamaVer", "notes", "models",'
     ' "loads", "falls", "view", "pendingCells", "modals", "who", "order"], true, [{}, ""]]',
     "defect-history: window.__fpDebug называл части своим списком, без hosts и engines, — каждая часть после "
     "clients печаталась под именем соседки; теперь имена и порядок — сами части, и отпечаток — их склейка; "
     "boundary: топологии нет — частей нет, отпечаток пустой"),
    ("fingerprint_follows_the_loads_that_failed",
     'st.setTopology({ ...st.topology, nodes: [{ id: "h1", online: true }] });',
     '(() => { const part = () => m.topologyStructureParts().loads; const moved = (change) => { const before = part(); change(); return part() !== before; };'
     ' const node = st.topology.nodes[0]; const failed = (at) => [{ file: "M/o/F16/m.gguf", runner: "llama-server", at }];'
     ' return [moved(() => { node.loadFailures = failed(5); }), moved(() => { node.loadFailures = failed(9); }), moved(() => { delete node.loadFailures; }),'
     ' moved(() => { node.loadFailures = []; }), moved(() => { node.llamaUpdate = { running: true }; })]; })()',
     '[true,true,true,false,false]',
     "issue #155: a load remembered, remembered again and lifted rebuilds the cards — a lift by a run that loaded changes no phase; "
     "negative: no field and an empty list are the same (none), and another word of the machine is no load"),
    # Issue #764: a start that failed twice in a row stands in the same phase, and the page kept the reason of the first: the phase was all the fingerprint knew.
    ("fingerprint_follows_the_words_of_a_failure",
     'const { BOARD_VIEW } = await import(pathToFileURL(process.env.JS_ROOT + "/board-view.js").href); BOARD_VIEW.machine = "h1";'
     ' const FELL = (over, crash) => ({ cellId: "c1", port: null, model: "m", phase: "error", lastError: "out of memory", crash: { count: 1, at: "T1", reason: "out of memory", tail: "l1", ...crash }, ...over });'
     ' let last = m.topologyStructureFingerprint(); const told = (servers, node = {}) => { st.setTopology({ ...st.topology, nodes: [{ id: "h1", online: true, servers, ...node }] }); const was = last; last = m.topologyStructureFingerprint(); return last !== was; };'
     ' const other = { lastError: "unknown architecture" }, second = { count: 2, at: "T2", reason: "unknown architecture", tail: "l2" }, ran = FELL({ phase: "running", lastError: "", crash: null }), refused = { error: "no place", key: "onDemandStartAfterFall" };'
     ' globalThis.__told = { first: told([FELL()]), again: told([FELL()]), other: told([FELL(other, second)]), later: told([FELL(other, { ...second, at: "T3" })]), counted: told([FELL(other, { ...second, at: "T3", count: 3 })]),'
     ' refused: told([FELL(other, { ...second, at: "T3", count: 3, refused })]), started: told([ran]), runs: told([ran]), anew: told([FELL({}, { at: "T9" })]), silent: told([FELL({}, { at: "T9" })], { online: false }) };'
     ' const two = (one, other) => told([FELL({ lastError: one }), FELL({ cellId: "c2", lastError: other })], { online: false }); two("a", "b"); __told.swapped = two("b", "a");'
     ' __told.elsewhere = ["h2", "", null].map((machine) => { BOARD_VIEW.machine = machine; told([FELL()], { online: false }); return told([FELL(other, second)], { online: false }); });',
     '__told',
     '{"first": true, "again": false, "other": true, "later": true, "counted": true, "refused": true, "started": true, "runs": false, "anew": true, "silent": true, "swapped": true, "elsewhere": [false, false, false]}',
     "issue #764: первый сбой, второй с другой причиной, та же причина позже, ещё одно падение, отказ поднимать дальше, удачный запуск, снова сбой, машина замолчала, две сборки поменялись причинами — каждый раз страница рисуется "
     "сама; negative: тот же отчёт ещё раз ничего не двигает; страница другой машины, главная доска и «Маршрутизация» из-за чужой причины заново не рисуются: первым её негде показать, "
     "третья пишет её на месте"),
    # Issue #760: with an assembly shown, the catalogue's answer writes the launch block alone (#694), and the list of models went on naming an engine by its id until something else moved.
    ("fingerprint_sees_what_the_catalogue_says_of_the_engines",
     'const { BOARD_VIEW } = await import(pathToFileURL(process.env.JS_ROOT + "/board-view.js").href); const { MACHINE_BUILD } = await import(pathToFileURL(process.env.JS_ROOT + "/machine-build.js").href);'
     ' const LINE = (over) => [{ id: "lineengine", name: "Threadworks", icon: "🧵", note: "Set up by hand.", ...over }], held = MACHINE_BUILD.engineCatalog;'
     ' const moved = (was, now) => { const [a, b] = [was, now].map((engines) => { MACHINE_BUILD.engineCatalog = engines; return m.topologyStructureFingerprint(); }); return a !== b; };'
     ' const each = () => [moved(null, LINE()), moved(LINE(), LINE({ name: "Other" })), moved(LINE(), LINE({ note: "New." })), moved(LINE(), LINE({ icon: "🪡" })), moved(LINE(), LINE({ iconImage: "data:image/png;base64,AA==" })), moved(LINE(), [...LINE(), { id: "next" }]), moved(LINE(), LINE()), moved(null, null), moved(undefined, null)];'
     ' globalThis.__engines = ["h1", null].map((machine) => { BOARD_VIEW.machine = machine; return each(); }); MACHINE_BUILD.engineCatalog = held; BOARD_VIEW.machine = null;',
     '__engines',
     '[[true, true, true, true, true, true, false, false, false], [false, false, false, false, false, false, false, false, false]]',
     "issue #760: каталог движков пришёл или сказал новое — имя, заметку, значок, ещё один движок, — и страница машины рисуется с ним на следующем опросе; "
     "negative: тот же каталог и непрочитанный каталог ничего не двигают, а главная доска списка моделей не рисует и от каталога не зависит"),
    ("fingerprint_ignores_what_moves_under_a_failure",
     'const { BOARD_VIEW } = await import(pathToFileURL(process.env.JS_ROOT + "/board-view.js").href); BOARD_VIEW.machine = "h1";'
     ' const row = (now) => ({ cellId: "c1", port: 22001, model: "m", phase: "warming", crash: { count: 2, at: "T2", reason: "r", tail: "l", retryTry: 3 }, genTps: now, promptTps: now, ramBytes: now, readBytes: now, readBytesPerSec: now, downloadedBytes: now,'
     ' ctxUsed: now, requestsProcessing: now, ageSeconds: now, memory: { chargeBytes: now }, status: { phase: "warming", progressNote: `loading ${now}`, lastError: { detail: "r", tail: "l" } } });'
     ' const fp = (now) => { st.setTopology({ ...st.topology, nodes: [{ id: "h1", online: true, ageSeconds: now, servers: [row(now)] }] }); return m.topologyStructureFingerprint(); }; globalThis.__still = [fp(1) === fp(2), fp(2) === fp(3)]; BOARD_VIEW.machine = null;',
     '__still',
     '[true, true]',
     "negative (issue #764): упавшую модель поднимают снова, и с каждым опросом у неё другие байты, скорость, память, возраст отчёта и слова о ходе запуска — страница из-за них не рисуется заново"),
]

# Model servers is one list of machines and cloud providers in the operator's order
# (server-order.js, 2026-10-04). Routing's Models column is built in that order, so
# the order is structure; the board must not be rebuilt under a card in the air. The
# order is module state that outlives a pin: each pin starts it empty and leaves it so.
_SO_FRESH = ('globalThis.__so = (await import(pathToFileURL(process.env.JS_ROOT + "/server-order.js").href)).SERVER_ORDER;'
             ' Object.assign(globalThis.__so, { held: { order: [], rev: -1 }, shown: null, dragging: null, target: null });')
_SO_DONE = 'Object.assign(globalThis.__so, { held: { order: [], rev: -1 }, shown: null, dragging: null, target: null });'
# #769: the machine the caravan itself stands on. Its own reboot kills the request, so an order with no answer reads as given; a refusal was read so too, and the page
# said «Reboot sent» of a machine nobody rebooted. The board is drawn whole here, and the machine's menu is pressed.
_POWER = r"""await (async () => { const said = {}, held = [globalThis.__fields, globalThis.__fetchReply, st.topology], press = async (id, path, reply) => {
    globalThis.__fetchReply = { ...globalThis.__fetchReply, [path]: reply }; const listeners = [], attr = path.endsWith("reboot") ? "data-reboot-host" : "data-poweroff-host";
    const button = { dataset: {}, getAttribute: (name) => (name === attr ? id : null), addEventListener: (_, fn) => listeners.push(fn) };
    const box = () => ({ innerHTML: "", hidden: false, dataset: {}, style: {}, classList: { add() {}, remove() {}, toggle() {} }, addEventListener() {}, setAttribute() {}, querySelector: () => null,
      querySelectorAll: (sel) => (sel === `[${attr}]` ? [button] : []) });
    globalThis.__fields = { topologyLlamaServers: box(), topologyProxies: box(), toast: { textContent: "", classList: { add() {}, remove() {} } } };
    st.setTopology({ proxies: [], clients: [], routers: [], assignments: {}, nodes: [{ id: "home", controllerMachine: true }, { id: "other" }], hosts: [] });
    m.renderTopology(); for (const fn of listeners) await fn({ stopPropagation() {} }); return globalThis.__fields.toast.textContent; };
  const refused = { __status: 409, error: "the caravan did not read its settings" }, cut = () => { throw new TypeError("Failed to fetch"); };
  for (const path of ["/api/host/reboot", "/api/host/poweroff"]) said[path.slice(10)] = [await press("home", path, refused), await press("home", path, cut), await press("other", path, refused), await press("other", path, cut)];
  delete globalThis.__stubReturns["dialogs.appConfirmTyped"]; [globalThis.__fields, globalThis.__fetchReply] = held; st.setTopology(held[2]); return said; })()"""
PINS += [
    ("a_refused_reboot_of_the_caravans_own_machine_is_no_reboot",
     'globalThis.__stubReturns = { ...(globalThis.__stubReturns || {}), "dialogs.appConfirmTyped": async () => true };',
     _POWER, json.dumps({"reboot": ["the caravan did not read its settings", "Reboot sent to home — it will be back in a minute or two", "the caravan did not read its settings", "The caravan did not answer"],
                         "poweroff": ["the caravan did not read its settings", "Power off sent to home — it will not come back on its own", "the caravan did not read its settings", "The caravan did not answer"]}),
     "Караван отказал в перезагрузке и в выключении своей машины — видны слова отказа, а не «отправлено»; negative: ответа нет вовсе — его машина и вправду уходит, и «отправлено» "
     "верно; о чужой машине обрыв связи — это обрыв"),
]
# #792: the drawer of a machine's builds is drawn with the whole page too, and the emoji of its rows and the window over them have to hear of it: the lane is written by then.
_DRAWER_TOLD = r"""await (async () => { const at = (name) => import(pathToFileURL(process.env.JS_ROOT + name).href), { BOARD_VIEW } = await at("/board-view.js"), { MachineBuildsPanel } = await at("/machine-builds-panel.js");
  const held = [globalThis.__fields, st.topology, MachineBuildsPanel.settled], told = [];
  const box = () => ({ innerHTML: "", hidden: false, dataset: {}, style: {}, classList: { add() {}, remove() {}, toggle() {} }, addEventListener() {}, setAttribute() {}, querySelector: () => null, querySelectorAll: () => [] });
  const drawn = (machine) => { BOARD_VIEW.machine = machine; globalThis.__fields = { topologyLlamaServers: box(), topologyProxies: box(), toast: box() }; m.renderTopology(); return told.splice(0); };
  MachineBuildsPanel.settled = (root) => told.push([root === document, globalThis.__fields.topologyLlamaServers.innerHTML !== ""]);
  st.setTopology({ proxies: [], clients: [], routers: [], assignments: {}, nodes: [], hosts: [] }); const said = [drawn("h1"), drawn(null)];
  BOARD_VIEW.machine = null; [globalThis.__fields, , MachineBuildsPanel.settled] = held; st.setTopology(held[1]); return said; })()"""
PINS += [
    ("the_drawer_of_builds_hears_of_the_whole_drawing",
     '', _DRAWER_TOLD, '[[[true, true]], []]',
     "страница машины нарисована целиком: ящик «Сборки» узнаёт об этом один раз и после того, как полоса записана; negative: на главной доске ящика нет"),
]
# #769: the lane of the clients while their file does not read. The entry's address stands among the consumers' cards (consumers.js), and "waiting for clients" under them.
_CLIENTS_LANE = r"""(() => { const held = [globalThis.__fields, st.topology];
  const box = () => ({ innerHTML: "", hidden: false, dataset: {}, style: {}, classList: { add() {}, remove() {}, toggle() {} }, addEventListener() {}, setAttribute() {}, querySelector: () => null, querySelectorAll: () => [] });
  const lane = (unreadLists) => { globalThis.__fields = { topologyLlamaServers: box(), topologyProxies: box(), topologyClients: box(), toast: box() };
    st.setTopology({ proxies: [], clients: [], routers: [], assignments: {}, nodes: [], hosts: [], unreadLists }); m.renderTopology(); const html = globalThis.__fields.topologyClients.innerHTML;
    return [(html.match(/data-t="unread-list" data-t-id="(\w+)"/) || [])[1] || "", html.includes('<div class="topology-muted">'), m.topologyStructureFingerprint()]; };
  const left = (known) => ({ clients: { known, params: { file: "agent-proxies.json", why: "a comma too many" } } });
  const all = [lane(undefined), lane(left(false)), lane(left(true))]; [globalThis.__fields] = held; st.setTopology(held[1]);
  return { lanes: all.map(([list, waits]) => [list, waits]), drawings: new Set(all.map((one) => one[2])).size }; })()"""
# #787, Б26: whose page it is, in the lane of the clients: its head's «＋», the «✎» of a client with several agents, and what an empty lane says.
_LANE_OF = r"""(() => { const held = [globalThis.__fields, st.topology, st.ui.accountRole];
  const box = () => ({ innerHTML: "", hidden: false, dataset: {}, style: {}, classList: { add() {}, remove() {}, toggle() {} }, addEventListener() {}, setAttribute() {}, querySelector: () => null, querySelectorAll: () => [] });
  const lane = (role, clients) => { st.ui.accountRole = role; globalThis.__fields = { topologyLlamaServers: box(), topologyProxies: box(), topologyClients: box(), topologyClientAddBtn: box(), toast: box() };
    st.setTopology({ proxies: [], clients, routers: [], assignments: {}, nodes: [], hosts: [] }); m.renderTopology(); return globalThis.__fields; };
  const seen = (role) => { const two = lane(role, [CLIENT({ agents: [{ id: "a1" }, { id: "a2" }] })]), html = two.topologyClients.innerHTML, none = lane(role, []).topologyClients.innerHTML;
    return [!two.topologyClientAddBtn.hidden, html.includes('data-client-rename="c1"'), html.includes("<strong>C</strong>"), (none.match(/<div class="topology-muted">([^<]*)/) || [])[1]]; };
  const all = ["admin", "viewer", "", undefined].map(seen); [globalThis.__fields] = held; st.setTopology(held[1]); st.ui.accountRole = held[2]; return all; })()"""


# #787: the browser's tab says what the head of the page says. A machine's page has its machine's name there, and that is no word of a language.
_MACHINE_TAB = r"""await (async () => { const { BOARD_VIEW } = await import(pathToFileURL(process.env.JS_ROOT + "/board-view.js").href);
  const held = [globalThis.__fields, st.topology, document.querySelector, BOARD_VIEW.machine], said = [];
  globalThis.__stubReturns = { ...(globalThis.__stubReturns || {}), "llama-edit.runnerRegistry": () => [] };
  const box = () => ({ innerHTML: "", hidden: false, dataset: {}, style: {}, classList: { add() {}, remove() {}, toggle() {} }, addEventListener() {}, setAttribute() {}, querySelector: () => null, querySelectorAll: () => [] });
  for (const machine of ["h1", "gone-7", null]) {
    const head = { textContent: "Main board", key: "boardPageName", removeAttribute(name) { if (name === "data-i18n") this.key = null; } };
    globalThis.__fields = { topologyLlamaServers: box(), topologyProxies: box(), toast: box() }; document.title = "as it was"; BOARD_VIEW.machine = machine;
    document.querySelector = (sel) => (sel === ".page-title" ? head : null);
    st.setTopology({ proxies: [], clients: [], routers: [], assignments: {}, nodes: [{ id: "h1", name: "alpha-pc", servers: [], gpus: [] }], hosts: [] });
    m.renderTopology();
    said.push([head.textContent, document.title, head.key]); }
  delete globalThis.__stubReturns["llama-edit.runnerRegistry"]; [globalThis.__fields, , document.querySelector, BOARD_VIEW.machine] = held; st.setTopology(held[1]); return said; })()"""
PINS += [
    ("a_viewer_s_lane_has_no_button_the_caravan_would_refuse",
     '', _LANE_OF,
     json.dumps([[True, True, True, "No clients yet — add one with "], *[[False, False, True, "None yet."]] * 3], ensure_ascii=False),
     "полоса клиентов у гостя (#787): «＋» в шапке и «✎» у имени нет, имя видно, а пустая полоса говорит «пока нет», не зовя нажать «＋»; пока не сказано, кто смотрит, — то же; "
     "negative: у администратора обе кнопки и прежние слова"),
    ("clients_nobody_read_are_not_waited_for",
     '', _CLIENTS_LANE,
     json.dumps({"lanes": [["", True], ["clients", False], ["clients", True]], "drawings": 3}),
     "файл клиентов не прочитан: в полосе слова о файле, а не «ждём клиентов»; файл испортился, починился — полоса перерисовывается; negative: файл прочитан — прежние слова; "
     "последний прочитанный список и вправду был пуст — под словами о файле прежние слова"),
    ("the_tab_of_a_machines_page_says_its_machine",
     '', _MACHINE_TAB, json.dumps([["alpha-pc", "alpha-pc — Lama Caravan", None], ["gone-7", "gone-7 — Lama Caravan", None], ["Main board", "as it was", "boardPageName"]]),
     "страница машины называет её в заголовке и во вкладке, и смена языка имени не трогает: ключа у заголовка больше нет (#787); машины, которой на доске нет, — именем из адреса; "
     "negative: у главной доски заголовок и вкладка остаются за языком"),
    ("lane_switch_counts_by_board",
     '',
     '[m.laneSwitchCounts({ clients: [{ agents: [1, 2] }, { agents: [3] }], hosts: [{}, {}] }, { isMachine: false }),'
     ' m.laneSwitchCounts({ hosts: [{}, {}] }, { isMachine: true }), m.laneSwitchCounts(null, { isMachine: false })]',
     '[{"clients":3,"cells":0},{"clients":0,"cells":2},{"clients":0,"cells":0}]',
     "⊟ ячеек — только там, где ячейки нарисованы: в окне машины; negative: главная доска ячеек не рисует — счёт 0, "
     "и переключатель прячется (раньше считал машины и стоял без дела, 2026-10-11); нет сведений — ноль, а не падение"),
    ("server_order_is_structure",
     _SO_FRESH,
     '(() => { const so = globalThis.__so; try {'
     ' st.setTopology({ ...st.topology, layout: { serverOrder: ["cloud:p", "node:a"], serverOrderRev: 2 } }); so.read(st.topology);'
     ' const a = m.topologyStructureParts().order, fa = m.topologyStructureFingerprint();'
     ' st.setTopology({ ...st.topology, layout: { serverOrder: ["cloud:p", "node:a"], serverOrderRev: 2 } }); so.read(st.topology);'
     ' const same = m.topologyStructureFingerprint() === fa;'
     ' st.setTopology({ ...st.topology, layout: { serverOrder: ["node:a", "cloud:p"], serverOrderRev: 3 } }); so.read(st.topology);'
     ' return [a, same, m.topologyStructureParts().order, m.topologyStructureFingerprint() !== fa]; } finally { ' + _SO_DONE + ' } })()',
     '["cloud:p,node:a||", true, "node:a,cloud:p||", true]',
     "порядок карточек Model servers — часть структуры: новый порядок (с этой страницы или с другой) перестраивает "
     "панель «Серверы» Маршрутизации, которая собрана в этом порядке; negative: тот же порядок на следующем опросе — нет"),
    ("server_order_is_read_before_the_update_decides",
     _SO_FRESH + ' globalThis.__ae = document.activeElement; document.activeElement = { matches: () => true, closest: () => null };',
     '(() => { const so = globalThis.__so; try {'
     ' st.setTopology({ ...st.topology, layout: { serverOrder: ["cloud:p", "node:a"], serverOrderRev: 1 } });'
     ' m.applyTopologyUpdate(); return so.current(); }'
     ' finally { document.activeElement = globalThis.__ae; ' + _SO_DONE + ' } })()',
     '["cloud:p", "node:a"]',
     "опрос берёт порядок из топологии до решения о перерисовке — иначе отпечаток считался бы по старому порядку "
     "и Маршрутизация ждала бы следующего изменения; взят и тогда, когда перерисовка отложена (фокус в поле)"),
    ("fingerprint_sees_an_opened_cache_fold",
     '',
     'await (async () => { const mc = await import(pathToFileURL(process.env.JS_ROOT + "/model-cache.js").href);'
     ' const open = mc.ModelCacheLine.cacheOffOpen; open.clear(); try {'
     ' const OFF = (id) => ({ id, online: true, scoutVersion: "2.48.0", modelCache: { keep: 1, off: true, through: true, managedBytes: 0 } });'
     ' const ON = (id) => ({ id, online: true, scoutVersion: "2.48.0", modelCache: { keep: 1, off: false, managedBytes: 0 } });'
     ' st.setTopology({ ...st.topology, nodes: [OFF("h1"), ON("h2")] }); const shut = m.topologyStructureFingerprint();'
     ' open.add("h1"); const opened = m.topologyStructureFingerprint(); const again = m.topologyStructureFingerprint();'
     ' open.add("h2"); const onToo = m.topologyStructureFingerprint();'
     ' open.delete("h1"); open.delete("h2"); const back = m.topologyStructureFingerprint();'
     ' return [opened !== shut, again === opened, onToo === opened, back === shut]; } finally { open.clear(); } })()',
     '[true, true, true, true]',
     "issue #125: стрелка свёрнутого блока выключенного кэша двигает отпечаток доски, и перерисовка, которую она просит, "
     "рисует блок открытым вместе с «Изменить…» библиотеки; negative: тот же набор на следующем опросе — не перерисовывается; "
     "у включённого кэша стрелки нет, и набор ничего не двигает; свёрнут обратно — отпечаток прежний"),
]

_fail = []


def check(cond, msg):
    print(("  ok  " if cond else " FAIL ") + msg)
    if not cond:
        _fail.append(msg)


def main():
    # The floor catches a list cut short by accident, so it follows the list: 16
    # since the host card's seven pins went with the card (2026-09-24), the
    # host's liveness came to the fingerprint and the live patch as three, and
    # the scout's version as one more; 18 since a field that survives the
    # render stopped holding it back; 20 since autostart came to the print.
    if len(PINS) < 20:
        print(f"js topology-render FAILED: всего {len(PINS)} пинов — снимок урезан")
        return 1
    node = find_node()
    if node is None:
        print("js topology-render: SKIPPED — node не найден: " + ", ".join(node_search_paths()))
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
    path = ROOT / "scripts" / ".probe_js_topology_render.tmp.mjs"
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
        print(f"js topology-render FAILED: node вышел с кодом {run.returncode}")
        return 1
    both = json.loads(run.stdout.strip().splitlines()[-1])
    got, rev = both["out"], both["rev"]
    print("перерисовка доски:")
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
    print(f"js topology-render OK: настоящий модуль в node, {len(PINS)} пинов отпечатка значениями")
    return 0


if __name__ == "__main__":
    sys.exit(main())
