#!/usr/bin/env python3
"""Snapshot of static/js/agent-access-panel.js — the libraries an agent account may download models to (#364).

Pinned by value. The right `models.download` is granted per library (`storeId`), and the editor of an account shows which
libraries it holds and changes them. The libraries offered are the controller's own `resources.stores` (GET /api/auth/agents),
never a second list of the page; a granted ID the controller does not name keeps its box and is said in words. The block says its
state in words and in `data-t-state`: `allowed`, `none-allowed` (no library allowed — the agent cannot download), `none-known` (the
controller names none) and `unread` (the answer has no `resources.stores`): four states, not one empty place. A box changed goes
to the controller as `set-grants` with the account's whole grants — every other grant as it was, `models.download` on exactly the
boxes checked, by the field the controller reads, `target.storeId`. The add-grant form offers the same libraries for `storeId`.
A 409 means that another hand changed the account, and the panel reads it again — but not the refusal of settings that did not read
(`settingsUnread`): it is said as it is.

Run: python3 scripts/test_js_agent_access_panel.py
"""
import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from _js_pins import run  # noqa: E402

PREAMBLE = r"""
import "./_js_globals.mjs";
import { pathToFileURL } from "node:url";
const P = await import(pathToFileURL(process.env.JS_ROOT + "/agent-access-panel.js").href);
const settle = async () => { for (let i = 0; i < 20; i++) await new Promise((r) => setImmediate(r)); };
const STORES = [{ id: "local", name: "", role: "local" }, { id: "lib-1", name: "NAS", role: "library" }];
const CATALOG = { action: "catalog.read", target: { hostId: "box" } };
const LOCAL = { action: "models.download", target: { storeId: "local" } };
const account = (grants) => ({ id: "ag1", name: "Codex", revision: 3, tokenState: "active", expiresAt: null, grants });
let panel, boxes;
const reset = () => {
  globalThis.__fetchCalls = []; globalThis.__fetchReply = {}; boxes = [];
  const root = { addEventListener() {}, isConnected: true, innerHTML: "", closest: () => null,
    querySelector: (sel) => (sel === "[data-agent-controls]" ? { disabled: false } : null),
    querySelectorAll: (sel) => (sel === "[data-agent-store]" ? boxes : []) };
  panel = new P.AgentAccessPanel(root);
  panel.actions = [{ id: "catalog.read", fields: ["hostId"] }, { id: "models.download", fields: ["storeId"] }];
  panel.resources = { hosts: [], engines: [], groups: [], stores: STORES };
  panel.accounts = [account([CATALOG, LOCAL])]; panel.selected = "ag1";
  globalThis.__fetchReply["/api/auth/agents"] = ({ body }) => ({ ok: true, account: { ...account(JSON.parse(body).grants), revision: 4 } });
};
// `stores` as given, `undefined` included: an answer with no `resources.stores` is a case of its own.
const block = (grants, ...given) => { panel.resources = { ...panel.resources, stores: given.length ? given[0] : STORES }; return panel.storesHtml(account(grants)); };
const boxesOf = (html) => [...html.matchAll(/value="([^"]+)"( checked)?/g)].map((m) => [m[1], Boolean(m[2])]);
const stateOf = (html) => html.match(/data-t-state="([^"]+)"/)[1];
const saidOf = (html) => html.match(/data-agent-stores-said>([^<]*)</)[1];
const sent = () => globalThis.__fetchCalls.filter((c) => c.method === "POST").map((c) => JSON.parse(c.body));
"""

PINS = [
    ("the_rules", "",
     r"""[P.StoreGrants.allowed([CATALOG, LOCAL, { action: "models.download", target: { storeId: "lib-1" } }]),
        P.StoreGrants.state(STORES, [LOCAL]), P.StoreGrants.state(STORES, [CATALOG]), P.StoreGrants.state([], []),
        P.StoreGrants.state(undefined, [LOCAL]),
        P.StoreGrants.replaced([LOCAL, CATALOG], ["lib-1"]), P.StoreGrants.replaced([LOCAL, CATALOG], [])]""",
     '[["local","lib-1"],"allowed","none-allowed","none-known","unread",'
     '[{"action":"catalog.read","target":{"hostId":"box"}},{"action":"models.download","target":{"storeId":"lib-1"}}],'
     '[{"action":"catalog.read","target":{"hostId":"box"}}]]',
     "правило: разрешённые хранилища — это гранты models.download; четыре состояния; замена трогает только models.download, прочие гранты остаются"),

    ("the_libraries_come_from_resources_stores", "",
     r"""(() => { const h = block([CATALOG, LOCAL]);
        return [boxesOf(h), stateOf(h), saidOf(h), h.includes('data-t="agent-store"') && h.includes('data-t-id="lib-1"'), h.includes("NAS (lib-1)")]; })()""",
     '[[["local",true],["lib-1",false]],"allowed","Downloads allowed into: local",true,true]',
     "право включено: показан каждый сток из resources.stores, разрешённый отмечен, словами — куда разрешено"),

    ("an_empty_list_is_said_and_is_not_an_unread_one", "",
     r"""(() => { const none = block([CATALOG]); const known = block([CATALOG], []); const unread = block([CATALOG], undefined);
        return [[stateOf(none), saidOf(none), boxesOf(none)], [stateOf(known), saidOf(known), boxesOf(known)],
                [stateOf(unread), saidOf(unread), boxesOf(unread)]]; })()""",
     '[["none-allowed","No library is allowed: this agent cannot download models.",[["local",false],["lib-1",false]]],'
     '["none-known","The controller has no library to allow downloads into.",[]],'
     '["unread","The controller did not list its libraries, so none can be chosen here.",[]]]',
     "пустой список — названное состояние «ни одно не разрешено», и это не «контроллер не назвал ни одного» и не «ответ без stores»"),

    ("a_grant_the_controller_does_not_name_keeps_its_box", "",
     r"""(() => { const h = block([{ action: "models.download", target: { storeId: "ghost" } }]);
        return [boxesOf(h), stateOf(h), h.includes("ghost — not a library the controller knows")]; })()""",
     '[[["local",false],["lib-1",false],["ghost",true]],"allowed",true]',
     "грант на хранилище, которого контроллер не называет, не прячется: его коробка отмечена и подписана словами"),

    ("the_account_shows_the_block", "",
     r"""panel.accountHtml(account([CATALOG, LOCAL])).includes('data-t="agent-stores" data-t-state="allowed"')""",
     "true",
     "блок хранилищ стоит в карточке учётной записи"),

    ("a_box_changed_goes_to_the_controller_by_the_field_it_reads", "",
     r"""await (async () => {
        boxes = [{ value: "local", checked: false }, { value: "lib-1", checked: true }];
        panel.changed({ matches: (sel) => sel === "[data-agent-store]" }); await settle();
        boxes = [{ value: "local", checked: false }, { value: "lib-1", checked: false }];
        panel.changed({ matches: (sel) => sel === "[data-agent-store]" }); await settle();
        return sent(); })()""",
     '[{"action":"set-grants","id":"ag1","revision":3,"grants":[{"action":"catalog.read","target":{"hostId":"box"}},'
     '{"action":"models.download","target":{"storeId":"lib-1"}}]},'
     '{"action":"set-grants","id":"ag1","revision":4,"grants":[{"action":"catalog.read","target":{"hostId":"box"}}]}]',
     "коробка изменена — на сервер уходит set-grants со всеми грантами, models.download ровно на отмеченных, поле target.storeId; снята последняя — грантов загрузки нет, прочие на месте"),

    ("the_add_form_offers_the_same_libraries", "",
     r"""[panel.entries("storeId"), panel.list("storeId", panel.entries("storeId")).includes('id="agent-storeId-choices"')]""",
     '[[{"id":"local","label":"local"},{"id":"lib-1","label":"NAS"}],true]',
     "форма нового гранта предлагает для storeId те же resources.stores"),

    ("a_refusal_of_unread_settings_is_no_other_hand_s_change", "",
     r"""await (async () => {
        const unread = { __status: 409, error: "the caravan did not read its settings file", key: "settingsUnread", params: { file: "admin.json", why: "the file is empty" } };
        const moved = { __status: 409, error: "agent account changed: read the current revision" };
        const list = { ok: true, accounts: panel.accounts, actions: panel.actions, resources: panel.resources };
        const said = [];
        for (const refusal of [unread, moved]) for (const act of [{ action: "set-grants", grants: [] }, { action: "issue", expiresAt: 5 }, { action: "revoke" }]) {
          let words = ""; panel.status = (text) => { words = text; };
          globalThis.__fetchCalls = []; globalThis.__fetchReply["/api/auth/agents"] = ({ method }) => (method === "POST" ? refusal : list);
          panel.secret = "shown once"; await panel.save({ id: "ag1", revision: 3, ...act }); await settle();
          said.push([words, globalThis.__fetchCalls.some((c) => c.path === "/api/auth/agents" && c.method === "GET"), panel.secret]);
        }
        return said; })()""",
     json.dumps([["The caravan did not read its settings file admin.json: the file is empty. Nothing was changed. Repair the file and restart the "
                  "caravan, or load the settings from a file on the System page.", False, "shown once"]] * 3
                + [["The account changed. Check its current state and try again.", True, ""]] * 3),
     "Н103: права, новый ключ и отзыв при непрочитанных настройках — страница говорит причину отказа, а не «запись изменилась»; ключ на экране "
     "остаётся, список не перечитан; negative: чужая правка (409 без ключа) говорится и читается заново, как раньше"),
]


if __name__ == "__main__":
    sys.exit(run("js agent-access-panel", ".probe_js_agent_access_panel.tmp.mjs", PREAMBLE, PINS, stubs="dialogs,engine-groups"))
