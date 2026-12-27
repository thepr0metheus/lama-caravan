#!/usr/bin/env python3
"""A person writes to a stopped model of an on-demand group, in a real Chrome (issue #746).

What a message does on its way is held by value elsewhere: the words over the field (test_js_on_demand_talk.py), the wire (test_js_cell_message.py),
the conversation (test_js_cell_chat.py) and its place in a page made up in node (test_js_page_chat.py). Where things stand, what a hand can press,
where the keyboard and the reading are while the page writes itself anew, what a browser does with a page that is left — only a browser knows. So
this test opens the block in a real headless Chrome: the page's modules and every stylesheet of it from this tree, the block drawn by the page's own
builder, real keys, presses and touches. The controller is made up (`Caravan`): it answers the same doors with the words the test gives it.

Pinned, in four windows — 1440×900, 1432×900, 1440×300 (lower than the page's stack: the page's body scrolls) and 393×852 by touch — and in the
page's six languages:
  * the message sent: what it waits for, the strip of its card and «Cancel» stand on the screen, whole, over everything, with nothing scrolled by
    hand — with a short talk and with a long one, with the longest reason (the model on the card stays there, or everybody leaves it for this one), and
    while the model loads —, and a press lands on «Cancel»;
  * the page grows over it — the machine's head does when its model starts to load, by a drawing of the page or by itself —, and all of it stands
    on the screen still; a person who scrolled the page to another part of it stays there;
  * the last answer of four lines, the field and «Send» stand whole before the eyes of a person who reads and writes, in every window higher than 300;
  * the model leaves its card while a person sits at the field of a long talk: what becomes of a message is said right over the field, and the field
    and «Send» stay before their eyes, though the assembly's head takes another line;
  * the seconds and the strip move, and nothing else does: the history stays where it was scrolled, words selected in it stay selected, its picture
    is the same element, the keyboard stays on what held it; so does a drawing of the whole page, with the caret in the typed text;
  * a screen reader is told once that the message waits, once that the model comes, once how it ended; the seconds stand in no live region;
  * another language: what waits, its strip and the reason of a refusal are said in it at once;
  * a computer whose clock is off counts the strip by the controller's;
  * the page left: the message is taken back at once; the page come back to («Back») says so and gives the text back;
  * a slow controller: never two questions about messages at once;
  * a text typed to a running model that has left its card meanwhile goes into the queue, and is not refused;
  * an assembly of no group stopped on another screen while the cursor stands in the field, where the page itself put it after an answer: the page
    says so with its next reading and «Start» opens, the field stays with its words and its caret, «Send» and Enter are shut; one press on «Start»,
    held as long as a hand holds it, is heard; started again, the same words are sent;
  * the strip has its colours here as on Routing, and its words can be read, in both of the page's themes.

Pinned in seven windows (`Eyes.WINDOWS`), in Russian and in Arabic, with nothing scrolled by the test for the person (issue #676):
  * an assembly opened by a press on its block: the whole path, from the model to the power, is before the eyes in every window that holds it, 1120×713
    the lowest; the page moves for it once, and scrolled back by hand it stays there over a new reading. Where the path is seen without that, in a
    window lower than the path and on a phone the page does not move;
  * the words over the path take more lines — the model stops, stands, copies its file, loads, fell and is brought back, fell for good — with nobody
    pressing: the path that stood whole stands whole, the page moves once a change and not for the same report again. A person who scrolled 12 px of the
    path out stays there through all of it, till they open the assembly again;
  * «Stop» by the toggle, with the mouse and with the keys: the question gives the keyboard back, the toggle keeps it while the model leaves, and the
    next press is of the same toggle, which asks about a start;
  * a window that holds the path and the field of a model that stands, and not both once it answers: «Send» of the one who writes stays, else the path;
  * the model answered, one that ran or one that waited for its card: the answer, the field with the keyboard in it and «Send» are whole before the
    eyes; a person who scrolled the page away meanwhile, or has the keyboard elsewhere, stays where they are.

Needs Google Chrome (or Chromium): without one it prints «SKIPPED: Chrome not found» and ends with 0. CI's images have none, so it is not named
in .github/workflows/ci.yml (scripts/check_ci_coverage.py EXEMPT); AGENTS.md says when to run it.

Run: python3 scripts/test_js_page_chat_chrome.py [--shots DIR]
"""
import http.server
import json
import re
import sys
import tempfile
import threading
import time
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from urllib.parse import parse_qs, urlsplit

sys.path.insert(0, str(Path(__file__).resolve().parent))
from test_js_build_focus import BoardPage, Chrome, ROOT  # noqa: E402

LANGUAGES = ("ru", "en", "de", "es", "zh", "ar")
#: (width, height, a finger rather than a mouse): the task's windows.
WINDOWS = ((1440, 900, False), (1432, 900, False), (1440, 300, False), (393, 852, True))
CELL, RESIDENT, OUTSIDER = "c22011", "Qwen4-35B-A3B-Basalt", "Hermes-4-405B-Uncensored-Heretic-MAX-i1-GGUF-Q4_K_M"

#: The page: the boxes of static/index.html down to the machine's card, their classes as the page wears them, and in them the block of one assembly
#: with its conversation. The map over the block is a box of its height; the machine, its models and the group are made up, what is drawn is the
#: page's own. `clock` — how many seconds the computer's clock is ahead of the controller's.
HARNESS = r"""<!doctype html><html lang="en" data-theme="dark"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1">
%LINKS%</head><body data-t-page="board"><header class="topbar" style="height:55px;box-sizing:border-box"></header>
<main id="topologyView" class="app-view topology-view active" data-view="topology"><section class="topology-board"><div class="topology-column topology-server-column">
<div class="topology-lanes nodes-on"><section class="lane-servers board-col"><div class="board-col-body board-scroll"><div id="boardMachineCards" class="machine-cards">
<div id="topologyLlamaServers" class="topology-stack nodes-mode"></div></div></div></section></div></div></section></main>
%DIALOG%
<script>
const asked = new URLSearchParams(location.search), AHEAD = Number(asked.get("clock")) * 1000 || 0, exact = Date.now;
Date.now = () => exact() + AHEAD;
localStorage.setItem("llamacppAdminLang", asked.get("lang") || "en");
</script>
<script type="module">
const R = "/static/js/", KEY = "%CELL%";
try {
  const { loadLanguage } = await import(R + "i18n-data.js");
  await loadLanguage(asked.get("lang") || "en");
  const { BOARD_VIEW } = await import(R + "board-view.js");
  BOARD_VIEW.mark();
  const { MACHINE_BUILD: b } = await import(R + "machine-build.js");
  const { MachinePanes } = await import(R + "machine-head.js");
  const { MachineSize } = await import(R + "machine-size.js");
  const { CellDetails } = await import(R + "cell-details.js");
  const { CELL_CHAT } = await import(R + "cell-chat.js");
  const { ON_DEMAND } = await import(R + "on-demand-view.js");
  const { BOARD_CLOCK } = await import(R + "board-clock.js");
  const words = await import(R + "i18n.js"), { setLang, t } = words;
  const { appConfirm, settleAppConfirm } = await import(R + "dialogs.js");
  const { LastStop } = await import(R + "last-stop.js");
  const { setState, setTopology, ui } = await import(R + "state.js");
  const { topologyInteractionActive } = await import(R + "topology-render.js");
  setState({ runners: (await (await fetch("/contract/controller.json")).json()).runners });
  ui.accountRole = "admin";
  const lane = document.getElementById("topologyLlamaServers");
  const get = async (path) => (await fetch(path)).json();
  let phase = "stopped", told = 0, head = 51, owed = false, started = 0;
  // What a running assembly says of itself over the talk (server-line.js): every fact there is, as long as they come.
  const facts = () => [["speed", "cwTileSpeed", "555 t/s"], ["prompt", "cwFactPrompt", "5786 t/s"], ["context", "cwTileContext", t("cwFactOf", { n: "262k", max: "1049k" })],
    ["gpu", "cwTileGpu", `23.6 ${MachineSize.pageUnit}`], ["ram", "cwTileRam", `${t("cwFactOf", { n: "23.4", max: "44" })} ${MachineSize.pageUnit}`], ["slots", "topologySlots", "2"]].map(([id, word, text]) => ({ id, word: t(word), text, state: "known" }));
  // The board's reading: the machine and its lane drawn whole, as topology-render.js draws it. `told` is what it said last, so every drawing differs.
  const draw = () => {
    told += 1;
    // "retry": it died, and the scout's watchdog brings it back.
    const server = { cellId: KEY, phase: phase === "retry" ? "error" : phase, crash: phase === "retry" ? { retryTry: 2 } : null, engineId: "E1", slotConfig: { RUNNER: "llama-server" } };
    setTopology({ nodes: [{ id: "box", online: true, gpus: [{ index: 0 }, { index: 1 }], servers: [server] }] });
    const running = phase === "running", stands = ["stopped", "error"].includes(phase);
    const details = new CellDetails({ key: KEY, name: "gemma-5-26B-A4B-it-heretic · Q4", runner: "llama-server", running,
      overview: { facts: running ? facts() : [] },
      chat: CELL_CHAT.html(KEY, { running, carried: 8, format: (n) => n.toFixed(1), model: "gemma-5-26B-A4B-it-heretic", vision: null }) });
    const cell = { details, quant: "Q4", runner: "llama.cpp", runnerId: "llama-server", launch: stands ? "data-start-it" : "", stop: stands || phase === "stopping" ? "" : "data-stop-it" };
    const shown = { quant: "Q4", verdict: "GPU 1", ...(phase === "stopped" && { lastStop: new LastStop({ state: "known", at: Date.now() / 1000 - 60 }, { lang: words.lang }) }) };
    const block = b.html(null, BOARD_VIEW.machine, { runners: { rows: [{ id: "llama-server" }], gate: () => ({ ok: true }) },
      inspection: b.inspected ? { id: KEY, name: "gemma-5-26B-A4B-it-heretic", line: null, title: `gemma-5-26B-A4B-it-heretic · Q4 · ${told}`, server, cell, facts: shown } : null });
    MachinePanes.replace(lane, `<section class="node-card machine-page online"><div class="ui-win ui-win--page"><div class="ui-win-head" style="height:${head}px;box-sizing:border-box"></div>`
      + `<div class="ui-win-body"><div class="machine-grid"><div class="machine-top"><section class="machine-map" style="height:394px;box-sizing:border-box"><button type="button" data-t="machine-map-block" data-machine-pick="${KEY}" style="margin:40px">gemma</button></section>${block}</div></div></div></div></section>`);
    b.mounted(document);
  };
  // The groups' reading (polling.js GroupRead): the answer, then what the conversation says of it. The controller's clock comes with it.
  const read = async () => {
    const { time, phase: now, ...answer } = await get("/api/on-demand/groups");
    BOARD_CLOCK.hear(time);
    ui.latestOnDemand = { answer, at: Date.now() };
    owed ||= phase !== now;
    phase = now;
    // The board draws what moved, unless something of the page puts it off (topology-render.js applyTopologyUpdate): then it is owed.
    if (owed && !topologyInteractionActive()) { owed = false; draw(); } else CELL_CHAT.page.mounted(document);
    return true;
  };
  b.bind(document, { redraw: draw, admin: () => ui.accountRole === "admin", config: async () => null, aliases: async () => null, preview: async () => null, startWords: (cellId) => ON_DEMAND.startHtml(cellId) });
  CELL_CHAT.bind(document, { format: (n) => n.toFixed(1), talk: (cellId) => ON_DEMAND.talk(cellId), refresh: read });
  document.addEventListener("click", (event) => { if (event.target.closest('[data-t="machine-build-talk-start"]')) started += 1; });
  // What the board binds to a Stop and to a Start (remote-cells.js), and what the page binds to the question's own buttons (main.js).
  document.addEventListener("click", async ({ target }) => {
    if (target.id === "confirmCancel") settleAppConfirm(false);
    if (target.id === "confirmDelete") ui.pendingConfirm?.();
    const from = target.closest("[data-stop-it], [data-start-it]"), stop = from?.matches("[data-stop-it]");
    if (from && await appConfirm(stop ? "Stop it?" : "Start it?", { confirmLabel: stop ? "Stop" : "Start", danger: stop, from }) && stop) { await fetch("/api/topology/server-cell/action", { method: "POST", body: "{}" }); await read(); }
  });
  await read();
  // The first drawing of a machine begins with nothing open. `closed`: a person opens the assembly by its block.
  draw();
  if (!asked.get("closed")) { b.inspected = KEY; b.nodes.set(KEY, "power"); draw(); }
  if (!asked.get("still")) setInterval(read, 1000);

  const one = (q) => document.querySelector(q);
  const stage = () => one("[data-build-stage]");
  // The one part of the block that scrolls (issue #676): what is said of the assembly and the card with the talk, under the facts.
  const list = () => one("[data-stage-list]");
  const box = (el) => { const r = el?.getBoundingClientRect(); return r ? { top: r.top, bottom: r.bottom, left: r.left, right: r.right, width: r.width, height: r.height } : null; };
  // Whether a person sees all of `el`: on the screen, inside what scrolls it, and what lies at its corners and its middle is it.
  const whole = (el) => {
    const r = box(el), s = box(list()?.contains(el) ? list() : stage());
    if (!r || !r.width || !r.height) return "not drawn";
    if (r.top < 0 || r.bottom > innerHeight + .5 || r.left < 0 || r.right > innerWidth + .5) return `off the screen: ${JSON.stringify(r)} of ${innerWidth}×${innerHeight}`;
    if (r.top < s.top - .5 || r.bottom > s.bottom + .5) return `off the block: ${JSON.stringify(r)} of ${JSON.stringify(s)}`;
    for (const x of [.04, .5, .96]) for (const y of [.12, .5, .88]) {
      const top = document.elementFromPoint(r.left + r.width * x, r.top + r.height * y);
      if (!top || !(el === top || el.contains(top) || top.contains(el))) return `covered at ${x}, ${y} by ${top?.outerHTML.slice(0, 90)}`;
    }
    return "";
  };
  const wide = (el) => (el ? el.scrollWidth - el.clientWidth : 0);
  const rolled = () => scrollY + one(".ui-win-body").scrollTop;
  // Where the page stood, frame by frame, as a person sees it; one that stands still is one place.
  let stood = [];
  const look = () => { if (stood.at(-1) !== rolled()) stood.push(rolled()); };
  const watch = () => { look(); requestAnimationFrame(watch); };
  watch();
  const spoken = [];
  new MutationObserver(() => { const said = one('[data-t="cell-chat-status"]').textContent; if (said) spoken.push(said); })
    .observe(one('[data-t="cell-chat-status"]'), { childList: true, characterData: true, subtree: true });
  window.__page = {
    draw, read, spoken, drawn: () => told,
    lang: async (code) => { await setLang(code); draw(); },
    // What a person has in front of them of a message that waits: the words, and for each part why it is not seen whole ("" — it is).
    waits: () => { const wait = one("[data-cell-chat-wait]"), swap = one(".pb-swap"), why = one(".cw-chat-wait .cw-chat-why");
      return wait ? { words: wait.querySelector(".cw-chat-wait-words").textContent, cancel: wait.querySelector("[data-cell-chat-cancel]").textContent.trim(),
        strip: swap?.querySelector(".pb-swap-head").textContent || "", why: why?.textContent || "",
        unseen: { row: whole(wait), words: whole(wait.querySelector(".cw-chat-wait-words")), cancel: whole(wait.querySelector("[data-cell-chat-cancel]")), ...(swap ? { strip: whole(swap) } : {}), ...(why ? { why: whole(why) } : {}) },
        wide: [wide(wait), wide(stage()), wide(list())] } : null; },
    over: () => { const el = one('[data-t="cell-chat-over"]'); return el ? { text: el.innerText.replace(/\s+/g, " ").trim(), state: el.dataset.tState, wide: wide(el) } : null; },
    field: () => { const f = one("[data-cell-chat-draft]"); return f ? { value: f.value, shut: f.disabled, held: document.activeElement === f, start: f.selectionStart, end: f.selectionEnd, box: box(f), unseen: whole(f), send: whole(one("[data-cell-chat-send]")) } : null; },
    // An assembly that stands and is of no group: its «Start» and how often it was pressed, and what is said over the field.
    start: () => { const el = one('[data-t="machine-build-talk-start"]'); return el ? { shut: el.disabled, pressed: started } : null; },
    off: () => { const el = one(".cw-chat .cw-empty"); return el ? { text: el.innerText, box: box(el), wide: wide(el) } : null; },
    ended: () => { const el = one('[data-t="cell-chat-refused"]'); return el ? { state: el.dataset.tState, text: el.textContent, unseen: whole(el) } : null; },
    turns: () => [...document.querySelectorAll('[data-t="cell-chat-turn"]')].map((el) => [el.dataset.tState, el.innerText.replace(/\s+/g, " ").trim()]),
    answer: () => ({ answer: whole([...document.querySelectorAll('[data-t="cell-chat-turn"]')].at(-1)), field: whole(one("[data-cell-chat-draft]")), send: whole(one("[data-cell-chat-send]")) }),
    box: (q) => box(one(q)), whole: (q) => whole(one(q)),
    held: () => document.activeElement?.dataset?.t || document.activeElement?.tagName,
    // A talk had before: `n` questions with their answers, a picture in the first of them; nothing is said of a message that ended. `long`: how much
    // each answer says — 5 are four lines on a phone.
    talked: (n, long = 9) => { const png = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==";
      CELL_CHAT.keep(KEY, { end: null, turns: Array.from({ length: n }, (_, i) => [{ role: "user", text: `Question ${i + 1}`, ...(i ? {} : { attachments: [{ name: "a.png", type: "image/png", data: png }] }) },
        { role: "assistant", text: `Answer ${i + 1}: ` + "the caravan goes on, ".repeat(long), ms: { total: 600 } }]).flat() });
      draw(); },
    // Where the talk is scrolled to, how far it goes, and what else of the block could be scrolled: nothing may (issue #676).
    log: () => { const more = (el) => (el ? el.scrollHeight - el.clientHeight : 0); return { top: list().scrollTop, end: more(list()), others: [stage(), one(".stage-card"), one(".cw-chat-turns")].map(more).filter((n) => n > 1) }; },
    scroll: (top) => { list().scrollTop = top; },
    select: (text) => { const walk = document.createTreeWalker(one(".cw-chat-turns"), NodeFilter.SHOW_TEXT);
      for (let node = walk.nextNode(); node; node = walk.nextNode()) { const at = node.data.indexOf(text); if (at >= 0) { getSelection().setBaseAndExtent(node, at, node, at + text.length); return true; } } return false; },
    selected: () => getSelection().toString(),
    mark: () => { const img = one(".cw-chat-turns img"); if (img) img.__mine = true; return !!img; }, marked: () => one(".cw-chat-turns img")?.__mine === true,
    // The field emptied by hand, as a person empties it before another question.
    empty: () => { const f = one("[data-cell-chat-draft]"); f.focus(); f.select(); document.execCommand("delete"); },
    bottom: () => { stage().scrollIntoView({ block: "end" }); list().scrollTop = list().scrollHeight; },
    // The machine's head higher by `px`: by the page's own drawing, or a part of the page written apart from it.
    grow: (px, apart) => { head += px; if (apart) one(".ui-win-head").style.height = `${head}px`; else draw(); },
    // The page scrolled by hand, and where it stands: the document on a phone, the machine's page under its head on a wide screen. A hand's scroll
    // and its event come to the page in one frame. A script's event comes a frame later, and on a busy computer a beat of the second between the two
    // brought the row back into sight (seen on 2026-12-22 at a load of 400): so the event is given at once.
    roll: (to) => { const page = one(".ui-win-body"); scrollTo(0, to); page.scrollTop = to; page.dispatchEvent(new Event("scroll")); },
    rolled,
    // Since the last time it was asked: the place of now is the last one, though no frame was drawn since.
    stood: () => { look(); const places = stood; stood = [places.at(-1)]; return places; },
    // The question the page asks now, "" for none; what the assembly is said to do; the row of the switch or the step that has the keyboard.
    asks: () => (one("#confirmOverlay").hidden ? "" : one("#confirmText").textContent), state: () => one('[data-t="machine-build-phase"]').dataset.tState,
    on: () => document.activeElement?.dataset?.tId || document.activeElement?.tagName,
    // A person scrolls to the field before they write, where it is not before their eyes: «Send» under it comes to the nearest edge, no further.
    reach: () => one("[data-cell-chat-send]").scrollIntoView({ block: "nearest" }),
    // The steps of the path that are not whole before the eyes: in the page's window and in the path's own room.
    cut: () => { const parts = [one("[data-build-nodes]"), one(".ui-win-body")].map(box), from = Math.max(0, ...parts.map((r) => r.top)), to = Math.min(innerHeight, ...parts.map((r) => r.bottom));
      return [...document.querySelectorAll("[data-build-nodes] [data-build-step]")].filter((el) => { const r = box(el.closest(".launch-path-switch") || el); return r.top < from - .5 || r.bottom > to + .5; }).map((el) => el.dataset.buildStep); },
    // The live regions the seconds stand in: none may.
    live: () => { const seconds = one(".cw-chat-wait-words"); return seconds?.closest('[aria-live]:not([aria-live="off"]), [role="status"], [role="alert"], [role="log"]')?.outerHTML.slice(0, 80) || ""; },
    named: () => { const wait = one("[data-cell-chat-wait]"); return wait ? [wait.getAttribute("role"), wait.getAttribute("aria-label")] : null; },
    // The strip's own look: its height, its parts' grounds, and how well each of its words is told from what lies under it.
    colours: () => { const rgb = (s) => { const c = document.createElement("canvas").getContext("2d", { willReadFrequently: true }); return (list) => { c.clearRect(0, 0, 1, 1); for (const one of list) { c.fillStyle = one; c.fillRect(0, 0, 1, 1); } return [...c.getImageData(0, 0, 1, 1).data].slice(0, 3); }; };
      const mix = rgb(), lum = ([r, g, b]) => { const f = (v) => { v /= 255; return v <= .03928 ? v / 12.92 : ((v + .055) / 1.055) ** 2.4; }; return .2126 * f(r) + .7152 * f(g) + .0722 * f(b); };
      const under = (el) => { const list = []; for (let e = el; e; e = e.parentElement) list.unshift(getComputedStyle(e).backgroundColor); return mix(["#000", ...list]); };
      const told = (el) => { const ground = under(el), ink = mix([`rgb(${ground.join(",")})`, getComputedStyle(el).color]); const [a, z] = [lum(ink), lum(ground)].sort((x, y) => y - x); return Number(((a + .05) / (z + .05)).toFixed(2)); };
      const bar = one(".pb-swap-bar"), words = [".pb-swap-head", ".pb-swap-part em", ".cw-chat-wait-words", ".cw-chat-over strong", ".cw-chat-over span", ".cw-chat-ended"];
      return { bar: box(bar)?.height || 0, dashed: bar ? getComputedStyle(bar).borderTopStyle : "", parts: [...document.querySelectorAll(".pb-swap-part")].length,
        told: Object.fromEntries(words.flatMap((q) => [...document.querySelectorAll(q)].map((el, i) => [`${q} ${i}`, told(el)]))) }; },
  };
} catch (error) { window.__failed = String(error?.stack || error); }
window.__ready = true;
</script></body></html>
"""


class Caravan:
    """The controller's doors of a conversation, made up. The test sets what the group says (`scene`) and what becomes of the message; the doors keep
    what they were asked, and how many questions about messages stood at once. The number of a message is its page's, as the real controller takes it
    (issue #772), and a page of the step before takes back its own alone while the next one opens."""

    def __init__(self):
        self.lock = threading.Lock()
        self.scene, self.phase = "busy", "stopped"
        self.message = None          # {"id", "state", "asked", "said"}: the one under way or over
        self.sent, self.cancels, self.straight = [], [], []
        self.taken_back = set()      # the numbers of messages taken back before they came: they wait for nobody when they do
        self.slow, self.asking, self.most = 0, 0, 0
        self.thinks = 0              # seconds before the straight door answers
        self.refuse_straight = None

    RUN = {"state": "measured", "healthSeconds": 24.6, "vramMiB": [{"card": 1, "mib": 20480}], "ramMiB": 4096}

    def groups(self):
        now = time.time()
        idle = {"waiting": 0, "waitingSince": None, "running": 0, "lastDoneAt": now - 30}
        waiting = self.message and self.message["state"] == "waiting"
        mine = {"cellId": CELL, "output": "mm:mine", "name": "gemma-5-26B-A4B-it-heretic", "mark": "held", "card": None, "lastRun": self.RUN, "waits": None,
                "goes": {"card": 1, "reason": "busy"}, "cardFit": {"takes": [1], "refused": []}, "queue": {**idle, **({"waiting": 1, "waitingSince": self.message["asked"]} if waiting else {})}}
        other = {"cellId": "c1", "output": "mm:other", "name": RESIDENT, "mark": "open", "card": 1, "lastRun": self.RUN, "waits": None, "goes": {"card": 1, "reason": "on"},
                 "cardFit": {"takes": [1], "refused": []}, "queue": {**idle, "running": 1}}
        third = {**other, "cellId": "c3", "output": "mm:third", "name": "gpt-oss-240b-Uncensored-HauhauCS-Aggressive-GGUF", "mark": "held", "card": None, "queue": idle}
        lane = {"card": 1, "state": "steady", "holders": [{"cellId": "c1", "since": now - 700}], "next": None, "since": None}
        group = {"id": "g1", "hostId": "box", "cards": [1], "sliceMinutes": 2, "waitSeconds": 10, "createdAt": now - 9000, "on": True, "heldBy": [], "cells": [other, mine, third]}
        since = self.message["asked"] if self.message else now

        def leaves(at, **more):
            """Who leaves the card for the one written to and when, in the controller's words (`place`, issue #751)."""
            return {"card": 1, "leaves": [{"cellId": "c1", "at": at}], "at": at, "why": None, "alone": False, **more}

        mine["place"] = leaves(now + 10)
        scenes = {
            # The card is another one's: its slice runs, or is over.
            "early": lambda: (mine.update(waits={"reason": "no-room", "card": 1} if waiting else None, place=leaves(now + 90)), lane.update(holders=[{"cellId": "c1", "since": now - 30}])),
            "busy": lambda: mine.update(waits={"reason": "no-room", "card": 1} if waiting else None),
            "behind": lambda: mine.update(waits={"reason": "behind", "card": 1, "first": "c3"} if waiting else None),
            # Nobody measured the one on the card, and the rule never takes it off. The one written to has no figures of its own, waits behind another and
            # gets the card once everybody has left it: the longest words of all.
            "stays": lambda: (mine.update(waits={"reason": "no-room", "card": 1} if waiting else None, place={**leaves(None, why="unmeasured", cells=["c1"]), "leaves": []}),
                              other.update(lastRun={"state": "unmeasured"})),
            "unsized": lambda: mine.update(lastRun={**self.RUN, "state": "stale"}, place=leaves(now + 10, alone=True), waits={"reason": "behind", "card": 1, "first": "c3"} if waiting else None),
            "held": lambda: (mine.update(goes={"card": 1, "reason": "held"}, waits={"reason": "held", "heldBy": [{"cellId": "cx", "name": OUTSIDER, "cards": [1]}]} if waiting else None),
                             group.update(heldBy=[{"cellId": "cx", "name": OUTSIDER, "cards": [1]}])),
            "starting": lambda: (mine.update(goes={"card": 1, "reason": "on"}, card=1, waits={"reason": "starting", "card": 1, "since": since + 1, "expectSeconds": 24.6}),
                                 other.update(mark="held", card=None), lane.update(state="starting", holders=[], next=CELL, since=since + 1)),
            "on": lambda: (mine.update(mark="open", card=1, goes={"card": 1, "reason": "on"}), other.update(mark="held", card=None), lane.update(holders=[{"cellId": CELL, "since": now - 5}])),
            "off": lambda: group.update(on=False),
            "alone": lambda: None,
        }
        scenes[self.scene]()
        if mine["goes"]["reason"] != "busy":
            del mine["place"]
        group["switch"] = {**lane, "lanes": [lane], "history": []}
        return {"ok": True, "time": now, "phase": self.phase, "groups": [] if self.scene == "alone" else [group]}

    def say(self, number):
        """What the door of a message answers of the one it keeps, and of one taken back before it came; of any other it knows nothing."""
        one = self.message
        if not one or one["id"] != number:
            return {"ok": True, "id": number, "state": "cancelled" if number in self.taken_back else "unknown"}
        waited = {"waitedSeconds": round(one.get("waited") or time.time() - one["asked"], 1)}
        return {"ok": True, "id": one["id"], "cellId": CELL, "state": one["state"], **waited, **(one["said"] or {})}

    def becomes(self, state, **said):
        with self.lock:
            self.message.update(state=state, said=said, waited=time.time() - self.message["asked"])

    def answer(self, words="Six times seven is forty-two."):
        return {"mode": "text-chat", "status": 200, "text": words, "error": "", "ms": {"first": 90, "total": 600}, "tokens": {"read": 12, "written": 31}, "speed": {"read": 812.5, "written": 96.4}}

    def post(self, path, body):
        if path == "/api/cell-talk":
            time.sleep(self.thinks)
        with self.lock:
            if path == "/api/cell-talk":
                self.straight.append(body)
                return self.refuse_straight or (200, self.answer())
            if path == "/api/topology/server-cell/action":
                self.phase = "stopping"
                return 200, {"ok": True}
            if path == "/api/cell-talk/message":
                self.sent.append(body)
                now = self.scene == "on"
                if body["id"] not in self.taken_back:
                    self.message = {"id": body["id"], "state": "running" if now else "waiting", "asked": time.time(), "said": None}
                return 200, self.say(body["id"])
            said = self.say(body["id"])
            if said["state"] == "unknown":
                self.taken_back.add(body["id"])
            else:
                self.cancels.append(body)
            if said["state"] == "waiting":
                self.message["state"] = "cancelled"
            return 200, self.say(body["id"])

    def get(self, path, query):
        if path == "/api/on-demand/groups":
            with self.lock:
                return 200, self.groups()
        if path != "/api/cell-talk/message":
            return 404, {"ok": False, "error": "no such door here"}
        with self.lock:
            self.asking += 1
            self.most = max(self.most, self.asking)
        time.sleep(self.slow)
        with self.lock:
            self.asking -= 1
            return 200, self.say(query["id"][0])


class Desk(BoardPage):
    """This tree, the page above and the doors of `Caravan`. One server is one Chrome's."""

    def answer(self, status, said):
        raw = json.dumps(said).encode()
        self.send_response(status)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(raw)))
        self.end_headers()
        self.wfile.write(raw)

    def do_GET(self):
        url = urlsplit(self.path)
        if url.path.startswith("/api/"):
            self.answer(*self.server.caravan.get(url.path, parse_qs(url.query)))
        else:
            super().do_GET()

    def do_POST(self):
        body = json.loads(self.rfile.read(int(self.headers.get("Content-Length") or 0)) or b"{}")
        self.answer(*self.server.caravan.post(urlsplit(self.path).path, body))


class ChatPage:
    """The page in one Chrome and the hands on it."""

    def __init__(self, chrome, server):
        self.chrome, self.caravan, self.touch, self.height = chrome, server.caravan, False, 0
        self.url = f"http://127.0.0.1:{server.server_port}/machine?host=box"

    def open(self, width, height, touch=False, lang="en", **asked):
        self.touch, self.height = touch, height
        self.chrome.call("Emulation.setDeviceMetricsOverride", {"width": width, "height": height, "deviceScaleFactor": 1, "mobile": touch})
        self.chrome.call("Emulation.setTouchEmulationEnabled", {"enabled": touch})
        more = "".join(f"&{key}={value}" for key, value in asked.items())
        self.chrome.call("Page.navigate", {"url": f"{self.url}&lang={lang}{more}"})
        self.ready()

    def ready(self):
        for _ in range(300):
            if self.chrome.eval("window.__ready === true"):
                break
            time.sleep(.1)
        failed = self.chrome.eval("window.__failed || (window.__ready ? '' : 'the test page did not come up')")
        if failed:
            raise RuntimeError(failed)

    def ask(self, words):
        return self.chrome.eval(f"window.__page.{words}")

    def until(self, what, words, seconds=8):
        """Waits until `words` of the page say something true; what they said."""
        end = time.monotonic() + seconds
        while time.monotonic() < end:
            said = self.ask(words)
            if said:
                return said
            time.sleep(.05)
        raise RuntimeError(f"not reached in {seconds} s: {what}")

    def press(self, selector, held=0):
        """`held` — how many seconds a hand keeps the button down."""
        box = self.ask(f"box({json.dumps(selector)})")
        x, y = (box["left"] + box["right"]) / 2, (box["top"] + box["bottom"]) / 2
        if self.touch:
            self.chrome.call("Input.dispatchTouchEvent", {"type": "touchStart", "touchPoints": [{"x": x, "y": y}]})
            self.chrome.call("Input.dispatchTouchEvent", {"type": "touchEnd", "touchPoints": []})
            time.sleep(.05)
            return
        for kind in ("mousePressed", "mouseReleased"):
            self.chrome.call("Input.dispatchMouseEvent", {"type": kind, "x": x, "y": y, "button": "left", "clickCount": 1})
            time.sleep(held if kind == "mousePressed" else 0)

    def type(self, words):
        self.chrome.call("Input.insertText", {"text": words})

    def shot(self, path):
        import base64
        path.write_bytes(base64.b64decode(self.chrome.call("Page.captureScreenshot", {"format": "png"})["data"]))



class ChatTest:
    """What a person sees and does, in one language and one window."""
    SEND, CANCEL, FIELD = "[data-cell-chat-send]", "[data-cell-chat-cancel]", "[data-cell-chat-draft]"

    def __init__(self, page, where):
        self.page, self.caravan, self.where, self.problems = page, page.caravan, where, []

    def expect(self, what, holds, seen):
        if not holds:
            self.problems.append(f"{self.where}: {what} — {seen}")

    def now(self, scene, phase=None):
        """The controller's word changes, and the page reads it."""
        self.caravan.scene, self.caravan.phase = scene, phase or self.caravan.phase
        self.page.ask("read()")

    def send(self, words="2 + 2?"):
        """A person comes to the field, types and sends: by a finger on the press, else by Enter."""
        self.page.ask("bottom()")
        field = self.page.ask("field()")
        self.expect("the field and «Send» can be reached", (field["unseen"], field["send"], field["shut"]) == ("", "", False), field)
        self.page.press(self.FIELD)
        self.page.type(words)
        had = len(self.caravan.sent)
        if self.page.touch:
            self.page.press(self.SEND)
        else:
            self.page.chrome.key("Enter", 13)
        self.page.until("the message waits", "waits()")
        self.came(had)
        self.page.ask("read()")

    def came(self, had):
        """The controller has a message more than `had`: the page shows its row before that, and what the group says of its wait, and what the test says
        becomes of it, are said after."""
        for _ in range(400):
            if len(self.caravan.sent) > had:
                break
            time.sleep(.02)

    def waits(self, what, *, strip=False):
        """Everything of a message that waits is before the person's eyes, with nothing scrolled by hand."""
        told = self.page.ask("waits()")
        self.expect(f"{what}: a message waits", bool(told), told)
        if not told:
            return {}
        self.expect(f"{what}: its words, «Cancel» and what its card waits for are seen whole", not any(told["unseen"].values()), told["unseen"])
        self.expect(f"{what}: nothing is wider than its place", all(over <= 0 for over in told["wide"]), told["wide"])
        self.expect(f"{what}: {'the strip' if strip else 'the reason in words'} says what the card waits for", bool(told["strip"]) == strip and bool(told["why"]) != strip, told)
        return told

    def sight(self):
        """The same in every window and language."""
        page, caravan = self.page, self.caravan
        for scene in ("stays", "unsized", "busy"):
            self.now(scene)
            over = page.ask("over()")
            self.expect(f"{scene}: the words over the field stand, no wider than their place", bool(over) and over["wide"] <= 0 and RESIDENT in over["text"], over)
        self.send()
        self.waits("sent", strip=True)
        for scene, strip in (("early", True), ("behind", False), ("held", False), ("stays", False), ("unsized", False), ("starting", True)):
            self.now(scene)
            self.waits(scene, strip=strip)
        self.grown()
        page.press(self.CANCEL)
        page.until("«Cancel» heard", "ended()")
        self.came_back("cancelled", "2 + 2?")
        self.expect("the word went to the controller once", len(caravan.cancels) == 1, caravan.cancels)
        # A talk of many questions: the row that waits stands in sight at once, and wherever the talk is scrolled to.
        self.now("busy")
        page.ask("talked(9)")
        page.ask("empty()")
        self.send("3 + 3?")
        self.waits("sent after a long talk", strip=True)
        log = page.ask("log()")
        self.expect("one part of the block scrolls, and no other", log["end"] > 0 and not log["others"], log)
        page.ask("scroll(0)")
        time.sleep(.1)
        self.waits("the talk scrolled to its start", strip=True)
        caravan.becomes("refused", reason="failed", error="llama-server exited with code 1: failed to allocate buffer of 41322.50 MiB on CUDA1, tensor data is not within the file bounds")
        page.until("the refusal", "ended()", 12)
        self.came_back("refused", "3 + 3?")
        self.left_its_card()

    def left_its_card(self):
        """The model leaves its card under a person who sits at the field of a long talk."""
        page = self.page
        self.now("on", "running")
        self.expect("a model on its card has no words over the field", page.ask("over()") is None, page.ask("over()"))
        page.ask("empty()")
        page.ask("talked(9)")
        page.ask("bottom()")
        time.sleep(.1)
        field = page.ask("field()")
        self.expect("a model on its card: the field and «Send» are before the eyes", not field["unseen"] and not field["send"], field)
        # The answer just read, of four lines on a phone, stands whole over the field a person writes in (issue #676): there its top went over the edge.
        if page.height > 300:
            page.ask("talked(9, 5)")
            page.ask("bottom()")
            time.sleep(.1)
            seen = page.ask("answer()")
            self.expect("a model on its card: the last answer, the field and «Send» are whole before the eyes", not any(seen.values()), seen)
            page.ask("talked(9)")
            page.ask("bottom()")
            time.sleep(.1)
        self.now("busy", "stopped")
        over, field, words = page.ask("over()"), page.ask("field()"), page.ask("box('[data-t=\"cell-chat-over\"]')")
        self.expect("it left its card: the words stand right over the field", bool(over) and RESIDENT in over["text"] and 0 <= field["box"]["top"] - words["bottom"] < 24, (over, words, field and field["box"]))
        self.expect("it left its card: the field and «Send» stay before the eyes", not field["unseen"] and not field["send"], field)
        if page.height >= 900:
            self.expect("it left its card: the words are seen whole", page.ask("whole('[data-t=\"cell-chat-over\"]')") == "", page.ask("whole('[data-t=\"cell-chat-over\"]')"))
        # One of no group, stopped on another screen: nobody can write to it, and the field is still the person's.
        self.now("alone", "running")
        page.ask("empty()")
        page.ask("bottom()")
        time.sleep(.1)
        self.now("alone", "stopped")
        off, field = page.ask("off()"), page.ask("field()")
        self.expect("it was stopped: the words stand right over the field", bool(off) and off["wide"] <= 0 and bool(field) and 0 <= field["box"]["top"] - off["box"]["bottom"] < 24, (off, field and field["box"]))
        self.expect("it was stopped: the field stays before the eyes, the cursor in it", bool(field) and not field["unseen"] and (field["held"], field["shut"]) == (True, False), field)

    def grown(self):
        """The machine's head takes another line while the message waits, as it does when a model starts to load."""
        page = self.page
        page.ask("grow(30)")
        self.waits("the page drawn with a higher head", strip=True)
        page.ask("grow(-30)")
        page.ask("grow(30, true)")
        time.sleep(1.2)
        self.waits("the head grew by itself, and a second passed", strip=True)
        page.ask("grow(-30, true)")
        # The person reads another part of the page: it is not taken from them. On a phone the row may be whole before their eyes there too, and it stays so.
        page.ask("roll(0)")
        time.sleep(.1)
        away = any(page.ask("waits()")["unseen"].values())
        self.expect("in the low window the page's top has no room for the row", away or page.height > 300, page.ask("waits()"))
        page.ask("grow(30)")
        time.sleep(1.2)
        if away:
            self.expect("the page scrolled to its top by hand stays there when it grows", page.ask("rolled()") == 0, page.ask("rolled()"))
        else:
            self.waits("the page scrolled to its top by hand, the row still seen there", strip=True)
        page.ask("grow(-30)")
        page.ask("roll(9999)")
        time.sleep(.1)

    def came_back(self, what, words):
        """A message that ended without an answer: why, and its text in the field, both before the eyes; the next key lands there."""
        ended, field = self.page.ask("ended()"), self.page.ask("field()")
        self.expect(f"{what}: why it ended is seen", bool(ended["text"]) and not ended["unseen"], ended)
        self.expect(f"{what}: the text is in the field again, the keyboard with it", (field["value"], field["shut"], field["held"]) == (words, False, True), field)
        self.expect(f"{what}: the field is seen", not field["unseen"], field)


class HandsTest(ChatTest):
    """One window, one language: what a second's beat, a drawing, another language, a wrong clock and a page left do to a person."""

    def open(self, **asked):
        self.caravan.__init__()
        self.page.open(1440, 900, **asked)

    def beat(self):
        """The seconds pass over a person who reads, selects and holds a press."""
        page = self.page
        self.open()
        page.ask("talked(9)")
        self.send()
        page.ask("scroll(40)")
        self.expect("words can be selected in the talk, a picture stands there", (page.ask('select("Answer 1")'), page.ask("mark()")) == (True, True), "")
        page.chrome.eval(f"document.querySelector('{self.CANCEL}').focus()")
        before, log = page.ask("waits()"), page.ask("log()")
        time.sleep(2.6)
        after = page.ask("waits()")
        self.expect("the seconds move", before["words"] != after["words"], (before["words"], after["words"]))
        self.expect("a beat: the talk stays where it was scrolled", page.ask("log()") == log and log["top"] == 40, (log, page.ask("log()")))
        self.expect("a beat: what was selected stays selected", page.ask("selected()") == "Answer 1", page.ask("selected()"))
        self.expect("a beat: the picture is the same element", page.ask("marked()"), "another one")
        self.expect("a beat: the keyboard stays on «Cancel»", page.ask("held()") == "cell-chat-cancel", page.ask("held()"))
        page.ask("draw()")
        self.expect("a drawing of the page: the keyboard stays on «Cancel», the talk where it was",
                    (page.ask("held()"), page.ask("log()")) == ("cell-chat-cancel", log), (page.ask("held()"), page.ask("log()"), log))
        page.chrome.key(" ", 32)
        page.until("«Cancel» by the keyboard", "ended()")
        self.came_back("cancelled by the keyboard", "2 + 2?")

    def typing(self):
        """A person types to a running model; it leaves its card before they send, and the page does not know it yet."""
        page, caravan = self.page, self.caravan
        self.open(still=1)
        self.now("on", "running")
        self.expect("a model on its card: nothing stands over the field", page.ask("over()") is None, page.ask("over()"))
        page.press(self.FIELD)
        page.type("6 times 7")
        page.chrome.eval(f"document.querySelector('{self.FIELD}').setSelectionRange(2, 2)")
        page.ask("draw()")
        page.chrome.key("x", ord("x"))
        field = page.ask("field()")
        self.expect("a drawing of the page while a person types: the caret stands where it stood, and the next key lands there",
                    (field["value"], field["start"], field["held"]) == ("6 xtimes 7", 3, True), field)
        caravan.scene, caravan.phase = "busy", "stopped"
        page.chrome.key("Enter", 13)
        page.until("it waits", "waits()")
        self.expect("its model left the card meanwhile: the message waits its turn, no refusal", (len(caravan.sent), caravan.straight, page.ask("ended()")) == (1, [], None), (caravan.sent, caravan.straight, page.ask("ended()")))

    def stopped_elsewhere(self):
        """An assembly of no group is stopped, and started again, on another screen while the cursor stands in the field."""
        page, caravan = self.page, self.caravan
        caravan_says = lambda phase: setattr(caravan, "phase", phase)
        self.open()
        self.now("alone", "running")
        page.press(self.FIELD)
        page.type("6 times 7")
        page.chrome.key("Enter", 13)
        page.until("the answer", "turns().length === 2")
        self.expect("an answer: the page puts the cursor into the field", page.ask("held()") == "cell-chat-draft", page.ask("held()"))
        page.type("and 8 times 9")
        page.chrome.eval(f"document.querySelector('{self.FIELD}').setSelectionRange(3, 3)")
        caravan_says("stopped")
        start = page.until("the page says it was stopped", "start()", 5)
        page.chrome.key("Enter", 13)
        field, off = page.ask("field()"), page.ask("off()")
        self.expect("stopped elsewhere: «Start» is open, and over the field stands why nobody can be written to", (start, bool(off and off["text"])) == ({"shut": False, "pressed": 0}, True), (start, off))
        self.expect("stopped elsewhere: the words and the caret stay in the field", field and (field["value"], field["start"], field["held"], field["shut"]) == ("and 8 times 9", 3, True, False), field)
        self.expect("Enter sends nothing to it", (len(caravan.straight), caravan.sent) == (1, []), (caravan.straight, caravan.sent))
        page.press('[data-t="machine-build-talk-start"]', held=.15)
        self.expect("one press on «Start» is heard", (page.ask("start()")["pressed"], page.ask("asks()")) == (1, "Start it?"), (page.ask("start()"), page.ask("asks()")))
        page.press("#confirmDelete")
        page.press(self.FIELD)
        caravan_says("running")
        page.until("the page says it runs", "start() === null", 5)
        page.chrome.key("Enter", 13)
        page.until("the second answer", "turns().length === 4")
        self.expect("started again: the same words are sent", [body["text"] for body in caravan.straight] == ["6 times 7", "and 8 times 9"], caravan.straight)

    def heard(self):
        """What a screen reader says and names from «Send» to a refusal, and the answer after it."""
        page, caravan = self.page, self.caravan
        self.open(still=1)
        self.send()
        name = page.ask("named()")
        self.expect("the row that waits is a group named without its seconds, and holds the keyboard", name == ["group", "The message waits its turn"] and page.ask("held()") == "cell-chat-wait", (name, page.ask("held()")))
        self.expect("the seconds stand in no live region", page.ask("live()") == "", page.ask("live()"))
        tree = {(node["role"]["value"], (node.get("name") or {}).get("value")) for node in page.chrome.call("Accessibility.getFullAXTree")["nodes"] if node.get("role")}
        strip = "slice of 2:00 over · " + RESIDENT + " answers · loading ≈25\u00a0s"
        for said in (("group", "The message waits its turn"), ("button", "Cancel"), ("textbox", "Message to the model"), ("image", strip)):
            self.expect(f"the browser gives a reader the {said[0]} «{said[1]}»", said in tree, sorted(name for role, name in tree if role == said[0]))
        time.sleep(2.2)
        self.expect("two seconds later nothing was said", page.ask("spoken") == [], page.ask("spoken"))
        self.now("starting")
        caravan.becomes("refused", reason="off")
        page.until("the refusal", "ended()")
        self.expect("said once each: the model comes, how it ended", page.ask("spoken") == ["The model is coming onto the card", page.ask("ended()")["text"]], page.ask("spoken"))
        self.now("on", "running")
        had = len(caravan.sent)
        page.chrome.key("Enter", 13)
        page.until("it is asked again", "turns().length === 1")
        self.came(had)
        caravan.becomes("done", answer=caravan.answer())
        page.until("the answer", "turns().length === 2")
        self.expect("the answer stands in the same talk and the keyboard in the field", page.ask("turns()")[1][1].startswith("Six times seven is forty-two.") and page.ask("held()") == "cell-chat-draft", (page.ask("turns()"), page.ask("held()")))

    def languages(self):
        """Another language in the middle of it."""
        page = self.page
        self.open(still=1)
        self.send()
        said = {code: (page.ask(f'lang("{code}")'), page.ask("waits()"))[1] for code in ("ru", "de", "en")}
        for code, words, strip in (("ru", "Сообщение ждёт очереди", "Перестановка на GPU 1"), ("de", "Die Nachricht wartet", "Wechsel auf GPU 1"), ("en", "The message waits its turn", "Swap on GPU 1")):
            told = said[code] or {}
            self.expect(f"{code}: what waits and its strip are said in it at once", told.get("words", "").startswith(words) and told.get("strip", "").startswith(strip), told)
        self.caravan.becomes("refused", reason="off")
        page.until("the refusal", "ended()")
        page.ask('lang("ru")')
        self.expect("a refusal that stands is said in the new language too", page.ask("ended()")["text"].startswith("Группу по запросу выключили"), page.ask("ended()"))

    def clocks(self):
        """A computer an hour ahead of the controller, and one half a minute behind."""
        said = {}
        for ahead in (0, 3600, -30):
            self.open(still=1, clock=ahead)
            self.caravan.scene = "early"
            self.send()
            told = self.page.ask("waits()")
            minutes, seconds = re.search(r"(\d+):(\d\d)", told["strip"]).groups()
            said[ahead] = (int(minutes) * 60 + int(seconds), told["words"])
        self.expect("the strip counts by the controller's clock", all(86 <= left <= 91 for left, _ in said.values()), said)
        self.expect("so does the message", all(re.search(r"· [0-3]\u00a0s$", words) for _, words in said.values()), said)

    def left(self):
        """The page left while the message waits, and come back to."""
        page, caravan = self.page, self.caravan
        self.open()
        self.send()
        number = caravan.message["id"]
        page.chrome.call("Page.navigate", {"url": page.url.split("/machine")[0] + "/contract/controller.json"})
        for _ in range(60):
            if caravan.cancels:
                break
            time.sleep(.05)
        self.expect("the page left: the message is taken back at once", caravan.cancels == [{"id": number}], caravan.cancels)
        time.sleep(.3)
        page.chrome.eval("history.back()")
        time.sleep(.3)
        page.ready()
        kept = page.chrome.eval("performance.getEntriesByType('navigation')[0].type") != "back_forward"
        if kept:
            page.until("the page given back says what became of it", "ended()")
            self.expect("the page given back by «Back»: the message left the queue, its text is in the field", (page.ask("ended()")["state"], page.ask("field()")["value"], page.ask("waits()")) == ("left", "2 + 2?", None), (page.ask("ended()"), page.ask("field()")))
        else:
            self.expect("the page read anew by «Back»: nothing waits on it", page.ask("waits()") is None and page.ask("field()")["value"] == "", page.ask("field()"))
        self.kept = kept

    def questions(self):
        """A controller that needs two seconds for every answer."""
        self.open(still=1)
        self.send()
        self.caravan.slow = 1.7
        time.sleep(5.5)
        self.expect("never two questions about messages at once", self.caravan.most == 1, self.caravan.most)

    def looks(self):
        """The strip and the words in both themes of the page."""
        page = self.page
        self.open(still=1)
        over = page.ask("colours()")["told"]
        self.send()
        for theme in ("dark", "llm"):
            page.chrome.eval(f"document.documentElement.dataset.theme = '{theme}'")
            time.sleep(.3)
            look = page.ask("colours()")
            self.expect(f"{theme}: the strip has its frame and its parts", look["bar"] >= 12 and look["parts"] == 3, look)
            for what, told in {**(over if theme == "dark" else {}), **look["told"]}.items():
                self.expect(f"{theme}: {what} can be read on its ground", told >= 4.5, told)

    def run(self):
        self.kept = None
        for step in (self.beat, self.typing, self.stopped_elsewhere, self.heard, self.languages, self.clocks, self.left, self.questions, self.looks):
            try:
                step()
            except RuntimeError as error:
                self.problems.append(f"{self.where}, {step.__name__}: {error}")
        return self.problems


class Eyes(ChatTest):
    """What the page puts before a person's eyes by itself, in one window. The test never scrolls to the end of the block here, as `ChatTest.send` does:
    so it did not see that an answer pushed the field and «Send» under the edge."""

    BLOCK = '[data-t="machine-map-block"]'
    POWER = f"{CELL}:power"
    TOGGLE = f'[data-t="launch-safety-toggle"][data-t-id="{POWER}"]'
    #: (width, height, a finger) -> what holds in it once the assembly is opened: "path", the whole path is before the eyes; "moved", for that the page
    #: moved; "field", so is the field, and a person writes with nothing scrolled.
    WINDOWS = {(1432, 900, False): {"path", "field"}, (1440, 789, False): {"path", "field"}, (1366, 768, False): {"path", "moved", "field"},
               (1280, 720, False): {"path", "moved"}, (1120, 713, False): {"path", "moved"}, (1440, 300, False): set(), (393, 852, True): set()}

    def __init__(self, page, lang, window):
        width, height, self.touch = window
        super().__init__(page, f"{lang} {width}×{height}")
        self.lang, self.window, self.holds = lang, window, self.WINDOWS[window]

    def open(self, scene="alone", phase="running", window=None):
        self.caravan.__init__()
        self.caravan.scene, self.caravan.phase = scene, phase
        self.page.open(*(window or self.window), lang=self.lang, closed=1, still=1)
        # Drawn by the press, and once more when its settings are read: a press held over that drawing is of a button that is gone.
        drawn = self.page.ask("drawn()")
        self.page.press(self.BLOCK)
        self.page.until("the assembly is opened and its settings are read", f"drawn() > {drawn + 1}")

    def opened(self):
        page = self.page
        self.open()
        cut, moved = page.ask("cut()"), page.ask("rolled()")
        self.expect("opened: the whole path is before the eyes, from the model to the power", cut == [] or "path" not in self.holds, cut)
        self.expect("opened: the page moves where the path was under its edge, and nowhere else", (moved > 0) == ("moved" in self.holds), moved)
        page.ask("roll(0)")
        page.ask("draw()")
        page.ask("read()")
        time.sleep(.1)
        self.expect("scrolled back by hand: a new reading of the machine leaves the page there", page.ask("rolled()") == 0, page.ask("rolled()"))

    def says(self, phase, scene="alone"):
        """The machine says `phase` of the assembly; how many times the page moved for it, frame by frame."""
        self.page.ask("stood()")
        self.now(scene, phase)
        self.page.ask("draw()")   # another report with the same state in it
        time.sleep(.1)
        return len(self.page.ask("stood()")) - 1

    def changed(self):
        """The words of the state over the path take two or three lines more than those of a model that runs (issue #676): nobody scrolled, and the path stays whole."""
        page = self.page
        for phases in (("stopping", "stopped"), ("downloading", "loading", "running"), ("retry",), ("broken",), ("error",)):
            self.open()
            for phase in phases:
                at = page.ask("rolled()")
                moves, now, cut = self.says(phase), page.ask("rolled()"), page.ask("cut()")
                if "path" not in self.holds:
                    self.expect(f"{phase}: the page stays where it was", now == at, (at, now))
                    continue
                self.expect(f"{phase}: the whole path is before the eyes, from the model to the power", cut == [], cut)
                self.expect(f"{phase}: the page moves for it once at most", moves <= 1, moves)
                self.expect(f"{phase}, said once more: the page stands", (self.says(phase), page.ask("rolled()")) == (0, now), (now, page.ask("rolled()")))

    def left_there(self):
        """The person scrolled some of the path out of the window: the page is theirs whatever comes, a state that needs less room too, until they open something."""
        page = self.page
        self.open(phase="stopped")
        at = page.ask("rolled()") - 12
        page.ask(f"roll({at})")
        self.expect("scrolled by 12 px: some of the path is out of the window", page.ask("cut()") != [], page.ask("cut()"))
        for phase in ("loading", "running", "stopping", "stopped", "loading"):
            self.expect(f"scrolled by hand, then «{phase}»: the page stands", (self.says(phase), page.ask("rolled()")) == (0, at), (at, page.ask("rolled()")))
        page.ask("roll(0)")   # up to the map, where its block is
        page.press(self.BLOCK)
        page.until("the assembly is let go", "state() === 'none'")
        page.press(self.BLOCK)
        page.until("the assembly is opened again", "state() !== 'none'")
        self.expect("opened again: the whole path is before the eyes", page.ask("cut()") == [], page.ask("cut()"))

    def no_room_for_both(self):
        """A window that holds the path and the field of a model that stands, and not both once it answers: what the person writes goes before the path."""
        page = self.page
        for writes in (True, False):
            who = "low window, a person writes" if writes else "low window, nobody writes"
            self.open(scene="busy", phase="stopped", window=(1440, 460))
            page.ask("talked(6)")
            page.ask("reach()")
            if writes:
                page.press(self.FIELD)
                page.type("hello")
            seen = lambda: (page.ask("cut()") == [], page.ask("field()")["send"] == "")
            self.expect(f"{who}: the path and «Send» are both whole", seen() == (True, True), seen())
            at = page.ask("rolled()")
            self.says("loading", "busy")
            self.says("running", "busy")
            self.expect(f"{who}, the model answers: whole is " + ("«Send», and the page did not move" if writes else "the path"), (seen(), page.ask("rolled()") == at) == ((not writes, writes), writes), (seen(), at, page.ask("rolled()")))
            self.expect(f"{who}, said once more: the page stands", self.says("running", "busy") == 0, page.ask("rolled()"))

    def turned_off(self):
        """The power turned off by its toggle, with the mouse and with the keys: the question takes the keyboard and gives it back, and the next press is of the toggle."""
        page = self.page
        for how in ("the mouse", "the keys"):
            self.open()
            if how == "the keys":
                page.chrome.eval(f"document.querySelector('{self.TOGGLE}').focus({{ preventScroll: true }})")
            press = lambda: page.chrome.key(" ", 32) if how == "the keys" else page.press(self.TOGGLE)
            press()
            page.until(f"{how}: «Stop» is asked about", "asks()")
            time.sleep(.05)
            if how == "the keys":
                page.chrome.key("Tab", 9)
                page.chrome.key(" ", 32)
            else:
                page.press("#confirmDelete")
            page.until(f"{how}: it stops", "state() === 'stopping'")
            self.expect(f"{how}: it stops, and the keyboard is on the toggle", page.ask("on()") == self.POWER, page.ask("on()"))
            press()
            self.expect(f"{how}: a press while it stops asks nothing", page.ask("asks()") == "", page.ask("asks()"))
            self.says("stopped")
            self.expect(f"{how}: it stands, the whole path is before the eyes and the keyboard is on the toggle", (page.ask("cut()"), page.ask("on()")) == ([], self.POWER), (page.ask("cut()"), page.ask("on()")))
            press()
            self.expect(f"{how}: the next press is of the toggle, a start is asked about", page.ask("asks()") == "Start it?", page.ask("asks()"))
            page.press("#confirmCancel")
            self.expect(f"{how}: «Cancel» gives the keyboard back as well", page.ask("on()") == self.POWER, page.ask("on()"))

    def write(self, words):
        page = self.page
        field = page.ask("field()")
        if field["unseen"]:
            self.expect("a person writes with nothing scrolled", "field" not in self.holds, field)
            page.ask("reach()")
        page.press(self.FIELD)
        page.type(words)
        page.press(self.SEND) if self.touch else page.chrome.key("Enter", 13)

    def answered(self, scene, phase):
        """Two questions one after another, to a model that runs or to one that waits for its card."""
        page, caravan = self.page, self.caravan
        self.open(scene, phase)
        for turn in (1, 2):
            self.write(f"{turn} times 7")
            if phase == "stopped":
                page.until("the message waits", "waits()")
                page.until("the controller has it", "waits().words")
                for _ in range(200):
                    if caravan.message and caravan.message["state"] == "waiting":
                        break
                    time.sleep(.02)
                caravan.becomes("done", answer=caravan.answer())
            page.until("the answer", f"turns().length === {2 * turn}")
            time.sleep(.15)
            seen = page.ask("answer()")
            if page.height <= 300:
                seen["answer"] = ""   # no room for its four lines there beside the words over the field
            self.expect(f"a model that {'ran' if phase == 'running' else 'stood'}, answer {turn}: it, the field and «Send» are whole before the eyes", not any(seen.values()), seen)
            self.expect(f"answer {turn}: the keyboard is in the field", page.ask("held()") == "cell-chat-draft", page.ask("held()"))

    def left_alone(self):
        """The model thinks, and the person reads another part of the page, or has the keyboard elsewhere."""
        page = self.page
        for what, leaves, held in (("scrolled the page to its top", "window.__page.roll(0)", "cell-chat-draft"),
                                   ("has the keyboard on the map", f"(window.__page.roll(3), document.querySelector('{self.BLOCK}').focus({{ preventScroll: true }}))", "machine-map-block")):
            self.open()
            self.caravan.thinks = .8
            self.write("6 times 7")
            page.until("the question is sent", "turns().length === 1")
            time.sleep(.1)
            page.chrome.eval(leaves)
            at = page.ask("rolled()")
            page.until("the answer", "turns().length === 2")
            time.sleep(.2)
            self.expect(f"the answer came to a person who {what}: the page stays, and so does the keyboard", (page.ask("rolled()"), page.ask("held()")) == (at, held), (at, page.ask("rolled()"), page.ask("held()")))

    def run(self):
        steps = [self.opened, self.changed, lambda: self.answered("alone", "running"), lambda: self.answered("busy", "stopped")] + ([self.left_there, self.turned_off] if "moved" in self.holds else [])
        steps += [self.left_alone, self.no_room_for_both] if self.window[:2] == (1366, 768) else []
        for step in steps:
            try:
                step()
            except RuntimeError as error:
                self.problems.append(f"{self.where}: {error}")
        return self.problems


class Runner:
    """One Chrome and one controller of its own for each language, one for the hands and one for the eyes; three at a time."""

    #: Started one after another: macOS marks a pipe as not to be inherited in a call of its own, and a Chrome started between the two calls holds
    #: the other one's pipe open, whose start then waits for its end for ever (seen on 2026-12-22).
    STARTS = threading.Lock()

    def __init__(self, shots=None):
        self.binary, self.shots, self.kept = Chrome.find(), shots, None

    @staticmethod
    def links():
        """The stylesheets static/index.html names, in its order."""
        page = (ROOT / "static/index.html").read_text(encoding="utf-8")
        return "\n".join(re.findall(r'<link rel="stylesheet" href="/css/[^"]+">', page)).replace('href="/css/', 'href="/static/css/')

    @staticmethod
    def dialog():
        """The page's one question, as static/index.html has it."""
        return re.search(r'  <div id="confirmOverlay".*?\n  </div>\n', (ROOT / "static/index.html").read_text(encoding="utf-8"), re.S)[0]

    def serve(self, folder):
        http.server.ThreadingHTTPServer.request_queue_size = 512
        server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Desk)
        server.daemon_threads = True
        server.handle_error = lambda *_: None   # a page that is left drops its questions
        server.caravan = Caravan()
        server.harness = Path(folder) / "page.html"
        server.harness.write_text(HARNESS.replace("%LINKS%", self.links()).replace("%DIALOG%", self.dialog()).replace("%CELL%", CELL), encoding="utf-8")
        threading.Thread(target=server.serve_forever, daemon=True).start()
        return server

    def in_chrome(self, what):
        with tempfile.TemporaryDirectory(prefix="caravan-chat-page-") as folder:
            server = self.serve(folder)
            with self.STARTS:
                chrome = Chrome(self.binary)
            try:
                chrome.open("about:blank")
                return what(ChatPage(chrome, server))
            except RuntimeError as error:
                return [str(error)]
            finally:
                chrome.close()
                server.shutdown()

    def sights(self, lang):
        def every(page):
            found = []
            for width, height, touch in WINDOWS:
                page.caravan.__init__()
                page.open(width, height, touch, lang=lang, still=1)
                test = ChatTest(page, f"{lang} {width}×{height}")
                try:
                    test.sight()
                except RuntimeError as error:
                    test.problems.append(f"{test.where}: {error}")
                if self.shots:
                    page.shot(self.shots / f"{lang}-{width}x{height}.png")
                found += test.problems
            return found
        return self.in_chrome(every)

    def hands(self):
        def every(page):
            test = HandsTest(page, "en 1440×900")
            found = test.run()
            self.kept = test.kept
            return found
        return self.in_chrome(every)

    def eyes(self, lang):
        def every(page):
            found = []
            for window in Eyes.WINDOWS:
                found += Eyes(page, lang, window).run()
                if self.shots:
                    page.shot(self.shots / f"eyes-{lang}-{window[0]}x{window[1]}.png")
            return found
        return self.in_chrome(every)

    def run(self):
        if not self.binary:
            print("SKIPPED: Chrome not found")
            return 0
        with ThreadPoolExecutor(3) as pool:
            jobs = [pool.submit(self.hands), *(pool.submit(self.eyes, lang) for lang in ("ru", "ar")), *(pool.submit(self.sights, lang) for lang in LANGUAGES)]
            problems = [line for job in jobs for line in job.result()]
        if problems:
            print(f"page chat FAILED ({len(problems)}):\n  - " + "\n  - ".join(problems))
            return 1
        print(f"page chat OK: in {len(WINDOWS)} windows and {len(LANGUAGES)} languages a message that waits, its strip and «Cancel» are on the screen; the beat, a drawing, another "
              f"language, a wrong clock and a slow controller take nothing from the person; the page left takes the message back (given back by the browser: {self.kept}); "
              f"in {len(Eyes.WINDOWS)} windows an assembly opened shows its whole path where it fits, whatever state comes and after «Stop» too, and an answer leaves the field and «Send» before the eyes")
        return 0


if __name__ == "__main__":
    folder = Path(sys.argv[sys.argv.index("--shots") + 1]) if "--shots" in sys.argv else None
    if folder:
        folder.mkdir(parents=True, exist_ok=True)
    sys.exit(Runner(folder).run())
