#!/usr/bin/env python3
"""Snapshot of static/js/staged-fetch.js — the one rule of "fetch new" (issue #266).

Two pages write the build on Hugging Face over the copy on this disk: /models
has had the button since the staged buttons, /hf got it beside the ⇪ mark. The
question and the post live here once, so the pages cannot drift apart.

Pinned by value. The report's row for a path: found across repositories, absent
is null, not an empty row. The report's KEY for a repository's file: by the
file's name and repository, since the disk path the report files rows under is
not the HF path /hf knows. The question: the file's name, the size of the build
that replaces it, and whether the current build survives — kept as the previous
one only when the watch setting says so, and the dialog dangerous exactly when
it does not. The buttons that wait for the caravan (`StagedPosts`, issue #787):
nothing is sent before the question is answered yes; from then to the end of the
work the button says the busy word, whatever draws the page, and a second press
does nothing; the other buttons stay free; a refusal or a network failure frees
the button and says the reason.

Run: python3 scripts/test_js_staged_fetch.py
"""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from _js_pins import run  # noqa: E402

PREAMBLE = r"""
import "./_js_globals.mjs";
import { pathToFileURL } from "node:url";
const S = await import(pathToFileURL(process.env.JS_ROOT + "/staged-fetch.js").href);
// The page's words and figures as stand-ins that say what they were asked: the rule passes them through, it does not own them.
const t = (key, vars) => key + (vars ? ":" + JSON.stringify(vars) : "");
const bytes = (b) => `${b}B`;
const FRESH = { watch: { keepPrev: true }, repos: { "a/b": { files: { "x/m-Q8_0.gguf": { state: "size", remoteSize: 1200, name: "m-Q8_0.gguf", repo: "a/b" } } }, "c/d": { files: { "y/other.gguf": { state: "same", remoteSize: 5, name: "other.gguf", repo: "c/d" } } } } };
const POST = "/api/models/staged/download";
const reset = () => {};
"""

PINS = [
    ("the_reports_row_for_a_path", "",
     r"""[S.freshRowOf(FRESH, "x/m-Q8_0.gguf"), S.freshRowOf(FRESH, "y/other.gguf"), S.freshRowOf(FRESH, "nowhere.gguf"), S.freshRowOf(null, "x/m-Q8_0.gguf"), S.freshRowOf({}, "x/m-Q8_0.gguf")]""",
     '[{"state":"size","remoteSize":1200,"name":"m-Q8_0.gguf","repo":"a/b"},{"state":"same","remoteSize":5,"name":"other.gguf","repo":"c/d"},null,null,null]',
     "строка отчёта сторожа по пути: ищется по всем репозиториям; нет пути, нет отчёта — null, а не пустая строка (не знаем — не «ноль»)"),

    ("the_reports_key_by_file_and_repository", "",
     r"""[S.reportKeyFor(FRESH, "a/b", "m-Q8_0.gguf"), S.reportKeyFor(FRESH, "c/d", "other.gguf"), S.reportKeyFor(FRESH, "a/b", "other.gguf"), S.reportKeyFor(FRESH, "a/b", "nope.gguf"), S.reportKeyFor(null, "a/b", "m-Q8_0.gguf")]""",
     '["x/m-Q8_0.gguf","y/other.gguf",null,null,null]',
     "ключ отчёта для файла репозитория: строка называется именем файла и репозиторием, ключ — путь на диске (он отличается от пути на HF); чужой репозиторий, незнаемое имя, нет отчёта — null, не выдуманный ключ"),

    ("the_reports_key_of_two_files_of_one_name", "",
     r"""(() => { const row = (remotePath) => ({ state: "size", name: "unet.gguf", repo: "a/b", ...(remotePath === undefined ? {} : { remotePath }) });
         const report = (files) => ({ repos: { "a/b": { files } } }), asks = (fresh) => ["full/unet.gguf", "small/unet.gguf"].map((path) => S.reportKeyFor(fresh, "a/b", "unet.gguf", path));
         return [asks(report({ "m/a/full/unet.gguf": row("full/unet.gguf"), "m/a/small/unet.gguf": row("small/unet.gguf") })),
                 asks(report({ "m/a/default/unet.gguf": row(""), "m/a/small/unet.gguf": row("small/unet.gguf") })), asks(report({ "m/a/default/unet.gguf": row(undefined) }))]; })()""",
     '[["m/a/full/unet.gguf","m/a/small/unet.gguf"],[null,"m/a/small/unet.gguf"],["m/a/default/unet.gguf","m/a/default/unet.gguf"]]',
     "два файла репозитория с одним именем (issue #772): ключ — той строки, что называет путь этого файла на HF; копия, про которую сторож не знает, какой это из двух, "
     "ничьим ключом не служит и чужой не заслоняет; репозитория, на который HF не ответил, пути в строке нет — ключ по имени: строка говорит, почему не проверено"),

    ("the_question_says_what_is_lost", "",
     r"""[S.fetchQuestion("x/m-Q8_0.gguf", S.freshRowOf(FRESH, "x/m-Q8_0.gguf"), true, t, bytes),
         S.fetchQuestion("x/m-Q8_0.gguf", S.freshRowOf(FRESH, "x/m-Q8_0.gguf"), false, t, bytes),
         S.fetchQuestion("x/m-Q8_0.gguf", null, false, t, bytes)]""",
     '[{"text":"mdlStagedGetConfirm:{\\"name\\":\\"m-Q8_0.gguf\\",\\"size\\":\\"1200B\\"}\\n\\nmdlStagedGetKept","opts":{"title":"mdlStagedGetTitle","confirmLabel":"mdlStagedGet","danger":false,"scene":"change"}},'
     '{"text":"mdlStagedGetConfirm:{\\"name\\":\\"m-Q8_0.gguf\\",\\"size\\":\\"1200B\\"}\\n\\nmdlStagedGetLost","opts":{"title":"mdlStagedGetTitle","confirmLabel":"mdlStagedGet","danger":true,"scene":"change"}},'
     '{"text":"mdlStagedGetConfirm:{\\"name\\":\\"m-Q8_0.gguf\\",\\"size\\":\\"0B\\"}\\n\\nmdlStagedGetLost","opts":{"title":"mdlStagedGetTitle","confirmLabel":"mdlStagedGet","danger":true,"scene":"change"}}]',
     "вопрос: имя файла (без папки), размер новой сборки словами страницы, и что теряется — прежняя сохранится только когда сторож её хранит; не хранит — диалог опасный; строки отчёта нет — размер 0, не выдуманный"),

    ("a_post_accepted_refused_or_lost", "",
     r"""await (async () => {
         const asked = [], toasts = [], answers = [{ ok: true, jobId: "j1" }, { ok: false, error: "busy" }, { error: "unread", key: "settingsUnread" }, new Error("offline")];
         const api = async (url, opts) => { asked.push([url, opts]); const said = answers.shift(); if (said instanceof Error) throw said; return said; };
         const posts = new S.StagedPosts({ api, toast: (m) => toasts.push(m), drawn: () => {} }), post = () => posts.post(POST, "x/m-Q8_0.gguf");
         return [await post(), asked.shift(), await post(), await post(), await post(), toasts]; })()""",
     '[{"ok":true,"jobId":"j1"},["/api/models/staged/download",{"method":"POST","body":{"file":"x/m-Q8_0.gguf"}}],null,null,null,["busy","unread","offline"]]',
     "посылка: POST с одним файлом; принято — ответ Каравана, в нём номер задания; отказ, непрочитанные настройки и обрыв связи — null и тост с причиной"),

    ("a_button_waits_whatever_draws_the_page", "",
     r"""await (async () => {
         const posts = new S.StagedPosts({ api: null, toast: null, drawn: () => drawn.push(["a", "b", "c"].map((name) => posts.word(name))) }), drawn = [], done = [];
         const held = () => { let go; const wait = new Promise((r) => { go = r; }); return [wait, go]; }, settle = () => new Promise((r) => setImmediate(r));
         const words = () => ["a", "b", "c"].map((name) => posts.word(name));
         const [question, answer] = held(), [work, end] = held(); const first = posts.run(["a", "b"], "busy", () => question, async () => { await work; done.push("ab"); });
         const asking = words(); await posts.run(["b"], "again", async () => { done.push("asked twice"); return true; }, async () => {}); answer(true); await settle(); const waiting = words();
         await posts.run(["a"], "again", async () => { done.push("asked twice"); return true; }, async () => {}); await posts.run(["c"], "alone", async () => true, async () => { done.push(words()); });
         end(); await first; const after = words(), seen = drawn.splice(0);
         await posts.run(["a"], "busy", async () => false, async () => { done.push("sent after a no"); }); const no = [words(), drawn.splice(0)];
         const lost = await posts.run(["a"], "busy", async () => true, async () => { throw new Error("broke"); }).then(() => "kept", (e) => e.message);
         return { asking, waiting, done, after, seen, no, lost: [lost, words()] }; })()""",
     '{"asking":["","",""],"waiting":["busy","busy",""],"done":[["busy","busy","alone"],"ab"],"after":["","",""],'
     '"seen":[["busy","busy",""],["busy","busy","alone"],["busy","busy",""],["","",""]],"no":[["","",""],[]],"lost":["broke",["","",""]]}',
     "кнопка ждёт Караван (Б17, #787): пока задаётся вопрос, она со своим словом, но второе нажатие ничего не спрашивает; после «да» и до конца работы любая перерисовка видит слово «занято» "
     "у всех имён нажатой строки, а у чужой строки — ничего, и та работает сама; «нет» — работа не начата, и список заново не рисуют: клавиатура остаётся на кнопке; работа сорвалась — кнопка снова свободна"),
]


if __name__ == "__main__":
    sys.exit(run("js staged-fetch", ".probe_js_staged_fetch.tmp.mjs", PREAMBLE, PINS))