import { OwnLine } from "./own-line.js";
import { CaravanIcon } from "./caravan-icons.js";
// A text chat with a cell from its page's Talk tab (1.3.624): a typed question, the model's words back, and what the server said
// of them — the tokens it wrote and how fast it read and wrote. The page asks the controller (POST /api/cell-talk {cellId}, mode
// text-chat), and the controller asks the cell on the port its run leased: the board is https and the cell plain http, and the
// controller asks only the mode's one path (/v1/chat/completions) — the window is no door into the cell
// (rust/crates/admin/src/fleet/cell_talk.rs).
//
// A model of a switched-on on-demand group is written to whether it runs or stands (issue #746): its message goes into the group's queue, waits
// its turn there as a program's request does, and the caravan brings the model onto its card for it (cell-message.js has the wire,
// on-demand-talk.js the words over the field and the strip under a message that waits). A message that ends without an answer goes back into the
// field, with its files and with the reason.
//
// The talk is kept here, by cell id, and not in the window: the board repaints the lane wholesale, and a talk drawn only into the
// window would go with the next repaint, the typed draft with it. The window draws it from here (html), and what changes between two of its
// drawings is written over it in place (cell-chat-page.js).
import { CellChatPage } from "./cell-chat-page.js";
import { CellMessages } from "./cell-message.js";
import { errorWords, t } from "./i18n.js";
import { QueueTime } from "./model-queue.js";
import { OnDemandTalk } from "./on-demand-talk.js";
import { Units } from "./units.js";
import { api, escapeHtml } from "./utils.js";

/** How a message of a group's queue ended without an answer, as the page says it over the field. What is kept of the end is the controller's own:
 *  its code, its figures, an error's words. The sentence is made at each drawing, in the page's language of that moment — a refusal kept as
 *  words stood in English on a Russian page (issue #703) — and by what is known then (`by`): `talk`, what the group says of the assembly, null for one of
 *  no group. */
class MessageEnd {
  /** The sentences of an end by its code; one with no code here is a refusal of the model, or of the way to it, and says its own words. */
  static SAYS = {
    cancelled: (end) => [t("cwChatCancelled"), end.comes ? t("cwChatComing") : ""],
    unknown: () => [t("cwChatForgotten")],
    thrown: (end) => [t("cwChatNotTaken", { error: end.reason })],
    nobody: () => [t("cwChatNobody")],
    failed: (end) => [end.unfit ? end.unfit.unfit : t("cwChatNotStarted", { error: end.reason })],
    limit: (end) => [t("cwChatWaitOver", { time: OnDemandTalk.bare(MessageEnd.limit(end.limitSeconds)) })],
    off: () => [t("cwChatGroupOff")],
    silent: (end, talk) => (talk?.state === "silent" ? talk.words() : [t("onDemandTalkSilent")]),
    removed: () => [t("cwChatRemoved")],
    deleted: () => [t("cwChatDeleted")],
    left: () => [t("cwChatLeft")],
    answer: (end) => [t("cwChatNoAnswer", { error: end.reason })],
  };

  /** The ends that say how things stand, and whether they stand so by what is known now; the others say what was. */
  static STANDS = {
    nobody: ({ talk, running }) => !talk && !running,
    silent: ({ talk, silent }) => silent || talk?.said?.reason === "silent",
  };

  /** @param said how it ended (CellMessages.send), or a refusal of the door itself
   *  @param question the message that comes back; `talk` — what the group says as it does: for an assembly no card takes, the figures of it */
  constructor({ state, reason, answer, error, key, params, limitSeconds }, { question, talk }) {
    const code = state === "refused" || reason === "left" ? reason : state;
    Object.assign(this, { code: Object.hasOwn(MessageEnd.SAYS, code) ? code : "answer", error: answer?.error ?? error, key, params, limitSeconds,
                          files: !!question.attachments, text: !!question.text, unfit: talk?.state === "none" ? talk : null });
    this.at = talk?.group.now ?? null;   // the controller's clock as it ended
    this.comes = false;                  // the model of a cancelled message comes onto its card all the same
    this.seen = false;                   // the page has seen what this end says of now, or has read the groups since
    this.by({ talk });
  }

  /** The end by what the page knows now; null — what it said of now is over, and over the field stands what is so instead (#772). A start is seen some seconds
   *  after it begins: one that went on as the message was cancelled is said once it is seen, and stays said; a later one is somebody else's. */
  by({ talk, running = false, silent = false }) {
    if (this.code === "cancelled") this.comes ||= !!talk?.comes && talk.startedBy(this.at);
    if (this.code === "failed" && talk?.failedBy(this)) this.error = talk.said.error;
    const stands = MessageEnd.STANDS[this.code]?.({ talk, running, silent });
    this.seen ||= stands === true;
    return stands === false && this.seen ? null : this;
  }

  /** The words of the error, inside a sentence. */
  get reason() { return this.key || this.error ? OnDemandTalk.bare(errorWords(this)) : t("onDemandTalkWhyUnsaid"); }

  /** The queue's limit in whole minutes, as its setting says it; one that is no whole minute, as a clock. */
  static limit(seconds) { return seconds >= 60 && seconds % 60 === 0 ? t("pbQueueMin", { n: String(seconds / 60) }) : QueueTime.left(seconds); }

  /** What of the message is in the field again. */
  get back() { return t(!this.files ? "cwChatBack" : this.text ? "cwChatBackFiles" : "cwChatBackFilesOnly"); }

  /** What this end says of its cause, in the group's own words: they are not said over the field too (OnDemandTalk.html). */
  told(talk) { return [...MessageEnd.SAYS[this.code](this, talk), talk.failedBy(this) ? talk.lastFailure : ""]; }

  words(talk) { return [...MessageEnd.SAYS[this.code](this, talk), this.back].filter(Boolean).join(" "); }

  html(k, talk) {
    return `<p class="cw-chat-ended${this.code === "cancelled" ? "" : " is-bad"}" data-t="${CellChat.HOOKS.ended}" data-t-id="${k}" data-t-state="${this.code}">`
      + `${escapeHtml(this.words(talk))}</p>`;
  }
}

export class CellChat {
  /** The chat's data-t names (docs/testability.md), data-t-id = the cell's id. The section's data-t-state says idle, waiting (the message
   *  waits its turn in its group's queue), busy (an answer is awaited) or off (nobody can be written to); a message's says user, answer or
   *  error; what waits says queue or loading; a message that ended without an answer says the code of its end (MessageEnd). */
  static HOOKS = { view: "cell-chat", draft: "cell-chat-draft", send: "cell-chat-send", clear: "cell-chat-clear", turn: "cell-chat-turn",
                   attach: "cell-chat-attach", attachRemove: "cell-chat-attach-remove", facts: "cell-chat-facts",
                   attachPick: "cell-chat-attach-pick", wait: "cell-chat-wait", cancel: "cell-chat-cancel", ended: "cell-chat-refused" };
  /** The controller's mode (cell_talk.TextChat). */
  static MODE = "text-chat";
  /** The most bytes one attached file may carry, the same as the controller's Attachments::MAX_EACH (cell_talk/attach.rs):
   *  the controller is the one that refuses an over-limit file, and this keeps the page from reading one into memory only
   *  to be refused. The two are held equal by scripts/test_js_cell_chat.py — one limit, checked in one place. */
  static MAX_FILE = 8_000_000;
  /** What a message waits for, as its row says it and as it is read aloud: its turn, or its model on the way to the card. */
  static PHASES = { queue: "cwChatWaitQueue", loading: "cwChatWaitLoad" };

  constructor({ call = api, messages = new CellMessages({ call }) } = {}) {
    Object.assign(this, { call, messages });
    // cellId → {turns: [{role, text, error, ms, tokens, speed, waited}], draft, busy, model, end}
    this.cells = new Map();
    this.page = new CellChatPage(this);
    this.bound = false;
    this.talk = () => null;          // (cellId) → its OnDemandTalk while it is a member of a switched-on on-demand group (on-demand-view.js)
    this.silent = () => false;       // whether the machine of this page does not answer
    this.refresh = async () => {};   // the groups read again: a message has just changed what they say; false — they were not read
  }

  /** True when the window offers a text chat: the runner answers it (its talk modes) and the cell is a chat — an embedding server
   *  of the same runner is not (its job). */
  static offered(spec, jobs) {
    return !!spec && Array.isArray(spec.modes) && spec.modes.includes(CellChat.MODE) && Array.isArray(jobs) && jobs.includes("llm");
  }

  /** Only the controller may offer a trial. An explicit contrary job on the card still wins. */
  static trial(server, jobs) {
    return OwnLine.of(server)?.trial === true && Array.isArray(jobs) && (!jobs.length || jobs.includes("llm"));
  }

  of(cellId) {
    return { turns: [], draft: "", busy: false, attachments: [], attachError: null, vision: null, end: null,
           ...(this.cells.get(String(cellId)) || {}) };
  }

  /** `more` of the talk of `cellId`, kept. */
  keep(cellId, more) { this.cells.set(String(cellId), { ...this.of(cellId), ...more }); }

  /** The talk of `cellId` is held with `model`: a talk is the model's it was had with. Kept by the cell's port, a cell made anew
   *  on the port of a deleted one showed the deleted cell's questions and answers, a gemma's speeds under a Hermes, as its own
   *  (2026-10-26); a new cell has an id of its own now, and the model still parts the talks of one cell given another model. A
   *  model not said keeps the talk as it is, and so does an answer still awaited. */
  heldWith(cellId, model) {
    const k = String(cellId);
    const m = String(model || "");
    if (!m) return;
    const s = this.of(k);
    if (s.model && s.model !== m && !s.busy) this.cells.set(k, { turns: [], draft: "", busy: false, attachments: [], attachError: null, vision: null, model: m });
    else if (s.model !== m && !s.busy) this.cells.set(k, { ...s, model: m });
  }

  /** What goes with a new message: as many of the last question-and-answer pairs as fit in `carried - 1` messages. Whole pairs:
   *  an answer without its question reads as the model's own words out of nowhere. A question whose answer failed was never
   *  answered, and goes with its failure (two questions in a row are a conversation some models refuse). */
  history(cellId, carried) {
    const turns = this.of(cellId).turns;
    const said = [];
    for (let i = 0; i < turns.length; i += 1) {
      const turn = turns[i];
      const reply = turns[i + 1];
      if (turn.role === "user" && reply?.role === "assistant" && !reply.error) {
        said.push({ role: "user", text: turn.text }, { role: "assistant", text: reply.text });
        i += 1;
      }
    }
    const pairs = Math.floor(Math.max(0, (Number(carried) || 1) - 1) / 2);
    return pairs ? said.slice(-2 * pairs) : [];
  }

  /** The words under an answer: how many tokens it wrote, how fast it wrote and read, how long it took — what the server and the
   *  controller said; a part nobody said is left out. The wait in a group's queue stands first. `format` is the board's writing of a speed
   *  (polling.js formatTps). */
  static meta(turn, format = (n) => String(n)) {
    const parts = [];
    if (turn.waited > 0) parts.push(t("cwChatWaited", { time: QueueTime.left(turn.waited) }));
    if (turn.tokens?.written > 0) parts.push(t("cwChatTokens", { n: String(turn.tokens.written) }));
    if (turn.speed?.written > 0) parts.push(t("cwChatWriting", { tps: format(turn.speed.written) }));
    if (turn.speed?.read > 0) parts.push(t("cwChatReading", { tps: format(turn.speed.read) }));
    if (turn.ms?.total > 0) parts.push(t("cwChatSeconds", { s: (turn.ms.total / 1000).toFixed(1) }));
    return parts.join(" · ");
  }

  turnHtml(cellId, turn, format) {
    const k = escapeHtml(String(cellId));
    const hook = `data-t="${CellChat.HOOKS.turn}" data-t-id="${k}"`;
    if (turn.role === "user") {
      const attached = (turn.attachments || []).map((a, i) => this.attachChip(cellId, a, i, false)).join("");
      const files = attached ? `<span class="cw-turn-attach">${attached}</span>` : "";
      return `<div class="cw-turn me" ${hook} data-t-state="user">${escapeHtml(turn.text)}${files}</div>`;
    }
    const meta = CellChat.meta(turn, format);
    const tail = meta ? `<div class="cw-turn-meta">${escapeHtml(meta)}</div>` : "";
    if (turn.error) {
      return `<div class="cw-turn it bad" ${hook} data-t-state="error" role="alert"><div class="cw-turn-text">${escapeHtml(errorWords(turn))}</div>${tail}</div>`;
    }
    const words = turn.text ? escapeHtml(turn.text) : `<em>${escapeHtml(t("cwChatNoWords"))}</em>`;
    return `<div class="cw-turn it" ${hook} data-t-state="answer"><div class="cw-turn-text">${words}</div>${tail}</div>`;
  }

  /** The Talk tab's chat of cell `cellId`. `running`: it can be asked; `carried` how many messages one request carries (the
   *  runner's talk.turns); `model` the cell's model, which the talk is held with (heldWith). No link to the server's own page:
   *  a cell listens on its machine's loopback since 2026-11-08, out of a browser's reach. A member of a switched-on on-demand group is written to
   *  whether it runs or not (issue #746): over its field stands what the caravan does with a message to it. `typing`: the last drawing found
   *  the person's cursor in the field, where that alone keeps the field (below). */
  html(cellId, { running = false, carried = 8, format, model = "", vision = null, speaks = false, trial = false, typing = false } = {}) {
    this.heldWith(cellId, model);
    const k0 = String(cellId);
    const talk = this.talk(k0);
    const v = trial ? false : vision === true || vision === false ? vision : null;
    // The model's promise about pictures, kept with the talk: it gates what may be attached (attach) and is drawn as a fact (issue #179).
    this.keep(k0, { vision: v, end: this.of(k0).end?.by({ talk, running, silent: this.silent() }) ?? null });
    const s = this.of(cellId);
    const k = escapeHtml(k0);
    const H = CellChat.HOOKS;
    const open = running || !!talk;
    const wait = this.waitHtml(k0, talk);
    const state = wait ? "waiting" : !open ? "off" : s.busy ? "busy" : "idle";
    // Over the field: the first thing of a talk that has not begun, and under all that was said of one that has — over a long history nobody at the
    // field would see them.
    const over = s.busy ? "" : talk?.html(s.end?.told(talk)) || "";
    const turns = s.turns.map((turn) => this.turnHtml(cellId, turn, format)).join("");
    const waiting = s.busy && !wait
      ? `<div class="cw-turn it wait"><span class="topology-spinner" aria-hidden="true"></span> ${escapeHtml(t("cwChatWaiting"))}</div>` : "";
    const log = turns || waiting ? `<div class="cw-chat-turns" aria-live="polite">${turns}${waiting}</div>` : "";
    const clear = s.turns.length && !wait
      ? `<button type="button" class="cw-btn" data-cell-chat-clear="${k}" data-t="${H.clear}" data-t-id="${k}"${s.busy ? " disabled" : ""}>`
        + `${escapeHtml(t("cwChatClear"))}</button>` : "";
    // Nobody can be written to now — the assembly was stopped, its group switched off —, and what is the person's stays with them: a message that
    // came back, words, files, and the field itself while their cursor is in it. «Send» alone is shut then, and Enter with it (onKey).
    const theirs = open || wait || s.end || s.draft || s.attachments.length;
    const cursor = !theirs && (typing || this.page.typing(k0));
    const offId = `cell-chat-off-${k}`;
    const off = open || wait || s.end ? "" : `<p class="cw-empty" id="${offId}">${escapeHtml(t("cwChatOff"))}</p>`;
    const said = over ? escapeHtml(talk.id) : off && offId;
    // The first line's end after the tag is the browser's own to drop: without it a message that begins with an empty line would be another one in the markup.
    const ask = theirs || cursor
      ? `${off}<textarea class="cw-chat-draft" rows="3" data-cell-chat-draft="${k}" data-t="${H.draft}" data-t-id="${k}"`
        + ` placeholder="${escapeHtml(t(s.vision === false ? "cwChatPlaceholderNoImages" : "cwChatPlaceholder"))}"`
        + ` aria-label="${escapeHtml(t("cwChatDraftLabel"))}"${said ? ` aria-describedby="${said}"` : ""}${s.busy ? " disabled" : ""}>`
        + `\n${escapeHtml(s.draft)}</textarea>`
        + this.attachPreview(k, s)
        + `<div class="cw-chat-foot">${this.attachPickHtml(k, s.vision, !!wait || !open)}<span class="cw-chat-memory">${escapeHtml(t("cwChatMemory", { n: String(Math.max(1, Number(carried) || 1)) }))}</span>`
        + `<span class="cw-chat-gap"></span>${clear}<button type="button" class="cw-btn primary" data-cell-chat-send="${k}" data-t="${H.send}"`
        + ` data-t-id="${k}"${s.busy || !open ? " disabled" : ""}>${escapeHtml(t("cwChatSend"))}</button></div>`
      : `${off}${clear ? `<div class="cw-buttons">${clear}</div>` : ""}`;
    return `<section class="cw-sec cw-chat" data-cell-chat-view="${k}" data-cell-chat-carried="${escapeHtml(String(carried))}"`
      + ` data-t="${H.view}" data-t-id="${k}" data-t-state="${state}" data-cell-chat-running="${running ? "1" : ""}" data-cell-chat-model="${escapeHtml(s.model || "")}"`
      + ` data-cell-chat-vision="${v === true ? "1" : v === false ? "0" : ""}" data-cell-chat-trial="${trial ? "1" : "0"}" data-cell-chat-speaks="${speaks ? "1" : ""}" data-cell-chat-typing="${cursor ? "1" : ""}">`
      + `${log ? "" : over}${CellChat.leadHtml(s.vision, speaks, trial)}${log}${log ? over : ""}${wait}`
      + `${s.end ? s.end.html(k, talk) : ""}${ask}</section>`;
  }

  /** The conversation that stands in `view` (cell-chat-page.js), as it is now. What the page says of its assembly — it runs, its model — is read
   *  back off the section: the page alone says it anew, with its next drawing. */
  again({ dataset: d }, format = this.format) {
    return this.html(d.cellChatView, { running: d.cellChatRunning === "1", carried: d.cellChatCarried, format, model: d.cellChatModel || "",
                                       vision: d.cellChatVision === "1" ? true : d.cellChatVision === "0" ? false : null,
                                       speaks: d.cellChatSpeaks === "1", trial: d.cellChatTrial === "1", typing: d.cellChatTyping === "1" });
  }

  /** What the message of `cellId` waits for now, of PHASES; "" — none waits: it is answered, or nothing was sent. One just sent to a model that
   *  answers does not wait: it is there with the controller's first word. */
  phase(cellId, talk = this.talk(cellId)) {
    const state = this.messages.of(cellId)?.state;
    if (!state || state === "running" || (state === "sending" && talk?.state === "on")) return "";
    // Its model has come, and the controller's word that the message went to it is a second behind: the row does not fall back to «waits».
    const come = talk?.state === "on" && this.page.heard.get(String(cellId)) === "loading";
    return talk?.loads || come ? "loading" : "queue";
  }

  phaseWords(phase) { return t(CellChat.PHASES[phase]); }

  /** A message that waits, under its question: what it waits for and how long, «Cancel», and what its card waits for — the strip Routing draws,
   *  or the reason in words. Its name for a reader has no seconds: they would be read out as they change. */
  waitHtml(cellId, talk = this.talk(cellId)) {
    const phase = this.phase(cellId, talk);
    if (!phase) return "";
    const { seconds, stopping, stopError } = this.messages.of(cellId);
    const k = escapeHtml(String(cellId));
    const H = CellChat.HOOKS;
    const words = this.phaseWords(phase);
    const time = QueueTime.left(Math.floor(seconds));
    const failed = stopError ? `<p class="cw-chat-why is-bad" role="alert">${escapeHtml(t("cwChatCancelFailed", { error: errorWords(stopError) }))}</p>` : "";
    return `<div class="cw-turn it cw-chat-wait" data-cell-chat-wait="${k}" data-t="${H.wait}" data-t-id="${k}" data-t-state="${phase}" role="group"`
      + ` aria-label="${escapeHtml(words)}" tabindex="-1"><div class="cw-chat-wait-head"><span class="topology-spinner" aria-hidden="true"></span>`
      + `<span class="cw-chat-wait-words">${escapeHtml(words)} · ${escapeHtml(phase === "loading" ? t("cwChatWaitTime", { time }) : time)}</span>`
      + `<button type="button" class="cw-btn" data-cell-chat-cancel="${k}" data-t="${H.cancel}" data-t-id="${k}"${stopping ? " disabled" : ""}>`
      + `${escapeHtml(t("cwChatCancel"))}</button></div>${talk?.waitHtml() || ""}${failed}</div>`;
  }

  /** The one line over the talk: where a message goes, and what the model takes in and gives out (issue #179): text in, pictures if the cell
   *  said it reads them («pictures?» and a hint when it said nothing, the whole word when it said it does not), text out and the model's voice
   *  if its runner answers in one. A trial says what it is a trial of, and nothing of either. */
  static leadHtml(vision, speaks, trial) {
    if (trial) return `<p class="cw-lead">${escapeHtml(t("cwChatTrial"))}</p>`;
    const inWords = [escapeHtml(t("cwChatModText"))];
    if (vision === true) inWords.push(escapeHtml(t("cwChatModImages")));
    else if (vision === null)
      inWords.push(`<span class="cw-chat-mod-unsaid" title="${escapeHtml(t("cwChatVisionUnsaid"))}">${escapeHtml(t("cwChatModImagesUnsaid"))}</span>`);
    const outWords = [escapeHtml(t("cwChatModText"))];
    if (speaks) outWords.push(escapeHtml(t("cwChatModVoice")));
    const noVision = vision === false ? ` · <span class="cw-chat-novision">${escapeHtml(t("cwChatNoVision"))}</span>` : "";
    return `<p class="cw-lead">${escapeHtml(t("cwChatLead"))} · <span data-t="${CellChat.HOOKS.facts}">`
      + `${escapeHtml(t("cwChatFactsIn"))} ${inWords.join(", ")} · ${escapeHtml(t("cwChatFactsOut"))} ${outWords.join(", ")}</span>${noVision}</p>`;
  }

  /** The visible way to attach a picture (issue #179): a file picker by the message box, next to the paste that already worked.
   *  Absent when the model said it reads no pictures — the way back out of a blind attempt is the note in the fact line. `shut`: nothing can be
   *  attached while a message waits its turn. */
  attachPickHtml(k, vision, shut = false) {
    if (vision === false) return "";
    const words = escapeHtml(t("cwChatAttachPick"));
    return `<label class="cw-chat-attach-pick" data-t="${CellChat.HOOKS.attachPick}" data-t-id="${escapeHtml(String(k))}"`
      + ` title="${words}">${CaravanIcon.html("image")} <span>${words}</span>`
      + `<input type="file" accept="image/*" multiple hidden data-cell-chat-file="${escapeHtml(String(k))}"${shut ? " disabled" : ""}></label>`;
  }

  /** Keeps what is typed, so a repaint of the lane gives it back. */
  draft(cellId, text) {
    this.keep(cellId, { draft: String(text ?? "") });
  }

  /** Sends what is typed and what is attached, with the talk so far, and keeps the answer — the model's words and counts, or
   *  the refusal's own words. Nothing is sent while an answer is awaited, nor a message with neither words nor attachments.
   *  The controller is asked by the cell's id alone: it knows the port the cell's run leased, and a cell that does not run has
   *  none. Attachments go as base64 in the body only when there are any, and the user turn keeps them so the history shows
   *  what was attached; the controller says honestly when the cell cannot read them. */
  async send(cellId, { carried = 8, doc = globalThis.document, format = this.format } = {}) {
    const k = String(cellId);
    const s = this.of(k);
    const text = s.draft.trim();
    const { attachments } = s;
    if ((!text && !attachments.length) || s.busy) return s;
    const question = { role: "user", text, ...(attachments.length ? { attachments } : {}) };
    const body = { cellId: k, mode: CellChat.MODE, text, history: this.history(k, carried) };
    if (attachments.length) body.attachments = attachments.map((a) => ({ name: a.name, type: a.type, data: a.data }));
    this.keep(k, { turns: [...s.turns, question], draft: "", attachments: [], attachError: null, busy: true, end: null });
    this.page.begins(k);
    const asked = this.ask(k, body);
    this.page.paint(doc, k, { format });
    const end = await asked;
    if (end.queued) this.finish(k, question, end);
    else this.keep(k, { turns: [...this.of(k).turns, CellChat.reply(end)], busy: false });
    this.page.ended(doc, k, { format, words: this.of(k).end?.words(this.talk(k)) ?? "" });
    if (end.queued) this.reread(k, doc);
    return this.of(k);
  }

  /** Asks the model by the door the page knows it by: a member of a switched-on group through its group's queue, even while it runs — it may
   *  leave its card this very second, and the message then waits —, any other assembly straight. The page knows it some seconds late, so a door
   *  that says the assembly is the other one's leads there, once. Turned away there too (409), the model stands and nobody puts it on a card: its
   *  group was switched off, or lost it, those seconds ago. Never thrown: a refusal is an end too. `queued`: the end is one of a message of
   *  the group's queue, and what is not answered goes back into the field; otherwise the refusal stands in the history, as an answer does. */
  async ask(cellId, body) {
    const member = !!this.talk(cellId);
    const queue = async () => ({ ...await this.messages.send(cellId, body), queued: true });
    const straight = async () => ({ state: "done", answer: await this.call("/api/cell-talk", { method: "POST", body: JSON.stringify(body) }), queued: member });
    const [first, second, elsewhere] = member ? [queue, straight, (err) => err?.status === 409 && !err.data?.key]
      : [straight, queue, (err) => ["cellTalkNotOnCard", "cellTalkRestarting"].includes(err?.data?.key)];
    try {
      return await first().catch((err) => {
        if (!elsewhere(err)) throw err;
        return second().catch((again) => {
          if (again?.status !== 409) throw again;
          if (member) return { state: "nobody", queued: true };
          throw err;
        });
      });
    } catch (err) {
      return { state: "thrown", error: String(err?.data?.error ?? err?.message ?? err), key: err?.data?.key, params: err?.data?.params, queued: member };
    }
  }

  /** The end of a message as a turn of the history: the model's words and counts, or a refusal — with its key where the controller gave one, so
   *  its words are the page's language at every drawing. */
  static reply({ state, answer, waitedSeconds, error, key, params }) {
    if (state !== "done") return { role: "assistant", error, ...(key ? { key, params } : {}) };
    if (answer?.error) return { role: "assistant", error: String(answer.error), ms: answer.ms || null };
    return { role: "assistant", text: String(answer?.text || ""), ms: answer?.ms || null, tokens: answer?.tokens || null, speed: answer?.speed || null,
             ...(waitedSeconds >= 1 ? { waited: Math.floor(waitedSeconds) } : {}) };
  }

  /** The end of a message of a group's queue. Answered, it stands in the history. Otherwise it was never said: its question leaves the history,
   *  and its words and files go back into the field, before whatever was typed there meanwhile. */
  finish(cellId, question, end) {
    const now = this.of(cellId);
    if (end.state === "done" && !end.answer?.error) {
      this.keep(cellId, { turns: [...now.turns, CellChat.reply(end)], busy: false });
      return;
    }
    this.keep(cellId, { turns: now.turns.filter((turn) => turn !== question), busy: false,
                        draft: [question.text, now.draft].filter(Boolean).join("\n"), attachments: [...(question.attachments || []), ...now.attachments],
                        end: new MessageEnd(end, { question, talk: this.talk(cellId) }) });
  }

  /** The groups read again after a message's end: what the page knew of them is some seconds old. What they say of the assembly now is newer than the end,
   *  whether it tells why the message came back or that it is so no more. */
  async reread(cellId, doc) {
    const { end } = this.of(cellId), comes = end?.comes, read = await this.refresh(), talk = this.talk(cellId);
    if (!end || this.of(cellId).end !== end) return;
    if (read !== false && talk) end.seen = true;
    // The line is written again only where it changes: its place in the room is the person's.
    if (!end.by({ talk, silent: this.silent() }) || end.comes !== comes) this.page.paint(doc, cellId, { newest: false });
  }

  /** Forgets the talk of `cellId` (not while an answer is awaited: it would come into an empty talk). */
  clear(cellId, doc = globalThis.document) {
    const s = this.of(cellId);
    if (s.busy) return s;
    this.keep(cellId, { turns: [], end: null });
    this.page.paint(doc, String(cellId));
    return this.of(cellId);
  }

  /** Once, on the document (the lanes are repainted wholesale): Send and Clear, Enter in the message (Shift+Enter is a new line,
   *  and a word still being composed by an input method is not sent), and what is typed. */
  bind(doc = globalThis.document, { format, talk = this.talk, silent = this.silent, refresh = this.refresh } = {}) {
    if (this.bound || !doc) return;
    Object.assign(this, { bound: true, format, talk, silent, refresh });
    this.page.bind(doc);
    this.messages.bind(doc);
    this.messages.ticked = (cellId) => this.page.tick(doc, cellId);
    this.messages.changed = (cellId) => {
      this.page.paint(doc, cellId, { newest: false });
      this.refresh();
    };
    doc.addEventListener("click", (e) => this.onClick(e, doc));
    doc.addEventListener("keydown", (e) => this.onKey(e, doc));
    doc.addEventListener("input", (e) => this.onInput(e));
    doc.addEventListener("paste", (e) => this.onPaste(e, doc));
    doc.addEventListener("change", (e) => this.onChange(e, doc));
  }

  carriedOf(el) {
    return Number(el?.closest?.("[data-cell-chat-view]")?.dataset?.cellChatCarried) || 8;
  }

  onClick(e, doc = globalThis.document) {
    const send = e.target?.closest?.("[data-cell-chat-send]");
    if (send) return this.send(send.dataset.cellChatSend, { carried: this.carriedOf(send), doc, format: this.format });
    const cancel = e.target?.closest?.("[data-cell-chat-cancel]");
    if (cancel) return this.messages.cancel(cancel.dataset.cellChatCancel);
    const clear = e.target?.closest?.("[data-cell-chat-clear]");
    if (clear) return this.clear(clear.dataset.cellChatClear, doc);
    const remove = e.target?.closest?.("[data-cell-chat-attach-remove]");
    if (remove) return this.removeAttach(remove.dataset.cellChatAttachRemove, Number(remove.dataset.attachIndex), doc);
    const pick = e.target?.closest?.("[data-cell-chat-file]");
    if (pick) this.picking(pick, doc);
    return null;
  }

  /** The browser's own window to choose a file opens over the page, and the page may draw the conversation anew under it. The choice comes to the input the
   *  window was opened from, and the document hears nothing of one that is on the page no more (#772). */
  picking(pick, doc) { pick.onchange = (e) => { if (!pick.isConnected) this.onChange(e, doc); }; }

  onKey(e, doc = globalThis.document) {
    const box = e.target?.closest?.("[data-cell-chat-draft]");
    if (!box || e.key !== "Enter" || e.shiftKey || e.isComposing) return null;
    e.preventDefault?.();
    this.draft(box.dataset.cellChatDraft, box.value);
    // Enter is a press of «Send», and shut with it: a stopped assembly would answer the words with a refusal.
    if (box.closest("[data-cell-chat-view]")?.querySelector?.("[data-cell-chat-send]")?.disabled) return null;
    return this.send(box.dataset.cellChatDraft, { carried: this.carriedOf(box), doc, format: this.format });
  }

  onInput(e) {
    const box = e.target?.closest?.("[data-cell-chat-draft]");
    if (!box) return null;
    this.draft(box.dataset.cellChatDraft, box.value);
    return this.of(box.dataset.cellChatDraft).draft;
  }

  /** A paste into the message box that carries files attaches them; a paste of text alone is left to the box. The clipboard's
   *  files are read where they stand — the page never fetches a link for them, as the controller never does for a reader. */
  onPaste(e, doc = globalThis.document) {
    const box = e.target?.closest?.("[data-cell-chat-draft]");
    if (!box) return null;
    const files = e.clipboardData?.files;
    if (!files || !files.length) return null;
    e.preventDefault?.();
    return this.attach(box.dataset.cellChatDraft, files, doc);
  }

  /** A picture chosen through the picker attaches like a pasted one (issue #179). The picker stays where it is, so it is emptied: the same
   *  picture taken back out can be chosen again, which is no change of it otherwise. */
  onChange(e, doc = globalThis.document) {
    const pick = e.target?.closest?.("[data-cell-chat-file]");
    if (!pick) return null;
    const files = Array.from(pick.files || []);
    pick.value = "";
    return this.attach(pick.dataset.cellChatFile, files, doc);
  }

  /** Reads pasted files into the draft's attachments, each as base64 with its name, type and size. A file over the limit is
   *  not read — the controller would refuse it, and the page says so instead of loading it into memory only to be refused.
   *  A file that cannot be read is said so, not drawn as attached. Nothing is attached while an answer is awaited. */
  async attach(cellId, files, doc = globalThis.document) {
    const k = String(cellId);
    if (this.of(k).busy) return this.of(k);
    const list = Array.from(files || []);
    if (!list.length) return this.of(k);
    let attachError = null;
    const noVision = this.of(k).vision === false;
    const added = [];
    for (const file of list) {
      // A model that said it reads no pictures is told so in human words before its own words (issue #179): its picture does not
      // even go to the controller. A promise not said stays the cell's to decide.
      if (noVision && String(file.type || "").startsWith("image/")) {
        attachError = { key: "cwChatNoVision" };
        continue;
      }
      if (file.size > CellChat.MAX_FILE) {
        attachError = { key: "cwChatAttachTooBig", name: file.name, limit: CellChat.fileSize(CellChat.MAX_FILE) };
        continue;
      }
      try {
        const data = await CellChat.readFile(file);
        added.push({ name: file.name, type: file.type || "", size: file.size, data });
      } catch {
        attachError = { key: "cwChatAttachReadFail", name: file.name };
      }
    }
    this.keep(k, { attachments: [...this.of(k).attachments, ...added], attachError });
    this.page.paint(doc, k, { focus: true });
    return this.of(k);
  }

  /** Takes one attachment back out of the draft (not while an answer is awaited). */
  removeAttach(cellId, index, doc = globalThis.document) {
    const k = String(cellId);
    const s = this.of(k);
    if (s.busy) return s;
    this.keep(k, { attachments: s.attachments.filter((_, i) => i !== index), attachError: null });
    this.page.paint(doc, k, { focus: true });
    return this.of(k);
  }

  /** What is attached but not yet sent: a thumbnail for a picture, the name and size for another file, each with a way back
   *  out; and the word for a file that could not be attached. Nothing attached draws nothing. */
  attachPreview(k, s) {
    const error = s.attachError ? `<div class="cw-attach-error" role="alert">${escapeHtml(t(s.attachError.key, s.attachError))}</div>` : "";
    if (!s.attachments.length && !error) return "";
    const chips = s.attachments.map((a, i) => this.attachChip(k, a, i, true)).join("");
    return `<div class="cw-chat-attach" data-t="${CellChat.HOOKS.attach}" data-t-id="${k}">${chips}${error}</div>`;
  }

  /** One attachment as a chip: a picture as its thumbnail, another file as its name and size. `removable` adds the way back
   *  out (the draft); a turn's attachments are kept as they were sent, with no way to take them back. */
  attachChip(k, a, index, removable) {
    const body = String(a.type || "").startsWith("image/")
      ? `<img class="cw-attach-thumb" src="${escapeHtml(`data:${a.type};base64,${a.data}`)}" alt="${escapeHtml(a.name)}">`
      : `<span class="cw-attach-file"><span class="cw-attach-name">${escapeHtml(a.name)}</span>`
        + `<span class="cw-attach-size">${escapeHtml(CellChat.fileSize(a.size))}</span></span>`;
    const remove = removable
      ? `<button type="button" class="cw-attach-rm" data-cell-chat-attach-remove="${k}" data-attach-index="${index}"`
        + ` data-t="${CellChat.HOOKS.attachRemove}" data-t-id="${k}" title="${escapeHtml(t("cwChatAttachRemove"))}"`
        + ` aria-label="${escapeHtml(t("cwChatAttachRemove"))}">${CaravanIcon.html("close")}</button>`
      : "";
    return `<span class="cw-attach">${body}${remove}</span>`;
  }

  /** A file's bytes as base64, read from the clipboard's own File — the data URL's payload, which is the bytes themselves. */
  static readFile(file) {
    return new Promise((resolve, reject) => {
      const reader = new FileReader();
      reader.onload = () => {
        const url = String(reader.result || "");
        const at = url.indexOf(",");
        resolve(at >= 0 ? url.slice(at + 1) : "");
      };
      reader.onerror = () => reject(reader.error || new Error("the file could not be read"));
      reader.readAsDataURL(file);
    });
  }

  /** A size as the chip says it: MB from a million bytes, KB from a thousand, bytes below. */
  static fileSize(n) {
    const bytes = Number(n) || 0;
    if (bytes >= 1_000_000) return Units.say((bytes / 1_000_000).toFixed(1), "MB");
    if (bytes >= 1_000) return Units.say(Math.round(bytes / 1_000), "KB");
    return Units.say(bytes, "B");
  }
}

export const CELL_CHAT = new CellChat();
