#!/usr/bin/env python3
"""Actual header-machines.js: the bar's list of machines on every page, by value.

The owner, 2026-10-29: "buttons to all the connected machines, by a drop-down list is fine". What is pinned, on the real
module with a small page of its own: nothing is asked until the button is pressed; each press reads the list anew; each
machine is a link to its page, in the order answered, with a word for one that does not answer; the machine this page shows
says so; and each thing that is not a list of machines says what it is — reading, none, refused, an answer with no list.
An older reading that lands after a newer one says nothing.

And the way to a machine's hardware map beside it (issue #117): on a machine's page a link to that machine's map and no list; anywhere else the
list of the machines, each to its own map, as /hardware with no machine named only says so — the link stays hidden and with no address; on the
map's own page the button says so, and so does the row of the machine it shows. The address is one: what HardwareView writes is what the map's
page (hardware-page.js) reads.

Run: python3 scripts/test_js_header_machines.py
"""
import os
from pathlib import Path
import subprocess
import sys
sys.path.insert(0, str(Path(__file__).resolve().parent))
from _node import find_node, probe_args
ROOT = Path(__file__).resolve().parent.parent
PROBE = r'''
globalThis.__stubReturns = {
  "utils.escapeHtml": (x) => String(x ?? "").replaceAll("&", "&amp;").replaceAll("<", "&lt;").replaceAll('"', "&quot;"),
};
const { HardwareView, HeaderMachines } = await import("../static/js/header-machines.js");
const { BoardView } = await import("../static/js/board-view.js");
const failed = [];
let pins = 0;
const pin = (what, got, want) => {
  pins++;
  const a = JSON.stringify(got), b = JSON.stringify(want);
  console.log(a === b ? `  ok  ${what}` : ` FAIL ${what}\n       got  ${a}\n       want ${b}`);
  if (a !== b) failed.push(what);
};
const el = () => ({ hidden: true, innerHTML: "", attrs: {}, on: {}, setAttribute(k, v) { this.attrs[k] = v; },
  addEventListener(type, fn) { this.on[type] = fn; }, contains(x) { return x === this || x === this.within; } });
const MAIN = new BoardView({ pathname: "/board", search: "" });
// A page with the bar's three elements, and a controller that answers `answers` in turn.
const page = (answers, { view = MAIN } = {}) => {
  const box = el(), button = el(), menu = el();
  box.within = menu;
  const listeners = {}, capture = {};
  const doc = { getElementById: (id) => ({ headerMachines: box, headerMachinesBtn: button, headerMachinesMenu: menu })[id] || null,
    addEventListener: (type, fn, phase) => { listeners[type] = fn; capture[type] = phase === true; } };
  const asked = [], queue = [...answers];
  const get = (url) => { asked.push(url); const next = queue.shift(); return typeof next === "function" ? next() : Promise.resolve(next); };
  const words = (key, values) => (values ? `${key}${JSON.stringify(values)}` : key);
  const header = new HeaderMachines({ doc, get, words, view });
  return { header, bound: header.bind(), button, menu, box, asked, listeners, capture,
    press: () => button.on.click({ stopPropagation() {} }) };
};
const LIST = { machines: [{ id: "alpha 1", name: "Alpha", online: true }, { id: "b", name: "B<ta", online: false }, { id: "c", name: "", online: true }] };
const rows = (html) => [...html.matchAll(/<a [^>]*href="([^"]*)"[^>]*data-t-id="([^"]*)"[^>]*>(.*?)<\/a>/g)].map((m) => [m[1], m[2], m[3].replace(/<[^>]+>/g, "|")]);

{
  const p = page([LIST]);
  pin("привязан; пока кнопку не нажали, ничего не спрошено и меню закрыто", [p.bound, p.asked, p.menu.hidden], [true, [], true]);
  const opening = p.press();
  pin("нажата: меню открыто и говорит, что читает, пока ответа нет", [p.menu.hidden, p.button.attrs["aria-expanded"], p.menu.innerHTML.includes(">headerMachinesReading<"), p.asked],
    [false, "true", true, ["/api/machines"]]);
  await opening;
  pin("каждая машина — ссылка на свою страницу, в порядке ответа, без имени — по id; не отвечающая так и названа",
    rows(p.menu.innerHTML), [["/machine?host=alpha%201", "alpha 1", "|||Alpha|"], ["/machine?host=b", "b", "|||B&lt;ta||headerMachineOff|"], ["/machine?host=c", "c", "|||c|"]]);
  pin("отвечающая — с зелёной точкой, не отвечающая — без неё", (p.menu.innerHTML.match(/topbar-machine-dot( on)?"/g) || []),
    ['topbar-machine-dot on"', 'topbar-machine-dot"', 'topbar-machine-dot on"']);
  pin("negative: на главной доске ни кнопка, ни строка не говорят «эта страница»", [p.button.attrs["aria-current"] ?? null, p.menu.innerHTML.includes("aria-current")], [null, false]);
}
{
  const p = page([LIST, { machines: [] }]);
  await p.press();
  p.press();
  pin("второе нажатие закрывает и ничего не спрашивает", [p.menu.hidden, p.button.attrs["aria-expanded"], p.asked.length], [true, "false", 1]);
  await p.press();
  pin("открыто снова — список читается заново: машина, подключённая минуту назад, в нём есть", [p.asked.length, p.menu.innerHTML.includes(">headerMachinesNone<"), p.menu.innerHTML.includes("<a ")], [2, true, false]);
}
{
  const p = page([{ machines: [] }]);
  await p.press();
  pin("машин нет — так и сказано, ссылок нет", [p.menu.innerHTML.includes(">headerMachinesNone<"), p.menu.innerHTML.includes("<a ")], [true, false]);
}
{
  const p = page([() => Promise.reject(new Error("controller is down"))]);
  await p.press();
  pin("negative: отказ — сказано, что не прочитано и почему, а не «машин нет»", [p.menu.innerHTML.includes("headerMachinesFailed"), p.menu.innerHTML.includes("controller is down"), p.menu.innerHTML.includes("headerMachinesNone")], [true, true, false]);
}
{
  const p = page([{ ok: true }]);
  await p.press();
  pin("negative: ответ без списка — тоже «не прочитано», а не «машин нет»", [p.menu.innerHTML.includes('headerMachinesFailed'), p.menu.innerHTML.includes("headerMachinesNone")], [true, false]);
}
{
  const p = page([LIST]);
  await p.press();
  p.listeners.keydown({ key: "Enter" });
  const after = p.menu.hidden;
  p.listeners.keydown({ key: "Escape" });
  pin("Esc закрывает; negative: другая клавиша — нет", [after, p.menu.hidden, p.button.attrs["aria-expanded"]], [false, true, "false"]);
}
{
  const p = page([LIST]);
  await p.press();
  p.listeners.click({ target: p.menu });
  const inside = p.menu.hidden;
  p.listeners.click({ target: {} });
  pin("щелчок мимо закрывает, ловится на фазе захвата (маршрутизатор доски гасит всплытие); negative: щелчок внутри — нет", [inside, p.menu.hidden, p.capture.click], [false, true, true]);
}
{
  let first;
  const p = page([() => new Promise((ok) => { first = ok; }), { machines: [{ id: "new", name: "New", online: true }] }]);
  const older = p.press();
  p.press();
  await p.press();
  first(LIST);
  await older;
  pin("negative: старое чтение, пришедшее после нового, ничего не рисует", rows(p.menu.innerHTML).map((r) => r[1]), ["new"]);
}
{
  const p = page([LIST], { view: new BoardView({ pathname: "/machine", search: "?host=b" }) });
  await p.press();
  pin("на странице машины её строка — «эта страница»; negative: кнопка не горит — она открывает список, а не страницу (issue #277, п. 5); другие строки — нет",
    [p.button.attrs["aria-current"] ?? null, (p.menu.innerHTML.match(/<a [^>]*aria-current="page"/g) || []).length, /data-t-id="b" aria-current="page"/.test(p.menu.innerHTML)], [null, 1, true]);
}
{
  const listened = [];
  const header = new HeaderMachines({ doc: { getElementById: () => null, addEventListener: (t) => listened.push(t) }, get: () => { throw new Error("asked"); }, words: (k) => k });
  pin("negative: страница без шапки — не привязан и не слушает", [header.bind(), listened], [false, []]);
}
// Issue #117: the way to a machine's hardware map, before the list in the bar's row. A page with the bar's elements, the entry's among them: its
// link (hidden, with no address, as the template has it), its button and its menu.
const NOWHERE = new HardwareView({ pathname: "/board", search: "" });
const withMap = (answers, { view = MAIN, map = NOWHERE, entry = true } = {}) => {
  const box = el(), button = el(), menu = el(), hwBox = el(), link = el(), hwButton = el(), hwMenu = el();
  box.within = menu;
  hwBox.within = hwMenu;
  hwButton.hidden = false;
  const ids = { headerMachines: box, headerMachinesBtn: button, headerMachinesMenu: menu,
                ...(entry ? { headerHardware: hwBox, headerHardwareLink: link, headerHardwareBtn: hwButton, headerHardwareMenu: hwMenu } : {}) };
  const capture = [];
  const doc = { getElementById: (id) => ids[id] || null, addEventListener: (type, fn, phase) => { if (type === "click") capture.push(phase === true); } };
  const asked = [], queue = [...answers];
  const get = (url) => { asked.push(url); return Promise.resolve(queue.shift()); };
  const words = (key, values) => (values ? `${key}${JSON.stringify(values)}` : key);
  const header = new HeaderMachines({ doc, get, words, view, map });
  return { header, bound: header.bind(), link, hwButton, hwMenu, capture, asked, press: () => hwButton.on.click({ stopPropagation() {} }) };
};
{
  const p = withMap([LIST], { view: new BoardView({ pathname: "/machine", search: "?host=alpha%201" }) });
  pin("на странице машины — ссылка на карту железа ЭТОЙ машины, видна; кнопки списка нет; ничего не спрошено и меню не привязано",
    [p.bound, p.header.hardware, p.link.hidden, p.link.attrs.href, p.hwButton.hidden, p.asked, p.capture.length],
    [true, "link", false, "/hardware?host=alpha%201", true, [], 1]);
}
{
  const p = withMap([LIST]);
  pin("на доске машина не названа — список машин к их картам; ссылка скрыта и без адреса (/hardware без машины — тупик); negative: кнопка не «эта страница»",
    [p.header.hardware, p.link.hidden, p.link.attrs.href ?? null, p.hwButton.hidden, p.hwButton.attrs["aria-current"] ?? null, p.capture], ["list", true, null, false, null, [true, true]]);
  await p.press();
  pin("нажата: каждая машина — ссылка на свою карту железа, со своим хуком; negative: ни одна не «эта страница»",
    [p.asked, rows(p.hwMenu.innerHTML).map((r) => r[0]), (p.hwMenu.innerHTML.match(/data-t="header-hardware-machine"/g) || []).length, p.hwMenu.innerHTML.includes("aria-current")],
    [["/api/machines"], ["/hardware?host=alpha%201", "/hardware?host=b", "/hardware?host=c"], 3, false]);
}
{
  const p = withMap([LIST], { map: new HardwareView({ pathname: "/hardware", search: "?host=b" }) });
  await p.press();
  pin("на карте железа машины b: её строка — «эта страница», по ней — к другим машинам; negative: кнопка не горит — она открывает список (issue #277, п. 5); другие строки — нет",
    [p.header.hardware, p.hwButton.attrs["aria-current"] ?? null, (p.hwMenu.innerHTML.match(/<a [^>]*aria-current="page"/g) || []).length, /data-t-id="b" aria-current="page"/.test(p.hwMenu.innerHTML)],
    ["list", null, 1, true]);
}
{
  const p = withMap([LIST], { map: new HardwareView({ pathname: "/hardware", search: "" }) });
  await p.press();
  pin("на карте, где машина не названа (страница так и говорит): кнопка горит, и список — выход из тупика; negative: ни одна строка не «эта страница»",
    [p.hwButton.attrs["aria-current"], rows(p.hwMenu.innerHTML).length, p.hwMenu.innerHTML.includes("aria-current")], ["page", 3, false]);
}
{
  const p = withMap([], { view: new BoardView({ pathname: "/machine", search: "?host=" }) });
  pin("negative: страница машины без имени машины — не ссылка на /hardware?host= ни о какой машине, а список",
    [p.header.hardware, p.link.hidden, p.link.attrs.href ?? null, p.hwButton.hidden], ["list", true, null, false]);
}
{
  const p = withMap([], { entry: false });
  pin("negative: шапка без пути к карте (старый шаблон) — список машин привязан, путь к карте — пусто, без исключения", [p.bound, p.header.hardware], [true, ""]);
}
if (failed.length) {
  console.log(`\nFAILED (${failed.length}):`);
  process.exit(1);
}
console.log(`js header machines OK: настоящий модуль в node, ${pins} пинов значениями`);
'''
# The address of a map, held to one rule from both ends: what HardwareView writes is what the map's page reads. hardware-page.js links half the
# page's modules (i18n, the hardware parts), which a stub of utils cannot satisfy, so this runs with the real ones.
ADDRESS = r'''
import "./_js_globals.mjs";
const { HardwareView, MachineList } = await import("../static/js/header-machines.js");
const { HardwarePage } = await import("../static/js/hardware-page.js");
const failed = [];
let pins = 0;
const pin = (what, got, want) => {
  pins++;
  const a = JSON.stringify(got), b = JSON.stringify(want);
  console.log(a === b ? `  ok  ${what}` : ` FAIL ${what}\n       got  ${a}\n       want ${b}`);
  if (a !== b) failed.push(what);
};
{
  const read = (url) => { const at = new URL(url, "http://caravan.test"); return new HardwarePage({ defaultView: { location: at }, getElementById: () => null }).host; };
  const odd = "box 1&b=2";
  pin("адрес карты один: HardwareView его пишет, страница карты (hardware-page.js) читает ту же машину; negative: машина с пробелом и & не теряется",
    [HardwareView.url(odd), read(HardwareView.url(odd)), read(HardwareView.url("sierra"))], ["/hardware?host=box%201%26b%3D2", odd, "sierra"]);
  pin("какую машину показывает страница: на /hardware — названную (пустая строка — не названа), на любой другой — null",
    [new HardwareView({ pathname: "/hardware", search: "?host=%20sierra%20" }).machine, new HardwareView({ pathname: "/hardware", search: "" }).machine,
     new HardwareView({ pathname: "/machine", search: "?host=sierra" }).machine, new HardwareView(undefined).machine], ["sierra", "", null, null]);
  let refused = "";
  try { new MachineList("sheets", { doc: {}, get: () => null, words: (k) => k }); } catch (e) { refused = e.message; }
  pin("negative: список незнакомого вида — отказ, а не догадка", refused, 'MachineList: no kind "sheets" (pages, hardware)');
}
if (failed.length) {
  console.log(`\nFAILED (${failed.length}):`);
  process.exit(1);
}
console.log(`js header machines, the map's address OK: ${pins} pins`);
'''

def run(name, text, stubs):
    """One probe through the stub loader, in a file of its own, the modules named in `stubs` stood in for; says its exit code."""
    probe = ROOT / 'scripts' / name
    probe.write_text(text)
    try:
        harness = ROOT / 'scripts' / '_js_harness.mjs'
        result = subprocess.run(probe_args(node, harness, probe), cwd=ROOT,
                                env={**os.environ, 'JS_ROOT': str(ROOT / 'static/js'), 'JS_STUBS': stubs}, capture_output=True, text=True, timeout=120)
        print(result.stdout, end='')
        print(result.stderr, end='', file=sys.stderr)
    finally:
        probe.unlink(missing_ok=True)
    return result.returncode


node = find_node()
if not node:
    raise SystemExit('node required')
# The address probe stands in for form.js and header-fit.js only, as test_js_hardware_map.py does: i18n.js links form.js, which links the board.
codes = [run('.probe_header_machines.tmp.mjs', PROBE, 'utils'), run('.probe_header_machines_address.tmp.mjs', ADDRESS, 'form,header-fit')]
raise SystemExit(max(codes))
