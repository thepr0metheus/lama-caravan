#!/usr/bin/env python3
"""Snapshot of static/js/hf-comments.js — the owner's comment on a model, written on /hf, by value.

The comment is the one /models shows (rust/crates/admin/src/models/notes.rs, ModelFields `comment`): one for the model, whatever
its quants, kept by the folder a download of the repository lands in. What is pinned, on the real module with the real words:

The key: the box of a repository writes under the model its download lands in — the same folder LibraryPath.model reads off the
path of every file the download makes (a GGUF, a checkpoint's file in a subfolder), so /models shows it after the download; two
authors of one model share it; no repository, no box. Reading: no box before the comments are read, nor after a reading that
failed (it says why) — an empty box over a comment not read would save over it; a later reading that fails keeps what was read.
The box: its markup at both places, the comment a model in the library has, the limit the controller said, words escaped.
Typing keeps the words through a redraw; letting go sends them, unless untouched or what is kept already; the answer is what the
box shows; empty takes the comment away; a refusal or a lost answer keeps the words and says why, and typing again clears it;
one save of a model at a time, the newest words last; "saved" goes after a while, and an old timer does not take a newer word
away. Enter lets go (not with Shift, not inside an input method); Escape puts back what is kept. The page draws again on the
next turn, not inside the event. The words in the page's language, the models page's own where it names the same thing.

Run: python3 scripts/test_js_hf_comments.py
"""
import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from _js_pins import run  # noqa: E402

PREAMBLE = r"""
import "./_js_globals.mjs";
import { IconSnapshot } from "./_icon_snapshot.mjs";
IconSnapshot.useNames();
import { pathToFileURL } from "node:url";
const H = await import(pathToFileURL(process.env.JS_ROOT + "/hf-comments.js").href);
const D = await import(pathToFileURL(process.env.JS_ROOT + "/hf-downloads.js").href);
const L = await import(pathToFileURL(process.env.JS_ROOT + "/library-path.js").href);
const Q = "unsloth/Qwen3.8-Flash-Next-GGUF", G = "bartowski/gemma-4-12B-it-GGUF";
const NOTES = (comments = {}) => ({ ok: true, notes: { "gemma-4-12B-it-GGUF": "a description" }, params: {}, comments, ratings: {},
  limits: { note: 1000, params: 4000, comment: 1000 }, limit: 1000, root: "(root)" });
let c, posts, replies, gates, timers, draws;
const settle = async () => { for (let i = 0; i < 20; i++) await new Promise((r) => setImmediate(r)); };
// A reply is a value, an Error to throw, or a list served in turn; a gate holds the next answer until it is opened.
const reply = async () => { if (gates.length) await gates.shift(); const r = replies.length > 1 ? replies.shift() : replies[0]; if (r instanceof Error) throw r; return r; };
const gate = () => { let open; gates.push(new Promise((r) => { open = r; })); return () => open(); };
const runTimers = async (ms = null) => { const due = timers.filter((t) => ms === null || t.ms === ms); for (const t of due) timers.splice(timers.indexOf(t), 1); for (const t of due) t.fn(); await settle(); };
// The box as the page has it: the textarea a comment's markup draws, found by the attribute the module reads.
const box = (model, value = "") => { const b = { dataset: { commentModel: model }, value, blurred: 0, blur() { this.blurred += 1; },
  closest(sel) { return sel === "[data-comment-model]" ? this : null; } }; return b; };
const ev = (target, extra = {}) => ({ target, prevented: false, preventDefault() { this.prevented = true; }, ...extra });
const type = (b, text) => { b.value = text; c.onInput(ev(b)); };
const textOf = (html) => { const m = html.match(/<textarea[^>]*>([^<]*)<\/textarea>/); return m ? m[1] : null; };
const stateOf = (html) => (html.match(/data-t-state="([^"]*)"/) || [])[1] ?? null;
const chipOf = (html) => (html.match(/<span class="hfp-comment-state" role="(?:status|alert)">([^<]*)<\/span>/) || [])[1] ?? null;
const reset = () => { localStorage.clear(); replies = [{ ok: true, note: "" }]; gates = []; draws = 0;
  // Each instance writes into the lists it was made with: a save one pin left on its way cannot land in the next pin's.
  const mine = { posts: [], timers: [] }; posts = mine.posts; timers = mine.timers;
  c = new H.HfComments({ postJson: async (url, body) => { mine.posts.push([url, JSON.parse(JSON.stringify(body))]); return reply(); },
    later: (fn, ms) => mine.timers.push({ fn, ms }), onChange: () => { draws += 1; } }); };
"""

BOX_KEPT = ('<div class="hfp-comment is-kept" data-t="hf-repo-comment" data-t-id="gemma-4-12B-it-GGUF" data-t-state="kept">'
            '<span class="hfp-comment-mark" title="My comment" aria-hidden="true">⟦comment⟧</span>'
            '<textarea class="hfp-comment-input" data-hf-keep data-comment-model="gemma-4-12B-it-GGUF" data-t="hf-repo-comment-input" '
            'data-t-id="gemma-4-12B-it-GGUF" rows="1" maxlength="1000" placeholder="What I noticed about this model myself." '
            'aria-label="My comment on gemma-4-12B-it-GGUF" title="One comment on gemma-4-12B-it-GGUF for all its quants — the one /models shows. '
            'Enter saves, Shift+Enter starts a new line, Esc puts back what is kept.">fast on a 5090 &lt;b&gt; &amp; &quot;ok&quot;</textarea></div>')

PINS = [
    ("the_key_is_the_folder_the_download_lands_in", "",
     r"""(() => { c.take(NOTES()); const keyOf = (repo) => (c.html(repo, "repo").match(/data-comment-model="([^"]*)"/) || [])[1] ?? null;
        const landed = (repo, file) => new L.LibraryPath(`${D.HfDownloads.destDir(repo, file)}/${file.name}`).model();
        const checkpoint = (repo) => new L.LibraryPath(`${D.HfDownloads.checkpointFileDir(D.HfDownloads.checkpointDir(repo, "BF16"), "sub/w.safetensors")}/w.safetensors`).model();
        return [keyOf(Q), landed(Q, { quant: "Q4_K_M", name: "q.gguf" }), landed(Q, { quant: "", name: "mmproj.gguf" }), checkpoint(Q),
                keyOf("solo-GGUF"), landed("solo-GGUF", { quant: "Q8_0", name: "s.gguf" }),
                keyOf("bartowski/Qwen3.8-Flash-Next-GGUF") === keyOf(Q), keyOf(Q) === "unsloth", keyOf(""), keyOf(null)]; })()""",
     json.dumps(["Qwen3.8-Flash-Next-GGUF", "Qwen3.8-Flash-Next-GGUF", "Qwen3.8-Flash-Next-GGUF", "Qwen3.8-Flash-Next-GGUF",
                 "solo-GGUF", "solo-GGUF", True, False, None, None]),
     "ключ: поле репозитория пишет под той моделью, в чью папку ляжет скачанное, — ту же, что LibraryPath.model читает с пути каждого файла "
     "(GGUF, спутник без кванта, файл чекпойнта в подпапке), поэтому /models покажет его после скачивания; два автора одной модели — один комментарий, "
     "как у оценки; negative: автор ключом не бывает; без репозитория — ни поля, ни ключа"),

    ("no_box_until_the_comments_are_read", "",
     r"""(() => { const before = c.html(G, "repo");
        c.take({ ok: false, error: "the controller restarts" }); const refused = c.html(G, "repo");
        reset(); c.take({}); const empty = c.html(G, "repo"); reset(); c.take(null); const none = c.html(G, "repo");
        reset(); c.lost(new TypeError("Failed to fetch")); const lost = c.html(G, "repo");
        reset(); c.take({ ok: true, ratings: {} }); const noComments = c.html(G, "repo");
        reset(); c.take(NOTES({ "gemma-4-12B-it-GGUF": "kept" })); c.take({ ok: false, error: "x" }); c.lost(new Error("y")); const later = c.html(G, "repo");
        const note = (h) => (h.match(/<span class="hfp-comment-note[^"]*">([^<]*)<\/span>/) || [])[1] ?? null;
        return [[stateOf(before), note(before), before.includes("<textarea")], [stateOf(refused), note(refused), refused.includes("<textarea")],
                note(empty), note(none), note(lost), stateOf(noComments), [stateOf(later), textOf(later), c.read]]; })()""",
     json.dumps([["reading", "Reading the comments…", False],
                 ["unknown", "Could not read the comments: the controller restarts. No box until they are read, so as not to write over one.", False],
                 "Could not read the comments: Error. No box until they are read, so as not to write over one.",
                 "Could not read the comments: Error. No box until they are read, so as not to write over one.",
                 "Could not read the comments: Failed to fetch. No box until they are read, so as not to write over one.",
                 "unknown", ["kept", "kept", "ok"]]),
     "чтение: пока комментарии не прочитаны — «читаю», поля нет; не прочитались (отказ, пустой ответ, нет ответа, ответ без comments) — сказано почему, "
     "и поля нет: пустое поле поверх непрочитанного комментария записало бы поверх него; negative: позднее неудачное чтение не отнимает прочитанное"),

    ("the_box_and_the_comment_of_a_model_in_the_library", "",
     r"""(() => { c.take(NOTES({ "gemma-4-12B-it-GGUF": 'fast on a 5090 <b> & "ok"', other: "theirs", odd: 7 }));
        const kept = c.html(G, "repo"); const job = c.html(G, "job", "j42"); const fresh = c.html(Q, "repo");
        const noLimit = (() => { c.take({ ok: true, comments: {}, limits: {} }); return c.html(Q, "repo"); })();
        return [kept, [job.includes('data-t="hf-download-comment" data-t-id="j42" data-t-state="kept"'), job.includes('data-t="hf-download-comment-input" data-t-id="j42"'),
                       job.includes('data-comment-model="gemma-4-12B-it-GGUF"'), job.includes("hf-repo-comment")],
                [stateOf(fresh), textOf(fresh), fresh.includes('placeholder="What I noticed about this model myself."')],
                c.kept("odd"), noLimit.includes("maxlength"), c.html(G, "nowhere")]; })()""",
     json.dumps([BOX_KEPT, [True, True, True, False], ["empty", "", True], "", False, ""]),
     "поле: в шапке — свои хуки, имя модели, предел контроллера, подсказка о клавишах, слова экранированы; у модели в библиотеке в поле её комментарий с /models; "
     "в строке загрузки — свои хуки и id задания; negative: у модели без комментария поле пустое с подсказкой, чужой комментарий в нём не стоит, "
     "не-текст комментарием не считается, предела не сказано — maxlength нет (а не выдуманный), у незнакомого места поля нет"),

    ("typing_keeps_the_words", "",
     r"""(() => { c.take(NOTES({ "Qwen3.8-Flash-Next-GGUF": "old" })); const b = box("Qwen3.8-Flash-Next-GGUF", "old");
        type(b, "old, and new"); const h = c.html(Q, "repo");
        const stray = { target: { closest: () => null, value: "x" } }; c.onInput(stray); c.onInput({ target: null });
        return [stateOf(h), textOf(h), c.kept("Qwen3.8-Flash-Next-GGUF"), posts.length, draws, timers.length]; })()""",
     json.dumps(["editing", "old, and new", "old", 0, 0, 0]),
     "набор: напечатанное держится в объекте, и перерисовка показывает его, а не сохранённое; negative: набор ничего не шлёт и страницу не перерисовывает, "
     "событие не из поля — ничего"),

    ("letting_go_sends_what_was_typed", "",
     r"""await (async () => { c.take(NOTES({ "Qwen3.8-Flash-Next-GGUF": "old" })); const m = "Qwen3.8-Flash-Next-GGUF";
        // A box opened before a later reading landed still shows the older words: let go untouched, it must not write them back.
        const untouched = box(m, "older words the box still shows"); c.onFocusout(ev(untouched)); const quiet = [posts.length, timers.length, c.kept(m)];
        const same = box(m, "old"); type(same, "old!"); type(same, "old"); c.onFocusout(ev(same)); const back = [posts.length, stateOf(c.html(Q, "repo"))];
        replies = [{ ok: true, model: m, field: "comment", note: "fast" }]; const b = box(m); type(b, "  fast  "); const open = gate();
        c.onFocusout(ev(b)); await settle(); const sending = [posts, stateOf(c.html(Q, "repo")), chipOf(c.html(Q, "repo"))];
        open(); await settle(); const saved = c.html(Q, "repo");
        await runTimers(0); const drawn = draws; await runTimers(H.HfComments.SAVED_MS); const after = c.html(Q, "repo");
        return [quiet, back, sending, [stateOf(saved), chipOf(saved), textOf(saved), c.kept(m)], drawn > 0, [stateOf(after), chipOf(after)]]; })()""",
     json.dumps([[0, 1, "old"], [0, "kept"],
                 [[["/api/model-notes", {"model": "Qwen3.8-Flash-Next-GGUF", "field": "comment", "note": "  fast  "}]], "saving", "Saving…"],
                 ["saved", "⟦done⟧ Saved", "fast", "fast"], True, ["kept", None]]),
     "отпустил поле: напечатанное уходит в дверь /models (model, field comment, note) — «сохраняю…», потом в поле то, что контроллер сохранил (он обрезает края), "
     "и «✓ сохранено», которое уходит через время; negative: нетронутое поле не шлёт ничего (оно может показывать комментарий старше прочитанного позже), "
     "вернул как было — тоже ничего"),

    ("empty_takes_it_away", "",
     r"""await (async () => { c.take(NOTES({ "Qwen3.8-Flash-Next-GGUF": "old" })); const m = "Qwen3.8-Flash-Next-GGUF";
        replies = [{ ok: true, model: m, field: "comment", note: "" }]; const b = box(m, "old"); type(b, ""); c.onFocusout(ev(b)); await settle();
        const gone = c.html(Q, "repo"); await runTimers(H.HfComments.SAVED_MS);
        return [posts[0][1].note, stateOf(gone), chipOf(gone), c.kept(m), c.comments.has(m), stateOf(c.html(Q, "repo"))]; })()""",
     json.dumps(["", "removed", "⟦done⟧ Removed", "", False, "empty"]),
     "пустое поле снимает комментарий: уходит пустой текст, «✓ удалено», потом поле пустое с подсказкой; negative: снятого комментария в карте нет"),

    ("a_failed_save_keeps_the_words", "",
     r"""await (async () => { c.take(NOTES({ "Qwen3.8-Flash-Next-GGUF": "old" })); const m = "Qwen3.8-Flash-Next-GGUF";
        replies = [{ error: "read-only account" }]; const b = box(m, "old"); type(b, "mine"); c.onFocusout(ev(b)); await settle(); const refused = c.html(Q, "repo");
        reset(); c.take(NOTES({ [m]: "old" })); replies = [new Error("The caravan did not answer")]; const b2 = box(m); type(b2, "mine"); c.onFocusout(ev(b2)); await settle(); const lost = c.html(Q, "repo");
        reset(); c.take(NOTES({ [m]: "old" })); replies = [{ ok: true }]; const b3 = box(m); type(b3, "mine"); c.onFocusout(ev(b3)); await settle(); const vague = c.html(Q, "repo"); const vagueKept = c.kept(m);
        await runTimers(H.HfComments.SAVED_MS); const stays = stateOf(c.html(Q, "repo"));
        type(b3, "mine!"); const retyped = stateOf(c.html(Q, "repo"));
        replies = [{ ok: true, note: "mine!" }]; c.onFocusout(ev(b3)); await settle();
        return [[stateOf(refused), chipOf(refused), textOf(refused), refused.includes('aria-invalid="true"')], chipOf(lost), [chipOf(vague), textOf(vague), vagueKept],
                stays, retyped, c.html(Q, "repo").includes("aria-invalid"), [posts.length, c.kept(m)]]; })()""",
     json.dumps([["failed", "⟦error⟧ Not saved: read-only account", "mine", True], "⟦error⟧ Not saved: The caravan did not answer", ["⟦error⟧ Not saved: Error", "mine", "old"],
                 "failed", "editing", False, [2, "mine!"]]),
     "отказ: в поле остаются напечатанные слова, рядом — «не сохранено» и причина контроллера (у читателя — read-only account), поле помечено неверным; "
     "ответа нет — его слова (utils.js `NoAnswer`, #787); ответ без сохранённого текста — не «сохранено»; negative: отказ не уходит сам по таймеру и не меняет сохранённое; "
     "новый набор снимает его, следующее «отпустил» шлёт снова"),

    ("one_save_of_a_model_at_a_time", "",
     r"""await (async () => { c.take(NOTES()); const m = "Qwen3.8-Flash-Next-GGUF"; const b = box(m);
        replies = [{ ok: true, note: "a" }, { ok: true, note: "abc" }]; const first = gate(); const second = gate();
        type(b, "a"); c.onFocusout(ev(b)); await settle(); type(b, "ab"); c.onFocusout(ev(b)); type(b, "abc"); c.onFocusout(ev(b)); await settle();
        const waiting = posts.map((p) => p[1].note);
        first(); await settle(); const between = [c.kept(m), textOf(c.html(Q, "repo"))];
        second(); await settle();
        return [waiting, between, posts.map((p) => p[1].note), c.kept(m), stateOf(c.html(Q, "repo"))]; })()""",
     json.dumps([["a"], ["a", "abc"], ["a", "abc"], "abc", "saved"]),
     "одна запись модели за раз: пока первая в пути, следующие ждут, и уходит только самая новая — контроллер хранит то, что напечатано последним; "
     "negative: ответ на первую не стирает из поля слова, напечатанные после неё"),

    ("saved_goes_after_a_while_but_not_a_newer_word", "",
     r"""await (async () => { c.take(NOTES()); const m = "Qwen3.8-Flash-Next-GGUF"; const b = box(m);
        replies = [{ ok: true, note: "one" }, { error: "disk full" }]; type(b, "one"); c.onFocusout(ev(b)); await settle();
        const firstTimer = timers.filter((t) => t.ms === H.HfComments.SAVED_MS).length;
        type(b, "two"); c.onFocusout(ev(b)); await settle(); await runTimers(H.HfComments.SAVED_MS);
        return [firstTimer, stateOf(c.html(Q, "repo")), chipOf(c.html(Q, "repo"))]; })()""",
     json.dumps([1, "failed", "⟦error⟧ Not saved: disk full"]),
     "«сохранено» уходит по таймеру; negative: таймер прошлого «сохранено» не снимает более новое слово — отказ следующей записи остаётся"),

    ("enter_lets_go_escape_puts_back", "",
     r"""(() => { c.take(NOTES({ "Qwen3.8-Flash-Next-GGUF": "kept" })); const m = "Qwen3.8-Flash-Next-GGUF"; const b = box(m, "kept");
        const enter = ev(b, { key: "Enter" }); c.onKeydown(enter);
        const shift = ev(b, { key: "Enter", shiftKey: true }); c.onKeydown(shift);
        const ime = ev(b, { key: "Enter", isComposing: true }); c.onKeydown(ime);
        const ime229 = ev(b, { key: "Enter", keyCode: 229 }); c.onKeydown(ime229);
        const letter = ev(b, { key: "a" }); c.onKeydown(letter);
        const stray = ev({ closest: () => null, blur() { throw new Error("not a box"); } }, { key: "Enter" }); c.onKeydown(stray);
        const afterEnter = b.blurred;
        type(b, "half-written"); c.outcome.set(m, { kind: "failed", error: "x" }); c.onKeydown(ev(b, { key: "Escape" }));
        return [[enter.prevented, afterEnter], [shift.prevented, ime.prevented, ime229.prevented, letter.prevented, stray.prevented],
                [b.value, b.blurred, c.drafts.has(m), c.outcome.has(m), stateOf(c.html(Q, "repo")), posts.length]]; })()""",
     json.dumps([[True, 1], [False, False, False, False, False], ["kept", 2, False, False, "kept", 0]]),
     "клавиши: Enter отпускает поле (а «отпустил» сохраняет); Escape возвращает сохранённое, снимает напечатанное и отказ и отпускает поле, ничего не шля; "
     "negative: Shift+Enter — новая строка, Enter внутри метода ввода (isComposing, 229) — его, буква — просто буква, клавиша не в поле — ничего"),

    ("the_page_draws_on_the_next_turn", "",
     r"""(() => { c.take(NOTES()); const b = box("m"); type(b, "x"); c.onFocusout(ev(b)); const inside = draws; const queued = timers.filter((t) => t.ms === 0).length;
        for (const t of timers.filter((t) => t.ms === 0)) t.fn(); return [inside, queued > 0, draws > 0]; })()""",
     json.dumps([0, True, True]),
     "страница перерисовывается на следующем ходу, когда фокус уже переехал: клик из одного поля в другое не съедается перерисовкой; "
     "negative: внутри самого события ничего не рисуется"),

    ("words_in_the_page_language", "",
     r"""await (async () => { localStorage.setItem("llamacppAdminLang", "ru"); c.take(NOTES({ "gemma-4-12B-it-GGUF": "есть" })); const kept = c.html(G, "repo");
        const m = "Qwen3.8-Flash-Next-GGUF"; replies = [{ error: "нельзя" }]; const b = box(m); type(b, "x"); c.onFocusout(ev(b)); await settle();
        const failed = chipOf(c.html(Q, "repo")); reset(); localStorage.setItem("llamacppAdminLang", "ru"); const reading = c.html(G, "repo");
        const attr = (h, name) => (((h.match(/<textarea[^>]*>/) || [""])[0]).match(new RegExp(` ${name}="([^"]*)"`)) || [])[1] ?? null;
        return [attr(kept, "placeholder"), attr(kept, "aria-label"), attr(kept, "title"), (kept.match(/class="hfp-comment-mark" title="([^"]*)"/) || [])[1], failed,
                (reading.match(/hfp-comment-note">([^<]*)</) || [])[1]]; })()""",
     json.dumps(["Что я сам заметил в этой модели.", "Мой комментарий к gemma-4-12B-it-GGUF",
                 "Один комментарий к gemma-4-12B-it-GGUF на все его кванты — тот же, что на /models. Enter сохраняет, Shift+Enter — новая строка, Esc возвращает сохранённое.",
                 "Мой комментарий", "⟦error⟧ Не сохранено: нельзя", "Читаю комментарии…"]),
     "язык страницы: подсказка в поле, его имя, подсказка о клавишах, «мой комментарий», отказ и «читаю» — по-русски; подсказка и имя поля — "
     "те же слова, что на /models (check_i18n_calls.py держит копии равными)"),
]


if __name__ == "__main__":
    sys.exit(run("js hf-comments", ".probe_js_hf_comments.tmp.mjs", PREAMBLE, PINS))
