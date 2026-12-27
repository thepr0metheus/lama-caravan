#!/usr/bin/env python3
"""Value snapshot: a text chat with a cell from its window's Talk tab (static/js/cell-chat.js, 1.3.624).

A chat cell (its runner answers text-chat, its job is a chat) is asked in text from its window: the page asks the controller
(POST /api/cell-talk {cellId}, mode text-chat) and the controller the cell. The talk is kept by cell id, outside the window, so
a repaint of the lane keeps it — the typed draft too.

Pinned by value with a fake call and the small page of scripts/_js_dom.mjs: who is offered a chat, what goes with a question (the last messages that were
said — a question whose answer failed goes with it), the words under an answer (only what was said), the section running,
busy and stopped, and that it names no port, a question sent (its body by the cell's id and with no machine or port, the
answer kept, a refusal's own words, a throw, an empty message, a second question while one is awaited), clearing, the section
drawn again at its newest message with the typing given back, and the keys: Enter sends, Shift+Enter and a word still composed
do not. The words come from static/js/i18n/en.js. A model of a switched-on on-demand group is scripts/test_js_page_chat.py (#746).

Run: python3 scripts/test_js_cell_chat.py
"""
import json
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "scripts"))

from _node import find_node, node_search_paths, probe_args  # noqa: E402
from _js_pins import emit  # noqa: E402

_fail = []


def check(cond, msg):
    print(("  ok  " if cond else " FAIL ") + msg)
    if not cond:
        _fail.append(msg)


def esc(text):
    """A word as the page writes it: escapeHtml of static/js/utils.js."""
    return (str(text).replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;")
            .replace('"', "&quot;").replace("'", "&#39;"))


PROBE = r"""
import "./_js_globals.mjs";
import { pathToFileURL } from "node:url";
import { Page, seen, seenIn } from "./_js_dom.mjs";
const root = process.env.JS_ROOT;
const { CellChat } = await import(pathToFileURL(root + "/cell-chat.js").href);
const en = (await import(pathToFileURL(root + "/i18n/en.js").href)).default;
const out = { en: Object.fromEntries(Object.entries(en).filter(([k]) => k.startsWith("cwChat"))) };
const asked = [];
const answers = [];
const call = async (url, opts) => { asked.push([url, JSON.parse(opts.body)]); const a = answers.shift(); if (a instanceof Error) throw a; return a; };
const fmt = (n) => n.toFixed(1);

out.attempt = [{tryTextChat:true},{},null].map(ownLine=>CellChat.trial({ownLine},[]));
out.attempt.push(CellChat.trial({ownLine:{tryTextChat:true}},["embed"]));
const trial = new CellChat({call}).html("trial", {running:true,trial:true,vision:true});
out.trial = [trial.includes(en.cwChatTrial),trial.includes("data-cell-chat-send"),trial.includes('type="file"')];
out.offered = [
  CellChat.offered({ modes: ["heard-chat", "text-chat"] }, ["llm"]),
  CellChat.offered({ modes: ["heard-chat", "text-chat"] }, ["embed"]),
  CellChat.offered({ modes: ["transcription"] }, ["asr"]),
  CellChat.offered(null, ["llm"]),
  CellChat.offered({ modes: ["text-chat"] }, []),
];

// What goes with a question.
let chat = new CellChat({ call });
chat.cells.set("c3f9a02b1", { turns: [
  { role: "user", text: "q1" }, { role: "assistant", text: "a1" },
  { role: "user", text: "q2" }, { role: "assistant", error: "HTTP 500" },
  { role: "user", text: "q3" }, { role: "assistant", text: "a3" },
  { role: "user", text: "q4" }, { role: "assistant", text: "a4" } ] });
out.history = [chat.history("c3f9a02b1", 8), chat.history("c3f9a02b1", 3), chat.history("c3f9a02b1", 1), chat.history("c0d1e2f3a", 8),
               chat.history("c3f9a02b1", 4), chat.history("c3f9a02b1", 2)];

// The words under an answer.
out.meta = [
  CellChat.meta({ tokens: { written: 67 }, speed: { written: 6.12, read: 30.6 }, ms: { total: 11234 } }, fmt),
  CellChat.meta({ tokens: { read: 12 }, ms: { total: 800 } }, fmt),
  CellChat.meta({ ms: null }, fmt),
];

// The section.
chat = new CellChat({ call });
// A builder of before may still hand a port and a page: the section draws neither. A cell listens on its machine's loopback since
// 2026-11-08, and no browser reaches its own page.
out.empty = chat.html("c3f9a02b1", { running: true, port: 22020, carried: 8, page: "http://10.0.0.5:22020/", format: fmt });
out.emptyLead = seenIn((out.empty.match(/<p class="cw-lead">.*?<\/p>/) || [""])[0]);
chat.cells.set("c3f9a02b1", { turns: [{ role: "user", text: "Hi <b>" }, { role: "assistant", text: "Hello & bye", tokens: { written: 3 }, ms: { total: 1500 } },
                                       { role: "user", text: "and?" }, { role: "assistant", error: "cell c3f9a02b1 is not running: start it first" },
                                       { role: "user", text: "again" }, { role: "assistant", text: "" }], draft: "half <typed>" });
out.full = chat.html("c3f9a02b1", { running: true, carried: 8, format: fmt });
out.stoppedTyped = chat.html("c3f9a02b1", { running: false, carried: 8, format: fmt });
chat.draft("c3f9a02b1", "");
out.stopped = chat.html("c3f9a02b1", { running: false, carried: 8, format: fmt });
chat.cells.set("c22021", { turns: [{ role: "user", text: "q" }], busy: true, draft: "" });
out.busy = chat.html("c22021", { running: true, carried: 1, format: fmt });
out.stoppedEmpty = new CellChat({ call }).html("c5e01d7aa", { running: false });

// A question sent.
/** The page with the section of `id` as its block drew it, in the room that scrolls. */
const page = (chat, id = "c3f9a02b1", drawn = { running: true, carried: 8 }) => Object.assign(new Page(`<div data-stage-list>${chat.html(id, drawn)}</div>`), { defaultView: { innerHeight: 900 } });
chat = new CellChat({ call });
// A section drawn by a page of before carried a link to the server's own page.
const p = page(chat);
p.hit("[data-cell-chat-view]").appendChild(p.createElement("a")).setAttribute("class", "cw-chat-page");
chat.draft("c3f9a02b1", "  What is 2+2?  ");
answers.push({ mode: "text-chat", status: 200, text: "4", ms: { first: 900, total: 1200 }, tokens: { read: 20, written: 1 }, speed: { read: 33.3, written: 9.1 } });
out.sent = await chat.send("c3f9a02b1", { carried: 8, doc: p, format: fmt });
out.sentBody = asked.splice(0);
out.sentPaint = [seen(p.hit('[data-cell-chat-view="c3f9a02b1"] .cw-chat-turns')), !!p.querySelector(".cw-chat-page"), p.hit("[data-stage-list]").scrollTop,
                 p.activeElement === p.hit(".cw-chat-draft"), p.hit(".cw-chat-draft").value];
chat.draft("c3f9a02b1", "and 3+3?");
answers.push({ mode: "text-chat", status: 503, error: "Loading model", ms: { first: 5, total: 6 } });
await chat.send("c3f9a02b1", { carried: 8, doc: page(chat) });
out.secondBody = asked.splice(0);
out.refused = chat.of("c3f9a02b1").turns.slice(-1)[0];
chat.draft("c3f9a02b1", "once more");
answers.push(new Error("cell c3f9a02b1 is not running: start it first"));
await chat.send("c3f9a02b1", { carried: 8, doc: page(chat) });
asked.splice(0);
out.thrown = chat.of("c3f9a02b1").turns.slice(-1)[0];
out.emptySend = (await chat.send("c3f9a02b1", { doc: page(chat) })).turns.length;
out.emptyAsked = asked.length;
let release;
const slow = new CellChat({ call: (url, opts) => { asked.push([url, JSON.parse(opts.body)]); return new Promise((r) => { release = r; }); } });
slow.draft("c3f9a02b1", "first");
const first = slow.send("c3f9a02b1", { doc: page(slow) });
out.during = [slow.of("c3f9a02b1").busy, slow.of("c3f9a02b1").turns.length, slow.of("c3f9a02b1").draft];
slow.draft("c3f9a02b1", "second");
out.second = (await slow.send("c3f9a02b1", { doc: page(slow) })).turns.length;
out.clearBusy = slow.clear("c3f9a02b1", page(slow)).turns.length;
out.slowAsked = asked.splice(0).length;
release({ text: "done" });
await first;
out.afterSlow = [slow.of("c3f9a02b1").busy, slow.of("c3f9a02b1").turns.map((t) => t.text), slow.of("c3f9a02b1").draft];
out.cleared = chat.clear("c3f9a02b1", page(chat)).turns.length;

// The keys and what is typed.
chat = new CellChat({ call });
const box = { dataset: { cellChatDraft: "c3f9a02b1" }, value: "typed", closest: (s) => (s === "[data-cell-chat-draft]" ? box : s === "[data-cell-chat-view]" ? { dataset: { cellChatCarried: "4" } } : null) };
let prevented = 0;
const key = (k, extra = {}) => ({ key: k, target: box, preventDefault: () => { prevented += 1; }, ...extra });
out.shift = chat.onKey(key("Enter", { shiftKey: true }), page(chat));
out.composing = chat.onKey(key("Enter", { isComposing: true }), page(chat));
out.otherKey = chat.onKey(key("a"), page(chat));
answers.push({ text: "ok" });
await chat.onKey(key("Enter"), page(chat));
out.enter = [prevented, asked.splice(0)];
const typing = { dataset: { cellChatDraft: "c3f9a02b1" }, value: "kept while the lane repaints", closest: (s) => (s === "[data-cell-chat-draft]" ? typing : null) };
chat.onInput({ target: typing });
out.typed = chat.of("c3f9a02b1").draft;
out.inputElse = chat.onInput({ target: { closest: () => null } });
const send = { dataset: { cellChatSend: "c3f9a02b1" }, closest: (s) => (s === "[data-cell-chat-send]" ? send : s === "[data-cell-chat-view]" ? { dataset: { cellChatCarried: "2" } } : null) };
answers.push({ text: "ok2" });
await chat.onClick({ target: send }, page(chat));
out.clickSend = asked.splice(0);
const clearBtn = { dataset: { cellChatClear: "c3f9a02b1" }, closest: (s) => (s === "[data-cell-chat-clear]" ? clearBtn : null) };
out.clickClear = chat.onClick({ target: clearBtn }, page(chat)).turns.length;
out.clickElse = chat.onClick({ target: { closest: () => null } }, page(chat));
// A talk is held with the model it was had with: the cell given another model starts with no talk. A cell made anew has an id of
// its own — the talk of the deleted cell it may replace is not its own, whatever port either ran on.
const held = new CellChat({ call });
held.cells.set("c22030", { turns: [{ role: "user", text: "17*23?" }, { role: "assistant", text: "391" }], draft: "", busy: false });
held.html("c22030", { running: true, model: "gemma/gemma-4-12B.gguf" });
const keptSame = held.of("c22030").turns.length;
held.html("c22030", { running: true });
const keptUnsaid = held.of("c22030").turns.length;
held.html("c22030", { running: true, model: "hermes/Hermes-4-70B.gguf" });
const afterOther = [held.of("c22030").turns.length, held.of("c22030").model];
held.cells.set("c9a8b7c6d", { turns: [{ role: "user", text: "q" }], draft: "", busy: true, model: "a.gguf" });
held.html("c9a8b7c6d", { running: true, model: "b.gguf" });
const fresh = held.html("c4b5c6d7e", { running: true, model: "gemma/gemma-4-12B.gguf" });
out.heldWith = { keptSame, keptUnsaid, afterOther, busyKept: held.of("c9a8b7c6d").turns.length,
                 newCell: [held.of("c4b5c6d7e").turns.length, fresh.includes("cw-chat-turns"), held.of("c22030").model],
                 section: !held.html("c22030", { running: true, model: "hermes/Hermes-4-70B.gguf" }).includes("cw-chat-turns") };

// ── Attachments (issue #42): paste → preview → send, and the honest refusals. A fake FileReader reads the fake files. ──
globalThis.FileReader = class {
  readAsDataURL(file) {
    if (file.__fail) { this.error = new Error("nope"); this.onerror && this.onerror(); return; }
    this.result = `data:${file.type || "application/octet-stream"};base64,${file.__b64}`;
    this.onload && this.onload();
  }
};
const img = { name: "shot.png", type: "image/png", size: 4, __b64: "UklGRg==" };
const txt = { name: "notes.txt", type: "text/plain", size: 5, __b64: "aGVsbG8=" };
const big = { name: "big.png", type: "image/png", size: 9_000_000, __b64: "QQ==" };
const bad = { name: "bad.bin", type: "", size: 3, __fail: true };

chat = new CellChat({ call });
await chat.attach("c3f9a02b1", [img, txt], page(chat));
out.attached = chat.of("c3f9a02b1").attachments;
out.attachHtml = chat.html("c3f9a02b1", { running: true, carried: 8, format: fmt });
let pastePrevented = 0;
const pasteBox = { dataset: { cellChatDraft: "c3f9a02b1" }, closest: (s) => (s === "[data-cell-chat-draft]" ? pasteBox : null) };
await chat.onPaste({ target: pasteBox, clipboardData: { files: [img] }, preventDefault: () => { pastePrevented += 1; } }, page(chat));
out.pasteFiles = [pastePrevented, chat.of("c3f9a02b1").attachments.length];
const textPaste = chat.onPaste({ target: pasteBox, clipboardData: { files: [] }, preventDefault: () => { pastePrevented += 1; } }, page(chat));
out.pasteText = [textPaste, pastePrevented];
out.pasteElse = chat.onPaste({ target: { closest: () => null }, clipboardData: { files: [img] } }, page(chat));
chat = new CellChat({ call });
await chat.attach("c3f9a02b1", [big], page(chat));
out.tooBig = [chat.of("c3f9a02b1").attachments.length, chat.of("c3f9a02b1").attachError];
chat = new CellChat({ call });
await chat.attach("c3f9a02b1", [bad], page(chat));
out.readFail = [chat.of("c3f9a02b1").attachments.length, chat.of("c3f9a02b1").attachError];
out.attachRefusedHtml = chat.html("c3f9a02b1", { running: true, carried: 8, format: fmt });
chat = new CellChat({ call });
await chat.attach("c3f9a02b1", [img, txt], page(chat));
out.removed = chat.removeAttach("c3f9a02b1", 0, page(chat)).attachments;
chat = new CellChat({ call });
await chat.attach("c3f9a02b1", [img], page(chat));
answers.push({ text: "a picture" });
out.attSent = await chat.send("c3f9a02b1", { carried: 8, doc: page(chat), format: fmt });
out.attBody = asked.splice(0);
out.attTurnHtml = chat.turnHtml("c3f9a02b1", { role: "user", text: "look", attachments: [{ name: "shot.png", type: "image/png", size: 4, data: "UklGRg==" }] }, fmt);
const slowAtt = new CellChat({ call: () => new Promise(() => {}) });
slowAtt.cells.set("c3f9a02b1", { busy: true, attachments: [], draft: "", turns: [] });
out.busyAttach = (await slowAtt.attach("c3f9a02b1", [img], page(slowAtt))).attachments.length;
out.maxFile = CellChat.MAX_FILE;
out.fileSize = [CellChat.fileSize(4), CellChat.fileSize(5_000), CellChat.fileSize(8_000_000)];
// ── Issue #179: what the model takes and gives, and the visible way to attach a picture. ──
chat = new CellChat({ call });
out.facts = {
  saidYes: chat.html("c7a1b", { running: true, vision: true }),
  saidNo: chat.html("c8b2c", { running: true, vision: false }),
  unsaid: chat.html("c9c3d", { running: true }),
  voice: chat.html("c0d4e", { running: true, vision: true, speaks: true }),
};
chat = new CellChat({ call });
chat.html("c1e5f", { running: true, vision: false });
await chat.attach("c1e5f", [img, txt], page(chat, "c1e5f", { running: true, vision: false }));
out.noVisionAttach = [chat.of("c1e5f").attachments.map((a) => a.name), chat.of("c1e5f").attachError];
const input = { files: [img], dataset: { cellChatFile: "c2f60" }, closest: (sel) => (sel === "[data-cell-chat-file]" ? input : null) };
chat = new CellChat({ call });
chat.html("c2f60", { running: true, vision: true });
await chat.onChange({ target: input }, page(chat, "c2f60", { running: true, vision: true }));
out.picked = chat.of("c2f60").attachments.map((a) => a.name);
out.pickedElse = chat.onChange({ target: { closest: () => null } }, page(chat));
chat = new CellChat({ call });
const again = page(chat, "c3a7b", { running: true, carried: 6, vision: false, speaks: true });
chat.draft("c3a7b", "typed since");
chat.page.paint(again, "c3a7b");
out.paintFacts = { lead: seen(again.hit(".cw-lead")), pick: !!again.querySelector(".cw-chat-attach-pick"), placeholder: again.hit(".cw-chat-draft").getAttribute("placeholder"),
                   memory: seen(again.hit(".cw-chat-memory")), typed: again.hit(".cw-chat-draft").value };

""" + emit("out")


def main():
    node = find_node()
    if node is None:
        print("js cell-chat: SKIPPED — node не найден ни в PATH, ни у менеджеров версий: " + ", ".join(node_search_paths()))
        return 0
    probe = ROOT / "scripts" / ".probe_cell_chat.tmp.mjs"
    probe.write_text(PROBE, encoding="utf-8")
    try:
        env = {"JS_ROOT": str(ROOT / "static" / "js"), "PATH": "/usr/bin:/bin",
               "JS_STUBS": "command-preview,favorites,llama-edit,form,remote-cells,cloud,topology-render,polling"}
        proc = subprocess.run(probe_args(node, ROOT / "scripts" / "_js_harness.mjs", probe), capture_output=True,
                              text=True, cwd=ROOT, env=env, timeout=60)
    finally:
        probe.unlink(missing_ok=True)
    if proc.returncode != 0:
        print("js cell-chat: FAILED — харнесс не отработал")
        print(proc.stderr.strip()[:1500])
        return 1
    got = json.loads(proc.stdout.strip().splitlines()[-1])
    en = got["en"]

    print("кому чат:")
    check(got["attempt"] == [True, False, False, False], "Проба чата только по разрешению контроллера и для подходящей задачи")
    check(got["trial"] == [True, True, False], "При пробе чата видны предупреждение и отправка текста. Загрузки картинок нет")
    check(got["offered"] == [True, False, False, False, False],
          "чат — у раннера, что отвечает текстом, и у ячейки-чата; negative: сервер эмбеддингов того же раннера, распознаватель, "
          "раннер без разговора и ячейка, чья работа не названа, — без чата")

    print("что уходит с вопросом:")
    h8, h3, h1, none, h4, h2 = got["history"]
    check(h8 == [{"role": "user", "text": "q1"}, {"role": "assistant", "text": "a1"}, {"role": "user", "text": "q3"},
                 {"role": "assistant", "text": "a3"}, {"role": "user", "text": "q4"}, {"role": "assistant", "text": "a4"}],
          "сказанное парами — вопрос и ответ; negative: вопрос с проваленным ответом не уходит (два вопроса подряд иные модели не берут)")
    check(h3 == [{"role": "user", "text": "q4"}, {"role": "assistant", "text": "a4"}] and h1 == [] and none == [],
          "раннер несёт три сообщения — уходят два последних, новое третье; одно — только новое; у ячейки без разговора — ничего")
    check(h4 == [{"role": "user", "text": "q4"}, {"role": "assistant", "text": "a4"}] and h2 == [],
          "defect-history (1.3.624, до выкладки): мест нечётно — уходят только целые пары; negative: ответ без своего вопроса не уходит")

    print("слова под ответом:")
    m_full, m_part, m_none = got["meta"]
    check(m_full == " · ".join([en["cwChatTokens"].replace("{n}", "67"), en["cwChatWriting"].replace("{tps}", "6.1"),
                                en["cwChatReading"].replace("{tps}", "30.6"), en["cwChatSeconds"].replace("{s}", "11.2")]),
          "токены, скорость генерации и чтения — как их пишет доска, — и сколько шло")
    check(m_part == en["cwChatSeconds"].replace("{s}", "0.8") and m_none == "",
          "negative: не сказанное не пишется — ни «0 токенов», ни пустые части")

    print("секция:")
    e = got["empty"]
    check('data-cell-chat-view="c3f9a02b1" data-cell-chat-carried="8" data-t="cell-chat" data-t-id="c3f9a02b1" data-t-state="idle"' in e
          and got["emptyLead"] == "Straight to the assembly, past the pools and their routes · in: text, pictures? · out: text"
          and e.count("<p ") == 1 and "cw-chat-turns" not in e and "cell-chat-clear" not in e,
          "пустой разговор — одна строка (#676: «прямо в сборку», что на вход и что на выход), поле и «Send»; negative: ни второй строки, ни пустой ленты, ни «Clear»")
    check("{" not in en["cwChatLead"] and "22020" not in got["emptyLead"] and not re.search(r":\s*\d", got["emptyLead"]),
          "negative: строка о чате не называет порт — даже если доска по-старому его дала: порт у ячейки только пока она работает")
    check('<textarea class="cw-chat-draft" rows="3" data-cell-chat-draft="c3f9a02b1" data-t="cell-chat-draft" data-t-id="c3f9a02b1"' in e
          and f'aria-label="{esc(en["cwChatDraftLabel"])}"' in e and esc(en["cwChatMemory"].replace("{n}", "8")) in e
          and f'data-cell-chat-send="c3f9a02b1" data-t="cell-chat-send" data-t-id="c3f9a02b1">{en["cwChatSend"]}</button>' in e,
          "поле с подписью, сколько сообщений видит модель, и «Send»")
    check("cw-chat-page" not in e and "10.0.0.5" not in e and "cwChatPage" not in en,
          "negative: своей страницы llama.cpp нет — ячейка слушает петлю своей машины, браузер до неё не дойдёт, даже если доска "
          "по-старому дала адрес; и слова для ссылки ушли")
    f = got["full"]
    check('<div class="cw-turn me" data-t="cell-chat-turn" data-t-id="c3f9a02b1" data-t-state="user">Hi &lt;b&gt;</div>' in f
          and '<div class="cw-turn-text">Hello &amp; bye</div><div class="cw-turn-meta">'
              + esc(en["cwChatTokens"].replace("{n}", "3") + " · " + en["cwChatSeconds"].replace("{s}", "1.5")) + "</div>" in f,
          "вопрос справа, ответ слева со словами под ним — всё экранировано")
    check('data-t-state="error" role="alert"><div class="cw-turn-text">cell c3f9a02b1 is not running: start it first</div>' in f
          and f'<div class="cw-turn-text"><em>{esc(en["cwChatNoWords"])}</em></div>' in f,
          "отказ — его словами и красным; ответ без слов — так и сказано, а не пустой пузырь")
    check(">\nhalf &lt;typed&gt;</textarea>" in f and 'data-cell-chat-clear="c3f9a02b1" data-t="cell-chat-clear"' in f and "page" not in f.split("cw-chat-foot")[1].split("cw-chat-gap")[0],
          "набранное, но не отправленное, — в поле после перерисовки; есть «Clear»; negative: страницы нет — нет и ссылки")
    st = got["stopped"]
    check('data-t-state="off"' in st and "The assembly is not running: the talk goes straight to the assembly.</p>" in st and "textarea" not in st and "cell-chat-send" not in st
          and "Hello &amp; bye" in st and "cell-chat-clear" in st,
          "ячейка стоит — разговор виден, поле и «Send» убраны, сказано, почему; «Clear» есть; negative: кнопку «на полосе» не называют — полосы нет с #104 (#676)")
    typed = got["stoppedTyped"]
    check('data-t-state="off"' in typed and esc(en["cwChatOff"]) in typed and ">\nhalf &lt;typed&gt;</textarea>" in typed
          and f'data-cell-chat-send="c3f9a02b1" data-t="cell-chat-send" data-t-id="c3f9a02b1" disabled>{en["cwChatSend"]}</button>' in typed,
          "ячейка стоит, а в поле набран текст — он остаётся у человека (issue #746), закрыт только «Send»")
    b = got["busy"]
    check('data-t-state="busy"' in b and esc(en["cwChatWaiting"]) in b and b.count(" disabled") == 3 and "cell-chat-clear" in b
          and esc(en["cwChatMemory"].replace("{n}", "1")) in b,
          "ответ ждут — «модель отвечает…», поле и «Send» закрыты; «Clear» тоже закрыт")
    check("cw-chat-turns" not in got["stoppedEmpty"] and "cell-chat-clear" not in got["stoppedEmpty"],
          "negative: стоит и разговора не было — ни ленты, ни «Clear»")

    print("вопрос:")
    check(got["sentBody"] == [["/api/cell-talk", {"cellId": "c3f9a02b1", "mode": "text-chat", "text": "What is 2+2?", "history": []}]],
          "вопрос уходит контроллеру: имя ячейки (cellId), режим text-chat, текст без пробелов по краям, история")
    check(all("hostId" not in body and "port" not in body for _, body in got["sentBody"] + got["secondBody"] + got["enter"][1] + got["clickSend"]),
          "negative: ни в одном вопросе нет ни машины, ни порта — контроллер знает порт, который взял запуск ячейки")
    s = got["sent"]
    check(s["busy"] is False and s["draft"] == "" and s["turns"] == [{"role": "user", "text": "What is 2+2?"},
          {"role": "assistant", "text": "4", "ms": {"first": 900, "total": 1200}, "tokens": {"read": 20, "written": 1}, "speed": {"read": 33.3, "written": 9.1}}],
          "ответ держится с его числами; поле очищено")
    check(got["sentPaint"] == ["What is 2+2? 4 " + " · ".join([en["cwChatTokens"].replace("{n}", "1"), en["cwChatWriting"].replace("{tps}", "9.1"),
                               en["cwChatReading"].replace("{tps}", "33.3"), en["cwChatSeconds"].replace("{s}", "1.2")]).replace("\u00a0", " "), False, 640, True, ""],
          "вопрос и ответ видны на месте, лента у новейшего, курсор снова в пустом поле; negative: ссылка на свою страницу, если была в старой "
          "разметке, не переносится — страницы у ячейки на петле нет")
    check(got["secondBody"][0][1]["history"] == [{"role": "user", "text": "What is 2+2?"}, {"role": "assistant", "text": "4"}],
          "следующий вопрос несёт предыдущий разговор")
    check(got["refused"] == {"role": "assistant", "error": "Loading model", "ms": {"first": 5, "total": 6}},
          "отказ ячейки — её собственные слова и время")
    check(got["thrown"] == {"role": "assistant", "error": "cell c3f9a02b1 is not running: start it first"},
          "отказ контроллера (исключение) — его текст")
    check(got["emptySend"] == 6 and got["emptyAsked"] == 0, "negative: пустое сообщение не уходит")
    check(got["during"] == [True, 1, ""] and got["second"] == 1 and got["clearBusy"] == 1 and got["slowAsked"] == 1
          and got["afterSlow"] == [False, ["first", "done"], "second"],
          "negative: пока ждут ответ, второй вопрос не уходит, а очистка не стирает разговор; набранное остаётся в поле")
    check(got["cleared"] == 0, "«Clear» — разговор забыт")

    print("клавиши и набранное:")
    check(got["shift"] is None and got["composing"] is None and got["otherKey"] is None,
          "negative: Shift+Enter — новая строка, слово, которое ещё собирает метод ввода, — не отправка; другая клавиша — ничего")
    check(got["enter"] == [1, [["/api/cell-talk", {"cellId": "c3f9a02b1", "mode": "text-chat", "text": "typed", "history": []}]]],
          "Enter — отправляет то, что в поле, и не вставляет перевод строки")
    check(got["typed"] == "kept while the lane repaints" and got["inputElse"] is None, "набранное запоминается на каждый ввод — перерисовка его вернёт")
    check(got["clickSend"][0][1]["text"] == "kept while the lane repaints" and got["clickSend"][0][1]["history"] == []
          and got["clickClear"] == 0 and got["clickElse"] is None,
          "«Send» — отправляет набранное; ячейка несёт два сообщения — целая пара в одно место не влезает, история пуста; "
          "«Clear» очищает; клик мимо — ничего")
    h = got["heldWith"]
    check(h["afterOther"] == [0, "hermes/Hermes-4-70B.gguf"] and h["section"],
          "defect-history (2026-10-26): ячейке дали другую модель — разговор начинается заново: окно Hermes показывало вопросы "
          "и ответы gemma с её скоростями как свои")
    check(h["newCell"] == [0, False, "hermes/Hermes-4-70B.gguf"],
          "новая ячейка — со своим именем (cellId) и своим, пустым разговором; negative: разговор прежней ячейки к ней не переходит")
    check(h["keptSame"] == 2 and h["keptUnsaid"] == 2 and h["busyKept"] == 1,
          "negative: та же модель, модель не сказана, ответ ещё ждут — разговор остаётся")

    print("вложения (issue #42):")
    check(got["attached"] == [{"name": "shot.png", "type": "image/png", "size": 4, "data": "UklGRg=="},
                              {"name": "notes.txt", "type": "text/plain", "size": 5, "data": "aGVsbG8="}],
          "вставленные файлы читаются в base64 с именем, типом и размером — как их пошлют контроллеру")
    ah = got["attachHtml"]
    check('data-t="cell-chat-attach"' in ah and "cw-attach-thumb" in ah and 'src="data:image/png;base64,UklGRg=="' in ah
          and "cw-attach-name" in ah and "notes.txt" in ah and ah.count('data-t="cell-chat-attach-remove"') == 2,
          "превью до отправки: картинка — миниатюра, файл — имя и размер, у каждого — кнопка «убрать»")
    check(got["pasteFiles"] == [1, 3],
          "Ctrl+V с файлами в поле — preventDefault и файлы прикреплены к набранному")
    check(got["pasteText"] == [None, 1] and got["pasteElse"] is None,
          "negative: вставка одного текста не перехватывается (поле вставляет само); вставка мимо поля — ничего")
    check(got["tooBig"] == [0, {"key": "cwChatAttachTooBig", "name": "big.png", "limit": "8.0\u00a0MB"}],
          "negative: файл больше предела не читается в память — сказано, какой и чем больше")
    check(got["readFail"] == [0, {"key": "cwChatAttachReadFail", "name": "bad.bin"}],
          "negative: нечитаемый файл назван, а не нарисован прикреплённым")
    check("cw-attach-error" in got["attachRefusedHtml"] and esc(en["cwChatAttachReadFail"].replace("{name}", "bad.bin")) in got["attachRefusedHtml"],
          "отказ прикрепления виден в секции словами доски")
    check(got["removed"] == [{"name": "notes.txt", "type": "text/plain", "size": 5, "data": "aGVsbG8="}],
          "«убрать» вынимает одно вложение из набранного, остальные остаются")
    check(got["attBody"] == [["/api/cell-talk", {"cellId": "c3f9a02b1", "mode": "text-chat", "text": "", "history": [],
                                                 "attachments": [{"name": "shot.png", "type": "image/png", "data": "UklGRg=="}]}]],
          "вложение уходит контроллеру в base64 вместе с сообщением; одно изображение — и сообщение без слов")
    check(got["attSent"]["turns"][0] == {"role": "user", "text": "", "attachments": [{"name": "shot.png", "type": "image/png", "size": 4, "data": "UklGRg=="}]}
          and got["attSent"]["attachments"] == [] and got["attSent"]["draft"] == "",
          "отправленное вложение держится в вопросе (история показывает, что было прикреплено), из набранного уходит")
    check("cw-attach-thumb" in got["attTurnHtml"] and 'src="data:image/png;base64,UklGRg=="' in got["attTurnHtml"]
          and "cell-chat-attach-remove" not in got["attTurnHtml"] and ">look" in got["attTurnHtml"],
          "вопрос в ленте показывает прикреплённое; negative: у отправленного нет кнопки «убрать»")
    check(got["busyAttach"] == 0, "negative: пока ждут ответ, ничего не прикрепляется")
    check(got["fileSize"] == ["4\u00a0B", "5\u00a0KB", "8.0\u00a0MB"], "размер файла — как его пишет чип")
    rust_attach = (ROOT / "rust" / "crates" / "admin" / "src" / "fleet" / "cell_talk" / "attach.rs").read_text(encoding="utf-8")
    m = re.search(r"MAX_EACH: usize = ([\d_]+)", rust_attach)
    rust_max = int(m.group(1).replace("_", "")) if m else None
    check(got["maxFile"] == rust_max and rust_max is not None,
          "один предел в двух языках: MAX_FILE страницы == MAX_EACH контроллера — расхождение красит этот тест")

    print("что модель принимает и отдаёт (issue #179):")
    fy, fn, fu, fv = got["facts"]["saidYes"], got['facts']['saidNo'], got["facts"]["unsaid"], got["facts"]["voice"]
    facts_line = f'{en["cwChatFactsIn"]} {en["cwChatModText"]}, {en["cwChatModImages"]} \u00b7 {en["cwChatFactsOut"]} {en["cwChatModText"]}</span></p>'
    check('data-t="cell-chat-facts"' in fy and facts_line in fy and "cw-chat-mod-unsaid" not in fy
          and 'data-cell-chat-vision="1"' in fy,
          "модель сказала, что читает картинки: «на вход: текст, картинки · на выход: текст» — без вопроса, и на этом строка кончается")
    check("cw-chat-attach-pick" in fy and "data-cell-chat-file" in fy and esc(en["cwChatAttachPick"]) in fy,
          "картинки принимает — в чате видная кнопка приложить картинку (файл-выбор), а не только вставка из буфера")
    check(esc(en["cwChatNoVision"]) in fn and 'data-cell-chat-vision="0"' in fn
          and f'{esc(en["cwChatFactsIn"])} {esc(en["cwChatModText"])} \u00b7 {esc(en["cwChatFactsOut"])} {esc(en["cwChatModText"])}</span>' in fn
          and "cw-chat-mod-unsaid" not in fn and "cw-chat-attach-pick" not in fn
          and f'placeholder="{esc(en["cwChatPlaceholderNoImages"])}"' in fn,
          "модель сказала «не принимаю»: человеческими словами, картинки нет ни в строке, ни в кнопке, и поле не обещает вставку")
    check(esc(en["cwChatModImagesUnsaid"]) in fu and esc(en["cwChatVisionUnsaid"]) in fu and "cw-chat-attach-pick" in fu
          and 'data-cell-chat-vision=""' in fu,
          "модель не сказала: «картинки?» с подсказкой, что она не обещала, — отсутствие названо, а не нарисовано отказом")
    check(f'{en["cwChatFactsOut"]} {en["cwChatModText"]}, {en["cwChatModVoice"]}</span>' in fv,
          "раннер отвечает голосом — на выход подписаны и текст, и голос")
    check(got["noVisionAttach"] == [["notes.txt"], {"key": "cwChatNoVision"}],
          "negative: картинку модели, сказавшей «только текст», не прикрепляют вовсе — человеческое слово вместо технической фразы; "
          "текстовый файл при этом прикрепляется")
    check(got["picked"] == ["shot.png"] and got["pickedElse"] is None,
          "картинка, выбранная в кнопке, прикрепляется как вставленная; событие мимо выборки — ничего")
    check(got["paintFacts"] == {"lead": f'{en["cwChatLead"]} · {en["cwChatFactsIn"]} {en["cwChatModText"]} · {en["cwChatFactsOut"]} {en["cwChatModText"]}, {en["cwChatModVoice"]} · {en["cwChatNoVision"]}',
                                "pick": False, "placeholder": en["cwChatPlaceholderNoImages"], "memory": en["cwChatMemory"].replace("{n}", "6"), "typed": "typed since"},
          "перерисовка окна заново рисует обещание модели из его разметки: отказ от картинок, голос на выход, поле без обещаний, память — и набранное за это время")

    print()
    if _fail:
        print(f"js cell-chat FAILED ({len(_fail)}):")
        for m in _fail:
            print("  - " + m.splitlines()[0])
        return 1
    print("js cell-chat OK: кому чат, история, слова под ответом, секция, вопрос, клавиши — значениями")
    return 0


if __name__ == "__main__":
    sys.exit(main())
