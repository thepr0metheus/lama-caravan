#!/usr/bin/env python3
"""Snapshot of the hardware page (issue #109): static/js/hardware-speeds.js, hardware-facts.js, hardware-paths.js, hardware-board.js and
hardware-page.js, read on what the scout really answers for a machine with two cards and a RAID 0
(rust/crates/scout/tables/hardware-answer.json, which the scout's own test holds to its reading of tables/hardware.json, taken from a real
machine with its names and serial numbers left out).

Pinned by value. The speeds are the standards' own arithmetic on DecodeSpeed's lanes: PCIe 4.0 ×8 15.75 GB/s, DDR5-4800 on two channels 76.8,
SATA 6 Gbit/s 0.6, 1 Gbit/s of network about 0.12. The tree puts a part where it stands: the cards and one NVMe on the processor, a second NVMe,
the SATA disks and the network behind two chipsets in a chain. A path goes as fast as its narrowest hop, and a hop not known makes the path not
known (negative: a disk with no rating is no guess). The advice is the machine's own figures: memory at 4800 of the 6000 its modules are sold at,
a 2.5 Gbit/s card linked at 1, two cards on 8 of their 16 lanes, a disk of the array behind the chipset. A note an admin writes wins over the
reference, and the scout that does not tell its hardware is said in words, never drawn as an empty machine.

And a Mac mini with Apple M1 as its scout answers (rust/crates/scout/tables/hardware-mac-answer.json, held by the scout's test to its reading of
tables/hardware-mac.json): one chip whose processor, graphics and neural engine read one memory at 68.25 GB/s (Apple's figure, DecodeSpeed's
table), the SSD inside the chip not known until its speed is written, Thunderbolt's 40 Gbit/s 5 GB/s, the network cards and the USB controller on
the chip's PCIe ×1 lines, Bluetooth not drawn as a second Wi-Fi (negative: no interface hangs inside it). A chip the table does not know, a Mac
whose graphics' share of memory is not known here, a card up with no speed told: each said as not known, never a guess.

And «Замерить» (#109, note 2629): what the controller kept of the machine's measurements stands on each part with when — a disk or an array
reads at what was measured, the memory's link carries its copy speed, a network card its pull — and the paths go at what was measured. The page
asks, follows the steps to their end and draws the figures; a refusal is said in the scout's words, a measurement another admin started is
followed; a viewer has no button (negative: a measurement loads the machine). A card's measurement — the gauge beside the scout copying the
machine's memory to the card and back — stands on its link and in its facts, and the paths through the card go at it; a card a program
computes on is shown skipped with why.

And a route the admin drags from one part to another (#118, the owner's choice 2А): up the links to the processor, through the memory and
down to the other part, at its narrowest hop. An array goes at what it reads (its disks share the work: their links are no hops one after
another), a measured part at its measurement the whole way to the memory; a hop not known makes the route not known and is named. The page
opens with nothing chosen; a click chooses, Esc and an empty spot on the board clear (negative: Esc in a field being written is the field's).
A press that moves less than 6 px stays a click, a chipset ends no route, and the click a drag ends with is no choice.

And the slot a card or an NVMe disk sits in (#118, the owner's choice «1Б»): the reference of boards (HardwareBoards, ASUS's footnotes for
this machine's board) holds each slot's socket, lanes and the lanes it takes as data; a part fits the slots of its socket on the lanes it
hangs from, and not one that would take lanes a working card needs (both cards on ×8 of the processor's lanes: M.2_2 and M.2_3 do not fit),
each refusal in words; the one free slot that fits is named by the reference and frees the next (PCIEX16_1 for the 3090 leaves PCIEX16_2
to the 5090), what an admin wrote wins, and two parts left with one slot get neither. The panel draws the board's slots laid out from its
row, says the slot under the pointer, saves a clicked one as the note; the board carries the slot as a badge; a board not in the reference
keeps the text field, and a Mac has no slot row.
And an array's panel (#118, the owner's choice «3Б»): its reading large with where the figure comes from — arrayRead, the figure the paths go
at — a bar for each disk (what it gives inside what its link passes, orange dashes at the chipsets' link for a disk behind them), the disks
together on an axis in GB/s, the level's rule in words, the disks as rows that choose them, the write and the measurement. RAID 0 reads its
disks side by side, no faster than the slowest or than a chipset's link they share; RAID 1 reads like one disk and writes like the slowest;
any other level, and LVM, is not known (negative: never "the slowest" as a guess, and a disk not on the board makes the array not known, never
one disk's speed).

Run: python3 scripts/test_js_hardware_map.py
"""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from _js_pins import run  # noqa: E402

PREAMBLE = r"""
import "./_js_globals.mjs";
import { readFileSync } from "node:fs";
import { pathToFileURL } from "node:url";
const at = (name) => pathToFileURL(process.env.JS_ROOT + "/" + name).href;
const { HardwareSpeeds, HardwarePassports } = await import(at("hardware-speeds.js"));
const { HardwareFacts } = await import(at("hardware-facts.js"));
const { HardwarePaths, HardwareAdvice, HardwareRoute } = await import(at("hardware-paths.js"));
const { HardwareBoard } = await import(at("hardware-board.js"));
const { HardwarePage } = await import(at("hardware-page.js"));
const I18N = await import(at("i18n.js"));
const { HardwareChipFacts } = await import(at("hardware-chip.js"));
// The slots of a board (#118). A module that does not load leaves the slot pins red one by one, not the whole snapshot.
const { HardwareBoards } = await import(at("hardware-speeds.js"));
const { HardwareSlots, HardwareSlotScheme } = await import(at("hardware-slots.js")).catch(() => ({}));
const SCOUT =JSON.parse(readFileSync(process.env.JS_ROOT + "/../../rust/crates/scout/tables/hardware-answer.json", "utf8"));
const MAC = JSON.parse(readFileSync(process.env.JS_ROOT + "/../../rust/crates/scout/tables/hardware-mac-answer.json", "utf8"));
const answer = (notes = {}) => ({ ok: true, hostId: "sierra", hardware: structuredClone(SCOUT), notes });
const mac = (notes = {}) => ({ ok: true, hostId: "sierra", hardware: structuredClone(MAC), notes });
/** What the controller keeps of a machine's measurements, by part (machine_measure.rs): 2025-11-15 10:00 UTC. */
const MEASURES = {
  "disk:md127": { kind: "disk", target: "md127", mount: "/mnt/nvme", gbs: 5.4, at: 1763200800 },
  "disk:sda": { kind: "disk", target: "sda", mount: "/", gbs: 0.52, at: 1763200800 },
  memory: { kind: "memory", threads: 16, gbs: 58.3, at: 1763200800 },
  "network:eno1": { kind: "network", interface: "eno1", gbs: 0.112, at: 1763200800 },
};
const measured = () => ({ ...answer(), measures: structuredClone(MEASURES) });
const CARD = { kind: "card", target: "0000:01:00.0", name: "NVIDIA GeForce RTX 3090", gbs: 13.354, fromCardGbs: 13.184, at: 1763200800 };
const withCard = () => ({ ...answer(), measures: { ...structuredClone(MEASURES), "card:0000:01:00.0": structuredClone(CARD) } });
/** A page whose requests go to `get`, which waits for nothing between its looks. */
function measuringPage(get) {
  const root = { innerHTML: "", querySelector: () => null };
  const doc = { getElementById: (id) => (id === "hardwareRoot" ? root : null), addEventListener() {}, defaultView: { location: { search: "?host=sierra" } } };
  const page = new HardwarePage(doc, get, async () => {});
  page.take(answer()); page.role = "admin";
  return { page, root };
}
const RUNNING = [{ kind: "disk", target: "md127", mount: "/mnt/nvme", fileBytes: 20e9, seconds: 5, state: "running" },
                 { kind: "memory", threads: 16, seconds: 2, state: "waiting" }];
const DONE = [{ kind: "disk", target: "md127", mount: "/mnt/nvme", fileBytes: 20e9, seconds: 5, state: "done", gbs: 5.4 },
              { kind: "memory", threads: 16, seconds: 2, state: "done", gbs: 58.3 },
              { kind: "network", seconds: 5, state: "skipped", reason: "the controller did not send: 404" }];
const r = (x, n = 3) => (x === null || x === undefined ? x : Math.round(x * 10 ** n) / 10 ** n);
const short = (id) => id.replace(/0000:/g, "");
/** A page over a document of its own: the root it paints into, and the answers its requests get. */
function pageOf(reply = {}) {
  const root = { innerHTML: "", querySelector: () => null };
  const doc = { getElementById: (id) => (id === "hardwareRoot" ? root : null), addEventListener() {}, defaultView: { location: { search: "?host=sierra" } } };
  const asked = [];
  const get = async (path, options = {}) => { asked.push([path, options.method || "GET", options.body || null]); return reply[path]; };
  return { page: new HardwarePage(doc, get), root, asked };
}
/** A page bound to a document that hands its listeners back, so a pin presses, drags, clicks and presses keys as a browser would. */
function boundPage() {
  const root = { innerHTML: "", querySelector: () => null };
  const on = {};
  const doc = { getElementById: (id) => (id === "hardwareRoot" ? root : null), addEventListener: (type, listener) => { on[type] = listener; },
                defaultView: { location: { search: "?host=sierra" } } };
  const page = new HardwarePage(doc, async () => ({}), async () => {});
  page.take(answer()); page.role = "admin"; page.bind(); page.paint();
  return { page, root, on };
}
/** An event's target as `closest` sees it: a part (`node`), a link (`edge`), the route's ✕ (`clear`), a field being written (`field`); on the
 *  board unless `board` is false. */
function target({ node, edge, clear = false, field = false, board = true } = {}) {
  const self = { dataset: { node, edge }, tagName: "g", closest: (selector) => {
    if (selector.includes("input")) return field ? self : null;
    if (selector === ".hw-board") return board ? self : null;
    if (selector === "[data-route-clear]") return clear ? self : null;
    if (selector.includes("[data-node]") && node) return self;
    if (selector.includes("[data-edge]") && edge) return self;
    return null;
  } };
  return self;
}
/** The classes of the board's part `node` in the painted page. */
const classOf = (html, node) => (html.match(new RegExp(`class="([^"]*)" data-node="${node}"`)) || [])[1] || "";
/** A page whose document keeps every listener bound to it, to use as a browser would (#118): `click(selector, dataset)` and `press(key,
 *  selector, dataset)` hand the page's own listeners a target whose nearest `selector` carries `dataset`; `hover(part, slot)` moves the pointer
 *  over the slot `slot` of the schematic of `part` (null: off the slots, or off the schematic), and `status` is the line under the drawing.
 *  The note's POST answers `saved`, and `settled()` waits for every save begun (the snapshot's timers do not hold node up, so a wait is on the
 *  save itself). */
function slotPage(role, notes = {}, saved = {}) {
  const listeners = {};
  const root = { innerHTML: "", querySelector: () => null };
  const status = { innerHTML: "" };
  const doc = { getElementById: (id) => (id === "hardwareRoot" ? root : id === "hwSlotStatus" ? status : null),
                addEventListener: (kind, fn) => (listeners[kind] ||= []).push(fn), defaultView: { location: { search: "?host=sierra" } } };
  const asked = [];
  const page = new HardwarePage(doc, async (path, options = {}) => { asked.push([path, options.method || "GET", options.body || null]); return { ok: true, notes: saved }; });
  const saving = [];
  const save = page.saveNote.bind(page);
  page.saveNote = (...args) => { const done = save(...args); saving.push(done); return done; };
  page.take(answer(notes)); page.role = role; page.bind();
  const under = (selector, dataset) => ({ closest: (wanted) => (wanted === selector ? { dataset } : null) });
  const click = (selector, dataset) => { for (const fn of listeners.click) fn({ target: under(selector, dataset) }); };
  const press = (key, selector, dataset) => { for (const fn of listeners.keydown) fn({ key, target: under(selector, dataset), preventDefault() {} }); };
  const hover = (part, slot) => {
    const spot = { closest: (wanted) => (wanted === "[data-slot-part]" && part ? { dataset: { slotPart: part } } : wanted === "[data-slot-hover]" && slot ? { dataset: { slotHover: slot } } : null) };
    for (const fn of listeners.mouseover) fn({ target: spot });
  };
  return { page, root, status, asked, click, press, hover, settled: () => Promise.all(saving) };
}
/** The slots a part's panel draws, `id:state`, and the board's badges, `[part, source, words]`. */
const drawnSlots = (html) => [...html.matchAll(/data-t="hardware-slot" data-t-id="([^"]+)" data-t-state="([^"]+)"/g)].map((found) => `${found[1]}:${found[2]}`);
const drawnBadges = (html) => [...html.matchAll(/data-t="hardware-slot-badge" data-t-id="([^"]+)" data-t-state="([^"]+)"><rect[^>]*\/><text[^>]*>([^<]+)</g)]
  .map((found) => [short(found[1]), found[2], found[3]]);
const plain = (html) => html.replace(/<br>/g, " | ").replace(/<[^>]+>/g, "").replace(/&#39;/g, "'").replace(/&amp;/g, "&");
// The modules keep no state between pins: nothing to put back.
function reset() {}
"""

PINS = [
    ("speeds_are_the_standards_arithmetic", "",
     r"""[r(HardwareSpeeds.pcie(16, 8)), r(HardwareSpeeds.pcie(32, 8)), r(HardwareSpeeds.pcie(8, 4)), HardwareSpeeds.pcie(2.5, 1), HardwareSpeeds.pcie(64, 4),
        HardwareSpeeds.pcie(16, 0), HardwareSpeeds.memory(2, 4800), HardwareSpeeds.memory(2, 6000), HardwareSpeeds.memory(0, 4800), HardwareSpeeds.sata(6),
        r(HardwareSpeeds.network(1000), 4), HardwareSpeeds.pcieWords(16, 8), HardwareSpeeds.pcieWords(64, 8),
        [15.752, 31.504, 3.94, 0.25, 76.8, 936, 0.1175, 0, null].map((x) => HardwareSpeeds.said(x))]""",
     '[15.752,31.504,3.94,0.25,null,null,76.8,96,null,0.6,0.1175,"PCIe 4.0 ×8","",["15.8","31.5","3.9","0.25","76.8","936","0.12","",""]]',
     "PCIe — линии DecodeSpeed × ширина (4.0 ×8 — 15,75 ГБ/с), память — каналы × 8 байт × МТ/с (DDR5-4800 на двух — 76,8), SATA 6 Гбит/с — 0,6, гигабит сети — ≈0,12; negative: скорость не из лестницы PCIe и ноль линий — null, а не число"),

    ("passports_the_note_first_then_the_reference", "",
     r"""[HardwarePassports.disk("Samsung SSD 980 500GB"), HardwarePassports.disk("Samsung SSD 870 EVO 1TB"), HardwarePassports.disk("WDC WD5000BPVT-75HXZT3"),
        HardwarePassports.disk("WDC WD5000BPVT-75HXZT3", { readGBs: 0.1 }), HardwarePassports.module("KF560C36-32"), HardwarePassports.module("CMK32GX5M2B6000C36"),
        HardwarePassports.module("F5-6000J3038F16G"), HardwarePassports.module("M425R1GB4BB0-CQK"), HardwarePassports.module("KF560C36-32", { ratedMts: 5600 })]""",
     '[{"read":3.1,"write":2.6,"source":"table"},{"read":0.56,"write":0.53,"source":"table"},null,{"read":0.1,"write":null,"source":"hand"},'
     '{"mts":6000,"source":"table"},{"mts":6000,"source":"table"},{"mts":6000,"source":"table"},null,{"mts":5600,"source":"hand"}]',
     "паспорт: заметка оператора первой, потом справочник; номер модуля говорит его скорость (KF560C36 — 6000, Corsair и G.Skill — тоже); negative: модели нет в справочнике — null, а не догадка"),

    ("the_two_card_machine_as_parts_where_they_stand", "",
     r"""new HardwareFacts(answer()).nodes.map((node) => [short(node.id), node.role, node.title])""",
     '[["cpu","cpu","AMD Ryzen 7 9700X"],["ram","ram","Memory · 64\u00a0GB"],["pci:01:00.0","card","RTX 3090"],["pci:02:00.0","side","Samsung SSD 980 500GB"],'
     '["pci:03:00.0","card","RTX 5090"],["pci:04:00.0","switch","AMD 600 Series Chipset"],["pci:07:00.0","switch","AMD 600 Series Chipset"],'
     '["pci:09:00.0","behind","Samsung SSD 980 500GB"],["pci:0a:00.0","net","MEDIATEK Wi-Fi card"],["pci:0c:00.0","net","Intel I226-V"],'
     '["pci:0d:00.0","net","Realtek Network card"],["pci:13:00.0","side","USB · ASMedia"],["disk:sda","sata","Samsung SSD 870 EVO 1TB"],'
     '["disk:sdb","sata","TOSHIBA MK7559GSXF"],["disk:sdc","sata","WDC WD5000BPVT-75HXZT3"],["array:md127","array","RAID 0 · md127"]]',
     "части там, где стоят: карты и один NVMe на линиях процессора, второй NVMe, SATA и сеть — за цепочкой из двух чипсетов, USB4 — своим узлом; встроенная графика, контроллеры SATA и USB чипсета — не части доски"),

    ("each_link_with_its_words_and_speed", "",
     r"""new HardwareFacts(answer()).edges.filter((edge) => edge.kind !== "array").map((edge) => [short(edge.id), edge.words, r(edge.gbs), !!edge.shared])""",
     '[["cpu~ram","memory · channels: 2",76.8,false],["cpu~pci:01:00.0","PCIe 4.0 ×8",15.752,false],["cpu~pci:02:00.0","PCIe 3.0 ×4",3.94,false],'
     '["cpu~pci:03:00.0","PCIe 5.0 ×8",31.504,false],["cpu~pci:04:00.0","PCIe 4.0 ×4",7.876,true],["pci:04:00.0~pci:07:00.0","PCIe 4.0 ×4",7.876,true],'
     '["pci:07:00.0~pci:09:00.0","PCIe 3.0 ×4",3.94,false],["pci:07:00.0~pci:0a:00.0","PCIe 3.0 ×1",0.985,false],["pci:07:00.0~pci:0c:00.0","PCIe 2.0 ×1",0.5,false],'
     '["pci:07:00.0~pci:0d:00.0","PCIe 3.0 ×1",0.985,false],["cpu~pci:13:00.0","PCIe 4.0 ×4",7.876,false],["pci:04:00.0~disk:sda","SATA 6\u00a0Gbit/s",0.6,false],'
     '["pci:04:00.0~disk:sdb","SATA 3\u00a0Gbit/s",0.3,false],["pci:04:00.0~disk:sdc","SATA 3\u00a0Gbit/s",0.3,false],["pci:01:00.0~pci:03:00.0","no P2P: through RAM",null,false]]',
     "каждая связь — словами и скоростью: карта на договорённом поколении и нынешней ширине, канал чипсета общий (shared), SATA по скорости линии, P2P у GeForce нет"),

    ("a_card_link_says_what_it_takes_what_its_slot_gives_and_that_it_sleeps", "",
     r"""new HardwareFacts(answer()).edges.find((edge) => edge.id === "cpu~pci:0000:01:00.0").rows""",
     '[["The device takes","PCIe 4.0 ×16 · 31.5\u00a0GB/s"],["The slot gives","PCIe 5.0 ×8 · 31.5\u00a0GB/s"],["Works at","PCIe 4.0 ×8 · 15.8\u00a0GB/s"],'
     '["Now","PCIe 1.0 ×8 · 2\u00a0GB/s — asleep while idle"]]',
     "3090: карта умеет 4.0 ×16, слот даёт 5.0 ×8, договорились 4.0 ×8 — 15,8; сейчас 1.0 — сон без нагрузки, а не поломка"),

    ("paths_go_as_fast_as_their_narrowest_hop", "",
     r"""new HardwarePaths(new HardwareFacts(answer())).list().map((path) => [short(path.key), r(path.gbs), path.narrowest, path.effect])""",
     '[["load:array:md127",6.2,0,"a model of 20\u00a0GB ≈ 3\u00a0s"],["load:disk:sda",0.56,0,"a model of 20\u00a0GB ≈ 36\u00a0s"],'
     '["load:disk:sdc",null,-1,"a speed on the way is missing — write the disk\'s rated speed in its panel"],'
     '["layers:pci:03:00.0",31.504,1,"for every token the card reads them from here"],["layers:pci:01:00.0",15.752,1,"for every token the card reads them from here"],'
     '["pair:pci:01:00.0~pci:03:00.0",15.752,0,"no direct way: every byte goes through RAM"],["cores",76.8,-1,"how much the cores themselves read, a measurement will tell"],'
     '["net:pci:0c:00.0",0.118,0,"a model of 20\u00a0GB ≈ 2\u00a0min 50\u00a0s"]]',
     "RAID 0 — два диска по 3,1 рядом: 6,2, узко диск; 870 EVO — 0,56; WD без паспорта — «не знаю», а не догадка; Toshiba не смонтирован — пути нет; слои в RAM упираются в шину карты; 3090↔5090 через RAM — в 3090; сеть 1 Гбит/с"),

    ("the_advice_is_the_machine_s_own_figures", "",
     r"""new HardwareAdvice(new HardwareFacts(answer())).list().map((each) => [short(each.id), short(each.edge), each.title, each.text])""",
     '[["memory","cpu~ram","Memory at 4800 instead of 6000\u00a0MT/s","The modules are sold at 6000\u00a0MT/s and run at 4800: the profile (EXPO or XMP) is off in the BIOS. With it, 76.8 → 96\u00a0GB/s (+25\u00a0%). Layers and experts kept in RAM get faster."],'
     '["net:pci:0c:00.0","pci:07:00.0~pci:0c:00.0","eno1: link 1000 of 2500\u00a0Mbit/s","The card takes 2500\u00a0Mbit/s and its link came up at 1000: the cable or the switch\'s port."],'
     '["lanes:pci:01:00.0","cpu~pci:01:00.0","RTX 3090 on ×8 of ×16","Its slot gives ×8: 15.8\u00a0GB/s. On all its lanes the card would take 31.5\u00a0GB/s."],'
     '["lanes:pci:03:00.0","cpu~pci:03:00.0","RTX 5090 on ×8 of ×16","Its slot gives ×8: 31.5\u00a0GB/s. On all its lanes the card would take 63\u00a0GB/s."],'
     '["shared:pci:09:00.0","cpu~pci:04:00.0","Samsung SSD 980 500GB stands behind the chipset","It shares the 7.9\u00a0GB/s link to the processor with everything behind the chipset."]]',
     "память на 4800 из 6000 (+25\u00a0%), сеть 1 из 2,5 Гбит/с, обе карты на ×8 из ×16, диск массива за чипсетом делит канал 7,9 ГБ/с до процессора"),

    ("an_admins_note_wins_over_the_reference", "",
     r"""(() => { const facts = new HardwareFacts(answer({ "disk:WDC WD5000BPVT-75HXZT3": { readGBs: 0.1 }, "memory:KF560C36-32": { ratedMts: 5600 } }));
        const paths = new HardwarePaths(facts).list();
        return [r(paths.find((path) => path.key === "load:disk:sdc").gbs), facts.memory.rated, facts.memory.ratedSource,
                new HardwareAdvice(facts).memory().title, facts.node("disk:sdc").facts[0]]; })()""",
     '[0.1,5600,"hand","Memory at 4800 instead of 5600\u00a0MT/s",{"words":"Sold to read 0.1\u00a0GB/s · write ?\u00a0GB/s","source":"hand"}]',
     "вписанный паспорт диска даёт пути скорость, вписанная скорость модулей берёт верх над номером модели — и значок говорит «вписано»"),

    ("a_scout_that_does_not_tell_is_said_and_a_machine_that_tells_nothing_is_not_known", "",
     r"""(() => { const silent = new HardwareFacts({ ok: true, hostId: "sierra", hardware: { ok: false, error: "the scout reads the hardware on Linux and macOS only" }, notes: {} });
        const bare = new HardwareFacts({ ok: true, hostId: "sierra", hardware: { ok: true, system: "linux", pci: [], storage: { disks: [], arrays: [], mounts: [] }, network: [] }, notes: {} });
        const cores = new HardwarePaths(bare).list();
        return [silent.isRead(), silent.nodes.length, silent.error(), bare.nodes.map((node) => node.id), bare.edges.map((edge) => [edge.id, edge.gbs, edge.source]),
                bare.node("ram").facts[0].source, cores.map((path) => [path.key, path.gbs]), new HardwareAdvice(bare).list().length]; })()""",
     '[false,0,"the scout reads the hardware on Linux and macOS only",["cpu","ram"],[["cpu~ram",null,"unknown"]],"unknown",[["cores",null]],0]',
     "negative: скаут, который не рассказывает, — слова, а не пустая машина; машина без сведений — процессор и память «не знаю», связь без скорости, путь «не знаю», советов нет"),

    ("the_board_places_every_part_and_no_two_overlap", "",
     r"""(() => { const facts = new HardwareFacts(answer()); const board = new HardwareBoard(facts);
        const boxes = facts.nodes.map((node) => [node.id, board.places.get(node.id)]);
        const overlap = boxes.flatMap(([a, p], i) => boxes.slice(i + 1).filter(([, q]) => p.x < q.x + q.w && q.x < p.x + p.w && p.y < q.y + q.h && q.y < p.y + p.h).map(([b]) => short(a) + " & " + short(b)));
        const top = (id) => board.places.get(id).y;
        return [boxes.every(([, place]) => !!place), overlap, top("pci:0000:01:00.0") < top("cpu"), top("cpu") < top("pci:0000:04:00.0"),
                top("pci:0000:04:00.0") < top("pci:0000:07:00.0"), board.places.get("ram").x < board.places.get("cpu").x,
                board.places.get("pci:0000:02:00.0").x > board.places.get("cpu").x, Math.max(...facts.ofRole("net").map((node) => top(node.id))) > top("pci:0000:07:00.0")]; })()""",
     '[true,[],true,true,true,true,true,true]',
     "доска раскладывает каждую часть и ни одна не наезжает на другую: карты над процессором, чипсеты цепочкой вниз, память слева, части на линиях процессора справа, сеть ниже чипсетов"),

    ("the_board_draws_parts_links_and_flags", "",
     r"""(() => { const facts = new HardwareFacts(answer()); const advice = new HardwareAdvice(facts).list();
        const html = new HardwareBoard(facts, { chosen: "ram", flagged: new Map(advice.map((each) => [each.edge, each.title])) }).html();
        const count = (text) => html.split(text).length - 1;
        return [count('data-t="hardware-node"'), count('data-t="hardware-link"'), count("hw-flag"), count("hw-chosen"), html.includes(">76.8\u00a0GB/s<"), html.includes("hw-p2p")]; })()""",
     '[16,15,5,1,true,true]',
     "SVG: 16 частей, 15 подписей связей (у массива — пунктир без подписи), пять оранжевых флажков совета, выбранная память и P2P пунктиром"),
    ("the_marks_are_explained_the_board_fits_and_a_chosen_flag_stays_orange", "",
     r"""(() => { const shown = pageOf(); shown.page.take(answer()); shown.page.paint(); const html = shown.root.innerHTML;
        const css = readFileSync(process.env.JS_ROOT + "/../css/hardware.css", "utf8");
        const facts = new HardwareFacts(answer()); const board = new HardwareBoard(facts);
        const right = board.places.get("pci:0000:02:00.0").x; const array = board.places.get("array:md127").x;
        return [html.includes('data-t="hardware-legend-flag"') && html.includes("it could go faster: click the link to see how"),
                html.includes("The narrowest hop of each path is framed in orange: it sets the path&#39;s speed.") || html.includes("The narrowest hop of each path is framed in orange: it sets the path's speed."),
                html.includes("<title>RTX 3090 on ×8 of ×16</title>"), array - right - HardwareBoard.W, /\.hw-board \{[^}]*max-width: 100%/.test(css),
                css.indexOf(".hw-label.hw-flag.hw-on rect") > css.indexOf(".hw-label.hw-on rect")]; })()""",
     '[true,true,true,70,true,true]',
     "«!» объяснён в легенде, оранжевая рамка в путях — над путями; «!» при наведении говорит заголовок своей подсказки; массивы на полпромежутка от правой колонки, плата ужимается по колонке, а не режется краем; рамка подсказки остаётся оранжевой и у выбранной части (её правило — после правила выбора)"),

    ("the_page_paints_board_panel_paths_and_says_a_silent_scout", "",
     r"""(() => { const shown = pageOf(); shown.page.take(answer()); shown.page.paint();
        const silent = pageOf(); silent.page.take({ ok: true, hostId: "sierra", hardware: { ok: false, error: "an older scout" }, notes: {} }); silent.page.paint();
        const none = pageOf(); none.page.host = ""; none.page.load();
        const html = shown.root.innerHTML; const count = (text) => html.split(text).length - 1;
        return [shown.page.state, count('data-t="hardware-board"'), count('data-t="hardware-panel"'), count('data-t="hardware-path"'), html.includes("AMD Ryzen 7 9700X"),
                silent.page.state, silent.root.innerHTML.includes("an older scout") && silent.root.innerHTML.includes('data-t="hardware-silent"'),
                !silent.root.innerHTML.includes("hardware-board"), none.page.state, none.page.error]; })()""",
     '["read",1,1,8,true,"silent",true,true,"failed","No machine is named: open this page from a machine\'s page."]',
     "страница рисует доску, панель и восемь путей; скаут, который не рассказывает, — его словами без доски; без машины в адресе — отказ словами"),

    ("a_refusal_inside_an_answer_is_said_in_the_page_s_language", "",
     r"""await (async () => { const refused = { ok: false, error: "wire", key: "driverOtherMachine", params: { host: "Studio", other: "Lab" } };
        const silent = pageOf(); silent.page.take({ ok: true, hostId: "sierra", hardware: refused, notes: {} });
        const text = (root) => root.innerHTML.replace(/<[^>]*>/g, " ");
        const said = [];
        for (const lang of ["ru", "en"]) {
          await I18N.setLang(lang);
          silent.page.relabel();
          const { page, root } = measuringPage(async (path, options) => (options?.method === "POST" ? { measure: { steps: [] } } : { measure: refused }));
          await page.measure();
          said.push([text(silent.root).match(/(По адресу|Another machine)[^.]*\./)?.[0], page.run.state, page.run.words, /wire/.test(silent.root.innerHTML + root.innerHTML)]);
        }
        return said; })()""",
     '[["По адресу машины «Studio» отвечает другая машина «Lab».","refused","По адресу машины «Studio» отвечает другая машина «Lab».",false],'
     '["Another machine, Lab, answers at the address of Studio.","refused","Another machine, Lab, answers at the address of Studio.",false]]',
     "отказ другой машины (#771) внутри удачного ответа — словами страницы на её языке: и вместо железа, и вместо замера; английские слова контроллера на экран не идут"),

    ("an_admin_writes_a_note_and_the_figures_take_it", "",
     r"""await (async () => { const { page, root, asked } = pageOf({ "/api/fleet/hardware/note": { ok: true, notes: { "disk:WDC WD5000BPVT-75HXZT3": { readGBs: 0.1 } } } });
        page.take(answer()); page.role = "admin"; page.chosen = "disk:sdc"; page.paint();
        const before = root.innerHTML.includes('data-t="hardware-note-edit"');
        await page.saveNote("disk:WDC WD5000BPVT-75HXZT3|readGBs", "0.1");
        const viewer = pageOf(); viewer.page.take(answer()); viewer.page.role = "viewer"; viewer.page.chosen = "disk:sdc"; viewer.page.paint();
        return [before, asked, r(new HardwarePaths(page.facts).list().find((path) => path.key === "load:disk:sdc").gbs), root.innerHTML.includes("0.1"),
                viewer.root.innerHTML.includes('data-t="hardware-note-edit"')]; })()""",
     '[true,[["/api/fleet/hardware/note","POST",{"hostId":"sierra","part":"disk:WDC WD5000BPVT-75HXZT3","field":"readGBs","value":"0.1"}]],0.1,true,false]',
     "admin вписывает паспорт диска: страница шлёт поле части и перерисовывает путь с новой скоростью; negative: у viewer кнопки «вписать» нет"),
    ("a_language_chosen_after_the_answer_relabels_the_board_too", "",
     r"""await (async () => { const { page, root } = pageOf(); page.take(answer()); page.paint();
        await I18N.setLang("ru");
        page.paint();
        const frameOnly = [root.innerHTML.includes("прочитано"), root.innerHTML.includes("own memory 936\u00a0GB/s")];
        page.relabel();
        const relabelled = [root.innerHTML.includes("своя память 936\u00a0ГБ/с"), root.innerHTML.includes("Слот на плате") || root.innerHTML.includes("Устройство умеет"),
                            root.innerHTML.includes("own memory 936\u00a0GB/s")];
        await I18N.setLang("en");
        return [frameOnly, relabelled]; })()""",
     '[[true,true],[true,true,false]]',
     "язык, выбранный после ответа скаута, перекладывает и плату: слова частей и связей собираются при чтении ответа — их собирают заново; negative: одна перерисовка оставляет плату на прежнем языке (это и было видно на живой странице)"),
    ("a_mac_is_one_chip_with_its_parts_around_it", "",
     r"""HardwareChipFacts.of(mac()).nodes.map((node) => [node.id, node.role, node.title])""",
     '[["cpu","cpu","Apple M1"],["ram","ram","Unified memory · 16\u00a0GB"],["pci:wlan","net","Wi-Fi card"],["pci:pcie-xhci","top","USB controller"],'
     '["pci:lan-1gb","net","Broadcom 57762-A0"],["disk:disk0","side","APPLE SSD AP0256Q"],["ports:thunderbolt","top","Thunderbolt × 2"]]',
     "Mac — одна микросхема: память и SSD по бокам, порты и USB сверху, сеть снизу; negative: Bluetooth (сетевой класс, но без интерфейса) не второй Wi-Fi, мосты микросхемы — не части"),

    ("a_mac_s_links_with_their_words_speeds_and_sources", "",
     r"""HardwareChipFacts.of(mac()).edges.map((edge) => [edge.id, edge.words, r(edge.gbs), edge.source])""",
     '[["cpu~ram","unified memory",68.25,"table"],["cpu~pci:wlan","PCIe 2.0 ×1",0.5,"seen"],["cpu~pci:pcie-xhci","PCIe 2.0 ×1",0.5,"seen"],'
     '["cpu~pci:lan-1gb","PCIe 1.0 ×1",0.25,"seen"],["cpu~disk:disk0","Apple Fabric",null,"unknown"],["cpu~ports:thunderbolt","40\u00a0Gbit/s",5,"seen"]]',
     "общая память — 68,25 ГБ/с по справочнику (цифра Apple для M1), линии PCIe ×1 с машины, SSD внутри микросхемы — «не знаю», Thunderbolt 40 Гбит/с — 5 ГБ/с"),

    ("a_mac_s_chip_and_memory_say_what_the_mac_told", "",
     r"""(() => { const facts = HardwareChipFacts.of(mac()); const chip = facts.node("cpu");
        return [chip.blocks, chip.facts.map((fact) => [fact.words, fact.source]), facts.node("ram").facts.map((fact) => [fact.words, fact.source]),
                facts.edges.find((edge) => edge.id === "cpu~ram").rows]; })()""",
     '[[["Processor","4 + 4 cores"],["Graphics","8 cores"],["Neural engine",""]],'
     '[["Processor: 4 performance and 4 efficiency cores","seen"],["Graphics on the chip: 8 cores","seen"],["Mac mini (Macmini9,1), firmware 20457.41.3","seen"]],'
     '[["Type: LPDDR4, Hynix","seen"],["By default macOS lets the graphics take up to ≈10.7\u00a0GB of it","table"]],'
     '[["Works at","68.3\u00a0GB/s, Apple\'s figure for the Apple M1"],["Who reads it","the processor, the graphics and the neural engine, with no PCIe between them"]]]',
     "микросхема: 4+4 ядра и 8 графических — с машины; нейроядра без числа — машина его не говорит; графике по умолчанию — 2/3 из 16 ГБ, ≈10,7 (справочник)"),

    ("a_mac_s_paths_from_the_one_memory", "",
     r"""new HardwarePaths(HardwareChipFacts.of(mac())).list().map((path) => [path.key, r(path.gbs), path.narrowest, path.effect])""",
     '[["load:disk:disk0",null,-1,"a speed on the way is missing — write the disk\'s rated speed in its panel"],'
     '["chip",68.25,-1,"a model of 10\u00a0GB: at most ≈6.8\u00a0tokens/s (the memory\'s speed ÷ the model)"],'
     '["net:pci:lan-1gb",0.118,0,"a model of 10\u00a0GB ≈ 85\u00a0s"],["port:ports:thunderbolt",5,0,"nothing is connected to it"]]',
     "пути Mac на модели, что влезает в долю графики (10 ГБ): графика читает её из общей памяти — не больше ≈6,8 токенов/с; SSD без паспорта — «не знаю»; сеть 1 Гбит/с; на Thunderbolt пусто"),

    ("a_mac_s_advice_the_unseen_ssd_and_the_shared_memory", "",
     r"""new HardwareAdvice(HardwareChipFacts.of(mac())).list().map((each) => [each.id, each.edge, each.title, each.text])""",
     '[["unseen:disk:disk0","cpu~disk:disk0","The speed of APPLE SSD AP0256Q is not seen","Its controller is inside the chip and shows no line. Write the reading speed its maker gives in its panel, and the paths take it."],'
     '["unified","cpu~ram","One memory for everything","16\u00a0GB are shared by the processor, the graphics, the neural engine and macOS itself. By default the graphics take up to ≈10.7\u00a0GB: a bigger model does not fit."]]',
     "советы Mac: скорость SSD внутри микросхемы не видна — вписать паспорт; память одна на всех — графике ≈10,7 из 16 ГБ, модель больше не влезет"),

    ("a_mac_s_board_puts_the_chip_in_the_middle_and_nothing_overlaps", "",
     r"""(() => { const facts = HardwareChipFacts.of(mac()); const board = new HardwareBoard(facts); const html = board.html();
        const boxes = facts.nodes.map((node) => [node.id, board.places.get(node.id)]);
        const overlap = boxes.flatMap(([a, p], i) => boxes.slice(i + 1).filter(([, q]) => p.x < q.x + q.w && q.x < p.x + p.w && p.y < q.y + q.h && q.y < p.y + p.h).map(([b]) => a + " & " + b));
        const at = (id) => board.places.get(id); const chip = at("cpu");
        return [boxes.every(([, place]) => !!place), overlap, at("ports:thunderbolt").y + 64 < chip.y, at("pci:pcie-xhci").y + 64 < chip.y,
                facts.ofRole("net").every((node) => at(node.id).y > chip.y + chip.h), at("ram").x < chip.x, at("disk:disk0").x > chip.x + chip.w, chip.h,
                html.split('class="hw-block"').length - 1, html.includes(">68.3\u00a0GB/s<")]; })()""",
     '[true,[],true,true,true,true,true,176,3,true]',
     "доска Mac: микросхема в середине выше обычного, внутри три блока; порты и USB над ней, сеть под ней, память слева, SSD справа, ни одна часть не наезжает на другую"),

    ("a_mac_says_what_it_does_not_know_and_a_pc_stays_a_pc", "",
     r"""(() => { const m3 = mac(); m3.hardware.processor.model = "Apple M3 Max"; m3.hardware.memory.totalBytes = 48 * 2 ** 30; m3.hardware.network[1].state = "up";
        const facts = HardwareChipFacts.of(m3); const paths = new HardwarePaths(facts); const memory = facts.edges.find((edge) => edge.id === "cpu~ram");
        return [memory.gbs, memory.source, facts.node("ram").facts.map((fact) => [fact.words, fact.source]), paths.modelGb(),
                paths.list().find((path) => path.key === "chip").effect, new HardwareAdvice(facts).list().map((each) => each.id), facts.node("pci:wlan").sub,
                HardwareChipFacts.of(answer()).constructor.name, HardwareChipFacts.of(answer()).isChip()]; })()""",
     '[null,"unknown",[["Type: LPDDR4, Hynix","seen"],["How much of it the graphics may take is not known here","unknown"]],20,'
     '"the reference does not know this chip\'s memory speed",["unseen:disk:disk0"],"connected, speed not told","HardwareFacts",false]',
     "negative: M3 Max продавался с двумя памятями — скорость «не знаю», а не догадка; доля графики у Mac на 48 ГБ здесь не известна — так и сказано, совета нет; Wi-Fi в сети без скорости — «подключена», а не «нет кабеля»; ответ Linux читается как PC"),
    ("what_was_measured_stands_on_each_part_with_when", "",
     r"""(() => { const facts = new HardwareFacts(measured());
        return [facts.nodes.filter((node) => node.measured).map((node) => [short(node.id), node.sub, node.facts[0]]),
                facts.edges.find((edge) => edge.id === "cpu~ram").rows.at(-1), facts.node("pci:0000:0d:00.0").measured ?? null]; })()""",
     '[[["pci:0c:00.0","measured 0.11 · link 1000 of 2500\u00a0Mbit/s",{"words":"Measured 11/15, 10:00 AM: 0.11\u00a0GB/s from the controller","source":"measured"}],'
     '["disk:sda","measured 0.52 · 1.0\u00a0TB · /, /boot/efi",{"words":"Measured 11/15, 10:00 AM: reads 0.52\u00a0GB/s","source":"measured"}],'
     '["array:md127","measured 5.4 · 1.0\u00a0TB · /mnt/nvme",{"words":"Measured 11/15, 10:00 AM: reads 5.4\u00a0GB/s","source":"measured"}]],'
     '["Measured","58.3\u00a0GB/s · 11/15, 10:00 AM"],null]',
     "замер стоит на своей части с датой: массив и SATA читают замеренное, сеть eno1 — что притянула, связь с памятью — копирование ядрами; negative: карта без замера (enp13s0) замера не получает"),

    ("the_paths_go_at_what_was_measured", "",
     r"""new HardwarePaths(new HardwareFacts(measured())).list().filter((path) => ["load:array:md127", "load:disk:sda", "cores", "net:pci:0000:0c:00.0"].includes(path.key))
        .map((path) => [short(path.key), path.hops.map((hop) => [hop.gbs, hop.source]), path.effect])""",
     '[["load:array:md127",[[5.4,"measured"],[58.3,"measured"],[31.504,"seen"]],"a model of 20\u00a0GB ≈ 4\u00a0s"],'
     '["load:disk:sda",[[0.52,"measured"],[58.3,"measured"],[31.504,"seen"]],"a model of 20\u00a0GB ≈ 38\u00a0s"],'
     '["cores",[[58.3,"measured"]],"what the cores read and write, as the machine measured it"],'
     '["net:pci:0c:00.0",[[0.112,"measured"],[58.3,"measured"]],"a model of 20\u00a0GB ≈ 2\u00a0min 59\u00a0s"]]',
     "пути идут по замеру: RAID 0 — 5,4 вместо паспорта 6,2, 870 EVO — 0,52 вместо 0,56, память — 58,3 вместо 76,8, сеть — 0,112 вместо расчёта по связи; путь ядер говорит, что это замер"),

    ("the_page_measures_and_follows_the_steps_to_their_end", "",
     r"""await (async () => { let looks = 0; const asked = [];
        const { page, root } = measuringPage(async (path, options = {}) => { asked.push([path, options.method || "GET", options.body || null]);
          if (options.method === "POST") return { ok: true, hostId: "sierra", measure: { ok: true, state: "running", steps: RUNNING } };
          looks += 1;
          return looks < 2 ? { ok: true, measure: { ok: true, state: "running", steps: RUNNING } } : { ok: true, measure: { ok: true, state: "done", steps: DONE }, kept: MEASURES }; });
        page.paint();
        const button = root.innerHTML.includes('data-t="hardware-measure-start"');
        await page.measure();
        const html = root.innerHTML; const count = (text) => html.split(text).length - 1;
        return [button, asked, page.run.state, count('data-t="hardware-measure-step"'), count('hardware-measure-step" data-t-state="done"'), count('hardware-measure-step" data-t-state="skipped"'),
                html.includes("Reading a model file of 20\u00a0GB on RAID 0 · md127 (/mnt/nvme), 5\u00a0s") && html.includes("the controller did not send: 404"),
                page.facts.node("array:md127").sub, html.includes("Measure again"), html.includes('class="hw-measured"')]; })()""",
     '[true,[["/api/fleet/hardware/measure","POST",{"hostId":"sierra"}],["/api/fleet/hardware/measure?hostId=sierra","GET",null],'
     '["/api/fleet/hardware/measure?hostId=sierra","GET",null]],"done",3,2,1,true,"measured 5.4 · 1.0\u00a0TB · /mnt/nvme",true,true]',
     "кнопка шлёт замер, страница следит за шагами до конца (два взгляда), рисует шаги словами — пропущенный с причиной скаута — и встаёт с новыми цифрами: массив «замер 5,4», связь с памятью несёт замер на подписи"),

    ("a_refusal_is_said_and_a_measurement_already_running_is_followed", "",
     r"""await (async () => {
        const busy = Object.assign(new Error("the machine is busy: a request is being answered. Measure it once it is quiet"), { status: 409 });
        const refused = measuringPage(async (path, options = {}) => { if (options.method === "POST") throw busy; return { ok: true, measure: { ok: true, state: "done", steps: DONE }, kept: {} }; });
        await refused.page.measure();
        let looks = 0;
        const running = measuringPage(async (path, options = {}) => { if (options.method === "POST") throw new Error("a measurement runs already: wait for its end");
          looks += 1; return looks < 2 ? { ok: true, measure: { ok: true, state: "running", steps: RUNNING } } : { ok: true, measure: { ok: true, state: "done", steps: DONE }, kept: MEASURES }; });
        await running.page.measure();
        const viewer = measuringPage(async () => ({})); viewer.page.role = "viewer"; viewer.page.paint();
        return [refused.page.run.state, refused.root.innerHTML.includes("Not measured: the machine is busy: a request is being answered"),
                refused.page.facts.node("array:md127").measured ?? null, running.page.run.state, running.page.facts.node("array:md127").measured.gbs,
                viewer.root.innerHTML.includes('data-t="hardware-measure-start"')]; })()""",
     '["refused",true,null,"done",5.4,false]',
     "занятая машина — отказ словами скаута, старые шаги не рисуются за новый замер; замер, начатый другим admin, страница подхватывает и доводит до цифр; negative: у viewer кнопки нет — замер нагружает машину"),

    ("a_mac_s_ssd_measured_is_no_longer_unseen", "",
     r"""(() => { const kept = { ...mac(), measures: { "disk:disk0": { kind: "disk", target: "disk0", mount: "/System/Volumes/Data", gbs: 2.6, at: 1763200800 } } };
        kept.measures.memory = { kind: "memory", threads: 8, gbs: 20.7, at: 1763200800 };
        const facts = HardwareChipFacts.of(kept); const paths = new HardwarePaths(facts).list(); const chip = paths.find((path) => path.key === "chip");
        return [new HardwareAdvice(facts).list().map((each) => each.id), paths.find((path) => path.key === "load:disk:disk0").gbs, facts.node("disk:disk0").sub,
                [chip.gbs, chip.hops[0].source], paths.find((path) => path.key === "load:disk:disk0").hops[1].source]; })()""",
     '[["unified"],2.6,"measured 2.6 · 251\u00a0GB · /System/Volumes/Data, /",[68.25,"table"],"measured"]',
     "SSD внутри микросхемы после замера больше не «не виден»: подсказка уходит, путь модели с него идёт по замеру 2,6 ГБ/с; negative: графика читает общую память не скоростью копирования ядрами процессора — её путь остаётся на цифре Apple, 68,25"),
    ("a_card_s_measurement_stands_on_its_link_and_the_paths_through_it_go_at_it", "",
     r"""(() => { const facts = new HardwareFacts(withCard()); const link = facts.edges.find((edge) => edge.id === "cpu~pci:0000:01:00.0");
        const paths = new HardwarePaths(facts).list(); const hop = (key) => paths.find((path) => short(path.key) === key);
        const html = new HardwareBoard(facts).html();
        return [facts.node("pci:0000:01:00.0").facts[0], link.rows.at(-1), html.includes(">measured 13.4<"), facts.node("pci:0000:03:00.0").measured ?? null,
                hop("layers:pci:01:00.0").hops.map((each) => [each.gbs, each.source]), hop("pair:pci:01:00.0~pci:03:00.0").hops.map((each) => [each.name, each.gbs, each.source])]; })()""",
     '[{"words":"Measured 11/15, 10:00 AM: memory → card 13.4\u00a0GB/s, card → memory 13.2\u00a0GB/s","source":"measured"},'
     '["Measured","memory → card 13.4\u00a0GB/s, back 13.2\u00a0GB/s · 11/15, 10:00 AM"],true,null,'
     '[[58.3,"measured"],[13.354,"measured"]],[["RTX 3090",13.354,"measured"],["processor and RAM",58.3,"measured"],["RTX 5090",31.504,"seen"]]]',
     "замер карты стоит на её связи (третья строка подписи, строка в панели) и в её фактах — обе стороны; слои в RAM для 3090 и путь 3090 ↔ 5090 идут по замеру 13,4 вместо расчёта 15,8; negative: незамеренная 5090 остаётся на расчёте"),

    ("a_card_step_is_named_by_the_board_and_a_busy_card_says_why", "",
     r"""await (async () => {
        const steps = [{ kind: "card", target: "0000:01:00.0", name: "NVIDIA GeForce RTX 3090", seconds: 2, state: "done", gbs: 13.354, fromCardGbs: 13.184 },
                       { kind: "card", target: "0000:03:00.0", name: "NVIDIA GeForce RTX 5090", seconds: 2, state: "skipped", reason: "a program computes on it (basalt): measured once it is free" }];
        const { page, root } = measuringPage(async (path, options = {}) => options.method === "POST" ? { ok: true, measure: { ok: true, state: "running", steps } }
          : { ok: true, measure: { ok: true, state: "done", steps }, kept: { "card:0000:01:00.0": CARD } });
        await page.measure();
        const html = root.innerHTML;
        return [html.includes("RTX 3090 ↔ memory, 2\u00a0s") && html.includes("→ 13.4\u00a0GB/s to the card, 13.2 back"),
                html.includes("RTX 5090 ↔ memory, 2\u00a0s") && html.includes("a program computes on it (basalt): measured once it is free"),
                page.facts.node("pci:0000:01:00.0").measured.gbs]; })()""",
     '[true,true,13.354]',
     "шаг карты назван именем с платы и показывает обе стороны; карта, на которой считает программа, — пропущена со словами скаута; после замера 3090 несёт его"),
    ("a_part_s_line_is_said_once_in_its_panel", "",
     r"""(() => { const { page } = pageOf(); page.take(mac());
        const head = (id) => { page.chosen = id; return page.panelHtml([]).split('<div class="hw-links">')[0]; };
        const once = page.facts.nodes.filter((node) => node.sub).map((node) => head(node.id).split(node.sub).length - 1);
        const lines = ["cpu", "disk:disk0"].map((id) => head(id).includes('class="hw-sub-line"'));
        return [[...new Set(once)], lines]; })()""",
     '[[1],[false,true]]',
     "панель говорит вторую строку части один раз: ядра процессора, связь сетевой карты, тип памяти — фактом, без такой же подписи над ним (так было на живой странице Mac mini); negative: размер и места диска, которых в фактах нет, остаются подписью"),
    ("a_mac_s_ports_line_fits_the_board_in_every_language", "",
     r"""await (async () => { const out = {};
        for (const lang of ["en", "ru", "de", "es", "zh", "ar"]) { await I18N.setLang(lang);
          out[lang] = HardwareChipFacts.of(mac()).node("ports:thunderbolt").sub.length <= HardwareBoard.SUB_FITS; }
        await I18N.setLang("en"); return out; })()""",
     '{"en":true,"ru":true,"de":true,"es":true,"zh":true,"ar":true}',
     "строка свободных портов Thunderbolt («по 40 Гбит/с · все свободны») влезает в рамку платы на всех шести языках; прежняя «ничего не подключено» обрезалась по-русски, по-немецки, по-испански и по-арабски"),
    ("a_route_between_two_parts_goes_through_the_memory_at_its_narrowest_hop", "",
     r"""(() => { const R = new HardwareRoute(HardwareChipFacts.of(answer()));
        const brief = (one, other) => { const route = R.between(one, other);
          return route && [route.hops.map((hop) => [hop.name, r(hop.gbs)]), r(route.gbs), route.narrowest, route.effect, route.edges.size]; };
        return [brief("disk:sda", "pci:0000:01:00.0"), brief("array:md127", "pci:0000:03:00.0"), brief("pci:0000:01:00.0", "pci:0000:03:00.0"),
                brief("cpu", "ram"), R.between("pci:0000:04:00.0", "ram"), R.between("disk:sda", "disk:sda")]; })()""",
     '[[[["Samsung SSD 870 EVO 1TB",0.56],["Samsung SSD 870 EVO 1TB · SATA 6\u00a0Gbit/s",0.6],["AMD 600 Series Chipset · PCIe 4.0 ×4",7.876],["RAM",76.8],["RTX 3090 · PCIe 4.0 ×8",15.752]],0.56,0,"a model of 20\u00a0GB ≈ 36\u00a0s",4],[[["RAID 0 · md127",6.2],["RAM",76.8],["RTX 5090 · PCIe 5.0 ×8",31.504]],6.2,0,"a model of 20\u00a0GB ≈ 3\u00a0s",8],[[["RTX 3090 · PCIe 4.0 ×8",15.752],["RAM",76.8],["RTX 5090 · PCIe 5.0 ×8",31.504]],15.752,0,"no direct way: every byte goes through RAM",3],[[["RAM",76.8]],76.8,-1,"how much the cores themselves read, a measurement will tell",1],null,null]',
     "путь между любыми двумя частями — вверх по связям к процессору, через память и вниз: 870 EVO → RTX 3090 идёт со скоростью самого диска 0,56 (SATA 0,6, канал чипсета 7,9, память 76,8, ×8 карты 15,75); RAID 0 → RTX 5090 — по чтению массива 6,2: его диски делят работу, их связи не звенья подряд; карта ↔ карта — через память, узкое место ×8 у 3090; ядра ↔ память — одно звено; negative: чипсет — не конец пути, путь из части в неё же — не путь"),
    ("a_hop_not_known_makes_the_route_not_known_and_a_measured_part_goes_at_its_measurement", "",
     r"""(() => { const R = new HardwareRoute(HardwareChipFacts.of(answer())); const M = new HardwareRoute(HardwareChipFacts.of(measured()));
        const ssd = new HardwareRoute(HardwareChipFacts.of(mac())).between("disk:disk0", "ram");
        const kept = { ...mac(), measures: { "disk:disk0": { kind: "disk", target: "disk0", mount: "/System/Volumes/Data", gbs: 2.6, at: 1763200800 } } };
        const measuredSsd = new HardwareRoute(HardwareChipFacts.of(kept)).between("disk:disk0", "ram");
        const toshiba = R.between("disk:sdb", "ram"); const raid = M.between("array:md127", "pci:0000:03:00.0");
        return [[toshiba.gbs, toshiba.effect], [raid.hops.map((hop) => [hop.name, r(hop.gbs), hop.source]), r(raid.gbs)],
                [ssd.gbs, ssd.hops.map((hop) => hop.name)], [r(measuredSsd.gbs), measuredSsd.hops.map((hop) => [hop.name, hop.source])]]; })()""",
     '[[null,"no speed on the way: TOSHIBA MK7559GSXF"],[[["RAID 0 · md127",5.4,"measured"],["RAM",58.3,"measured"],["RTX 5090 · PCIe 5.0 ×8",31.504,"seen"]],5.4],[null,["APPLE SSD AP0256Q","APPLE SSD AP0256Q · Apple Fabric","unified memory"]],[2.6,[["APPLE SSD AP0256Q","measured"],["unified memory","table"]]]]',
     "звено без скорости делает путь «не знаю» и называется (паспорт TOSHIBA не вписан); замеренная часть идёт по замеру до самой памяти: RAID 0 — 5,4, связи по пути он уже прошёл; negative: SSD Mac без замера — «не знаю» (Apple Fabric без скорости), с замером 2,6 — путь известен"),
    ("the_page_opens_with_nothing_chosen_and_a_click_esc_or_an_empty_spot_choose_and_clear", "",
     r"""(() => { const { page, root, on } = boundPage();
        const opened = [root.innerHTML.includes('data-t="hardware-nothing"'), root.innerHTML.includes("hw-chosen"), root.innerHTML.includes('data-t="hardware-legend-route"')];
        on.click({ target: target({ node: "pci:0000:01:00.0" }), timeStamp: 10000 });
        const chosen = [page.chosen, classOf(root.innerHTML, "pci:0000:01:00.0"), root.innerHTML.includes('data-t="hardware-nothing"')];
        on.keydown({ key: "Escape", target: target({ field: true }) });
        const typing = page.chosen;
        on.keydown({ key: "Escape", target: target({ board: false }) });
        const escaped = [page.chosen, root.innerHTML.includes('data-t="hardware-nothing"')];
        on.click({ target: target({ edge: "cpu~ram" }), timeStamp: 11000 });
        const link = page.chosen;
        on.click({ target: target(), timeStamp: 12000 });
        return [opened, chosen, typing, escaped, link, page.chosen, root.innerHTML.includes('data-t="hardware-nothing"')]; })()""",
     '[[true,false,true],["pci:0000:01:00.0","hw-node hw-card hw-chosen",false],"pci:0000:01:00.0",["",true],"cpu~ram","",true]',
     "страница открывается без выбранной части: в панели «Ничего не выбрано» и как протянуть путь (владелец: «как будто всегда надо что-то выделять»); нажатие на часть выбирает её, Esc и пустое место на плате снимают выбор; negative: Esc в поле, которое пишут, принадлежит полю — выбор остаётся"),
    ("dragging_from_a_part_to_another_keeps_the_route_and_its_click_is_no_choice", "",
     r"""(() => { const { page, root, on } = boundPage();
        const flagsBefore = root.innerHTML.includes("hw-flag");
        on.pointerdown({ button: 0, target: target({ node: "disk:sda" }), clientX: 100, clientY: 100 });
        on.pointermove({ target: target({ node: "disk:sda" }), clientX: 103, clientY: 102 });
        const still = page.drag;
        on.pointermove({ target: target(), clientX: 160, clientY: 100 });
        const started = [page.drag?.from, page.drag?.over, root.innerHTML.includes('data-t="hardware-route-drag"'), root.innerHTML.includes('id="hwDragLine"')];
        on.pointermove({ target: target({ node: "pci:0000:04:00.0" }), clientX: 200, clientY: 140 });
        const chipset = page.drag?.over;
        on.pointermove({ target: target({ node: "pci:0000:01:00.0" }), clientX: 300, clientY: 40 });
        const html = root.innerHTML;
        const preview = [page.drag?.over, html.includes('data-t="hardware-route"'), html.includes('data-t="hardware-route-clear"'), classOf(html, "disk:sda"),
                         classOf(html, "pci:0000:01:00.0"), classOf(html, "disk:sdb"), (html.match(/hw-link [^"]*hw-route/g) || []).length];
        on.pointerup({ timeStamp: 20000 });
        const kept = [page.route, page.drag, root.innerHTML.includes('data-t="hardware-route-clear"'), root.innerHTML.includes('data-t-state="known"'), root.innerHTML.includes("hw-flag")];
        on.click({ target: target({ node: "pci:0000:01:00.0" }), timeStamp: 20100 });
        const swallowed = [page.chosen, Boolean(page.route)];
        on.click({ target: target({ clear: true, board: false }), timeStamp: 30000 });
        return [flagsBefore, still, started, chipset, preview, kept, swallowed, page.route, root.innerHTML.includes('data-t="hardware-nothing"'), root.innerHTML.includes("hw-flag")]; })()""",
     '[true,null,["disk:sda","",true,true],"",["pci:0000:01:00.0",true,false,"hw-node hw-sata hw-end hw-narrow","hw-node hw-card hw-end","hw-node hw-sata hw-faded",4],[{"from":"disk:sda","to":"pci:0000:01:00.0"},null,true,true,false],["",true],null,true,true]',
     "протянуть от части к другой: путь горит заранее, отпустили — остаётся с ✕; концы в рамке, узкое место (сам диск 870 EVO) оранжевое, части не на пути бледные, горят 4 связи; «!» советов уступают место, пока путь на плате, — оранжевое значит одно; щелчок, которым кончается протягивание, — не выбор; ✕ — снова «ничего не выбрано»; negative: сдвиг меньше 6 px — ещё щелчок, не протягивание; чипсет — не конец пути"),
    ("the_reference_names_the_board_s_slots_and_whose_lanes_each_takes", "",
     r"""(() => { const row = HardwareBoards.of(SCOUT.board);
        return [row.slots.map((slot) => [slot.id, slot.socket, slot.root, slot.gen, slot.lanes, slot.takes ? `${slot.takes.from}:${slot.takes.leaves}` : ""]),
                HardwareBoards.of({ maker: " asustek computer inc. ", name: "rog crosshair x870e hero " }) === row,
                HardwareBoards.of({ maker: "ASUSTeK COMPUTER INC.", name: "ROG STRIX B650E-F GAMING WIFI" }), HardwareBoards.of({ maker: "ASUSTeK COMPUTER INC." }),
                HardwareBoards.of(undefined)]; })()""",
     '[[["PCIEX16_1","x16","cpu",5,16,""],["PCIEX16_2","x16","cpu",5,8,"PCIEX16_1:8"],["M.2_1","m2","cpu",5,4,""],["M.2_2","m2","cpu",5,4,"PCIEX16_2:0"],'
     '["M.2_3","m2","cpu",5,4,"PCIEX16_2:4"],["M.2_4","m2","chipset",4,4,""],["M.2_5","m2","chipset",4,4,""]],true,null,null,null]',
     "справочник плат: ROG CROSSHAIR X870E HERO по сноскам ASUS — у слота гнездо, чьи линии и чьи линии он забирает данными (PCIEX16_2 оставляет PCIEX16_1 ×8, M.2_2 выключает PCIEX16_2, M.2_3 оставляет ×4); плата находится и при другом регистре и пробелах DMI; negative: чужая плата и плата без имени — null, а не догадка"),

    ("which_slots_fit_a_part_and_why_the_rest_do_not", "",
     r"""(() => { const slots = new HardwareSlots(new HardwareFacts(answer()));
        const say = (id) => slots.options(id).map((option) => `${option.slot.id} ${option.state}: ${HardwareSlots.stateWords(option)}`);
        return [slots.parts.map((part) => [short(part.id), part.socket, part.root, part.width]), say("pci:0000:01:00.0"), say("pci:0000:02:00.0"), say("pci:0000:09:00.0")]; })()""",
     '[[["pci:01:00.0","x16","cpu",8],["pci:02:00.0","m2","cpu",4],["pci:03:00.0","x16","cpu",8],["pci:09:00.0","m2","chipset",4]],'
     '["PCIEX16_1 ok: fits","PCIEX16_2 ok: fits","M.2_1 no: does not fit: an M.2 socket is for disks","M.2_2 no: does not fit: an M.2 socket is for disks",'
     '"M.2_3 no: does not fit: an M.2 socket is for disks","M.2_4 no: does not fit: an M.2 socket is for disks","M.2_5 no: does not fit: an M.2 socket is for disks"],'
     '["PCIEX16_1 no: does not fit: a slot for cards: a disk would sit in it only through an adapter","PCIEX16_2 no: does not fit: a slot for cards: a disk would sit in it only through an adapter",'
     '"M.2_1 mine: chosen","M.2_2 no: does not fit: in use, it would turn PCIEX16_2 off, and a card works there",'
     '"M.2_3 no: does not fit: in use, it would leave PCIEX16_2 ×4, and a card there works on ×8",'
     '"M.2_4 no: does not fit: behind the chipset, and the disk is on the processor\'s lanes","M.2_5 no: does not fit: behind the chipset, and the disk is on the processor\'s lanes"],'
     '["PCIEX16_1 no: does not fit: a slot for cards: a disk would sit in it only through an adapter","PCIEX16_2 no: does not fit: a slot for cards: a disk would sit in it only through an adapter",'
     '"M.2_1 no: does not fit: on the processor\'s lanes, and the disk is behind the chipset","M.2_2 no: does not fit: on the processor\'s lanes, and the disk is behind the chipset",'
     '"M.2_3 no: does not fit: on the processor\'s lanes, and the disk is behind the chipset","M.2_4 ok: fits","M.2_5 ok: fits"]]',
     "что подходит части: карте — слоты ×16 на линиях процессора, диску на процессоре — только M.2_1, диску за чипсетами — M.2_4 и M.2_5; negative: обе карты работают на ×8 на линиях процессора, значит PCIEX16_2 занят, и M.2_2 (выключил бы его) и M.2_3 (оставил бы ×4) не подходят — каждый «не подходит» со своей причиной словами"),

    ("one_fitting_slot_is_named_by_the_reference_and_naming_one_frees_the_next", "",
     r"""(() => { const named = (notes) => [...new HardwareSlots(new HardwareFacts(answer(notes))).placed].map(([id, chosen]) => [short(id), chosen.slot, chosen.source]);
        return [named({}), named({ "pci:0000:01:00.0": { slot: "PCIEX16_1" } }), named({ "pci:0000:01:00.0": { slot: "pciex16_2" } })]; })()""",
     '[[["pci:02:00.0","M.2_1","table"]],'
     '[["pci:01:00.0","PCIEX16_1","hand"],["pci:02:00.0","M.2_1","table"],["pci:03:00.0","PCIEX16_2","table"]],'
     '[["pci:01:00.0","PCIEX16_2","hand"],["pci:02:00.0","M.2_1","table"],["pci:03:00.0","PCIEX16_1","table"]]]',
     "один свободный подходящий слот страница называет сама («справочник»): диску на процессоре — M.2_1; PCIEX16_1 для RTX 3090 оставляет RTX 5090 только PCIEX16_2, и наоборот; вписанное рукой в другом регистре — тот же слот; negative: пока подходят два, картам не названо ничего"),

    ("a_hand_note_wins_and_two_parts_left_with_one_slot_get_neither", "",
     r"""(() => { const slots = new HardwareSlots(new HardwareFacts(answer({ "pci:0000:02:00.0": { slot: "M.2_2" }, "pci:0000:09:00.0": { slot: "the lower M.2" } })));
        const card = slots.options("pci:0000:01:00.0").find((option) => option.slot.id === "PCIEX16_2");
        return [[...slots.placed].map(([id, chosen]) => [short(id), chosen.slot, chosen.source]), `${card.state}: ${HardwareSlots.stateWords(card)}`,
                slots.options("pci:0000:09:00.0").filter((option) => option.state === "mine").length]; })()""",
     '[[["pci:02:00.0","M.2_2","hand"],["pci:09:00.0","the lower M.2","hand"]],'
     '"no: does not fit: M.2_2 is in use (Samsung SSD 980 500GB) and turns this one off",0]',
     "вписанное рукой побеждает справочник: диск, вписанный в M.2_2, выключает PCIEX16_2 — так и сказано у карт; слова, которых справочник не знает, стоят как вписаны и слота на схеме не занимают; negative: обеим картам остался один PCIEX16_1 — не названо ни одной, а не первой по списку"),

    ("the_panel_draws_the_board_s_slots_and_says_each_under_the_drawing", "",
     r"""(() => { const shown = pageOf(); shown.page.take(answer()); shown.page.role = "admin"; shown.page.chosen = "pci:0000:02:00.0"; shown.page.paint();
        const html = shown.root.innerHTML; const disk = new HardwareSlotScheme(shown.page.slots, "pci:0000:02:00.0", { admin: true });
        const card = new HardwareSlotScheme(shown.page.slots, "pci:0000:01:00.0", { admin: false });
        return [drawnSlots(html), /data-t="hardware-slot-value" data-t-state="table"><b>M\.2_1<\/b>/.test(html) && html.includes("only this one fits"),
                html.includes('data-note-edit="pci:0000:02:00.0|slot" data-t="hardware-slot-other"'), html.includes('data-t="hardware-slot-clear"'),
                html.includes('data-note-edit="pci:0000:02:00.0|slot" data-t="hardware-note-edit"'),
                plain(disk.statusHtml("")), plain(disk.statusHtml("M.2_3")), plain(disk.statusHtml("M.2_4")), plain(card.statusHtml("PCIEX16_2")), plain(card.statusHtml(""))]; })()""",
     '[["PCIEX16_1:no","PCIEX16_2:no","M.2_1:mine","M.2_2:no","M.2_3:no","M.2_4:no","M.2_5:no"],true,true,false,false,'
     '"The glowing slots fit this part: click one to choose it.",'
     '"M.2_3 — does not fit: in use, it would leave PCIEX16_2 ×4, and a card there works on ×8 | on the processor\'s lanes · PCIe 5.0 ×4 · in use, it leaves PCIEX16_2 ×4",'
     '"M.2_4 — does not fit: behind the chipset, and the disk is on the processor\'s lanes | behind the chipset · PCIe 4.0 ×4 · shares the chipset\'s link to the processor with SATA, USB and the network",'
     '"PCIEX16_2 — fits | on the processor\'s lanes · PCIe 5.0 ×8 · in use, it leaves PCIEX16_1 ×8 · off while M.2_2 is in use · ×4 while M.2_3 is in use",'
     '"The glowing slots fit this part."]',
     "в панели диска — схема семи слотов платы из справочника: свой M.2_1 со значком «справочник» и словами «подходит только он», строка под схемой говорит о слоте под указателем его линию и почему он подходит или нет; «другое — вписать» открывает прежнее поле; negative: у названного справочником слота нет «убрать» (записи нет), прежней строки «✎ вписать» у слота больше нет, а viewer не зовут нажимать"),

    ("clicking_a_fitting_slot_saves_the_note_and_a_viewer_only_reads", "",
     r"""await (async () => { const admin = slotPage("admin", {}, { "pci:0000:01:00.0": { slot: "PCIEX16_1" } }); admin.page.chosen = "pci:0000:01:00.0"; admin.page.paint();
        const glowing = [...admin.root.innerHTML.matchAll(/data-slot-pick="([^"]+)"/g)].map((found) => found[1]);
        admin.click("[data-slot-pick]", { slotPick: "PCIEX16_1", slotNote: "pci:0000:01:00.0|slot" });
        await admin.settled();
        const badges = drawnBadges(admin.root.innerHTML);
        admin.page.chosen = "pci:0000:03:00.0"; admin.page.paint();
        const next = /data-t="hardware-slot-value" data-t-state="table"><b>PCIEX16_2<\/b>/.test(admin.root.innerHTML);
        const viewer = slotPage("viewer"); viewer.page.chosen = "pci:0000:01:00.0"; viewer.page.paint();
        viewer.click("[data-slot-pick]", { slotPick: "PCIEX16_1", slotNote: "pci:0000:01:00.0|slot" });
        await viewer.settled();
        const html = viewer.root.innerHTML;
        return [glowing, admin.asked, badges, next, [html.includes('data-t="hardware-slot-scheme"'), html.includes("data-slot-pick"), html.includes('data-t="hardware-slot-other"'), viewer.asked.length]]; })()""",
     '[["PCIEX16_1","PCIEX16_2"],[["/api/fleet/hardware/note","POST",{"hostId":"sierra","part":"pci:0000:01:00.0","field":"slot","value":"PCIEX16_1"}]],'
     '[["pci:01:00.0","hand","PCIEX16_1"],["pci:02:00.0","table","M.2_1"],["pci:03:00.0","table","PCIEX16_2"]],true,[true,false,false,0]]',
     "нажатие на светящийся слот сохраняет его заметкой через прежний POST /api/fleet/hardware/note, и после этого у RTX 5090 страница сама называет PCIEX16_2; на плате у частей — значки слотов: вписанный и два из справочника; negative: viewer видит схему, но слоты не нажимаются и запроса нет, «другое — вписать» ему не показано"),

    ("the_board_carries_the_slot_as_a_badge_below_the_part_s_words", "",
     r"""(() => { const facts = new HardwareFacts(answer()); const slots = new HardwareSlots(facts);
        const board = new HardwareBoard(facts, { slots: slots.placed }); const html = board.html(); const place = board.places.get("pci:0000:02:00.0");
        const rect = html.match(/data-t-id="pci:0000:02:00.0" data-t-state="table"><rect x="([\d.]+)" y="([\d.]+)" width="([\d.]+)"/).slice(1).map(Number);
        return [drawnBadges(html), rect[0] >= place.x && rect[0] + rect[2] <= place.x + place.w, rect[1] - (place.y + place.h / 2 + 15) >= 5,
                drawnBadges(new HardwareBoard(facts).html()).length]; })()""",
     '[[["pci:02:00.0","table","M.2_1"]],true,true,0]',
     "плата берёт слоты частей входом: значок M.2_1 из справочника у диска на процессоре — справа внизу его рамки, ниже второй строки, не налезая на неё; negative: без слотов на входе значков нет, а части без слота (карты, диск за чипсетами) его не получают"),

    ("a_board_not_in_the_reference_keeps_the_text_field_and_a_mac_has_no_slot_row", "",
     r"""(() => { const other = answer(); other.hardware.board = { ...other.hardware.board, name: "ROG STRIX B650E-F GAMING WIFI" };
        const unknown = pageOf(); unknown.page.take(other); unknown.page.role = "admin"; unknown.page.chosen = "pci:0000:01:00.0"; unknown.page.paint();
        const unnamed = answer({ "pci:0000:01:00.0": { slot: "the upper slot" } }); delete unnamed.hardware.board;
        const bare = pageOf(); bare.page.take(unnamed); bare.page.chosen = "pci:0000:01:00.0"; bare.page.paint();
        const html = unknown.root.innerHTML;
        const apple = pageOf(); apple.page.take(mac()); apple.page.role = "admin";
        const macRows = apple.page.facts.nodes.filter((node) => { apple.page.chosen = node.id; apple.page.paint(); return apple.root.innerHTML.includes("hardware-slot"); }).length;
        return [html.includes('data-t="hardware-note-edit"'), plain(html.match(/<p class="hw-slot-unknown"[^>]*>[^<]*<\/p>/)?.[0] || ""), html.includes('data-t="hardware-slot-scheme"'),
                plain(bare.root.innerHTML.match(/<p class="hw-slot-unknown"[^>]*>[^<]*<\/p>/)?.[0] || ""), drawnBadges(bare.root.innerHTML), macRows]; })()""",
     '[true,"ASUSTeK ROG STRIX B650E-F GAMING WIFI is not in the reference of boards: the slot is written by hand.",false,'
     '"The machine did not name its board: the slot is written by hand.",[["pci:01:00.0","hand","the upper slot"]],0]',
     "плата не из справочника — прежнее поле «✎ вписать» и одна строка, что платы нет в справочнике; машина, не назвавшая плату, — так и сказано, а вписанный рукой слот всё равно стоит значком на плате; negative: схемы у такой платы нет, а у Mac нет строки слота ни у одной части"),

    ("the_schematic_is_laid_out_from_the_board_s_row_alone", "",
     r"""(() => { const row = { maker: "Sierra Boards", name: "Foxtrot X1", slots: [{ id: "PCIE_A", socket: "x16", root: "cpu", gen: 4, lanes: 16 },
          { id: "M2_A", socket: "m2", root: "cpu", gen: 4, lanes: 4 }, { id: "PCIE_B", socket: "x16", root: "chipset", gen: 3, lanes: 4 }] };
        const look = (board) => { const scheme = new HardwareSlotScheme(board, "", {}); return scheme.layout(); };
        HardwareBoards.BOARDS.push(row);
        try {
          const own = answer(); own.hardware.board = { maker: "Sierra Boards", name: "Foxtrot X1" };
          const made = look(new HardwareSlots(new HardwareFacts(own))); const real = look(new HardwareSlots(new HardwareFacts(answer())));
          const inside = (lay) => lay.bars.every((bar) => bar.x >= 0 && bar.x + bar.w <= HardwareSlotScheme.W && bar.y >= 0 && bar.y + bar.h <= lay.height);
          const apart = (lay) => lay.bars.every((bar, i) => lay.bars.slice(i + 1).every((next) => next.y >= bar.y + bar.h));
          const sized = (lay, id) => lay.bars.find((bar) => bar.slot.id === id).w;
          return [made.blocks.map((block) => [block.root, block.bars.map((bar) => bar.slot.id)]), real.blocks.map((block) => [block.root, block.bars.length]),
                  [made, real].every(inside), [made, real].every(apart), sized(real, "PCIEX16_1") > sized(real, "M.2_1"), real.blocks[0].y + real.blocks[0].h < real.bars[0].y,
                  real.blocks[1].y > real.blocks[0].bars.at(-1).y]; }
        finally { HardwareBoards.BOARDS.splice(HardwareBoards.BOARDS.indexOf(row), 1); } })()""",
     '[[["cpu",["PCIE_A","M2_A"]],["chipset",["PCIE_B"]]],[["cpu",5],["chipset",2]],true,true,true,true,true]',
     "схема слотов раскладывается по строке справочника, без координат на плату: новая плата — одна запись данных, и у неё свои блоки процессора и чипсета со своими слотами; у настоящей платы пять слотов у процессора и два у чипсета, слот ×16 длиннее M.2, всё внутри рисунка и ничто не наезжает; negative: слот чипсета не встаёт в блок процессора"),

    ("a_slot_under_the_pointer_is_said_under_the_drawing_and_enter_chooses_it", "",
     r"""await (async () => { const shown = slotPage("admin", { "pci:0000:01:00.0": { slot: "PCIEX16_1" } }); shown.page.chosen = "pci:0000:02:00.0"; shown.page.paint();
        const said = [];
        shown.hover("pci:0000:02:00.0", "M.2_2"); said.push(plain(shown.status.innerHTML));
        shown.hover(null, "M.2_3"); said.push(plain(shown.status.innerHTML));
        shown.hover("pci:0000:02:00.0", null); said.push(plain(shown.status.innerHTML));
        shown.press("a", "[data-slot-pick]", { slotPick: "M.2_4", slotNote: "pci:0000:09:00.0|slot" });
        shown.press("Enter", "[data-slot-pick]", { slotPick: "M.2_4", slotNote: "pci:0000:09:00.0|slot" });
        await shown.settled();
        return [said, shown.asked]; })()""",
     '[["M.2_2 — does not fit: in use, it would turn PCIEX16_2 off, and RTX 5090 works there | on the processor\'s lanes · PCIe 5.0 ×4 · in use, it turns PCIEX16_2 off",'
     '"M.2_2 — does not fit: in use, it would turn PCIEX16_2 off, and RTX 5090 works there | on the processor\'s lanes · PCIe 5.0 ×4 · in use, it turns PCIEX16_2 off",'
     '"The glowing slots fit this part: click one to choose it."],'
     '[["/api/fleet/hardware/note","POST",{"hostId":"sierra","part":"pci:0000:09:00.0","field":"slot","value":"M.2_4"}]]]',
     "наведённый слот назван строкой под схемой — его линия и почему он не подходит, с именем карты, которую названный справочником PCIEX16_2 держит; над схемой мимо слотов — подсказка, как выбрать; Enter на светящемся слоте выбирает его, как нажатие; negative: указатель вне схемы строку не трогает, другая клавиша ничего не сохраняет"),
    ("an_array_reads_and_writes_by_its_level_in_the_paths_arithmetic", "",
     r"""(() => { const of = (hardware) => { const facts = new HardwareFacts({ ok: true, hostId: "sierra", hardware, notes: {} }); return { facts, paths: new HardwarePaths(facts), node: facts.node("array:md127") }; };
        const changed = (change) => { const hardware = structuredClone(SCOUT); change(hardware); return of(hardware); };
        const brief = (figure) => [r(figure.gbs), figure.source, figure.rule ?? figure.worked.rule, (figure.missing ?? figure.worked.missing) || ""];
        const real = of(structuredClone(SCOUT)); const read = real.paths.arrayRead(real.node);
        const one = changed((hw) => { hw.storage.arrays[0].level = "raid1"; }); const five = changed((hw) => { hw.storage.arrays[0].level = "raid5"; });
        const lvm = changed((hw) => { const array = hw.storage.arrays[0]; delete array.level; delete array.chunkBytes; Object.assign(array, { kind: "dm", label: "vg-models" }); });
        const narrow = changed((hw) => { for (const device of hw.pci) { if (device.address === "0000:02:00.0") device.parent = "0000:08:04.0"; if (device.address === "0000:04:00.0") device.link.maxGts = 8; } });
        const unseen = changed((hw) => { hw.pci = hw.pci.filter((device) => device.address !== "0000:09:00.0"); });
        const held = narrow.paths.arrayRead(narrow.node).worked.held; const kept = new HardwareFacts(measured()); const measuredRead = new HardwarePaths(kept).arrayRead(kept.node("array:md127"));
        return [[r(read.gbs), read.source, read.worked.rule, read.worked.figures.map((each) => [short(each.member.id), each.gbs, each.source]), read.worked.pace, read.why],
                brief(real.paths.arrayWrite(real.node)), brief(real.paths.arrayLinks(real.node)),
                [real.facts.chipsetsAbove("pci:0000:02:00.0"), real.facts.chipsetsAbove("pci:0000:09:00.0"), short(real.facts.uplinkToProcessor("pci:0000:09:00.0").id)],
                brief(one.paths.arrayRead(one.node)), brief(one.paths.arrayWrite(one.node)),
                [...brief(five.paths.arrayRead(five.node)), five.paths.arrayRead(five.node).why], brief(five.paths.arrayWrite(five.node)), [lvm.node.title, ...brief(lvm.paths.arrayRead(lvm.node))],
                [...brief(narrow.paths.arrayRead(narrow.node)), short(held.link.id), held.members.length, r(held.each)], brief(unseen.paths.arrayRead(unseen.node)),
                [measuredRead.gbs, measuredRead.source, r(measuredRead.worked.gbs)]]; })()""",
     '[[6.2,"table","striped",[["pci:02:00.0",3.1,"table"],["pci:09:00.0",3.1,"table"]],3.1,""],[5.2,"table","striped",""],[7.88,"seen","striped",""],[0,2,"cpu~pci:04:00.0"],'
     '[3.1,"table","mirrored",""],[2.6,"table","mirrored",""],[null,"unknown","unknown","rule","how this array lays its data over its disks is not worked out here: «Measure» reads it"],'
     '[null,"unknown","unknown","rule"],["vg-models · md127",null,"unknown","unknown","rule"],[3.94,"table","striped","","cpu~pci:04:00.0",2,1.97],[null,"unknown","striped","unseen"],[5.4,"measured",6.2]]',
     "массив считается одним правилом в HardwarePaths, которым идут и пути (#118): RAID 0 — диски разом, 2 × 3,1 = 6,2, запись 2 × 2,6 = 5,2, связи пропустили бы 7,88; второй диск — за двумя чипсетами; RAID 1 читает как один диск (3,1) и пишет как самый медленный (2,6); "
     "два диска за каналом чипсета PCIe 3.0 ×4 делят его — по 1,97, вместе 3,94; замер берёт верх, а расчёт 6,2 остаётся рядом; negative: RAID 5 и LVM — «не знаю» со своими словами для пути, а не «самый медленный»; диск, которого нет на плате, — «не знаю», а не 1 × 3,1"),

    ("the_array_panel_says_its_speed_with_a_bar_per_disk", "",
     r"""(() => { const { page } = pageOf(); page.take(answer()); page.chosen = "array:md127"; const html = page.panelHtml([]);
        const words = (part) => part.replace(/<[^>]+>/g, " ").replace(/&#39;/g, "'").replace(/\s+/g, " ").trim();
        const block = (start, end) => words(html.split(start)[1].replace(/^[^>]*>/, "").split(end)[0]);
        const rows = html.split('data-t="hardware-array-bars">')[1].split('<p class="hw-array-words"')[0].split('<div class="hw-brow').slice(1);
        const bars = rows.map((row) => [(row.match(/data-t="([^"]+)"/) || [])[1], short((row.match(/data-t-id="([^"]+)"/) || [, ""])[1]), words((row.match(/class="hw-blabel">([^<]*)</) || [, ""])[1]),
          (row.match(/hardware-array-frame" data-t-state="(\w+)" style="width:([\d.]+%)/) || []).slice(1), (row.match(/hardware-array-fill" data-t-state="(\w+)" style="width:([\d.]+%)/) || []).slice(1),
          (row.match(/hardware-array-mark" data-t-id="([^"]+)" style="left:([\d.]+%)/) || []).slice(1).map(short), words(row.split('class="hw-bvalue">')[1] || "")]);
        const ticks = [...html.matchAll(/class="hw-btick" style="left:([\d.]+%)">([^<]*)</g)].map((found) => found.slice(1));
        const members = [...html.matchAll(/<button type="button" class="hw-array-member" data-node="([^"]+)"[^>]*>(.*?)<\/button>/g)].map((found) => [short(found[1]), words(found[2])]);
        return [block('class="hw-array-head"', "</div>"), bars, ticks, block('data-t="hardware-array-legend"', "</p>"), block('data-t="hardware-array-rule"', "</p>"),
                members, block('class="hw-array-rows"', "</dl>"), html.includes("hw-link-row"), html.split('data-t="hardware-array-mark"').length - 1]; })()""",
     '["RAID 0 · md127 reads ≈6.2 GB/s reference",'
     '[["hardware-array-bar","pci:02:00.0","① on the processor",["known","49.3%"],["table","78.7%"],[],"3.1 of 3.9"],'
     '["hardware-array-bar","pci:09:00.0","② behind 2 chipsets",["known","49.3%"],["table","78.7%"],["cpu~pci:04:00.0","98.5%"],"3.1 of 3.9"],'
     '["hardware-array-total","striped","together",["known","98.5%"],["table","78.7%"],[],"6.2 of 7.9"],["hardware-array-axis","","",[],[],[],"GB/s"]],'
     '[["0.0%","0"],["25.0%","2"],["50.0%","4"],["75.0%","6"],["100.0%","8"]],'
     '"The fill is what a disk gives, the frame what its link passes. Orange dashes at ②: the chipset\'s link to the processor, 7.9 GB/s, shared with SATA, USB and the network.",'
     '"RAID 0 reads its disks side by side: 2 × 3.1 = 6.2 GB/s.",'
     '[["pci:02:00.0","① Samsung SSD 980 500GB 02:00.0 · nvme0n1 slot not chosen · on the processor · PCIe 3.0 ×4 — 3.9 GB/s · Sold to read 3.1 GB/s · write 2.6 GB/s reference"],'
     '["pci:09:00.0","② Samsung SSD 980 500GB 09:00.0 · nvme1n1 slot not chosen · behind 2 chipsets · PCIe 3.0 ×4 — 3.9 GB/s · Sold to read 3.1 GB/s · write 2.6 GB/s reference"]],'
     '"Write ≈5.2 GB/s = 2 × 2.6, side by side reference Measured none: «Measure» reads the array past its cache not known",false,1]',
     "панель массива (#118, «3Б»): чтение крупно со значком «справочник»; у каждого диска полоса — 3,1 из 3,9 его связи PCIe 3.0 ×4, у второго оранжевая черта на канале чипсетов 7,9; «вместе» 6,2 из 7,9; ось 0–8 ГБ/с; "
     "диски строками — адрес, «слот не выбран», где стоит, связь, паспорт; запись 2 × 2,6 = 5,2; замера не было — так и сказано; negative: двух одинаковых строк «Samsung SSD 980 500GB» больше нет, черта только у диска за чипсетом"),

    ("the_array_panel_says_a_measurement_once_and_in_russian", "",
     r"""await (async () => { const words = (part) => part.replace(/<[^>]+>/g, " ").replace(/\s+/g, " ").trim();
        const panel = (reply) => { const { page } = pageOf(); page.take(reply); page.chosen = "array:md127"; return page.panelHtml([]); };
        const pick = (html, start, end) => words(html.split(start)[1].replace(/^[^>]*>/, "").split(end)[0]);
        const state = (html, hook) => (html.match(new RegExp(`data-t="${hook}"[^>]*data-t-state="([^"]+)"`)) || [])[1];
        const kept = panel(measured());
        const english = [pick(kept, 'class="hw-array-head"', "</div>"), state(kept, "hardware-array-read"), pick(kept, 'data-t="hardware-array-total"', "</div>"),
                         pick(kept, 'data-t="hardware-array-measured"', "</dd>"), state(kept, "hardware-array-measured"), kept.includes("Measured 11/15, 10:00 AM: reads 5.4 GB/s")];
        await I18N.setLang("ru");
        const ru = panel(answer()); const ruKept = panel(measured());
        const russian = [pick(ru, 'class="hw-array-head"', "</div>"), (ru.match(/слот не выбран/g) || []).length, pick(ru, 'data-t="hardware-array-measured"', "</dd>"), state(ru, "hardware-array-measured"),
                         pick(ru, 'data-t="hardware-array-rule"', "</p>"), pick(ru, 'data-t="hardware-array-write"', "</dd>"), pick(ruKept, 'data-t="hardware-array-measured"', "</dd>")];
        await I18N.setLang("en");
        return [english, russian]; })()""",
     '[["RAID 0 · md127 reads ≈5.4 GB/s measured","measured","together 6.2 of 7.9","5.4 GB/s · 11/15, 10:00 AM measured","measured",false],'
     '["RAID 0 · md127 чтение ≈6.2 ГБ/с справочник",2,"не было: «Замерить» прочтёт массив мимо кэша не знаю","none","RAID 0 читает диски разом: 2 × 3.1 = 6.2 ГБ/с.",'
     '"≈5.2 ГБ/с = 2 × 2.6, разом справочник","5.4 ГБ/с · 15.11, 10:00 замер"]]',
     "замер массива — крупное чтение со значком «замер» и строка «Замер» с датой, а «вместе» остаётся расчётом по дискам 6,2; по-русски — «слот не выбран» у обоих дисков и «не было: «Замерить» прочтёт массив мимо кэша»; negative: строка замера в списке фактов не повторяется"),

    ("a_disk_s_row_chooses_it_and_says_its_slot", "",
     r"""(() => { const root = { innerHTML: "", querySelector: () => null }; const listeners = {};
        const doc = { getElementById: (id) => (id === "hardwareRoot" ? root : null), addEventListener: (type, listener) => { listeners[type] = listener; }, defaultView: { location: { search: "?host=sierra" } } };
        const page = new HardwarePage(doc, async () => ({})); page.take(answer({ "pci:0000:02:00.0": { slot: "M.2_1" } })); page.chosen = "array:md127"; page.bind(); page.paint();
        const before = root.innerHTML; const nodes = [...before.matchAll(/class="hw-array-member" data-node="([^"]+)"/g)].map((found) => short(found[1]));
        const lines = [...before.matchAll(/class="hw-array-member-line">(.*?)<\/span><\/button>/g)].map((found) => found[1].replace(/<[^>]+>/g, " ").replace(/\s+/g, " ").trim().split(" · ")[0]);
        // A click on the second row: the page's own handler, given what the browser finds by closest("[data-node], [data-edge]") on that row.
        listeners.click({ target: { closest: (selector) => (selector.includes("[data-node]") ? { dataset: { node: "pci:0000:09:00.0" } } : null) } });
        const after = root.innerHTML;
        return [nodes, lines, short(page.chosen), [...after.matchAll(/<g class="hw-node[^"]*hw-chosen[^"]*" data-node="([^"]+)"/g)].map((found) => short(found[1])),
                after.includes('data-t="hardware-array-bars"'), after.includes("<h3>Samsung SSD 980 500GB</h3>")]; })()""",
     '[["pci:02:00.0","pci:09:00.0"],["M.2_1 written by hand","slot not chosen"],"pci:09:00.0",["pci:09:00.0"],false,true]',
     "строка диска выбирает его: страница открывает его панель, а плата подсвечивает его (обработчик нажатий самой страницы); вписанный слот стоит в строке со значком «вписано», невписанный — «слот не выбран»; negative: после выбора панели массива с полосами нет и выбран один диск, а не массив"),

    ("raid1_says_its_rule_and_another_level_is_never_guessed", "",
     r"""(() => { const words = (part) => part.replace(/<[^>]+>/g, " ").replace(/\s+/g, " ").trim();
        const level = (name) => { const hardware = structuredClone(SCOUT); hardware.storage.arrays[0].level = name; const { page } = pageOf();
          page.take({ ok: true, hostId: "sierra", hardware, notes: {} }); page.chosen = "array:md127"; return [page.panelHtml([]), page]; };
        const [one] = level("raid1"); const [five, fivePage] = level("raid5"); const pick = (html, start, end) => words(html.split(start)[1].replace(/^[^>]*>/, "").split(end)[0]);
        const state = (html, hook) => (html.match(new RegExp(`data-t="${hook}"[^>]*data-t-state="([^"]+)"`)) || [])[1];
        const total = (html) => html.split('data-t="hardware-array-total"')[1].split("</div>")[0];
        return [[pick(one, 'class="hw-array-head"', "</div>"), pick(one, 'data-t="hardware-array-total"', "</div>"), state(one, "hardware-array-rule"), pick(one, 'data-t="hardware-array-rule"', "</p>"),
                 pick(one, 'data-t="hardware-array-write"', "</dd>")],
                [pick(five, 'class="hw-array-head"', "</div>"), state(five, "hardware-array-read"), five.includes("hw-array-read-unknown"), pick(five, 'data-t="hardware-array-total"', "</div>"),
                 state(five, "hardware-array-total"), total(five).includes("hw-bfill"), total(five).includes("hw-btrack-unknown"), state(five, "hardware-array-rule"), pick(five, 'data-t="hardware-array-rule"', "</p>"),
                 pick(five, 'data-t="hardware-array-write"', "</dd>"), (five.match(/data-t="hardware-array-fill"/g) || []).length,
                 new HardwarePaths(fivePage.facts).list().find((path) => path.key === "load:array:md127").effect]]; })()""",
     '[["RAID 1 · md127 reads ≈3.1 GB/s reference","the array 3.1 of 3.9","mirrored","RAID 1 reads like one disk and writes like the slowest: every disk holds all of it.",'
     '"≈2.6 GB/s, like the slowest disk reference"],'
     '["RAID 5 · md127 reads not known","unknown",true,"the array not known","unknown",false,true,"rule",'
     '"How an array of this kind lays its data over the disks is not worked out here: «Measure» reads it past the cache.","not known",2,'
     '"how this array lays its data over its disks is not worked out here: «Measure» reads it"]]',
     "RAID 1 говорит своё правило словами — читает как один диск, пишет как самый медленный: 3,1 и 2,6; RAID 5 — «не знаю» в шапке (серым, а не цветом цифры), в полосе массива (пунктир без заливки) и в записи, со словами, почему, а у дисков полосы остаются; путь с такого массива говорит то же, а не «впишите паспорт диска»; negative: ни одной выдуманной цифры у уровня, которого правило не знает"),
]


if __name__ == "__main__":
    sys.exit(run("js hardware map", ".probe_js_hardware_map.tmp.mjs", PREAMBLE, PINS, stubs="form,header-machines,header-fit"))
