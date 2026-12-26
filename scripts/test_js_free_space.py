#!/usr/bin/env python3
"""What may go from the models' disk (#768): static/js/free-space.js, the files as models in three groups, and who needs them.

What broke before it: the window that frees the room listed files, so a model of nine parts was nine lines, and nothing said that the model beside it is
run by an assembly. The rule that matters most is the last one here: a file the controller does not call spare is never offered.
"""
import json
import sys

from _js_pins import run


def said(value):
    return json.dumps(value, ensure_ascii=False)


PREAMBLE = r"""
import "./_js_globals.mjs";
import { pathToFileURL } from "node:url";
const { FreeSpace, FreeTicks, DiskOwners } = await import(pathToFileURL(process.env.JS_ROOT + "/free-space.js").href);
const GB = 2 ** 30;
const file = (path, gb, over = {}) => ({ path, sizeBytes: gb * GB, ageDays: 3, referenced: false, referencedBy: [], readBy: [], group: path, ...over });
const needed = (path, gb, ...by) => file(path, gb, { referenced: true, referencedBy: by });
const DISK = [
  file("Cedar-8B/oakworks/Q4/cedar-1.gguf", 3, { ageDays: 9 }), file("Cedar-8B/oakworks/Q4/cedar-2.gguf", 2, { ageDays: 9 }), file("Cedar-8B/oakworks/Q8/cedar.gguf", 9, { ageDays: 2 }),
  file("Birch-70B/oakworks/Q2/birch.gguf", 20, { ageDays: 40 }), needed("Birch-70B/oakworks/Q4/birch.gguf", 40, "dune:c1", "oasis:c2"),
  file("Birch-70B/pinelab/NVFP4", 30, { kind: "safetensors", ageDays: 1 }),
  needed("Sprout-1B/oakworks/Q4/sprout.gguf", 1, "dune:c1"), needed("loose.gguf", 5, "legacy"), file("Fern/fern.gguf", 0.5, { ageDays: 0 }),
];
const space = new FreeSpace(DISK), names = (list) => list.map((one) => one.name + (one.author ? "/" + one.author : ""));
const NODES = [{ id: "controller", role: "controller", name: "shelf" },
  { id: "dune", role: "host", name: "Dune", servers: [{ cellId: "c1", modelPath: "Birch-70B/oakworks/Q4/birch.gguf" }] },
  { id: "oasis", role: "host", name: "oasis", servers: [{ cellId: "c2", modelPath: "/mnt/shelf/Birch-70B/oakworks/Q4/birch.gguf" }] }];
const reset = () => {};   // nothing here is changed by a pin
// The disk as it is read again: `more` came, `less` went, and what `over` says of a path is another by now.
const again = ({ more = [], less = [], over = {} }) => new FreeSpace([...DISK.filter((row) => !less.includes(row.path)).map((row) => ({ ...row, ...over[row.path] })), ...more]);
const pressed = (group, name = "") => { const ticks = new FreeTicks(); ticks.press(space.list(group).filter((it) => !name || it.name === name), true); return ticks; };
const paths = (models) => models.map((it) => it.rows.map((row) => row.path));
const who = new DiskOwners(NODES, space), one = (name, author, group) => space.models.find((it) => it.name === name && it.author === author && it.group === group);
"""

PINS = [
    ("groups", "", "FreeSpace.GROUPS.map((group) => names(space.list(group)))",
     said([["Birch-70B/pinelab", "Cedar-8B/oakworks", "Fern"], ["Birch-70B/oakworks"], ["Birch-70B/oakworks", "loose.gguf", "Sprout-1B/oakworks"]]),
     "три группы: сборок нет, сборка на другом варианте, нужны; у другого автора той же модели своя строка"),
    ("sums", "const all = DISK.reduce((sum, row) => sum + row.sizeBytes, 0);", "[space.bytes('free', 'other') / GB, space.bytes('needed') / GB, space.bytes('free') + space.bytes('other') + space.bytes('needed') === all]",
     said([64.5, 46, True]), "сумма групп равна сумме файлов"),
    ("files-once", "", "space.models.flatMap((it) => it.rows.map((row) => row.path)).sort().join() === DISK.map((row) => row.path).sort().join()", "true", "каждый файл стоит ровно в одной группе"),
    ("model", "const it = one('Cedar-8B', 'oakworks', 'free');", "[it.variants, it.bytes / GB, it.ageDays, it.files.map((f) => [f.label, f.bytes / GB])]",
     said([["Q4", "Q8"], 14, 2, [["Q8/cedar.gguf", 9], ["Q4/cedar-1.gguf", 3], ["Q4/cedar-2.gguf", 2]]]), "модель одной строкой: варианты, сумма, возраст самого нового файла, файлы от большого"),
    ("folder", "const it = one('Birch-70B', 'pinelab', 'free');", "[it.variants, it.files.map((f) => f.label)]", said([["NVFP4"], ["NVFP4"]]), "модель-папка: последняя папка пути — вариант, а не файл"),
    ("short-paths", "", "[FreeSpace.place({ path: 'loose.gguf' }), FreeSpace.place({ path: 'Fern/fern.gguf' }), FreeSpace.place({ path: 'Moss/oakworks/moss.gguf' })].map((it) => [it.name, it.author, it.variant, it.label])",
     said([["loose.gguf", "", "", "loose.gguf"], ["Fern", "", "", "fern.gguf"], ["Moss", "oakworks", "", "moss.gguf"]]), "короткий путь: чего он не говорит, то пусто"),
    ("old-first", "", "names(space.list('free', { sort: 'old' }))", said(["Cedar-8B/oakworks", "Birch-70B/pinelab", "Fern"]), "«сначала старые» — по возрасту"),
    ("find", "", "[names(space.list('free', { find: ' q8 ' })), names(space.list('needed', { find: 'BIRCH' })), space.list('free', { find: 'zzz' }).length]",
     said([["Cedar-8B/oakworks"], ["Birch-70B/oakworks"], 0]), "поиск — по имени, автору и варианту, без разницы в буквах"),
    ("spare", "const ticks = new FreeTicks(); ticks.press(space.models.filter((it) => ['Birch-70B', 'Sprout-1B'].includes(it.name) && it.author === 'oakworks'), true);",
     "[names(space.spare(ticks)), paths(space.spare(ticks)), ticks.over(space.list('needed'))]", said([["Birch-70B/oakworks"], [["Birch-70B/oakworks/Q2/birch.gguf"]], "some"]),
     "уйти могут только файлы, которые не нужны: нужный вариант той же модели остаётся, даже если его отметили"),
    ("ticks", "const ticks = pressed('free', 'Cedar-8B'), all = names(space.spare(ticks)); ticks.press([one('Cedar-8B', 'oakworks', 'free')], false);", "[all, space.spare(ticks), new FreeTicks().over([]), pressed('free').over(space.list('free'))]",
     said([["Cedar-8B/oakworks"], [], "none", "all"]), "галочка ставится и снимается со всех файлов модели; отмечена вся группа"),
    ("ticks-later", "const ticks = pressed('free', 'Cedar-8B'), now = again({ more: [file('Cedar-8B/oakworks/Q2/cedar.gguf', 1)] });",
     "[now.spare(ticks).map((it) => [it.bytes / GB, it.files.length, it.variants]), ticks.over(now.list('free').filter((it) => it.name === 'Cedar-8B')), ticks.over(now.list('free')), now.list('free').find((it) => it.name === 'Cedar-8B').bytes / GB]",
     said([[[14, 3, ["Q4", "Q8"]]], "some", "some", 15]), "файл пришёл позже: он не отмечен, а модель в списке весит всё, что в ней есть"),
    ("ticks-biggest", "const ticks = pressed('free'), now = again({ over: { 'Birch-70B/pinelab/NVFP4': { sizeBytes: 31 * GB } } });", "[names(space.spare(ticks)), names(now.spare(ticks))]",
     said([["Birch-70B/pinelab", "Cedar-8B/oakworks", "Fern"], ["Cedar-8B/oakworks", "Fern"]]), "папка модели выросла: это уже не то, что отметили; отмеченное стоит от большого"),
    ("ticks-gone", "const ticks = pressed('free'), gone = 'Fern/fern.gguf'; ticks.keep(again({ less: [gone] }));", "[names(space.spare(ticks)), ticks.has(DISK.find((row) => row.path === gone))]",
     said([["Birch-70B/pinelab", "Cedar-8B/oakworks"], False]), "файла не стало: он вернулся таким же, а галочка нет"),
    ("ticks-weightless", "const ticks = new FreeTicks(), bare = { path: 'A/b/Q4/a.gguf' }, before = ticks.has(bare); ticks.press([{ rows: [bare] }], true);", "[before, ticks.has(bare)]", "[false, true]", "о размере файла не сказано: сам он отмеченным не станет"),
    ("not-said", "const it = new FreeSpace([file('A/b/Q4/a.gguf', 1, { referenced: null, referencedBy: null }), { path: 'C/d/Q4/c.gguf', sizeBytes: GB }]);", "[it.bytes('needed') / GB, it.bytes('free', 'other')]",
     said([2, 0]), "о файле не сказано, нужен ли он: лишним его не называют"),
    ("owners", "", "[who.of(one('Birch-70B', 'oakworks', 'needed')), who.of(one('Sprout-1B', 'oakworks', 'needed')), who.of(one('loose.gguf', '', 'needed'))]",
     said([{"builds": 2, "hosts": ["Dune", "oasis"], "models": [], "own": False}, {"builds": 0, "hosts": [], "models": ["Birch-70B"], "own": False}, {"builds": 0, "hosts": [], "models": [], "own": True}]),
     "кому нужна: свои сборки по машинам, сборки другой модели — её именем, настройки контроллера"),
    ("owners-unread", "const none = new DiskOwners([], space);", "none.of(one('Sprout-1B', 'oakworks', 'needed'))", said({"builds": 1, "hosts": ["dune"], "models": [], "own": False}),
     "картина доски не прочитана: сборка сосчитана, чужой моделью ничего не названо"),
]

if __name__ == "__main__":
    sys.exit(run("free space", "._free_space_probe.mjs", PREAMBLE, PINS))
