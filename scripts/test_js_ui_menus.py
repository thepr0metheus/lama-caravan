#!/usr/bin/env python3
"""Value snapshot: the parts' "⋯" menus come alive (static/js/ui-menus.js, UiMenus, 1.3.630).

A menu opens by its button and closes by its button again, by Escape (the focus back on its button, and that Escape is the
menu's — no listener after it sees it), by a click outside it, and when one of its items is chosen; one menu is open at a time.
Pinned on a document of stand-ins, each claim with its negative: a click inside the open list that is no item keeps it open (the second
click of a double press on the button shuts it: the list may have come up under the pointer, #737),
Escape with nothing open is nobody's, binding twice listens once. And the cell window stands aside for an open menu
(card-fold.js, FoldPeek.LAYERS): Escape closes the menu over a window before the window. A list that stands over the page (Menu
`over`, issue #748) is in the browser's top layer exactly while it is open, and an item chosen there leaves the keyboard on the button.
The arrows up and down walk the items of an open list, round its ends and past an item that does nothing now, from the button as well (#772).

Run: python3 scripts/test_js_ui_menus.py
"""
import json
import os
import subprocess
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from _node import find_node, node_search_paths, probe_args  # noqa: E402
from _js_pins import emit  # noqa: E402

ROOT = Path(__file__).resolve().parent.parent
_fail = []


def check(cond, msg):
    print(("  ok  " if cond else " FAIL ") + msg)
    if not cond:
        _fail.append(msg)


PROBE = r'''
import "./_js_globals.mjs";
const { UiMenus } = await import("../static/js/ui-menus.js");
const { FoldPeek } = await import("../static/js/card-fold.js");
const out = {};
// A node of a stand-in document: a selector is one class (".x") or one attribute ("[x]"); closest() walks up to the document.
class El {
  constructor(name, { cls = [], attrs = {}, parent = null } = {}) {
    this.name = name; this.cls = cls; this.attrs = { ...attrs }; this.parent = parent; this.kids = []; this.hidden = false; this.focused = false;
    this.disabled = Object.hasOwn(attrs, "disabled");
    if (parent) parent.kids.push(this);
  }
  matches(sel) {
    const one = sel.trim();
    if (one.startsWith(".")) return this.cls.includes(one.slice(1).split(":")[0]);
    if (one.startsWith("#")) return one.slice(1) === this.name;
    if (one.startsWith("[")) return this.hasAttribute(one.slice(1, -1));
    return false;
  }
  closest(sel) { for (let n = this; n; n = n.parent) if (n.matches?.(sel)) return n; return null; }
  all() { return [this, ...this.kids.flatMap((k) => k.all())]; }
  querySelector(sel) { return this.querySelectorAll(sel)[0] || null; }
  querySelectorAll(sel) { return this.all().slice(1).filter((n) => n.matches(sel)); }
  setAttribute(k, v) { this.attrs[k] = String(v); }
  hasAttribute(k) { return Object.hasOwn(this.attrs, k); }
  focus() { this.focused = true; }
  getClientRects() { return this.hidden ? [] : [{}]; }
}
const listeners = {};
const page = new El("page");
const overlay = new El("confirmOverlay", { parent: page });
overlay.hidden = true;
const doc = {
  addEventListener: (type, fn) => { (listeners[type] ||= []).push(fn); },
  querySelector: (sel) => sel === "#confirmOverlay:not([hidden])" && !overlay.hidden ? overlay : null,
  querySelectorAll: (sel) => page.all().filter((n) => (sel.includes(":not([hidden])") ? n.matches(".ui-menu-list") && !n.hidden
    : sel.split(",").some((s) => n.matches(s)))),
};
const menu = (id) => {
  const box = new El(`menu-${id}`, { cls: ["ui-menu"], parent: page });
  const toggle = new El(`toggle-${id}`, { cls: ["ui-btn"], attrs: { "data-ui-menu-toggle": "", "aria-expanded": "false" }, parent: box });
  const list = new El(`list-${id}`, { cls: ["ui-menu-list"], parent: box });
  list.hidden = true;
  const item = new El(`item-${id}`, { cls: ["ui-menu-item"], parent: list });
  const gap = new El(`gap-${id}`, { cls: ["ui-menu-sep"], parent: list });
  const note = new El(`note-${id}`, { cls: ["ui-menu-note"], parent: list });
  return { box, toggle, list, item, gap, note };
};
const a = menu("a"), b = menu("b");
const outside = new El("outside", { parent: page });
const menus = new UiMenus(doc);
menus.bind();
menus.bind();
out.listeners = { click: (listeners.click || []).length, keydown: (listeners.keydown || []).length };
const click = (target, detail = 1) => listeners.click.forEach((fn) => fn({ target, detail }));
const key = (k) => { const e = { key: k, stopped: false, stopImmediatePropagation() { this.stopped = true; } }; listeners.keydown.forEach((fn) => fn(e)); return e.stopped; };
const state = () => ({ a: !a.list.hidden, aExpanded: a.toggle.attrs["aria-expanded"], b: !b.list.hidden, bExpanded: b.toggle.attrs["aria-expanded"] });

click(a.toggle); out.open = state();
click(a.toggle); out.again = state();
click(a.toggle); click(b.toggle); out.second = state();
click(b.gap); out.insideGap = state();
// A double press on the button whose second click falls on what the first one opened.
click(b.note, 2); out.doubleNote = state();
click(b.gap, 2); out.doubleGap = state();
click(b.toggle); click(b.list, 2); out.doublePadding = state();
click(b.toggle);
overlay.hidden = false;
out.confirm = { escape: key("Escape"), ...state() };
overlay.hidden = true;
click(overlay); out.confirmClick = state();
click(b.item); out.item = state();
click(a.toggle); click(outside); out.outside = state();
click(a.toggle); a.toggle.focused = false;
out.escape = { stopped: key("Escape"), ...state(), focused: a.toggle.focused };
out.escapeNothing = key("Escape");
out.otherKey = (() => { click(a.toggle); const stopped = key("Enter"); return { stopped, ...state() }; })();
click(outside);
// The cell window stands aside for an open menu: FoldPeek.layerAbove sees it.
const wdoc = { querySelectorAll: (sel) => page.all().filter((n) => sel.split(",").some((s) => n.matches(s.trim()))) };
out.layerClosed = FoldPeek.layerAbove(wdoc);
click(a.toggle);
out.layerOpen = FoldPeek.layerAbove(wdoc);
click(a.toggle);
// A list over the page (Menu `over`, issue #748): the browser's top layer has it while it is open, and what leaves by an item leaves the keyboard on the button.
const top = menu("top"), calls = [];
top.list.popover = "manual";
top.list.showPopover = () => calls.push("show");
top.list.hidePopover = () => calls.push("hide");
const taken = () => [state().a, !top.list.hidden, top.toggle.attrs["aria-expanded"], calls.splice(0), top.toggle.focused];
const fresh = () => { top.toggle.focused = false; };
click(top.toggle); out.topOpen = taken();
click(top.item); out.topItem = taken();
fresh(); click(top.toggle); click(outside); out.topOutside = taken();
click(top.toggle); click(a.toggle); out.topOther = taken();
click(top.toggle); key("Escape"); out.topEscape = taken();
a.toggle.focused = false; click(a.toggle); click(a.item); out.plainItem = [state().a, a.toggle.focused];
// The arrows (#772): a list of four items under a menu, the second of them does nothing now, a line stands between the last two.
const walk = menu("walk");
new El("item-walk-off", { cls: ["ui-menu-item"], attrs: { disabled: "" }, parent: walk.list });
new El("item-walk-2", { cls: ["ui-menu-item"], parent: walk.list });
new El("line-walk", { cls: ["ui-menu-sep"], parent: walk.list });
new El("item-walk-3", { cls: ["ui-menu-item"], parent: walk.list });
// One press where the keyboard stands: [who has it afterwards, was the browser's own scroll of the page called off].
const arrow = (from, key, held = {}) => {
  const all = page.all();
  for (const n of all) n.focused = false;
  const e = { key, target: from, kept: false, preventDefault() { this.kept = true; }, stopImmediatePropagation() {}, ...held };
  listeners.keydown.forEach((fn) => fn(e));
  return [all.find((n) => n.focused)?.name || "stays", e.kept];
};
const named = (name) => page.all().find((n) => n.name === name);
out.arrowsShut = arrow(walk.toggle, "ArrowDown");
click(walk.toggle);
out.arrows = { fromButton: arrow(walk.toggle, "ArrowDown"), upFromButton: arrow(walk.toggle, "ArrowUp"), down: arrow(walk.item, "ArrowDown"), line: arrow(named("item-walk-2"), "ArrowDown"),
  round: arrow(named("item-walk-3"), "ArrowDown"), up: arrow(named("item-walk-2"), "ArrowUp"), roundUp: arrow(walk.item, "ArrowUp") };
out.arrowsNot = { held: arrow(walk.item, "ArrowDown", { altKey: true }), across: arrow(walk.item, "ArrowRight"), outside: arrow(outside, "ArrowDown") };
out.arrowsOpen = !walk.list.hidden;
click(outside);
''' + emit("out")


def main():
    node = find_node()
    if node is None:
        print("js ui-menus: SKIPPED — node не найден ни в PATH, ни у менеджеров версий: " + ", ".join(node_search_paths()))
        return 0
    probe = ROOT / "scripts" / ".probe_ui_menus.tmp.mjs"
    probe.write_text(PROBE, encoding="utf-8")
    try:
        env = {**os.environ, "JS_ROOT": str(ROOT / "static" / "js"), "JS_STUBS": "i18n,topology-render,cables,polling,state",
               "LANG": "en_US.UTF-8", "LC_ALL": "en_US.UTF-8", "TZ": "UTC"}
        proc = subprocess.run(probe_args(node, ROOT / "scripts" / "_js_harness.mjs", probe), capture_output=True, text=True, cwd=ROOT,
                              env=env, timeout=90)
    finally:
        probe.unlink(missing_ok=True)
    if proc.returncode != 0:
        print("js ui-menus: FAILED — харнесс не отработал")
        print(proc.stderr.strip()[:2000])
        return 1
    got = json.loads(proc.stdout.strip().splitlines()[-1])

    check(got["listeners"] == {"click": 1, "keydown": 1}, "привязан дважды — слушает один раз: один щелчок, одна клавиша")
    check(got["open"] == {"a": True, "aExpanded": "true", "b": False, "bExpanded": "false"},
          "кнопка «⋯» открывает свой список и говорит об этом (aria-expanded)")
    check(got["again"] == {"a": False, "aExpanded": "false", "b": False, "bExpanded": "false"}, "та же кнопка ещё раз — закрывает")
    check(got["second"] == {"a": False, "aExpanded": "false", "b": True, "bExpanded": "true"},
          "открыто одно меню за раз: второе закрывает первое")
    check(got["insideGap"]["b"] is True, "negative: щелчок внутри открытого списка мимо пункта (черта) — список остаётся")
    check([got[key]["b"] for key in ("doubleGap", "doublePadding", "doubleNote")] == [False, False, True],
          "второй щелчок двойного нажатия на «⋯» попал между строками или на край списка — список закрыт; слово сноски двойным щелчком выделяют")
    check(got["confirm"]["escape"] is False and got["confirm"]["b"] is True and got["confirmClick"]["b"] is True,
          "вопрос, который задали при открытом меню (строку унесли в группу), получает Escape и щелчок, меню под ним остаётся")
    check(got["item"]["b"] is False, "пункт выбран — меню отходит в сторону (сам пункт слушает доска)")
    check(got["outside"]["a"] is False, "щелчок мимо меню — закрывает")
    check(got["escape"] == {"stopped": True, "a": False, "aExpanded": "false", "b": False, "bExpanded": "false", "focused": True},
          "Escape закрывает меню, возвращает фокус на его кнопку, и дальше этот Escape не идёт")
    check(got["escapeNothing"] is False, "negative: Escape, когда ничего не открыто, — не меню: идёт дальше (окну, диалогу)")
    check(got["otherKey"] == {"stopped": False, "a": True, "aExpanded": "true", "b": False, "bExpanded": "false"},
          "negative: другая клавиша меню не трогает")
    check(got["layerClosed"] is False and got["layerOpen"] is True,
          "открытое меню — слой над окном ячейки (FoldPeek.LAYERS): Escape сначала закрывает меню, окно остаётся; закрытое — не слой")

    # Поверх страницы (#748): открыто ли соседнее, открыто ли своё, что сказано кнопкой, что просили у браузера, на кнопке ли клавиатура.
    check(got["topOpen"] == [False, True, "true", ["show"], False], "список поверх страницы открыт: браузер поднял его в верхний слой")
    check(got["topItem"] == [False, False, "false", ["hide"], True],
          "пункт выбран: слой убран, клавиатура на кнопке «⋯» — пункта, где она была, на экране уже нет")
    check(got["topOutside"] == [False, False, "false", ["show", "hide"], False], "щелчок мимо закрывает, клавиатуру не забирает: она там, куда нажали")
    check(got["topOther"] == [True, False, "false", ["show", "hide"], False], "открыли соседнее — этот список закрыт и из верхнего слоя ушёл")
    check(got["topEscape"] == [False, False, "false", ["show", "hide"], True], "Escape — слой убран, клавиатура на кнопке")
    check(got["plainItem"] == [False, False], "negative: у обычного меню выбранный пункт клавиатуру не переносит")

    # Стрелки (#772): где клавиатура после нажатия и отменил ли список прокрутку страницы этой клавишей.
    check(got["arrows"] == {"fromButton": ["item-walk", True], "upFromButton": ["item-walk-3", True], "down": ["item-walk-2", True], "line": ["item-walk-3", True],
                            "round": ["item-walk", True], "up": ["item-walk", True], "roundUp": ["item-walk-3", True]} and got["arrowsOpen"],
          f"стрелки ходят по пунктам открытого списка: с кнопки, мимо недоступного пункта и черты, по кругу; список открыт: {got['arrows']}")
    check(got["arrowsShut"] == ["stays", False], "negative: список закрыт — стрелка на кнопке «⋯» листает страницу, как везде")
    check(got["arrowsNot"] == {"held": ["stays", False], "across": ["stays", False], "outside": ["stays", False]},
          "negative: стрелка с Alt, стрелка вбок и стрелка вне меню — не меню")

    print()
    if _fail:
        print(f"js ui-menus FAILED ({len(_fail)}):")
        for msg in _fail:
            print("  - " + msg)
        return 1
    print("js ui-menus OK: открыть, закрыть кнопкой, Escape, щелчком мимо и пунктом; одно открыто; слой над окном; стрелки по пунктам")
    return 0


if __name__ == "__main__":
    sys.exit(main())
