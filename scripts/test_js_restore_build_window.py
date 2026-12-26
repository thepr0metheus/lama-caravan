#!/usr/bin/env python3
"""static/js/restore-build-window.js — the question before a machine goes back to an earlier build of llama.cpp: always a machine's build, never the controller's own (#428)."""
import json
import sys

from _js_pins import run


def said(value):
    return json.dumps(value, ensure_ascii=False)


PREAMBLE = r"""
import "./_js_globals.mjs";
import { pathToFileURL } from "node:url";
const at = (name) => pathToFileURL(process.env.JS_ROOT + name).href;
const st = await import(at("/state.js"));
const { RestoreBuildWindow } = await import(at("/restore-build-window.js"));
const { t } = await import(at("/i18n.js"));
const { Page, seen } = await import("./_js_dom.mjs");
let page;
const F = (id) => page.getElementById(id);
const settle = async () => { for (let i = 0; i < 3; i++) await new Promise((r) => setImmediate(r)); };
const calls = () => globalThis.__fetchCalls.map((c) => [c.path, JSON.parse(c.body)]);
const reset = () => {
  page = new Page('<div id="confirmOverlay" hidden><b id="confirmTitle"></b><p id="confirmText"></p><div id="confirmMeta" hidden></div><code id="confirmPath"></code><button id="confirmDelete"></button></div><p id="toast"></p>');
  globalThis.document.getElementById = (id) => page.getElementById(id);
  globalThis.__shut = 0;
  globalThis.__stubReturns = { "dialogs.settleAppConfirm": (agreed) => { globalThis.__shut += agreed === false ? 1 : 100; } };
  globalThis.__fetchCalls.length = 0; globalThis.__fetchReply = {}; st.ui.pendingConfirm = null;
  st.setState({ ...st.state, llamaCpp: { version: "version: 9999 (ctl)" } });
};
const BOX = { hostId: "box-a", name: "Box A", version: "version: 9947 (abc)" };
"""

PINS = [
    ("asks", "", "(() => { new RestoreBuildWindow({ id: 'b2', version: 'version: 9900 (def)' }, BOX).open(); return [F('confirmOverlay').hidden, seen(F('confirmMeta')).includes('b9947 (abc) · Box A'), seen(F('confirmMeta')).includes('b9900 (def)'), "
     "seen(F('confirmMeta')).includes('9999'), F('confirmPath').textContent, F('confirmText').textContent === `${t('restoreBuildText')} ${t('restoreBuildRecoveryHost')}`, calls()]; })()",
     said([False, True, True, False, "b2", True, []]), "окно говорит, какая сборка той машины сменится какой и что останется, если и она не годится; до согласия никого не спрашивают"),
    ("does", "", "await (async () => { new RestoreBuildWindow({ id: 'b2', version: 'version: 9900 (def)' }, BOX).open(); await st.ui.pendingConfirm(); await settle(); return [calls(), globalThis.__shut, F('toast').textContent === t('llamaSuspectRestoring')]; })()",
     said([[["/api/fleet/llama-restore", {"hostId": "box-a", "id": "b2"}]], 1, True]), "согласились: окно закрыто, сборку возвращает скаут той машины"),
    ("refused", "globalThis.__fetchReply['/api/fleet/llama-restore'] = { __status: 502, error: 'scout at 10.0.0.5 did not answer' };",
     "await (async () => { new RestoreBuildWindow({ id: 'b2' }, { hostId: 'box-a', version: '' }).open(); const from = seen(F('confirmMeta')); await st.ui.pendingConfirm(); await settle(); return [from.includes('? · box-a'), from.includes('b2'), calls().length, F('toast').textContent]; })()",
     said([True, True, 1, "scout at 10.0.0.5 did not answer"]), "скаут не ответил: причина словами, повторов нет; версия машины не названа — «?»"),
]

if __name__ == "__main__":
    sys.exit(run("js restore-build-window", ".probe_js_restore_build_window.tmp.mjs", PREAMBLE, PINS, stubs="dialogs"))
