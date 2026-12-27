#!/usr/bin/env python3
"""Snapshot of static/js/model-places.js — where the library's files lie on the machines (issue #252).

The operator saw a 474\u00a0GiB quant's copies only on that machine's own card; the row of the model, on the page
he opens to ask where a model is, said nothing of them. The module is the page's half of that answer and it
has two faces, so it holds both: `ShelfWords` draws the word on a row out of the `alsoOn` the controller put
on the same rows it sent, and `MachineShelves` draws the block of shelves under the places of /models.

What is pinned is the page's own doing — the module never decides what counts as a copy of a file, the
controller does (`rules::StorePath::lies_in`) and answers from the machines' reports. Pinned here, by value:

the row's chip: the machine's name and, when several keep a copy, the count; the tooltip of each copy names
the machine, its shelf in the words the machine page already uses for it, the folder the copy lies in — the
shelf's folder and the path inside the store it is a copy of — and what it weighs; a copy the machine does
not weigh says no size, which is not "0\u00a0GB"; whether a cell reads it, or the copy holds all its files, is
said when the machine said it and silent when it did not;

absence, which has three shapes and is drawn apart: a row of a file no machine names gets no chip; a row the
controller did not answer at all (a library's row) gets no chip and no mark of being asked; and a row whose
answer was cut short says the doubt, in grey, rather than naming the machines it managed to count;

the block of shelves: one line per shelf with its folder, the shelf's word, the models it takes and the room
its disk leaves, and what the cells made there — a short list of those says so with a "+"; a machine that
keeps no shelf is not in the answer, and so no block is drawn; no machine keeping a cache at all is its own
sentence, and so are the answer not having come and the answer having failed.

Run: python3 scripts/test_js_model_places.py
"""
import json
import re
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from _js_pins import run  # noqa: E402


def _english():
    """Every one-string line of en.js — expectations quote the page's own words, not a copy that can drift."""
    out = {}
    for key, raw in re.findall(r'^  (\w+): (".*"),$', (Path(__file__).resolve().parent.parent / "static/js/i18n/en.js").read_text(encoding="utf-8"), re.M):
        try:
            out[key] = json.loads(raw)
        except ValueError:
            continue
    return out


EN = _english()


def en(key, **kw):
    text = EN[key]
    for k, v in kw.items():
        text = text.replace("{" + k + "}", str(v))
    return text


PREAMBLE = r"""
import "./_js_globals.mjs";
import { pathToFileURL } from "node:url";
const P = await import(pathToFileURL(process.env.JS_ROOT + "/model-places.js").href);
const GB = 2 ** 30;
// What the controller answers (/api/model-places) for two shelves of one machine: the SSD cache of the
// engines, which names its folders and weighs them, and the model cache, which names its files and does not.
const PLACES = () => [
  { hostId: "sky", host: "Sirius", online: true, waiting: false, shelves: [
    { word: "work", dir: "/mnt/nvme/shelf", bytes: 692 * GB, modelsBytes: 690 * GB, madeBytes: 2 * GB, budgetBytes: 300 * GB,
      rotational: false, disk: { totalBytes: 983 * GB, freeBytes: 240 * GB },
      copies: [{ hostId: "sky", host: "Sirius", shelf: "work", dir: "/mnt/nvme/shelf", name: "DeepSeek/Q8",
                 bytes: 473 * GB, complete: true, inUse: false }],
      made: [{ name: ".cells/ca644962c", bytes: 1 * GB }, { name: ".cells/c22001", bytes: 1 * GB }], madeMore: true },
    { word: "cache", dir: "/home/sirius/.strata/models", disk: { totalBytes: 983 * GB, freeBytes: 1900 * GB },
      copies: [{ hostId: "sky", host: "Sirius", shelf: "cache", dir: "/home/sirius/.strata/models",
                 name: "DeepSeek/Q8/x-00001.gguf", bytes: null, complete: null, inUse: null }], copiesMore: true } ] },
];
// Four rows of /api/models/rows: a file two machines name, a file they name none of, a file whose answer was
// cut short, and a file the controller did not answer about at all (its row is a library's).
const ROWS = () => ({ ok: true, models: [
  { path: "DeepSeek/Q8/x-00001.gguf", alsoOn: [
      { hostId: "sky", host: "Sirius", shelf: "work", dir: "/mnt/nvme/shelf", name: "DeepSeek/Q8",
        bytes: 473 * GB, complete: true, inUse: false },
      { hostId: "nas", host: "NAS", shelf: "cache", dir: "/volume1/models", name: "DeepSeek/Q8",
        bytes: null, complete: null, inUse: null }] },
  { path: "DeepSeek/Q8/x-00002.gguf", alsoOn: [] },
  { path: "Gemma/gemma.gguf", alsoOn: [], alsoCut: true },
  { path: "Solo/solo.gguf" }] });
const chip = (path) => P.ShelfWords.of(ROWS()).chip(path);
const reset = () => { globalThis.__fetchCalls.length = 0; globalThis.__fetchReply = {}; };
const settle = async () => { for (let i = 0; i < 4; i++) await new Promise((r) => setImmediate(r)); };
"""

PINS = [
    ("a_row_names_every_machine_that_keeps_the_file", '',
     r"""(() => { const h = chip("DeepSeek/Q8/x-00001.gguf");
        return [h.includes('class="mdl-shelf"'), h.includes("Sirius +1"), h.includes("/mnt/nvme/shelf/DeepSeek/Q8"),
                h.includes("473\u00a0GB"), h.includes("/volume1/models/DeepSeek/Q8"), h.includes("NAS"),
                h.includes("Engines&#39; SSD cache"), h.includes("Model cache")]; })()""",
     "[true,true,true,true,true,true,true,true]",
     "строка файла называет каждую машину, что держит его копию: её имя, полку её теми же словами, что страница "
     "машины, папку (полка + путь внутри хранилища) и размер"),

    ("a_copy_the_machine_did_not_weigh_says_no_size", '',
     r"""(() => { const h = chip("DeepSeek/Q8/x-00001.gguf");
        return [h.includes("0\u00a0GB"), h.includes("null"), h.split("NAS").length - 1, h.includes("all of its files")]; })()""",
     "[false,false,1,true]",
     "копия, которую машина не взвешивала, не получает «0\u00a0GB» и не получает слова «null»; про кэш-полку "
     "(машина молчит: не читает ли её сборка, цела ли копия) сказано только то, что она сказала"),

    ("what_is_read_now_and_what_is_only_partly_there_is_said", '',
     r"""(() => { const one = (copy) => new P.ShelfCopy(copy).state();
        return [one({ inUse: true, complete: true }), one({ inUse: false, complete: false }), one({ inUse: false, complete: true }),
                one({ inUse: null, complete: null }), one({})]; })()""",
     json.dumps([en("mdlShelfInUse"), en("mdlShelfPart"), en("mdlShelfWhole"), "", ""], ensure_ascii=False),
     "состояние копии: читают сейчас, цела не вся, цела — по слову машины; машина промолчала — и слова нет "
     "(молчание не рисуется ни целым, ни обрезанным)"),

    ("a_file_no_machine_names_gets_no_word", '',
     r"""[chip("DeepSeek/Q8/x-00002.gguf"), chip("Solo/solo.gguf"),
         P.ShelfWords.of(ROWS()).of("Solo/solo.gguf") === null]""",
     '["","",true]',
     "отрицание: файлу, о котором не сказала ни одна машина, и файлу, о котором контроллер вовсе не отвечал "
     "(строка чужой библиотеки), — ни знака; у них разный смысл, и ни один не рисуется как «спросили — никто не держит»"),

    ("an_answer_cut_short_says_the_doubt_not_the_machines", '',
     r"""(() => { const h = chip("Gemma/gemma.gguf");
        return [h.includes("mdl-shelf--doubt"), h.includes("Machines"), h.length > 0,
                chip("DeepSeek/Q8/x-00001.gguf").includes("A machine keeps more")]; })()""",
     "[true,false,true,false]",
     "ответ, который машина обрезала, помечен сомнением (серый ⌗ со словами «держит больше копий, чем назвала») и "
     "не называет машин, до которых досчитали; полной машине эта фраза не пишется"),

    ("rows_that_never_came_ask_nothing", '',
     r"""[P.ShelfWords.of(null).chip("DeepSeek/Q8/x-00001.gguf"), P.ShelfWords.of({ ok: true }).chip("x"),
         P.ShelfWords.of({ ok: true, models: [] }).of("x")]""",
     '["","",null]',
     "отрицание: ответа строк нет — ни одна строка не говорит «машину спросили, копий нет»; пустой список — то же самое"),

    ("the_block_names_the_machine_and_both_its_shelves", '',
     r"""(() => { const h = new P.MachineShelves(PLACES(), "").html();
        return [(h.match(/class="mdl-machine"/g) || []).length, (h.match(/class="mdl-shelf-row"/g) || []).length,
                h.includes(" Sirius</span>"), h.includes("/mnt/nvme/shelf"), h.includes("/home/sirius/.strata/models"),
                h.includes("Engines&#39; SSD cache"), h.includes("Model cache"),
                h.includes("690\u00a0GB · 240\u00a0GB free of 983\u00a0GB"), h.includes("1.9\u00a0TB free of 983\u00a0GB")]; })()""",
     "[1,2,true,true,true,true,true,true,true]",
     "блок: одна машина — её имя, и по строке на каждую полку с её папкой; у полки движков — сколько занимают "
     "модели и сколько свободно на её диске; у кэша моделей своих байтов нет — только диск"),

    ("what_the_cells_made_is_named_and_a_short_list_says_so", '',
     r"""(() => { const text = (h) => (h.match(/class="mdl-shelf-made">[^<]*/g) || []).map((s) => s.slice(s.indexOf(">") + 1));
        const one = (shelf) => text(new P.MachineShelves([{ hostId: "one", host: "One", shelves: [shelf] }], "").html());
        return [text(new P.MachineShelves(PLACES(), "").html()),
                one({ word: "work", dir: "/d", copies: [], made: [{ name: ".cells/c1", bytes: 2 * GB }] }),
                one({ word: "work", dir: "/d", copies: [], made: [{ name: ".cells/c1", bytes: 1 * GB }], madeBytes: 6 * GB, madeMore: true }),
                one({ word: "work", dir: "/d", copies: [], madeBytes: 3 * GB }),
                one({ word: "work", dir: "/d", copies: [], madeBytes: 0 }),
                one({ word: "work", dir: "/d", copies: [] })]; })()""",
     json.dumps([["made by assemblies 2.00\u00a0GB +"], ["made by assemblies 2.00\u00a0GB"], ["made by assemblies 6.00\u00a0GB +"],
                 ["made by assemblies 3.00\u00a0GB"], [], []], ensure_ascii=False),
     "то, что сделали сборки на этой полке, названо (это больше не одна сумма без имени): цифра та, что сказала сама машина "
     "— обрезанный список папок суммируется в меньше, чем полка держит; «+» стоит лишь там, где машина сказала, что список "
     "не весь; полке, где сборок нет (ноль или ничего не сказано), слова нет — ноль на прокторе выглядит цифрой, которую "
     "замечают"),

    ("the_copies_of_a_shelf_are_the_tooltip_and_a_short_one_is_named", '',
     r"""(() => { const html = new P.MachineShelves([PLACES()[0]], "").html();
        const plain = (s) => s.replace(/&quot;/g, "\"").replace(/&#39;/g, "'").replace(/&amp;/g, "&");
        const titles = [...html.matchAll(/title="([^"]*)"/g)].map((m) => plain(m[1]));
        const many = { hostId: "one", host: "One", shelves: [{ word: "cache", dir: "/c", copiesMore: true,
          copies: Array.from({ length: 14 }, (_, i) => ({ shelf: "cache", dir: "/c", name: "M" + i, bytes: null })) }] };
        return [titles[0].includes("Sirius — Engines' SSD cache"), titles[0].includes("/mnt/nvme/shelf/DeepSeek/Q8"),
                titles[0].includes("473\u00a0GB"), titles[1].includes("A machine keeps more"),
                new P.MachineShelves([many], "").html().includes("and 2 more")]; })()""",
     "[true,true,true,true,true]",
     "наведение на полку перечисляет её копии (кто, где, сколько); срезанный машинной проверкой список говорит, что "
     "это не весь список, а своя фраза стоит и там, где страница показала не всё"),

    ("no_machine_keeps_a_cache_is_its_own_sentence", '',
     r"""(() => { const none = new P.MachineShelves([], "").html();
        return [none.includes("No machine keeps a cache of these files"), none.includes("mdl-machine"),
                new P.MachineShelves(null, "").html(), new P.MachineShelves(null, "no answer in 8\u00a0s").html().includes("no answer in 8\u00a0s")]; })()""",
     json.dumps([True, False, "<p class=\"muted\">…</p>", True], ensure_ascii=False),
     "машин, которые держат кэш, нет — это отдельная фраза, а не пустой блок; ответа ещё нет — «…»; ответ не "
     "пришёл — его причина, и все три случая не похожи друг на друга на экране"),

    ("a_page_keeps_its_heading_back_until_there_is_a_block_under_it", '',
     r"""[P.MachineShelves.blank().pending(), new P.MachineShelves([], "").pending(),
         new P.MachineShelves(null, "no answer").pending(), new P.MachineShelves(PLACES(), "").pending()]""",
     "[true,false,false,false]",
     "отрицание: блок, о котором ещё не спрашивали, страница не подписывает — заголовок «Полки машин» над «…» "
     "обещал бы полки там, где ничего не просили; пришли полки, пустой список или отказ — заголовок на месте"),

    ("the_load_asks_the_controller_once_and_never_a_machine", '',
     r"""await (async () => { globalThis.__fetchReply["/api/model-places"] = { ok: true, places: PLACES() };
        const got = await P.MachineShelves.load(); await settle();
        globalThis.__fetchReply["/api/model-places"] = { __status: 503, error: "the controller does not answer" };
        const bad = await P.MachineShelves.load();
        return [globalThis.__fetchCalls.map((c) => c.path), got.places.length, got.error, bad.places, bad.html().includes("the controller does not answer")]; })()""",
     '[["/api/model-places","/api/model-places"],1,"",null,true]',
     "страница спрашивает контроллер (он читает то, что машины уже прислали, — сама машина не просыпается), а "
     "отказ не превращается в «полок нет»: он назван словами ответа"),
]


if __name__ == "__main__":
    sys.exit(run("js model-places", ".probe_js_model_places.tmp.mjs", PREAMBLE, PINS))
