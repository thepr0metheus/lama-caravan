#!/usr/bin/env python3
"""Snapshot of static/js/model-deletion.js — the one question before model files are deleted, and what came of it (issue #762).

/models, /system and /hf delete through it, as the controller has one door for a deletion (POST /api/models/gc). Pinned by value:
the question names how many files go and what they weigh, each assembly that names one of them once, and that a running one is stopped
first; a file the controller's own launch config names stays, is named before the press and is not asked to go; the request says the
files and the very assemblies the question named. A refusal `stale` reads the page's list again and asks again, with the assembly
that came to name a file; so does a page that has seen what the question named become another, and no request is made; a list with
nothing left in it is a notice and no request. What came of it is one toast, and a window
where something stayed: what went, each path that stayed with its reason under it — by its key in the page's language, by the
controller's own words where it has none —, and the assemblies stopped for nothing. An assembly is said by the words the page's list
has for its mark, its name and its machine (#772): the request alone says the marks. One stopped that stays with every file gone is a
window too (#768). A folder goes with every file in it: how many they are is said where the list knows it (#787), and those that have rows of
their own in the page's list are named (#772). A request the
controller refused is said by the page, and the list is read again either way; one with no answer may
have been done, or still go on: a window says so, and the list is read once more when it is closed.

DialogDeletion is the same in the shared window and toast, for /models.

Run: python3 scripts/test_js_model_deletion.py
"""
import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from _js_pins import run  # noqa: E402

PREAMBLE = r"""
import "./_js_globals.mjs";
import { pathToFileURL } from "node:url";
const load = (name) => import(pathToFileURL(`${process.env.JS_ROOT}/${name}`).href);
const { DialogDeletion, ModelDeletion } = await load("model-deletion.js");
const { PoolQuestion } = await load("pool-question.js");
const { setLang, t } = await load("i18n.js");
const GB = 2 ** 30, GC = "/api/models/gc";
const row = (path, gb, by = [], reads = []) => ({ path, sizeBytes: gb * GB, referencedBy: by, readBy: reads });
const TALK = row("Talk/maker/Q8/talk.gguf", 8, ["box:c1", "gpu:c2"], ["box:c1"]), SIGHT = row("Talk/maker/Q8/sight.gguf", 1, ["box:c1"], ["box:c1"]);
const FREE = row("Free/maker/Q4/free.gguf", 4), OWN = row("Old/maker/Q4/old.gguf", 2, ["legacy", "box:c3"], ["box:c3"]);
const GROWN = row("Grown/maker/NVFP4", 3);
const cell = (hostId, cellId) => ({ hostId, cellId });
const STALE = { __status: 409, error: "the assemblies that name x changed", stale: true };
const gone = (more = {}) => ({ ok: true, deleted: ["x"], freedGb: 4, kept: [], cells: [], stopped: [], strata: [], ...more });
// Everything the page is asked for, in order, and what its person presses, yes by itself. `lists`: what the page reads, one after another, the
// last one staying; each page has its own, so that a reading nobody waited for cannot change the list of the next pin.
let did, presses;
const ended = (asked) => { if (asked.length > 50) throw new Error("the questions have no end"); };
const page = (lists, called = {}) => ({
  rows: () => lists[0],
  list: () => ({ ok: true, assemblies: called, files: listed }),
  refresh: async () => { did.push("refresh"); called = {}; for (let turn = 0; turn < 9; turn++) await null; if (lists.length > 1) lists.shift(); },
  ask: async (question) => { did.push(["ask", question]); ended(did); return presses.length ? presses.shift() : true; },
  tell: async (notice) => { did.push(["tell", notice]); },
  toast: (words) => { did.push(["toast", words]); },
  failed: (error) => { did.push(["failed", error.message, error.status]); },
  hold: (on) => { did.push(on ? "busy" : "free"); },
});
// The presses of a person over `picked`, the lists read afterwards, and the controller's answers one after another; `called`: the names the first list has
// for the marks. The list read again has none, so that what came of it is seen to say them as the question did. `listed`: every row of the page's list.
let called, listed;
const deletion = async (picked, answers, ...later) => {
  let at = 0;
  __fetchReply["/api/pools/replacements"] = { models: [] };
  __fetchReply[GC] = () => answers[Math.min(at++, answers.length - 1)];
  await new ModelDeletion(page([picked, ...later], called)).run();
  return { did, sent: __fetchCalls.filter((call) => call.path === GC).map((call) => [call.method, JSON.parse(call.body)]) };
};
const reset = () => { did = []; presses = []; called = {}; listed = []; __fetchCalls.length = 0; globalThis.__fetchReply = {}; globalThis.__stubReturns = {}; };
"""


def J(value):
    return json.dumps(value, ensure_ascii=False)


def asked(lines, paths, head=""):
    return ["ask", {"head": head, "lines": lines, "paths": paths}]


def told(head, lines=(), paths=()):
    return ["tell", {"head": head, "lines": list(lines), "paths": list(paths), "ok": "OK"}]


GROWN = "Grown/maker/NVFP4"
TALK, SIGHT, FREE, OWN = "Talk/maker/Q8/talk.gguf", "Talk/maker/Q8/sight.gguf", "Free/maker/Q4/free.gguf", "Old/maker/Q4/old.gguf"
CHANGED = "The list has changed since this page read it, and nothing was deleted."
INSIDE = "Model files that lie in the folder will be deleted with it"
OWN_WORDS = "The controller's own launch config names some of these files; those cannot be deleted here."
ONE = "Delete 1 model file from the disk? This cannot be undone. (4.00\u00a0GB)"
NO_ANSWER = ("The caravan takes longer to delete a large folder than the connection waits. The deletion may have ended or may still be going: this page cannot see which. "
             "Wait a minute and close this window: the page then reads the list again.")
WORK = ["busy", "free", "refresh"]

PINS = [
    ("cancel_and_escape_do_not_delete_an_assembly", "",
     """await (async () => {
       const entries = {}, model = { output: "mm:iris", pools: ["East"], rows: 1, enabledPools: ["East"], empty: ["East"], choices: [] };
       __fetchReply["/api/pools/replacements"] = { models: [model] };
       const { createElement, body } = document;
       try {
         document.body = { append() {} };
         model.choices.push({ name: "Rose", group: 0, target: { output: "mm:rose" }, already: 0 });
         __fetchReply[GC] = gone();
         for (const press of ["cancel", "Escape", "Enter", "assemblyList", "fileList", "remove"]) {
           const list = press.endsWith("List");
           const listeners = {}, cancel = {}, radio = { type: "radio", value: list ? "replace" : "remove" };
           const select = { type: "select-one", value: "0" };
           const dialog = { setAttribute() {}, remove() {}, querySelectorAll: () => [select],
             addEventListener(key, fn) { listeners[key] = fn; },
             querySelector: key => key === "button" ? cancel : key === "input:checked" ? radio : {},
             close(value = "") { this.returnValue = value; listeners.close(); },
             showModal() { queueMicrotask(() => {
               if (press === "cancel") return cancel.onclick();
               if (press === "Escape") listeners.keydown({ key: press, stopPropagation() {} });
               if (press === "Enter" || list) {
                 let prevented = false;
                 listeners.keydown({ key: "Enter", target: list ? select : radio, stopPropagation() {}, preventDefault() { prevented = true; } });
                 // Chrome submits the dialog by default. It must still be open when we cancel it below.
                 if (!prevented) this.close("yes");
                 entries[press + "Open"] = this.returnValue === undefined;
                 if (this.returnValue !== undefined) return;
               }
               this.close(press === "remove" ? "yes" : "");
             }); }
           };
           document.createElement = () => dialog;
           if (press === "fileList") {
             await new ModelDeletion(page([[TALK]])).run();
             entries.fileDeletes = __fetchCalls.filter(call => call.path === GC).length;
           } else entries[press] = await PoolQuestion.assembly({ cellId: "c1", deleteQuestion: () => "Delete?" });
         }
       } finally { Object.assign(document, { createElement, body }); }
       return entries;
     })()""", J({"cancel": None, "Escape": None, "EnterOpen": True, "Enter": None,
                    "assemblyListOpen": True, "assemblyList": None, "fileListOpen": True, "fileDeletes": 0,
                    "remove": {"poolChoices": [{"output": "mm:iris", "action": "remove"}]}}),
     "Enter on a radio or a replacement list keeps both dialogs open. Cancel and Escape do not delete. Only confirmation removes the rows."),
    ("replacement_counts_and_words", "",
     """await (async () => {
       const model = { name: 'Iris', output: 'one', pools: ['A','B','C','D','E'], rows: 5, enabledPools: ['A','B','C','D','E'], empty: ['A'],
         choices: [{ target: {output:'two'}, name:'Iris 2', place:'Box', group:0, similar:true, already:0 }] };
       const files = {lines:['Delete?'],paths:['Iris','Rose']};
       const one = new PoolQuestion([model]), several = new PoolQuestion([model,{...model,name:'Rose'}],files);
       const hint = {}, say = (value, already=0) => {
         model.choices[0].already = already;
         one.dialog = { querySelectorAll: () => [{value:'0'}], querySelector: key => key === "input:checked" ? {value} : hint };
         one.paint();
         return hint.textContent;
       };
       const checked = [], titles = [];
       for (const code of ['ru','en','de','es','zh','ar']) {
         await setLang(code);
         const card = one.markup("Delete?", "Yes"), list = several.markup("Delete?", "Yes");
         const texts = [card,list,say('replace'),say('replace',2),say('later'),say('remove')];
         checked.push(!texts.some(line => /plural,|undefined|NaN/.test(line)) && texts[2] !== texts[3] && texts[4].includes('A') && list.indexOf('Iris') < list.indexOf('Rose'));
         if (code === 'ru') titles.push(card.includes('Удалить сборку'),card.includes('Она стоит в 5 пулах: A, B, C, D, E.'),list.includes('Удалить файлы'),list.includes('Другие модели'),...texts.slice(2));
       }
       await setLang('en');
       return [checked,titles];
     })()""", J([[True] * 6, [True] * 4 + ["Встанет на то же место во всех 5 пулах.", "Встанет в 3 пулах. В 2 она уже есть, там строка уйдёт.",
         "Строки сохранят её имя, пулы будут их пропускать. «A» останется без моделей.", "Уйдут 5 строк. «A» останется без моделей."]]),
     "Six languages, one and several files, the three answers and a replacement already in two pools."),
    ("a_disabled_replacement_does_not_help_an_empty_pool", "",
     """(() => {
       const model = { output: "one", pools: ["East", "West"], enabledPools: ["East"], empty: ["East", "West"], choices: [{target: {output: "two"}}] };
       const question = new PoolQuestion([model]), hint = {};
       question.dialog = { querySelectorAll: () => [{ value: "0" }], querySelector: key => key === "input:checked" ? {value:"replace"} : hint };
       question.paint();
       return [hint.textContent.includes("West"), hint.textContent.includes("East")];
     })()""", J([True, False]), "A replacement keeps the old switch. Only an enabled row can clear the warning."),
    ("mixed_answers_say_whose_rows_keep_a_name", "",
     """await (async () => {
       const model = name => ({ name, output: name, pools: ["North", "Team, day"], rows: 2, enabledPools: ["North", "Team, day"], empty: ["North", "Team, day"], choices: [{target: {output: "new"}}] });
       const question = new PoolQuestion([model("one"), model("two")]), hint = {}, said = {};
       const say = (...picked) => {
         question.dialog = { querySelectorAll: () => picked.map(value => ({ value })), querySelector: key => key === "input:checked" ? {value: "replace"} : hint };
         question.paint();
         return hint.textContent;
       };
       for (const code of ["ru", "en", "de", "es", "zh", "ar"]) {
         await setLang(code);
         const both = say("0", "0"), none = say("-1", "-1"), mixed = say("0", "-1");
         said[code] = [none.replace(t("poolRememberMany"), "").trim(), both === t("poolReplaceManyHint"), mixed === say("-1", "0"), mixed.includes(t("poolLater")) && !mixed.includes(t("poolRememberMany")), ...(code === "ru" ? [mixed] : [])];
       }
       await setLang("en");
       return said;
     })()""", J({"ru": ["«North» и «Team, day» останутся без моделей.", True, True, True,
                       "Выбранные модели встанут на те же места. Где такая модель уже есть, второй строки не будет. "
                       "Строки с ответом «Решу потом» сохранят имя удалённой модели, пулы будут их пропускать."],
                "en": ["Pools “North” and “Team, day” will have no models left.", True, True, True],
                "de": ["„North“ und „Team, day“ bleiben ohne Modelle.", True, True, True],
                "es": ["«North» y «Team, day» quedarán sin modelos.", True, True, True],
                "zh": ["以下 2 个池“North”和“Team, day”将没有可用模型。", True, True, True],
                "ar": ["ستبقى المجموعات \u2068«North»\u2069 و\u2068«Team, day»\u2069 بلا نماذج.", True, True, True]}),
     "One model is replaced and the other is left for later: the words say whose rows keep a name (#775). Equal answers keep their words. Every pool's name stands in quotes of its own."),
    ("names_what_goes_and_sends_what_it_named", "",
     'await deletion([TALK, SIGHT], [gone({ deleted: [TALK.path, SIGHT.path], freedGb: 9, cells: [cell("box", "c1"), cell("gpu", "c2")], stopped: [] })])',
     J({"did": [asked(["Delete 2 model files from the disk? This cannot be undone. (9.00\u00a0GB)",
                       "Assemblies that need these files will be deleted too: box:c1 and gpu:c2. Running ones are stopped first."], [TALK, SIGHT]),
                *WORK, ["toast", "9\u00a0GB freed · Assemblies deleted with the files: 2"]],
        "sent": [["POST", {"files": [TALK, SIGHT], "withCells": ["box:c1", "gpu:c2"]}]]}),
     "вопрос называет, сколько файлов и сколько они весят, каждую сборку один раз и что работающие сначала остановятся; один запрос на все файлы, "
     "с теми же сборками; один тост вместо трёх подряд"),
    ("nobody_s_file_and_a_stopped_assembly", "",
     'await (async () => { const free = await deletion([FREE], [gone()]); reset(); const { did } = await deletion([row(FREE.path, 4, ["box:c9"])], [gone()]); return [free, did[0]]; })()',
     J([{"did": [asked([ONE], [FREE]), *WORK, ["toast", "4\u00a0GB freed"]], "sent": [["POST", {"files": [FREE], "withCells": []}]]},
        asked([ONE, "Assemblies that need these files will be deleted too: box:c9."], [FREE])]),
     "файл ничей: сборок в вопросе нет, в запросе пустой список; negative: стоящая сборка названа, про остановку ни слова"),
    ("an_assembly_is_said_by_its_name_and_sent_by_its_mark", 'called = { "box:c1": "day (Studio)", "gpu:c2": "night (Bay)" };',
     '''await deletion([TALK, row(SIGHT.path, 1, ["box:c1", "box:c9"], ["box:c1"])], [gone({ ok: false, deleted: [SIGHT.path], freedGb: 1, stopped: [cell("box", "c1"), cell("gpu", "c2")],
          kept: [{ path: TALK.path, error: "Permission denied" }] })])''',
     J({"did": [asked(["Delete 2 model files from the disk? This cannot be undone. (9.00\u00a0GB)",
                       "Assemblies that need these files will be deleted too: day (Studio), night (Bay), and box:c9. Running ones are stopped first."], [TALK, SIGHT]), *WORK,
                told("Not everything was deleted", ["1\u00a0GB freed", f"{TALK}\nPermission denied",
                                                    "Stopped, but not deleted, because a file they need stayed: day (Studio) and night (Bay)"])],
        "sent": [["POST", {"files": [TALK, SIGHT], "withCells": ["box:c1", "gpu:c2", "box:c9"]}]]}),
     "сборку человек знает по имени, а не по отметке «машина:номер» (issue #772): вопрос и окно после удаления называют её словами списка страницы, теми же и тогда, когда список уже перечитан; "
     "запрос шлёт отметки; negative: у отметки без слов сказана она сама"),
    ("declined_asks_the_controller_nothing", "presses = [false];", "await deletion([TALK], [gone()])",
     J({"did": [asked(["Delete 1 model file from the disk? This cannot be undone. (8.00\u00a0GB)",
                       "Assemblies that need these files will be deleted too: box:c1 and gpu:c2. Running ones are stopped first."], [TALK])], "sent": []}),
     "negative: ответ «нет» — ни запроса, ни перечитывания"),
    ("the_controllers_own_file_stays_and_is_named_before_the_press", "",
     "await (async () => { const some = await deletion([OWN, FREE], [gone()]); reset(); return [some, await deletion([OWN], [gone()])]; })()",
     J([{"did": [asked([ONE, OWN_WORDS, OWN], [FREE]), *WORK, ["toast", "4\u00a0GB freed"]], "sent": [["POST", {"files": [FREE], "withCells": []}]]},
        {"did": [told(OWN_WORDS, paths=[OWN])], "sent": []}]),
     "файл собственной настройки контроллера назван до нажатия и в запрос не идёт, его вторая сборка тоже; остался только он — сообщение без вопроса и без запроса"),
    ("a_file_named_since_is_asked_about_again_with_its_assembly", "",
     'await deletion([FREE], [STALE, gone({ cells: [cell("box", "c7")] })], [row(FREE.path, 4, ["box:c7"], ["box:c7"])])',
     J({"did": [asked([ONE], [FREE]), *WORK,
                asked([ONE, "Assemblies that need these files will be deleted too: box:c7. Running ones are stopped first."], [FREE], CHANGED),
                *WORK, ["toast", "4\u00a0GB freed · Assemblies deleted with the files: 1"]],
        "sent": [["POST", {"files": [FREE], "withCells": []}], ["POST", {"files": [FREE], "withCells": ["box:c7"]}]]}),
     "файл назвали после чтения списка: отказ `stale` перечитывает список и, когда он прочитан, спрашивает снова, со сборкой и со словами, что список изменился; второй запрос называет её"),
    ("a_pool_preview_never_renames_the_assemblies", "",
     """await (async () => {
       const calls = [], original = PoolQuestion.prototype.ask;
       const seen = page([[TALK]], {"box:c1":"Day", "gpu:c2":"Night"});
       const preview = "/api/pools/replacements";
       __fetchReply[preview] = {models: [{output:"mm:iris", choices:[]}]};
       PoolQuestion.prototype.ask = async function () { calls.push(this.files.lines[1]); return null; };
       try { await new ModelDeletion(seen).run(); }
       finally { PoolQuestion.prototype.ask = original; }
       __fetchReply[preview] = {models: [], unknown:true};
       seen.ask = async ({ lines }) => { calls.push(lines.at(-1)); return false; };
       await new ModelDeletion(seen).run();
       return [...calls, __fetchCalls.filter(c => c.path === GC).length];
     })()""", J(["2 assemblies will also be deleted.\nDay, Night\nRunning ones are stopped first.",
       "The pools file could not be read. Affected pools are unknown. You can still delete without replacing.", 0]),
     "The question uses names from the file listing and warns when the pools cannot be read."),
    ("a_new_file_list_requires_its_own_pool_answer", "",
     """await (async () => {
       const lists = [[FREE]], seen = page(lists), calls = [], original = PoolQuestion.prototype.ask;
       seen.ask = async () => { if (calls.length) throw Error("missing pool question"); calls.push("old"); lists[0] = [TALK]; return ModelDeletion.ANOTHER; };
       __fetchReply["/api/pools/replacements"] = { models: [{ output: "mm:old", choices: [] }] };
       __fetchReply[GC] = () => gone();
       PoolQuestion.prototype.ask = async function () {
         calls.push(this.files.head, this.files.paths);
         return { poolChoices: [{ output: this.models[0].output, action: "later" }] };
       };
       try { await new ModelDeletion(seen).run(); }
       finally { PoolQuestion.prototype.ask = original; }
       return [calls, __fetchCalls.map(call => [call.path, JSON.parse(call.body)])];
     })()""",
     J([["old", CHANGED, [TALK]], [["/api/pools/replacements", {"cellIds": ["c1", "c2"], "files": [TALK]}],
        ["/api/models/gc", {"files": [TALK], "withCells": ["box:c1", "gpu:c2"], "poolChoices": [{"output": "mm:old", "action": "later"}]}]]]),
     "После смены списка заново спрашиваем о пулах. Уходит один запрос удаления, только со вторым списком и его ответом."),
    ("a_question_about_what_is_another_by_the_answer_is_asked_again", "presses = [ModelDeletion.ANOTHER]; const lists = [[FREE, GROWN]];",
     "await (async () => { const seen = page(lists), ask = seen.ask; seen.ask = async (question) => { const said = await ask(question); if (said === ModelDeletion.ANOTHER) lists[0] = [FREE]; return said; };"
     " __fetchReply[GC] = () => gone(); await new ModelDeletion(seen).run(); return { did, sent: __fetchCalls.filter((call) => call.path === GC).map((call) => JSON.parse(call.body).files) }; })()",
     J({"did": [asked(["Delete 2 model files from the disk? This cannot be undone. (7.00\u00a0GB)"], [FREE, GROWN]), asked([ONE], [FREE], CHANGED), *WORK, ["toast", "4\u00a0GB freed"]], "sent": [[FREE]]}),
     "страница увидела, что названное в вопросе уже другое: ничего не отправлено, спрошено заново со словами «список изменился», ушло только то, о чём спросили второй раз"),
    ("a_folder_names_the_files_in_it_that_have_rows_of_their_own", "",
     """await (async () => { const inside = row(`${GROWN.path}/grown-NVFP4.gguf`, 2), beside = row(`${GROWN.path}-fixed/grown-NVFP4.gguf`, 1), rows = [GROWN, inside, beside, FREE];
          const asks = async (picked, of = rows) => { reset(); listed = of; return (await deletion(picked, [gone()])).did[0][1]; };
          const one = await asks([GROWN, FREE]), both = await asks([GROWN, inside]), file = await asks([inside]), unread = await asks([GROWN], null);
          const many = await asks([GROWN], Array.from({ length: 14 }, (_, at) => row(`${GROWN.path}/part-${at + 1}.gguf`, 1)));
          const said = {}; for (const code of ["ru", "ar"]) { await setLang(code); said[code] = (await asks([GROWN])).lines[1]; } await setLang("en");
          return [one, both, file.lines, unread.lines, many.lines[1], said]; })()""",
     J([{"head": "", "lines": ["Delete 2 model files from the disk? This cannot be undone. (7.00\u00a0GB)", f"{INSIDE} (1): {GROWN}/grown-NVFP4.gguf."], "paths": [GROWN, FREE]},
        {"head": "", "lines": ["Delete 2 model files from the disk? This cannot be undone. (3.00\u00a0GB)"], "paths": [GROWN, f"{GROWN}/grown-NVFP4.gguf"]},
        ["Delete 1 model file from the disk? This cannot be undone. (2.00\u00a0GB)"], ["Delete 1 model file from the disk? This cannot be undone. (3.00\u00a0GB)"],
        f"{INSIDE} (14): " + ", ".join(f"{GROWN}/part-{at}.gguf" for at in range(1, 13)) + ", and ….",
        {"ru": f"Вместе с папкой удалятся файлы моделей, которые лежат в ней (1): {GROWN}/grown-NVFP4.gguf.",
         "ar": f"ستُحذف مع المجلد ملفات النماذج الموجودة داخله (1): \u2068{GROWN}/grown-NVFP4.gguf\u2069."}]),
     "папка уходит вместе с файлами, у которых в списке страницы своя строка (issue #772): вопрос их называет, путём, и сколько их; больше 12 — названы 12; размер — всей папки; "
     "файл внутри выбран сам — он уже назван, и его байты не считаются дважды; negative: соседняя папка, чьё имя начинается так же, файл без папки и непрочитанный список не добавляют ничего"),
    ("a_folder_is_called_a_folder_and_says_how_many_files_go_with_it", "",
     """await (async () => { const folder = (path, gb, files) => ({ ...row(path, gb), kind: "safetensors", ...(files !== undefined && { files }) }), A = "Oak/maker/BF16", B = "Elm/maker/FP8";
          const asks = async (...picked) => { reset(); return (await deletion(picked, [gone()])).did[0][1].lines; };
          const one = await asks(folder(A, 5, 14)), single = await asks(folder(A, 5, 1)), empty = await asks(folder(A, 0, 0)), unread = await asks(folder(A, 5)), nobody = await asks(folder(A, 5, null));
          const two = await asks(folder(A, 5, 14), folder(B, 2, 7)), part = await asks(folder(A, 5, 14), folder(B, 2)), beside = await asks(FREE, SIGHT, folder(A, 5, 14)), silent = await asks(FREE, folder(A, 5));
          const said = {}; for (const code of ["ru", "de", "es", "zh", "ar"]) { await setLang(code); said[code] = [await asks(folder(A, 5, 14)), await asks(folder(A, 5, 14), folder(B, 2, 7))].flat(); } await setLang("en");
          reset(); const again = (await deletion([folder(A, 5, 14)], [STALE, gone()], [folder(A, 6, 15)])).did.filter(([what]) => what === "ask").map(([, { head, lines }]) => [head, ...lines]);
          return { one, single, empty, unread, nobody, two, part, beside, silent, said, again }; })()""",
     J({"one": ["Delete the folder “Oak/maker/BF16” from the disk? It holds 14 files. This cannot be undone. (5.00\u00a0GB)"],
        "single": ["Delete the folder “Oak/maker/BF16” from the disk? It holds 1 file. This cannot be undone. (5.00\u00a0GB)"],
        "empty": ["Delete the folder “Oak/maker/BF16” from the disk? It holds 0 files. This cannot be undone. (0.00\u00a0GB)"],
        "unread": ["Delete the folder “Oak/maker/BF16” from the disk? This cannot be undone. (5.00\u00a0GB)"],
        "nobody": ["Delete the folder “Oak/maker/BF16” from the disk? This cannot be undone. (5.00\u00a0GB)"],
        "two": ["Delete 2 folders from the disk? This cannot be undone. (7.00\u00a0GB)", "The folders hold 21 files."], "part": ["Delete 2 folders from the disk? This cannot be undone. (7.00\u00a0GB)"],
        "beside": ["Delete 2 model files and 1 folder from the disk? This cannot be undone. (10.0\u00a0GB)", "The folder holds 14 files.",
                   "Assemblies that need these files will be deleted too: box:c1. Running ones are stopped first."],
        "silent": ["Delete 1 model file and 1 folder from the disk? This cannot be undone. (9.00\u00a0GB)"],
        "said": {"ru": ["Удалить папку «Oak/maker/BF16» с диска? В ней 14 файлов. Это необратимо. (5.00\u00a0ГБ)", "Удалить 2 папки с диска? Это необратимо. (7.00\u00a0ГБ)", "В папках 21 файл."],
                 "de": ["Den Ordner „Oak/maker/BF16“ von der Festplatte löschen? Er enthält 14 Dateien. Dies kann nicht rückgängig gemacht werden. (5.00\u00a0GB)",
                        "2 Ordner von der Festplatte löschen? Dies kann nicht rückgängig gemacht werden. (7.00\u00a0GB)", "Die Ordner enthalten 21 Dateien."],
                 "es": ["¿Eliminar la carpeta «Oak/maker/BF16» del disco? Contiene 14 archivos. Esto no se puede deshacer. (5.00\u00a0GB)",
                        "¿Eliminar 2 carpetas del disco? Esto no se puede deshacer. (7.00\u00a0GB)", "Las carpetas contienen 21 archivos."],
                 "zh": ["从磁盘删除文件夹“Oak/maker/BF16”？其中有 14 个文件。此操作无法撤销。 (5.00\u00a0GB)", "从磁盘删除 2 个文件夹？此操作无法撤销。 (7.00\u00a0GB)", "这些文件夹中共有 21 个文件。"],
                 "ar": ["هل تريد حذف المجلد «\u2068Oak/maker/BF16\u2069» من القرص؟ فيه 14 ملفًا. لا يمكن التراجع. (\u20685.00\u00a0غ.ب\u2069)",
                        "هل تريد حذف مجلدين من القرص؟ لا يمكن التراجع. (\u20687.00\u00a0غ.ب\u2069)", "في المجلدات 21 ملفًا."]},
        "again": [["", "Delete the folder “Oak/maker/BF16” from the disk? It holds 14 files. This cannot be undone. (5.00\u00a0GB)"],
                  [CHANGED, "Delete the folder “Oak/maker/BF16” from the disk? It holds 15 files. This cannot be undone. (6.00\u00a0GB)"]]}),
     "папку вопрос называет папкой, по имени, и говорит, сколько в ней файлов (issue #787: «Удалить 1 файл модели» про папку из десятков); файлов ноль — сказан ноль; контроллер числа не сказал — "
     "вопрос без числа, и ноль вместо него не стоит; несколько папок и папки рядом с файлами — сколько чего и сколько файлов в папках вместе; у одной папки числа нет — нет и суммы; папка стоит не первой; "
     "список перечитан — число уже новое"),
    ("a_list_that_lost_the_file_is_a_notice", "", "await deletion([FREE], [STALE], [])",
     J({"did": [asked([ONE], [FREE]), *WORK, told(CHANGED)], "sent": [["POST", {"files": [FREE], "withCells": []}]]}),
     "после перечитывания выбранного нет: сообщение «список изменился», второго запроса нет"),
    ("what_stayed_is_said_with_why", "",
     """await deletion([TALK, FREE], [gone({ ok: false, deleted: [FREE.path], cells: [cell("gpu", "c2")], stopped: [cell("box", "c1"), cell("box", "c5")], kept: [
          { path: TALK.path, error: "box:c1 did not stop: …", key: "gcKeptRunning", params: { cells: "box:c1", why: "the machine is silent" } },
          { path: SIGHT.path, error: "named", key: "gcKeptNamed", params: { cells: "box:c8" } },
          { path: "a/b.gguf", error: "last", key: "gcKeptLast", params: { cells: "box:c6" } },
          { path: "c/b.gguf", error: "retry", key: "gcBuildsChanging", params: {} },
          { path: "c/d.gguf", error: "the controller's own launch config names it", key: "diskNeededByConfig", params: {} },
          { path: OWN.path, error: "Permission denied (os error 13)" }, { path: "x/y.gguf", error: "in words", key: "gcNoSuchWords" }] })])""",
     J({"did": [asked(["Delete 2 model files from the disk? This cannot be undone. (12.0\u00a0GB)",
                       "Assemblies that need these files will be deleted too: box:c1 and gpu:c2. Running ones are stopped first."], [TALK, FREE]), *WORK,
                told("Not everything was deleted",
                     ["4\u00a0GB freed\nAssemblies deleted with the files: 1", f"{TALK}\nnot deleted: box:c1 did not stop — the machine is silent",
                      f"{SIGHT}\nnot deleted: it came to be needed while the deletion was under way, by box:c8",
                      "a/b.gguf\nnot deleted: it is the last file of this name, and an assembly finds it by the name: box:c6",
                      "c/b.gguf\nAssemblies keep changing. Try deleting again.",
                      "c/d.gguf\nneeded by the controller's own launch config", f"{OWN}\nPermission denied (os error 13)", "x/y.gguf\nin words",
                      "Stopped, but not deleted, because a file they need stayed: box:c1 and box:c5"])],
        "sent": [["POST", {"files": [TALK, FREE], "withCells": ["box:c1", "gpu:c2"]}]]}),
     "удалено не всё: окно, а не тост — что ушло, каждый оставшийся путь с причиной под ним (по ключу словами страницы, без ключа и с незнакомым — словами контроллера) "
     "и сборки, которые остановили зря"),
    ("a_folder_that_went_in_part_names_what_is_left", "",
     """await (async () => { const folder = "Tiny/maker/BF16", kept = (left) => gone({ ok: false, deleted: [], kept: [{ path: folder, error: "Permission denied", ...(left && { left }) }] });
          const lines = async (left) => (await deletion([{ ...row(folder, 4), kind: "safetensors" }], [kept(left)])).did.at(-1)[1].lines.at(-1);
          const many = Array.from({ length: 14 }, (_, at) => `part-${at + 1}`), two = await lines(["config.json", "sub/x.bin"]); reset(); const cut = await lines(many); reset();
          const none = await lines([]); reset(); const old = await lines(); reset(); await setLang("ru"); const ru = await lines(["config.json"]); await setLang("en"); return [two, cut, none, old, ru]; })()""",
     J(["Tiny/maker/BF16\nPermission denied\nFiles left (2): config.json and sub/x.bin",
        "Tiny/maker/BF16\nPermission denied\nFiles left (14): " + ", ".join(f"part-{at}" for at in range(1, 13)) + ", and …",
        "Tiny/maker/BF16\nPermission denied", "Tiny/maker/BF16\nPermission denied", "Tiny/maker/BF16\nPermission denied\nОстались файлы (1): config.json"]),
     "папка ушла не вся (issue #772): под причиной названы файлы, которые остались; их больше 12 — названы 12 и сказано, сколько всего; контроллер файлов не назвал — только причина"),
    ("a_folder_that_went_in_part_says_the_model_is_not_whole", "",
     """await (async () => { const part = (key, cells) => ({ ok: false, deleted: [], freedGb: 3, cells: [], kept: [{ path: "M/a/ckpt", error: "only a part", key, params: { why: "Permission denied", ...cells } }] });
          const { did } = await deletion([FREE], [gone(part("gcKeptInPartOf", { cells: "box:c1" }))]); reset(); return [did.at(-1), (await deletion([FREE], [gone(part("gcKeptInPart", {}))])).did.at(-1)]; })()""",
     J([told("Not everything was deleted", ["3\u00a0GB freed", "M/a/ckpt\nonly a part of it was deleted, the disk kept the rest — Permission denied. The model is no longer whole, and these assemblies "
                                             "may not start with it: box:c1. Delete what is left, or download the model again."]),
        told("Not everything was deleted", ["3\u00a0GB freed", "M/a/ckpt\nonly a part of it was deleted, the disk kept the rest — Permission denied. The model is no longer whole. Delete what is left, "
                                             "or download the model again."])]),
     "папка ушла наполовину (#768): сколько освободилось, что модель уже не целая, какие сборки с ней могут не запуститься и что делать дальше; negative: ничьей папке сборок не приписывают"),
    ("an_assembly_stopped_that_stays_is_a_window_with_every_file_gone", "",
     'await (async () => { const { did } = await deletion([FREE], [gone({ stopped: [cell("box", "c1")] })]); return did.at(-1); })()',
     J(told("4\u00a0GB freed", ["Stopped, but not deleted, because a file they need stayed: box:c1"])),
     "все файлы ушли, а сборку остановили и оставили: её слова подходят к другому файлу того же имени (#768) — окно, а не тост: её сервер надо запустить снова"),
    ("no_answer_is_no_failure", "",
     """await (async () => { const fetched = globalThis.fetch, seen = [];
          for (const answer of [async () => new Response("<html>Gateway Time-out</html>", { status: 504, statusText: "Gateway Time-out" }), async () => { throw new TypeError("Failed to fetch"); }]) {
            reset(); globalThis.fetch = (path, opts) => { __fetchCalls.push({ path, method: opts.method, body: opts.body }); return answer(); };
            seen.push(await deletion([FREE], [])); }
          globalThis.fetch = fetched; return seen.map(({ did, sent }) => [did, sent.length]); })()""",
     J([[[asked([ONE], [FREE]), *WORK, told(f"The caravan did not answer the deletion{status}", [NO_ANSWER]), "refresh"], 1] for status in (" (504)", "")]),
     "ответа Каравана нет: прокси перед ним перестал ждать или связь оборвалась (#768). Удаление могло дойти до конца, и «не удалось удалить» было неправдой. Окно говорит это, "
     "а когда его закроют, список прочитан ещё раз; второй раз сам не шлёт"),
    ("nothing_was_there", "", "await deletion([FREE], [gone({ deleted: [], freedGb: 0 })])",
     J({"did": [asked([ONE], [FREE]), *WORK, ["toast", CHANGED]], "sent": [["POST", {"files": [FREE], "withCells": []}]]}),
     "файлов уже не было: не «освобождено 0\u00a0GB», а «список изменился»"),
    ("the_work_copies_are_said", "",
     "await (async () => { const { did } = await deletion([FREE], [gone({ strata: [{ ok: true, freedBytes: GB }, { ok: true, freedBytes: GB / 2 }, { ok: false }] })]); return did.at(-1); })()",
     J(["toast", "4\u00a0GB freed · SSD cache: 2 copies removed on machines (1.50\u00a0GB) · SSD cache: 1 copy kept (in use or machine offline)"]),
     "копии Strata на дисках машин: сколько ушло и сколько осталось — в том же тосте"),
    ("a_request_that_failed_is_the_page_s_to_say", "",
     "await (async () => { const { did, sent } = await deletion([FREE], [{ __status: 502, error: \"bad gateway\" }]); return [did, sent.length]; })()",
     J([[asked([ONE], [FREE]), *WORK, ["failed", "bad gateway", 502]], 1]),
     "сбой запроса говорит сама страница, а список всё равно перечитан: удаление могло пройти; negative: второй раз сам не шлёт"),
    ("in_the_page_s_language", "",
     """await (async () => { const said = {}; for (const code of ["ru", "ar"]) { await setLang(code); reset(); said[code] = (await deletion([TALK, OWN], [STALE], [])).did; } await setLang("en");
          return [said.ru[0][1].lines, said.ru.at(-1)[1].head, said.ar[0][1].lines[1]]; })()""",
     J([["Удалить 1 файл модели с диска? Это необратимо. (8.00\u00a0ГБ)", "Вместе с файлами удалятся сборки, которым они нужны: box:c1 и gpu:c2. Работающие сначала будут остановлены.",
         "Часть файлов указывает собственная конфигурация запуска контроллера — такие здесь удалить нельзя.", OWN],
        "Список изменился после того, как страница его прочла. Ничего не удалено.",
        "ستُحذف أيضًا التجميعات التي تحتاج إلى هذه الملفات: \u2068box:c1\u2069 و\u2068gpu:c2\u2069. تُوقَف العاملة منها أولًا."]),
     "слова — на языке страницы; в арабском предложении каждое имя сборки стоит отдельно"),
    ("over_the_shared_window", "",
     """await (async () => { const shown = [], went = []; const toast = { textContent: "", classList: { add() {}, remove() {} } }; globalThis.__fields = { toast };
          const button = { disabled: false, classList: { toggle: (name, on) => went.push([name, on, button.disabled]) } };
          globalThis.__stubReturns = { "dialogs.appConfirm": async (...words) => { shown.push(words); ended(shown); return true; } };
          const press = async (answer, ...lists) => { __fetchReply[GC] = answer; const { rows, list, refresh } = page(lists); await new DialogDeletion({ rows, list, refresh, button }).run(); return toast.textContent; };
          await press(STALE, [FREE], [OWN]); const said = [toast.textContent, await press(gone(), [FREE]), await press({ __status: 400, error: "not a gguf" }, [FREE])];
          await press(gone({ ok: false, kept: [{ path: FREE.path, error: "Permission denied" }] }), [FREE]);
          delete globalThis.__fields; return [shown.slice(0, 2), shown.length, shown.at(-1), said, went.slice(0, 2), button.disabled]; })()""",
     J([[[ONE, {"title": "", "confirmLabel": "Delete selected"}],
         ["", {"title": OWN_WORDS, "detail": OWN, "confirmLabel": "OK", "danger": False, "notice": True}]], 6,
        [f"4\u00a0GB freed\n\n{FREE}\nPermission denied", {"title": "Not everything was deleted", "detail": "", "confirmLabel": "OK", "danger": False, "notice": True}],
        ["", "4\u00a0GB freed", "not a gguf"],
        [["btn-busy", True, True], ["btn-busy", False, False]], False]),
     "/models и /system: вопрос — общее окно с «Удалить выбранные», сообщение — оно же без «Отмены» и не опасное; итог и сбой — тост страницы; "
     "кнопка выключена и помечена занятой, пока идёт запрос"),
]

if __name__ == "__main__":
    sys.exit(run("js model-deletion", "_js_model_deletion_probe.mjs", PREAMBLE, PINS, stubs="dialogs"))
