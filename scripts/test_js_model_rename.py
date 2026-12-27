#!/usr/bin/env python3
"""Snapshot of static/js/model-rename.js — renaming a model's folder or file inside the place it lies in (issue #238).

The real module in node, its neighbours stubbed (the dialogs: a pin hands the window its answer). Pinned by value:

- the rule of a file's ending (`keepsEnding`) against the program's own table, contract/store_rename.json, which
  `rust/crates/rules/tests/contract.rs` runs `rules::StorePath` against: the two copies cannot part; where a path lies is
  the same rule and the server applies it to the machines' copies (`/api/model-stores/copies`), so the page has no copy of it;
  contract/store_rename.json, which rust/crates/rules/tests/contract.rs runs `rules::StorePath` against: the two copies cannot part;
- which rows offer a rename: inside a model's folder, not a hub's cache, not one part of a split model;
- what each place holds at and under a path, out of the page's two listings: the places, how much, who names it — and "not known" when
  a library's row does not say, never "nobody";
- which machines report a copy, out of the narrow read of them (issue #240: not out of the board's picture, whose read sets the
  scouts reporting faster), and what a machine did with its copies after the rename, by the code the server gives each outcome;
- a refusal in words by its code, a code the page does not know in the server's own words;
- the window: what was, the folder it stays in, a file's ending, the assemblies and the copies that follow — each "not known" said so;
  it chooses the last name in the box; it sends the rename only from its button, and a refusal stays in it, in words, with the server's
  sentence in the hover; a "no" sends nothing;
- what a rename says on a row afterwards: on its way (with Stop), renamed (amber when a machine kept the old path), not renamed and why,
  a note hidden stays hidden; what followed, machine by machine, by the machines' names.

Run: python3 scripts/test_js_model_rename.py
"""
import json
import os
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(Path(__file__).resolve().parent))
from _contract import Contract  # noqa: E402
from _node import find_node, node_search_paths, probe_args  # noqa: E402
from _js_pins import emit  # noqa: E402

# The same neighbours the models page stubs: the real i18n.js and utils.js pull the rest of the app in behind them.
STUBS = ("dialogs,dialog-llamas,polling,topology-dnd,topology-render,charts,cables,cloud,history,favorites,"
         "config-locator,onboarding,onboarding-tours,usage-stats,system-page,memory,command-preview,"
         "llama-edit,remote-cells,topology-nodes,topology-modals,routers,topology-activity,topology-proxies,model-meta,form")


def _english():
    """Every one-string line of en.js; a line holding anything else is skipped."""
    out = {}
    for key, raw in re.findall(r'^  (\w+): (".*"),$', (ROOT / "static/js/i18n/en.js").read_text(encoding="utf-8"), re.M):
        try:
            out[key] = json.loads(raw)
        except ValueError:
            continue
    return out


EN = _english()
PLURAL = re.compile(r"\{(\w+), plural,((?:\s*(?:zero|one|two|few|many|other)\s*\{[^{}]*\})+)\s*\}")


def en(key, **kw):
    """The English words of `key`, its counts written as the page's one rule writes them in English (one, other)."""
    def count(found):
        n = int(kw[found.group(1)])
        forms = dict(re.findall(r"(zero|one|two|few|many|other)\s*\{([^{}]*)\}", found.group(2)))
        return (forms["one"] if n == 1 else forms["other"]).replace("#", f"{n:,}")
    text = PLURAL.sub(count, EN[key])
    for k, v in kw.items():
        text = text.replace("{" + k + "}", str(v))
    return text


TABLE = Contract.table("store_rename")


def rename_btn(path, store, scope, label=None):
    return (f'<button class="mdl-rename" type="button" data-rename="{path}" data-rename-store="{store}" data-rename-scope="{scope}"'
            f' data-t="models-rename-open" data-t-id="{path}" title="{EN["mdlRenameOpen"]}"'
            f' aria-label="{label or en("mdlRenameOpenFor", path=path)}">⟦edit⟧</button>')


def dismiss(job, key):
    hide = EN["moveStayedHide"]
    return (f'<button class="mdl-mini" type="button" data-move-seen="{job}" data-move-seen-path="{key}" data-t="models-rename-dismiss"'
            f' data-t-id="{key}" title="{hide}" aria-label="{hide}">⟦close⟧</button>')


def way(key, job, frm, to, shown, phase, stalled=False):
    stop = EN["moveStop"]
    return (f'<span class="mdl-rename-way{" stalled" if stalled else ""}" data-t="models-rename-progress" data-t-id="{key}"'
            f' title="{frm} → {to}">⟦edit⟧ → {shown} · {phase}</span>'
            f'<button class="mdl-mini mdl-move-stop" type="button" data-move-stop="{job}" data-t="models-rename-stop" data-t-id="{key}"'
            f' title="{stop}" aria-label="{stop}">⟦close⟧</button>')


PREAMBLE = r"""
import "./_js_globals.mjs";
import { IconSnapshot } from "./_icon_snapshot.mjs";
IconSnapshot.useNames();
import { pathToFileURL } from "node:url";
const m = await import(pathToFileURL(process.env.JS_ROOT + "/model-rename.js").href);
const GB = 2 ** 30;
// A request of the page, as `send` gets it, and the answer a pin gives it.
const sender = (answers = {}) => { const calls = []; const send = async (path, opts = {}) => { calls.push({ path, method: opts.method || "GET", body: opts.body ?? null });
  const said = answers[path]; if (said instanceof Error) throw said; return typeof said === "function" ? said(opts) : said; }; return { calls, send }; };
// The window: what it was opened with, and the words a pin "types" — each asked of its check as a press of its button would ask.
const windowOf = (typed = [], answer = true) => { const seen = { opened: null, checks: [] }; const prompt = async (message, opts) => {
  seen.opened = { message, ...opts, check: typeof opts.check }; if (!answer) return null;
  for (const words of typed) { const said = await opts.check(words); seen.checks.push(said); if (said.ok) return words; } return null; }; return { seen, prompt }; };
const LOCAL = () => [
  { path: "M/a/Q4/x-00001-of-00002.gguf", sizeBytes: 3 * GB, referencedBy: ["box:c3f9a02b1"], readBy: [] },
  { path: "M/a/Q4/x-00002-of-00002.gguf", sizeBytes: 4 * GB, referencedBy: ["box:c3f9a02b1"], readBy: [] },
  { path: "M/a/Q8/y.gguf", sizeBytes: 8 * GB, referencedBy: ["gpu:c0aa11bb2", "box:c22002"], readBy: ["gpu:c0aa11bb2"] },
  { path: "N/b/z.gguf", sizeBytes: GB, referencedBy: [], readBy: [] }];
const LIBS = () => [
  { id: "lib-a", name: "NAS", files: [{ path: "M/a/Q5/w.gguf", size: 5 * GB, referencedBy: [] }, { path: "N/b/z.gguf", size: GB, referencedBy: [] },
    { path: "K/a/ckpt", kind: "safetensors", size: 2 * GB, referencedBy: ["box:c22003"] }] },
  { id: "lib-b", name: "Old", files: [{ path: "O/a/o.gguf", size: GB }] }];
const JOB = (over = {}, row = {}) => ({ id: "mv-r1", status: "running", reason: "", target: { id: "lib-a", name: "NAS" }, createdAt: 3,
  files: [{ path: "M/a/Q4", to: "M/a/Q4_K_M", item: "pending", phase: "", done: 0, size: 7 * GB, note: "", detail: "", removeIn: 0, ...row }], ...over });
// How a page says a mark (`ModelOwners.by`): the answer it has names one of the two assemblies.
const NAME = (await import(pathToFileURL(process.env.JS_ROOT + "/model-owners.js").href)).ModelOwners.by({ assemblies: { "box:c3f9a02b1": "day (Studio)" } });
const out = {};
"""

PINS = [
    ("the_ending_rule_is_the_programs_table", '',
     "(() => " + json.dumps([[row["from"], row["to"]] for row in TABLE["ending"]]) + ".map(([a, b]) => m.RenameRule.keepsEnding(a, b)))()",
     json.dumps([row["keeps"] for row in TABLE["ending"]]),
     "окончание файла — правило программы (rules::StorePath::keeps_ending) по её же таблице contract/store_rename.json: новое имя с тем же окончанием проходит, "
     "потерянное, другой регистр, чужое окончание, дописанное после .gguf — нет; страница и сервер не разойдутся, не покраснев"),
    ("the_ending_of_a_name", '',
     r"""(() => ["M/a/Q4/x.gguf", "M/a/x.tar.basalt", "M/a.b/x", "M/a/Q4", ""].map((p) => m.RenameRule.ending(p)))()""",
     '[".gguf",".basalt","","",""]',
     "окончание — от последней точки последнего имени; у имени без точки его нет, точка в имени папки — не окончание"),
    ("which_rows_offer_a_rename", '',
     r"""(() => [["M/a/Q4", { folder: true }], ["M/a/Q4/x.gguf", {}], ["M/x.gguf", {}], ["M", { folder: true }], ["x.gguf", {}],
       ["M/a/Q4/x-00002-of-00003.gguf", {}], ["whisper/models--openai--w", { folder: true, kind: "hf-cache" }],
       ["faster-whisper-large-v3/Systran/default", { folder: true, kind: "whisper", runner: "whisper" }],
       ["tiny-ko/moonshine-ai/quantized", { folder: true, kind: "moonshine", runner: "moonshine" }],
       ["Qwen4-35B-A3B-Strata/strata-engine/compact", { folder: true, kind: "strata", runner: "strata" }],
       ["nllb-200-3.3B/facebook/default", { folder: true, kind: "table" }],
       ["faster-whisper-large-v3/Systran/default", { folder: true, kind: "whisper" }], ["Zeta/x/default", { folder: true, kind: "zeta" }],
       ["K/a/ckpt", { folder: true, kind: "safetensors" }], ["../M/a/x.gguf", {}], ["/home/u/M/a/x.gguf", {}]].map(([p, o]) => m.RenameRule.offers(p, o)))()""",
     '[true,true,true,false,false,false,false,false,false,false,false,false,false,true,false,false]',
     "что предлагает переименование: папка и файл внутри папки модели — да; сама папка модели (за её имя держатся заметки) и файл прямо в библиотеке — нет; "
     "одна часть разделённой модели — нет (её папка переименует части вместе); кэш хаба (вид hf-cache, #436) — нет; папка таблицы моделей пакета (#437) — нет: "
     "строка называет свой runner (whisper, язык Moonshine, сборка Qwen4) или, после #438, вид table; строка библиотеки runner не называет, и её вид — id раннера: тоже нет, даже раннера, которого страница не знает (#441); папка-чекпойнт — да; путь, что выходит наружу или с диска машины, — нет"),
    ("a_new_path_as_a_row_shows_it", '',
     r"""(() => [m.RenameRule.shown("M/a/Q4", "M/a/Q4_K_M"), m.RenameRule.shown("M/x.gguf", "M/a/Q4/x.gguf"), m.RenameRule.shown("M/a/Q4/x.gguf", "M/b/Q4/x.gguf")])()""",
     '["Q4_K_M","a/Q4/x.gguf","b/Q4/x.gguf"]',
     "строка называет новый путь коротко: новое имя, когда сменилось только имя, — иначе путь внутри папки модели"),
    ("what_each_place_holds_under_a_path", '',
     r"""(() => { const p = m.RenamePlaces.of(LOCAL(), LIBS());
       return [p.stores("M/a/Q4"), p.stores("M/a/Q4/x-00002-of-00002.gguf"), p.stores("N/b"), p.stores("N/b/z.gguf"), p.stores("M"), p.stores("K/a/ckpt"), p.stores("nope"),
               p.facts("M/a/Q4"), p.facts("M/a"), p.facts("K/a/ckpt"), p.facts("nope")]; })()""",
     json.dumps([["local"], ["local"], ["lib-a", "local"], ["lib-a", "local"], ["lib-a", "local"], ["lib-a"], [],
                 {"count": 2, "bytes": 7 * 2 ** 30, "named": ["box:c3f9a02b1"], "read": False, "kept": False},
                 {"count": 4, "bytes": 20 * 2 ** 30, "named": ["box:c22002", "box:c3f9a02b1", "gpu:c0aa11bb2"], "read": True, "kept": False},
                 {"count": 1, "bytes": 2 * 2 ** 30, "named": ["box:c22003"], "read": False, "kept": False}, None]),
     "что лежит под путём — по обоим спискам: места (путь в двух местах назван обоими), сколько и сколько весит, кто называет (части одной модели — "
     "одна сборка, папка — все сборки внутри), читает ли работающая сборка (так говорит только список этого диска); пусто — null, а не нули"),
    # Issue #441: the server keeps the name of a folder a package's table of models names, and of a hub's cache, and of every folder that
    # holds one (`table-path`, `hub-cache`): a rename of the branch above a Moonshine language's folder would move the folder its runner
    # finds it by. The index says so of each path, from the kind of each folder row of either listing — a library's row names no runner.
    ("a_path_that_holds_a_kept_folder_is_kept", '',
     r"""(() => { const p = m.RenamePlaces.of(
         [{ path: "tiny-ko/moonshine-ai/quantized", kind: "moonshine", runner: "moonshine", sizeBytes: GB, referencedBy: [], readBy: [] }],
         [{ id: "lib-a", files: [{ path: "W/x/default", kind: "whisper", size: GB, referencedBy: [] }, { path: "H/models--a--b", kind: "hf-cache", size: GB, referencedBy: [] },
           { path: "K/a/ckpt", kind: "safetensors", size: GB, referencedBy: [] }, { path: "K/a/Q4/k.gguf", size: GB, referencedBy: [] }] }]);
       return ["tiny-ko/moonshine-ai/quantized", "tiny-ko/moonshine-ai", "W/x/default", "W/x", "H/models--a--b", "K/a/ckpt", "K/a", "K/a/Q4/k.gguf", "nope"]
         .map((path) => p.facts(path)?.kept ?? null); })()""",
     '[true,true,true,true,true,false,false,false,null]',
     "что сервер держит под путём (#441): папка таблицы моделей пакета и ветка над ней — держит, по виду строки любого из двух списков (строка "
     "библиотеки runner не называет); кэш хаба — держит; папка-чекпойнт, ветка над ней и файл — нет; пути нет — null"),
    ("a_library_row_that_does_not_say_who_names_it_is_not_known", '',
     r"""(() => { const p = m.RenamePlaces.of([], LIBS()); const q = m.RenamePlaces.of([{ path: "A/a/x.gguf" }], []);
       return [p.facts("O/a").named, p.facts("O").named, p.facts("N/b").named, q.facts("A/a").bytes, q.facts("A/a").named]; })()""",
     '[null,null,[],null,null]',
     "negative: строка библиотеки без referencedBy (сервер, который этого не говорит) — «не известно» (null), а не «никто»; пустой список — «никто», это факт; "
     "строка без размера — вес не известен, а не 0"),
    ("which_machines_report_a_copy", '',
     r"""(() => { const rows = [
         { id: "box", name: "Box", online: true, waiting: false, held: 2 },
         { id: "gpu", name: "gpu", online: false, waiting: false, held: 1 },
         { id: "old", name: "Old", online: true, waiting: false, held: null },
         { id: "cut", name: "cut", online: true, waiting: false, held: null },
         { id: "none", name: "None", online: true, waiting: false, held: 0 }];
       return [m.RenameCopies.of(rows), m.RenameCopies.of(undefined), m.RenameCopies.of([])]; })()""",
     json.dumps([{"holders": [{"name": "Box", "online": True, "n": 2}, {"name": "gpu", "online": False, "n": 1}],
                  "unsure": [{"name": "Old"}, {"name": "cut"}]}, None, {"holders": [], "unsure": []}]),
     "копии машин — по строкам узкого чтения: держит копию (сколько, на связи ли; имени нет — по id), не говорит, что держит (`held: null` — старый "
     "скаут, список обрезан), — «не известно»; ноль — машина сказала, что копий у неё нет, и она не в счёт ни тем ни другим; строк нет — null"),
    ("the_copies_are_read_narrow_and_not_off_the_boards_picture", '',
     r"""await (async () => { const a = sender({ "/api/model-stores/copies?path=M%2Fa%2FQ4":
         { ok: true, path: "M/a/Q4", hosts: [{ id: "box", name: "Box", online: true, waiting: false, held: 1 }] } });
       const b = sender({ "/api/model-stores/copies?path=M%2Fa%2FQ4": new Error("502") });
       return [await m.RenameCopies.read("M/a/Q4", a.send), a.calls.map((c) => c.path), await m.RenameCopies.read("M/a/Q4", b.send)]; })()""",
     json.dumps([{"holders": [{"name": "Box", "online": True, "n": 1}], "unsure": []}, ["/api/model-stores/copies?path=M%2Fa%2FQ4"], None]),
     "копии читаются одним узким запросом, где путь закодирован (issue #240); отрицание: картинка доски (`/api/topology`) не спрашивается — её чтение "
     "говорит, что доску смотрят, и скауты начинают отвечать чаще на полчаса; ответа нет — null, и окно скажет «не известно»"),
    ("a_refusal_in_words_by_its_code", '',
     r"""(() => { const vars = { model: "M", ending: ".gguf", place: "NAS" };
       const codes = ["other-model", "hub-cache", "split-part", "other-store", "name-taken", "busy", "in-use", "other-ending", "bad-path", "into-itself",
                      "same-store", "link", "unknown-file", "no-source", "table-path"];
       return [codes.map((code) => m.RenameWords.of({ ok: false, code, error: "x" }, vars)),
               m.RenameWords.of({ ok: false, code: "source-not-mounted", error: "the store it lies in is not-mounted" }, vars),
               m.RenameWords.of({ ok: false, code: "source-glacier", error: "the store it lies in is glacier" }, vars),
               m.RenameWords.of({ ok: false, code: "no-random", error: "the system gives no random bytes" }, vars),
               m.RenameWords.of({ ok: false }, vars), m.RenameWords.of(null, vars),
               ...["own-words", "by-link", "whole-folder", "in-use"].map((code) => m.RenameWords.of({ ok: false, code, error: "x", cells: ["box:c3f9a02b1", "gpu:c0aa11bb2"] }, vars)),
               ...["own-words", "in-use"].map((code) => m.RenameWords.of({ ok: false, code, error: "x", cells: ["box:c3f9a02b1", "gpu:c0aa11bb2"] }, vars, NAME))]; })()""",
     json.dumps([[en("mdlRenameNoOtherModel", model="M"), EN["mdlRenameNoHubCache"], EN["mdlRenameNoSplitPart"], EN["mdlRenameNoOtherStore"],
                  EN["mdlRenameNoNameTaken"], EN["mdlRenameNoBusy"], en("mdlRenameNoInUse", names=""), en("mdlRenameNoEnding", ending=".gguf"),
                  EN["mdlRenameNoBadPath"], EN["mdlRenameNoIntoItself"], EN["mdlRenameNoSame"], EN["mdlRenameNoLink"], EN["mdlRenameNoUnknown"],
                  en("mdlRenameNoSource", place="NAS"), EN["mdlRenameNoTablePath"]],
                 en("mdlRenameNoSourceState", place="NAS", state=EN["storeStateNotMounted"]),
                 en("mdlRenameNoSourceState", place="NAS", state=EN["storeStateUnknown"]),
                 "the system gives no random bytes", "?", "?",
                 *(en(key, names="box:c3f9a02b1, gpu:c0aa11bb2") for key in ("mdlRenameNoOwnWords", "mdlRenameNoByLink", "mdlRenameNoWholeFolder", "mdlRenameNoInUse")),
                 *(en(key, names="day (Studio), gpu:c0aa11bb2") for key in ("mdlRenameNoOwnWords", "mdlRenameNoInUse"))], ensure_ascii=False),
     "отказ сервера — словами по коду, а не кодом: папка модели, кэш хаба, часть модели, другое место, путь занят, занят переносом или загрузкой (один код busy), "
     "читает сборка, окончание, плохой путь, внутрь себя, уже здесь, ссылка, ничего нет, место не читается, папка таблицы моделей пакета (table-path, #437); "
     "место не годится сейчас — со словом его состояния "
     "(незнакомое состояние — «не отвечает», не «в порядке»); незнакомый код — словами сервера как есть, не выброшен; ни кода, ни слов — «?»; "
     "путь стоит в тексте сборки (own-words, #758), сборка находит его по ссылке (by-link, #768) или берёт всю его папку (whole-folder, #768), "
     "работающая сборка его читает (in-use, #787) — отказ называет эти сборки, как их называет список"),
    ("the_question_says_what_was_and_what_follows", '',
     r"""(() => { const copies = { holders: [{ name: "Box", online: true, n: 2 }, { name: "Gpu", online: false, n: 1 }], unsure: [{ name: "Old" }] };
       const folder = m.RenameQuestion.text({ place: "NAS", folder: true, facts: { count: 2, bytes: 7 * GB, named: ["box:c3f9a02b1", "gpu:c0aa11bb2"], read: false }, model: "M", ending: "", copies });
       const file = m.RenameQuestion.text({ place: "NAS", folder: false, facts: { count: 1, bytes: 5 * GB, named: [], read: false }, model: "M", ending: ".gguf", copies: { holders: [], unsure: [] } });
       const blind = m.RenameQuestion.text({ place: "NAS", folder: false, facts: { count: 1, bytes: null, named: null, read: false }, model: "M", ending: ".gguf", copies: null });
       const facts = (...named) => ({ count: 1, bytes: 5 * GB, named, read: false }), said = (...named) => m.RenameQuestion.text({ place: "NAS", folder: true, facts: facts(...named), model: "M", ending: "",
         copies: { holders: [], unsure: [] }, name: NAME }).split("\n").slice(3, -1);
       return [folder, file, blind, said("box:c3f9a02b1", "legacy"), said("legacy")]; })()""",
     json.dumps(["\n".join([en("mdlRenameFolder", place="NAS", n=2, size="7.00 GB"), en("mdlRenameStays", model="M"), "",
                            en("mdlRenameCells", names="box:c3f9a02b1, gpu:c0aa11bb2"), en("mdlRenameCopies", names="Box (2)"),
                            en("mdlRenameCopiesAway", names="Gpu"), en("mdlRenameCopiesUnsure", names="Old")]),
                 "\n".join([en("mdlRenameFile", place="NAS", size="5.00 GB"), en("mdlRenameStays", model="M"), en("mdlRenameKeepsEnding", ending=".gguf"), "",
                            EN["mdlRenameCellsNone"], EN["mdlRenameCopiesNone"]]),
                 "\n".join([en("mdlRenameFile", place="NAS", size="?"), en("mdlRenameStays", model="M"), en("mdlRenameKeepsEnding", ending=".gguf"), "",
                            EN["mdlRenameCellsUnknown"], EN["mdlRenameCopiesUnknown"]]),
                 [en("mdlRenameCells", names="day (Studio)"), EN["mdlRenameOwnConfig"]], [EN["mdlRenameCellsNone"], EN["mdlRenameOwnConfig"]]], ensure_ascii=False),
     "окно говорит, что было (место, папка или файл, сколько и сколько весит), в какой папке модели остаётся путь, что файл сохраняет окончание, и что "
     "последует: сборки по именам, копии машин на связи (сколько, если больше одной), машины не на связи — их копии останутся по старому пути, "
     "машины, о копиях которых не известно; никого — так и сказано; не известно — «не известно», а не «нет», и вес — «?», а не 0; "
     "сборка названа именем и машиной, `legacy` — собственная конфигурация контроллера, не сборка, и о ней своя фраза (issue #772)"),
    ("a_name_in_an_arabic_sentence_is_a_run_of_its_own", '',
     r"""await (async () => { const { setLang } = await import(pathToFileURL(process.env.JS_ROOT + "/i18n.js").href); const said = [];
       for (const code of ["ar", "ru"]) { await setLang(code); said.push(m.RenameQuestion.text({ place: "NAS", folder: true, facts: { count: 1, bytes: 5 * GB, named: ["box:c3f9a02b1"], read: false }, model: "M", ending: "",
         copies: { holders: [], unsure: [] }, name: NAME }).split("\n")[3].match(/\u2068?day \(Studio\)\u2069?/)[0]); }
       await setLang("en"); return said; })()""",
     json.dumps(["\u2068day (Studio)\u2069", "day (Studio)"], ensure_ascii=False),
     "имя сборки и машина внутри арабской фразы стоят отдельной строкой слева направо (#772); в языке, который и так идёт слева направо, лишних знаков нет"),
    ("the_box_chooses_the_last_name", '',
     r"""(() => [m.RenameQuestion.selection("M/a/Q4/x.gguf", false), m.RenameQuestion.selection("M/a/Q4", true), m.RenameQuestion.selection("M/a/Q4.v2", true)])()""",
     '[[7,8],[4,6],[4,9]]',
     "в поле выбрано последнее имя — у файла без окончания: переименование — это обычно новое имя, и набранное поверх оставляет папки и окончание"),
    ("the_button_on_a_row", '',
     r"""(() => [m.RenameQuestion.buttonHtml("M/a/Q4", "lib-a", true), m.RenameQuestion.buttonHtml('M/a/"q"&<x>.gguf', "local", false)])()""",
     json.dumps([rename_btn("M/a/Q4", "lib-a", "folder"),
                 rename_btn("M/a/&quot;q&quot;&amp;&lt;x&gt;.gguf", "local", "file",
                            label=en("mdlRenameOpenFor", path='M/a/&quot;q&quot;&amp;&lt;x&gt;.gguf'))], ensure_ascii=False),
     "✎ несёт путь, место и папка это или файл; подсказка — «Переименовать…», для чтеца экрана — с путём (пятьдесят одинаковых кнопок не различить); путь экранирован"),
    ("the_window_asks_and_sends_the_rename_from_its_button", '',
     r"""await (async () => { const w = windowOf(["M/a/Q4_K_M"]); const s = sender({ "/api/model-stores/move": { ok: true, job: { id: "mv-r1" } } });
       const job = await m.RenameQuestion.ask({ path: "M/a/Q4", store: "lib-a", folder: true, place: "NAS", facts: { count: 2, bytes: 7 * GB, named: [], read: false } },
                                              { send: s.send, prompt: w.prompt, copies: async () => ({ holders: [], unsure: [] }) });
       const o = w.seen.opened;
       return [job, s.calls, [o.message, o.title, o.detail, o.value, o.select, o.confirmLabel, o.needed, o.checking, o.scene, o.check], o.text.split("\n")[0], w.seen.checks]; })()""",
     json.dumps([{"id": "mv-r1"}, [{"path": "/api/model-stores/move", "method": "POST", "body": {"files": ["M/a/Q4"], "from": "lib-a", "to": "lib-a", "as": "M/a/Q4_K_M"}}],
                 [EN["mdlRenameTitle"], EN["mdlRenameTitle"], "M/a/Q4", "M/a/Q4", [4, 6], EN["mdlRenameGo"], EN["mdlRenameNeeded"], EN["mdlRenameChecking"], "move", "function"],
                 en("mdlRenameFolder", place="NAS", n=2, size="7.00 GB"), [{"ok": True}]], ensure_ascii=False),
     "окно подтверждения: заголовок, старый путь над полем, поле с ним же и выбранным последним именем, кнопка «Переименовать», пустое поле не уходит, "
     "пока спрашиваем — так и сказано, вьючная лама переноса; кнопка окна шлёт переименование: тот же путь, одно место с обеих сторон, новый путь в `as`; "
     "задание, которое взял сервер, возвращается странице"),
    ("a_refusal_stays_in_the_window_in_words", '',
     r"""await (async () => { const w = windowOf(["M/a/Q4", "M/a/Q4/x", "M/a/Q8", "M/a/Q5"]);
       const refusals = { "M/a/Q4/x": { ok: false, code: "into-itself", error: "M/a/Q4 cannot go inside itself: M/a/Q4/x" },
                          "M/a/Q8": { ok: false, code: "name-taken", error: "M/a/Q8 is taken: M/a/Q8/y.gguf is there" } };
       const s = sender({ "/api/model-stores/move": (opts) => refusals[opts.body.as] || { ok: true, job: { id: "mv-r2" } } });
       const job = await m.RenameQuestion.ask({ path: "M/a/Q4", store: "lib-a", folder: true, place: "NAS", facts: null }, { send: s.send, prompt: w.prompt, copies: async () => null });
       return [job, w.seen.checks, s.calls.map((c) => c.body.as)]; })()""",
     json.dumps([{"id": "mv-r2"},
                 [{"ok": False, "words": EN["mdlRenameNoSame"]},
                  {"ok": False, "words": EN["mdlRenameNoIntoItself"]}, {"ok": False, "words": EN["mdlRenameNoNameTaken"]}, {"ok": True}],
                 ["M/a/Q4/x", "M/a/Q8", "M/a/Q5"]], ensure_ascii=False),
     "отказ остаётся в окне словами: тот же путь — сказано сразу, без запроса; сервер отказал — словами по коду, а его собственной английской фразы окно не "
     "получает (#787: она стояла в подсказке строки и называла сборку «машина:номер»); "
     "следующий путь уходит снова, и принятый закрывает окно"),
    ("a_file_keeps_its_ending_before_any_request", '',
     r"""await (async () => { const w = windowOf(["M/a/Q4/x", "M/a/Q4/x.GGUF", "M/a/Q4/y.gguf"]); const s = sender({ "/api/model-stores/move": { ok: true, job: { id: "mv-r3" } } });
       const job = await m.RenameQuestion.ask({ path: "M/a/Q4/x.gguf", store: "local", folder: false, place: "This disk", facts: null }, { send: s.send, prompt: w.prompt, copies: async () => null });
       return [job, w.seen.checks.map((c) => c.words || "ok"), s.calls.map((c) => c.body), w.seen.opened.select]; })()""",
     json.dumps([{"id": "mv-r3"}, [en("mdlRenameNoEnding", ending=".gguf"), en("mdlRenameNoEnding", ending=".gguf"), "ok"],
                 [{"files": ["M/a/Q4/x.gguf"], "from": "local", "to": "local", "as": "M/a/Q4/y.gguf"}], [7, 8]], ensure_ascii=False),
     "файл, который теряет окончание (или меняет регистр), не уходит на сервер вовсе: окно говорит правило словами; с тем же окончанием — уходит"),
    ("a_no_sends_nothing", '',
     r"""await (async () => { const w = windowOf([], false); const s = sender({}); const job = await m.RenameQuestion.ask({ path: "M/a/Q4", store: "lib-a", folder: true, place: "NAS", facts: null },
       { send: s.send, prompt: w.prompt, copies: async () => null }); return [job, s.calls.length]; })()""",
     '[null,0]',
     "negative: «нет» в окне — ни одного запроса переименования, странице нечего ждать"),
    ("a_rename_on_its_way_says_where_it_goes", '',
     r"""(() => { const r = new m.RenameJobs(); r.index([JOB(), JOB({ id: "mv-r0", status: "done" }, { path: "M/a/Q4_K_M", to: "M/a/X", item: "done" })]);
       const seen = new Set(); const q = new m.RenameJobs(); q.index([JOB({ status: "queued" })]); const w = new m.RenameJobs(); w.index([JOB({ status: "waiting", reason: "OSError: EIO" })]);
       return [!!r.pending("M/a/Q4"), !!r.pending("M/a/Q4_K_M"), r.pending("M/a/X"), r.html("M/a/Q4", seen), q.html("M/a/Q4", seen), w.html("M/a/Q4_K_M", seen), r.shape(seen)]; })()""",
     json.dumps([True, True, None,
                 way("M/a/Q4", "mv-r1", "M/a/Q4", "M/a/Q4_K_M", "Q4_K_M", EN["mdlRenamePhaseRunning"]),
                 way("M/a/Q4", "mv-r1", "M/a/Q4", "M/a/Q4_K_M", "Q4_K_M", EN["movePhaseQueued"]),
                 way("M/a/Q4_K_M", "mv-r1", "M/a/Q4", "M/a/Q4_K_M", "Q4_K_M", en("moveRowWaiting", why="OSError: EIO"), stalled=True),
                 ["~M/a/Q4:running", "~M/a/Q4_K_M:running", "note:M/a/X"]], ensure_ascii=False),
     "переименование в пути — на строке старого пути и нового (список библиотеки мог уже показать новый): куда, в очереди или идёт, место держит — красным "
     "с причиной, «Остановить» рядом; о пути говорит самое новое задание: старое, законченное, его не перебивает"),
    ("a_finished_rename_leaves_a_note", '',
     r"""(() => { const done = JOB({ status: "done", followed: { cells: ["box:c22002"], copies: [{ hostId: "box", ok: true, renamed: 2 }] } }, { item: "done", done: 7 * GB });
       const kept = JOB({ id: "mv-r4", status: "done", followed: { cells: [], copies: [{ hostId: "box", ok: true, renamed: 0 }, { hostId: "gpu", ok: false, why: "the scout did not answer" },
         { hostId: "old", ok: false, why: "the scout 2.40.0 does not rename its copies" }] } }, { item: "done" });
       const skipped = JOB({ id: "mv-r5", status: "done" }, { item: "skipped", note: "in-use", detail: "box:c3f9a02b1" });
       const failed = JOB({ id: "mv-r6", status: "failed", reason: "the move ended early" });
       const stopped = JOB({ id: "mv-r7", status: "cancelled" }, { item: "cancelled" });
       const odd = JOB({ id: "mv-r8", status: "done" }, { item: "skipped", note: "brand-new" });
       const seen = new Set(); const at = (job, key) => { const r = new m.RenameJobs(); r.index([job]); return r.html(key, seen); };
       return [at(done, "M/a/Q4_K_M"), at(done, "M/a/Q4"), at(kept, "M/a/Q4_K_M"), at(skipped, "M/a/Q4"), at(skipped, "M/a/Q4_K_M"), at(failed, "M/a/Q4"), at(stopped, "M/a/Q4"),
               at(odd, "M/a/Q4").includes("not renamed: brand-new"), m.RenameJobs.kept(kept), m.RenameJobs.kept(JOB()), ...["own-words", "by-link", "whole-folder"].map((note) => m.RenameJobs.why({ note }))]; })()""",
     json.dumps([f'<button class="mdl-renamed" type="button" data-rename-done="mv-r1" data-rename-key="M/a/Q4_K_M" data-t="models-rename-done" data-t-id="M/a/Q4_K_M"'
                 f' title="{EN["mdlRenameDoneTip"]}">⟦done⟧ {EN["mdlRenameDoneWord"]}</button>' + dismiss("mv-r1", "M/a/Q4_K_M"),
                 "",
                 f'<button class="mdl-renamed kept" type="button" data-rename-done="mv-r4" data-rename-key="M/a/Q4_K_M" data-t="models-rename-done" data-t-id="M/a/Q4_K_M"'
                 f' title="{EN["mdlRenameDoneTip"]}">⟦warn⟧ {en("mdlRenameDoneKept", n=2)}</button>' + dismiss("mv-r4", "M/a/Q4_K_M"),
                 f'<span class="mdl-stayed" data-t="models-rename-stayed" data-t-id="M/a/Q4" title="box:c3f9a02b1">⟦warn⟧ {en("mdlRenameNotDone", why=EN["mdlRenameNoteInUse"])}</span>'
                 + dismiss("mv-r5", "M/a/Q4"),
                 "",
                 f'<span class="mdl-stayed" data-t="models-rename-stayed" data-t-id="M/a/Q4">⟦warn⟧ {en("mdlRenameNotDone", why="the move ended early")}</span>' + dismiss("mv-r6", "M/a/Q4"),
                 "", True, 2, 0, EN["mdlRenameNoteOwnWords"], EN["mdlRenameNoteByLink"], EN["mdlRenameNoteWholeFolder"]], ensure_ascii=False),
     "законченное переименование оставляет пометку: на новом пути — «переименовано» (кнопка: что последовало), жёлтым — «старый путь остался на N машинах»; "
     "на старом пути — ничего; не переименовано — на старом пути с причиной словами (подробность в подсказке), упавшее задание — своей причиной; "
     "остановленное руками молчит; незнакомая причина — как есть; сборка назвала путь в тексте после плана (own-words, #758), находит его по ссылке или берёт всю папку (#768) — словами"),
    ("a_hidden_note_stays_hidden_and_ended_renames_are_counted", '',
     r"""(() => { const done = JOB({ status: "done" }, { item: "done" }); const r = new m.RenameJobs(); r.index([done, JOB({ id: "mv-r9" }, { path: "P/a/Q", to: "P/a/R" })]);
       const seen = new Set(["mv-r1|M/a/Q4_K_M"]); return [r.html("M/a/Q4_K_M", seen), r.note("M/a/Q4_K_M", seen), r.shape(seen), [...r.ended()], r.shape(new Set())]; })()""",
     json.dumps(["", None, ["~P/a/Q:running", "~P/a/R:running"], ["mv-r1"], ["note:M/a/Q4_K_M", "~P/a/Q:running", "~P/a/R:running"]], ensure_ascii=False),
     "скрытая пометка не возвращается (тот же ключ «задание|путь», что у пометок переноса); законченные переименования считаются по id — "
     "одно новое значит, что список библиотеки надо прочитать заново"),
    ("what_followed_machine_by_machine", '',
     r"""(() => { const job = JOB({ status: "done", followed: { cells: ["box:c3f9a02b1", "gpu:c3f9a02b1"], copies: [{ hostId: "box", ok: true, renamed: 2 }, { hostId: "gpu", ok: true, renamed: 0 },
         { hostId: "nas", ok: false, renamed: 1, why: "work: Permission denied" }, { hostId: "old", ok: false, why: "the scout did not answer" }] } }, { item: "done" });
       const names = new Map([["box", "Box"], ["gpu", "Gpu"]]);
       return [m.RenameJobs.detailsText(job, names).split("\n"),
               m.RenameJobs.detailsText(JOB({ status: "done", followed: { cells: [], copies: [] } }, { item: "done" })).split("\n"),
               m.RenameJobs.detailsText(JOB({ status: "done" }, { item: "done" })).split("\n"), m.RenameJobs.detailsText(job, names, NAME).split("\n")[2]]; })()""",
     json.dumps([["M/a/Q4 → M/a/Q4_K_M", "", en("mdlRenameResultCells", names="box:c3f9a02b1, gpu:c3f9a02b1"), "", EN["mdlRenameResultCopiesHead"],
                  en("mdlRenameResultCopied", host="Box", n=2), en("mdlRenameResultNoCopy", host="Gpu"),
                  en("mdlRenameResultKept", host="nas", why="work: Permission denied"), en("mdlRenameResultKept", host="old", why="the scout did not answer")],
                 ["M/a/Q4 → M/a/Q4_K_M", "", EN["mdlRenameResultCellsNone"], "", EN["mdlRenameResultNoCaches"]],
                 ["M/a/Q4 → M/a/Q4_K_M", "", EN["mdlRenameResultUnknown"]], en("mdlRenameResultCells", names="day (Studio), gpu:c3f9a02b1")], ensure_ascii=False),
     "что последовало — по машинам: сборки, которые теперь называют новый путь, именами, какие дал ответ страницы (#772); у кого копии переименованы (сколько), у кого копии не было, "
     "у кого копии остались по старому пути — со словами сервера почему (не на связи, отказ полки, старый скаут); машины без кэша — так и сказано; "
     "сервер ничего не сказал — «не известно», а не «ничего»; машину зовут по имени из списка шапки, а без него — по id"),
    ("a_machine_says_what_it_did_with_its_copies_in_the_pages_own_words", '',
     r"""(() => { const line = (copy) => m.RenameWords.copyLine(copy, "Box");
       return [line({ hostId: "box", ok: false, code: "scout-old", version: "2.54.0", needs: "2.55.0",
                      why: "the scout 2.54.0 does not rename its copies (it takes 2.55.0): they keep the old path" }),
               line({ hostId: "box", ok: false, code: "not-reached", why: "box unreachable: connection refused" }),
               line({ hostId: "box", ok: false, code: "no-answer", why: "the scout's answer says nothing of its copies" }),
               line({ hostId: "box", ok: false, code: "shelf-refused", renamed: 1, shelves: ["work"],
                      why: "work: a running cell reads M/a/Q/x.gguf in the SSD cache: the copy keeps its path" }),
               line({ hostId: "box", ok: false, why: "something the program has not seen yet" }),
               line({ hostId: "box", ok: false, code: "a-code-added-tomorrow", why: "the server's own sentence" })]; })()""",
     json.dumps([en("mdlRenameCopyScoutOld", host="Box", version="2.54.0", needs="2.55.0"),
                 en("mdlRenameCopyNotReached", host="Box"), en("mdlRenameCopyNoAnswer", host="Box"),
                 en("mdlRenameCopyRefused", host="Box", shelves="work"),
                 en("mdlRenameResultKept", host="Box", why="something the program has not seen yet"),
                 en("mdlRenameResultKept", host="Box", why="the server's own sentence")], ensure_ascii=False),
     "копия, оставленная по старому пути, названа своими словами на шести языках по коду, который дал сервер (issue #240): старый скаут — с его "
     "версией и нужной, машина не ответила, скаут ничего не сказал, кэш отказался — с полками, которые отказали; слов сервера не видно "
     "(на русском боре не было бы английской фразы); и то же самое для кода, которого в таблице страницы ещё нет, и для записи переименования, "
     "деланного до кодов — там по-прежнему фраза сервера, потому что другой заменить нечем"),
    ("what_followed_uses_the_codes_of_the_copies", '',
     r"""(() => { const job = JOB({ status: "done", followed: { cells: [], copies: [
           { hostId: "box", ok: true, renamed: 2 },
           { hostId: "gpu", ok: false, code: "scout-old", version: "2.54.0", needs: "2.55.0", why: "the scout 2.54.0 does not rename its copies" },
           { hostId: "nas", ok: false, code: "shelf-refused", renamed: 1, shelves: ["work", "fast"], why: "work: Permission denied; fast: Read-only file system" }] } },
         { item: "done" });
       const lines = m.RenameJobs.detailsText(job, new Map([["gpu", "Gpu"], ["nas", "Nas"]])).split("\n");
       return [lines.slice(4), lines.some((l) => l.includes("Permission denied")), lines.some((l) => l.includes("does not rename its copies"))]; })()""",
     json.dumps([[EN["mdlRenameResultCopiesHead"], en("mdlRenameResultCopied", host="box", n=2),
                  en("mdlRenameCopyScoutOld", host="Gpu", version="2.54.0", needs="2.55.0"),
                  en("mdlRenameCopyRefused", host="Nas", shelves="work, fast")], False, False], ensure_ascii=False),
     "окно «что последовало» говорит копии машины своими словами по её коду, а не фразой сервера (отрицание: ни «Permission denied», ни английскую "
     "фразу про скаута в окне не видно); машина без кэша и та, что переименовала копии, сказаны как раньше"),
    ("the_details_window_names_the_machines_and_offers_to_hide", '',
     r"""await (async () => { const job = JOB({ status: "done", followed: { cells: [], copies: [{ hostId: "box", ok: true, renamed: 1 }] } }, { item: "done" });
       const asked = []; const confirm = async (text, opts) => { asked.push([text, opts]); return true; };
       const s = sender({ "/api/machines": { machines: [{ id: "box", name: "Box", online: true }] } }); const hide = await new m.RenameJobs().details(job, { send: s.send, confirm });
       const t = sender({ "/api/machines": new Error("502") }); await new m.RenameJobs().details(job, { send: t.send, confirm });
       return [hide, asked[0][0].split("\n").pop(), asked[0][1], asked[1][0].split("\n").pop()]; })()""",
     json.dumps([True, en("mdlRenameResultCopied", host="Box", n=1),
                 {"title": EN["mdlRenameDoneTitle"], "confirmLabel": EN["moveStayedHide"], "cancelLabel": EN["close"], "danger": False, "scene": "move"},
                 en("mdlRenameResultCopied", host="box", n=1)], ensure_ascii=False),
     "окно «что последовало» берёт имена машин из списка шапки (/api/machines); список не пришёл — машины по id; кнопка окна скрывает пометку, «Закрыть» — нет"),
]


_fail = []


def check(cond, msg):
    print(("  ok  " if cond else " FAIL ") + msg)
    if not cond:
        _fail.append(msg)


def main():
    if len(PINS) < 20:
        print(f"js model-rename FAILED: всего {len(PINS)} пинов — снимок урезан")
        return 1
    node = find_node()
    if node is None:
        print("js model-rename: SKIPPED — node не найден: " + ", ".join(node_search_paths()))
        return 0
    ids = [p[0] for p in PINS]
    dup = {i for i in ids if ids.count(i) > 1}
    if dup:
        print(f"js model-rename FAILED: повторяющиеся id пинов: {sorted(dup)}")
        return 1
    body = [f"try {{ {setup}\n  out[{json.dumps(pid)}] = {expr}; }} catch (e) {{ out[{json.dumps(pid)}] = {{ __threw: String(e && e.stack || e) }}; }}"
            for pid, setup, expr, _exp, _msg in PINS]
    probe = PREAMBLE + "\n".join(body) + emit("out")
    harness = ROOT / "scripts" / "_js_harness.mjs"
    path = ROOT / "scripts" / ".probe_js_model_rename.tmp.mjs"
    path.write_text(probe)
    try:
        env = {**os.environ, "JS_ROOT": str(ROOT / "static" / "js"), "JS_STUBS": STUBS,
               "LANG": "en_US.UTF-8", "LC_ALL": "en_US.UTF-8", "TZ": "UTC"}
        run = subprocess.run(probe_args(node, harness, path), capture_output=True, text=True, env=env, cwd=ROOT, timeout=120)
    finally:
        path.unlink(missing_ok=True)
    if run.returncode != 0:
        print(run.stdout)
        print(run.stderr)
        print(f"js model-rename FAILED: node вышел с кодом {run.returncode}")
        return 1
    got = json.loads(run.stdout.strip().splitlines()[-1])
    print("переименование на /models:")
    for pid, _setup, _expr, expected, msg in PINS:
        want, have = json.loads(expected), got.get(pid, {"__missing": True})
        check(have == want, msg if have == want else
              f"{msg}\n        ожидалось {json.dumps(want, ensure_ascii=False)[:600]}\n        получено  {json.dumps(have, ensure_ascii=False)[:600]}")
    print()
    if _fail:
        print(f"FAILED ({len(_fail)}):")
        for f in _fail:
            print("  - " + f.splitlines()[0])
        return 1
    print(f"js model-rename OK: настоящий модуль в node, {len(PINS)} пинов переименования значениями")
    return 0


if __name__ == "__main__":
    sys.exit(main())
