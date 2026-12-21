import { OwnLine } from "./own-line.js";
import { CaravanIcon } from "./caravan-icons.js";
// A text chat with a cell from its window's Talk tab (1.3.624): a typed question, the model's words back, and what the server said
// of them — the tokens it wrote and how fast it read and wrote. The page asks the controller (POST /api/cell-talk {cellId}, mode
// text-chat), and the controller asks the cell on the port its run leased: the board is https and the cell plain http, and the
// controller asks only the mode's one path (/v1/chat/completions) — the window is no door into the cell
// (rust/crates/admin/src/fleet/cell_talk.rs).
//
// The talk is kept here, by cell id, and not in the window: the board repaints the lane wholesale, and a talk drawn only into the
// window would go with the next repaint, the typed draft with it. The window draws it from here (html).
import { t } from "./i18n.js";
import { api, escapeHtml } from "./utils.js";

export class CellChat {
  /** The chat's data-t names (docs/testability.md), data-t-id = the cell's id. The section's data-t-state says idle, busy (an
   *  answer is awaited) or off (the cell does not run); a message's says user, answer or error. */
  static HOOKS = { view: "cell-chat", draft: "cell-chat-draft", send: "cell-chat-send", clear: "cell-chat-clear", turn: "cell-chat-turn",
                   attach: "cell-chat-attach", attachRemove: "cell-chat-attach-remove", facts: "cell-chat-facts",
                   attachPick: "cell-chat-attach-pick" };
  /** The controller's mode (cell_talk.TextChat). */
  static MODE = "text-chat";
  /** The most bytes one attached file may carry, the same as the controller's Attachments::MAX_EACH (cell_talk/attach.rs):
   *  the controller is the one that refuses an over-limit file, and this keeps the page from reading one into memory only
   *  to be refused. The two are held equal by scripts/test_js_cell_chat.py — one limit, checked in one place. */
  static MAX_FILE = 8_000_000;

  constructor({ call = api } = {}) {
    this.call = call;
    // cellId → {turns: [{role, text, error, ms, tokens, speed}], draft, busy, model}
    this.cells = new Map();
    this.bound = false;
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
    return { turns: [], draft: "", busy: false, attachments: [], attachError: null, vision: null,
           ...(this.cells.get(String(cellId)) || {}) };
  }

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
   *  controller said; a part nobody said is left out. `format` is the board's writing of a speed (polling.js formatTps). */
  static meta(turn, format = (n) => String(n)) {
    const parts = [];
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
      return `<div class="cw-turn it bad" ${hook} data-t-state="error" role="alert"><div class="cw-turn-text">${escapeHtml(turn.error)}</div>${tail}</div>`;
    }
    const words = turn.text ? escapeHtml(turn.text) : `<em>${escapeHtml(t("cwChatNoWords"))}</em>`;
    return `<div class="cw-turn it" ${hook} data-t-state="answer"><div class="cw-turn-text">${words}</div>${tail}</div>`;
  }

  /** The Talk tab's chat of cell `cellId`. `running`: it can be asked; `carried` how many messages one request carries (the
   *  runner's talk.turns); `model` the cell's model, which the talk is held with (heldWith). No link to the server's own page:
   *  a cell listens on its machine's loopback since 2026-11-08, out of a browser's reach. */
  html(cellId, { running = false, carried = 8, format, model = "", vision = null, speaks = false, trial = false } = {}) {
    this.heldWith(cellId, model);
    const k0 = String(cellId);
    const v = trial ? false : vision === true || vision === false ? vision : null;
    // The model's promise about pictures, kept with the talk: it gates what may be attached (attach) and is drawn as a fact (issue #179).
    this.cells.set(k0, { ...this.of(k0), vision: v });
    const s = this.of(cellId);
    const k = escapeHtml(String(cellId));
    const H = CellChat.HOOKS;
    const state = !running ? "off" : s.busy ? "busy" : "idle";
    const turns = s.turns.map((turn) => this.turnHtml(cellId, turn, format)).join("");
    const waiting = s.busy
      ? `<div class="cw-turn it wait"><span class="topology-spinner" aria-hidden="true"></span> ${escapeHtml(t("cwChatWaiting"))}</div>` : "";
    const log = turns || waiting ? `<div class="cw-chat-turns" aria-live="polite">${turns}${waiting}</div>` : "";
    const clear = s.turns.length
      ? `<button type="button" class="cw-btn" data-cell-chat-clear="${k}" data-t="${H.clear}" data-t-id="${k}"${s.busy ? " disabled" : ""}>`
        + `${escapeHtml(t("cwChatClear"))}</button>` : "";
    const ask = running
      ? `<textarea class="cw-chat-draft" rows="3" data-cell-chat-draft="${k}" data-t="${H.draft}" data-t-id="${k}"`
        + ` placeholder="${escapeHtml(t(s.vision === false ? "cwChatPlaceholderNoImages" : "cwChatPlaceholder"))}"`
        + ` aria-label="${escapeHtml(t("cwChatDraftLabel"))}"${s.busy ? " disabled" : ""}>`
        + `${escapeHtml(s.draft)}</textarea>`
        + this.attachPreview(k, s)
        + `<div class="cw-chat-foot">${this.attachPickHtml(k, s.vision)}<span class="cw-chat-memory">${escapeHtml(t("cwChatMemory", { n: String(Math.max(1, Number(carried) || 1)) }))}</span>`
        + `<span class="cw-chat-gap"></span>${clear}<button type="button" class="cw-btn primary" data-cell-chat-send="${k}" data-t="${H.send}"`
        + ` data-t-id="${k}"${s.busy ? " disabled" : ""}>${escapeHtml(t("cwChatSend"))}</button></div>`
      : `<p class="cw-empty">${escapeHtml(t("cwChatOff"))}</p>${clear ? `<div class="cw-buttons">${clear}</div>` : ""}`;
    return `<section class="cw-sec cw-chat" data-cell-chat-view="${k}" data-cell-chat-carried="${escapeHtml(String(carried))}"`
      + ` data-t="${H.view}" data-t-id="${k}" data-t-state="${state}" data-cell-chat-model="${escapeHtml(s.model || "")}"`
      + ` data-cell-chat-vision="${v === true ? "1" : v === false ? "0" : ""}" data-cell-chat-trial="${trial ? "1" : "0"}" data-cell-chat-speaks="${speaks ? "1" : ""}">`
      + `<p class="cw-lead">${escapeHtml(t(trial ? "cwChatTrial" : "cwChatLead"))}</p>${trial ? "" : this.factsHtml(s.vision, speaks)}${log}${ask}</section>`;
  }

  /** The line saying what the model takes in and gives out (issue #179): text in, pictures if the cell said it reads them
   *  («pictures?» and a hint when it said nothing, the whole word when it said it does not), text out and the model's voice
   *  if its runner answers in one. */
  factsHtml(vision, speaks) {
    const inWords = [escapeHtml(t("cwChatModText"))];
    if (vision === true) inWords.push(escapeHtml(t("cwChatModImages")));
    else if (vision === null)
      inWords.push(`<span class="cw-chat-mod-unsaid" title="${escapeHtml(t("cwChatVisionUnsaid"))}">${escapeHtml(t("cwChatModImagesUnsaid"))}</span>`);
    const outWords = [escapeHtml(t("cwChatModText"))];
    if (speaks) outWords.push(escapeHtml(t("cwChatModVoice")));
    const noVision = vision === false ? ` <span class="cw-chat-novision">${escapeHtml(t("cwChatNoVision"))}</span>` : "";
    return `<p class="cw-chat-facts" data-t="${CellChat.HOOKS.facts}">`
      + `${escapeHtml(t("cwChatFactsIn"))} ${inWords.join(" · ")} · ${escapeHtml(t("cwChatFactsOut"))} ${outWords.join(" · ")}`
      + `${noVision}</p>`;
  }

  /** The visible way to attach a picture (issue #179): a file picker by the message box, next to the paste that already worked.
   *  Absent when the model said it reads no pictures — the way back out of a blind attempt is the note in the fact line. */
  attachPickHtml(k, vision) {
    if (vision === false) return "";
    const words = escapeHtml(t("cwChatAttachPick"));
    return `<label class="cw-chat-attach-pick" data-t="${CellChat.HOOKS.attachPick}" data-t-id="${escapeHtml(String(k))}"`
      + ` title="${words}">${CaravanIcon.html("image")} <span>${words}</span>`
      + `<input type="file" accept="image/*" multiple hidden data-cell-chat-file="${escapeHtml(String(k))}"></label>`;
  }

  /** Keeps what is typed, so a repaint of the lane gives it back. */
  draft(cellId, text) {
    this.cells.set(String(cellId), { ...this.of(cellId), draft: String(text ?? "") });
  }

  /** Sends what is typed and what is attached, with the talk so far, and keeps the answer — the model's words and counts, or
   *  the refusal's own words. Nothing is sent while an answer is awaited, nor a message with neither words nor attachments.
   *  The controller is asked by the cell's id alone: it knows the port the cell's run leased, and a cell that does not run has
   *  none. Attachments go as base64 in the body only when there are any, and the user turn keeps them so the history shows
   *  what was attached; the controller says honestly when the cell cannot read them. */
  async send(cellId, { carried = 8, doc = globalThis.document, format } = {}) {
    const k = String(cellId);
    const s = this.of(k);
    const text = s.draft.trim();
    const attachments = s.attachments || [];
    if ((!text && !attachments.length) || s.busy) return s;
    const history = this.history(k, carried);
    const userTurn = { role: "user", text };
    if (attachments.length) userTurn.attachments = attachments;
    this.cells.set(k, { ...s, turns: [...s.turns, userTurn], draft: "", attachments: [], attachError: null, busy: true });
    this.paint(doc, k, { format });
    let answer;
    try {
      const body = { cellId: k, mode: CellChat.MODE, text, history };
      if (attachments.length) body.attachments = attachments.map((a) => ({ name: a.name, type: a.type, data: a.data }));
      const got = await this.call("/api/cell-talk", { method: "POST", body: JSON.stringify(body) });
      answer = got?.error
        ? { role: "assistant", error: String(got.error), ms: got.ms || null }
        : { role: "assistant", text: String(got?.text || ""), ms: got?.ms || null, tokens: got?.tokens || null, speed: got?.speed || null };
    } catch (e) {
      answer = { role: "assistant", error: String(e?.message || e) };
    }
    const now = this.of(k);
    this.cells.set(k, { ...now, turns: [...now.turns, answer], busy: false });
    this.paint(doc, k, { format, focus: true });
    return this.of(k);
  }

  /** Forgets the talk of `cellId` (not while an answer is awaited: it would come into an empty talk). */
  clear(cellId, doc = globalThis.document) {
    const s = this.of(cellId);
    if (s.busy) return s;
    this.cells.set(String(cellId), { ...s, turns: [] });
    this.paint(doc, String(cellId));
    return this.of(cellId);
  }

  /** Draws the chat of `cellId` again where it stands in `doc`, at its newest message; `focus` gives the typing back. */
  paint(doc, cellId, { format, focus = false } = {}) {
    const esc = globalThis.CSS?.escape ? globalThis.CSS.escape(cellId) : String(cellId).replace(/["\\]/g, "\\$&");
    const view = doc?.querySelector?.(`[data-cell-chat-view="${esc}"]`);
    if (!view) return;
    const running = view.dataset?.tState !== "off";
    const ds = view.dataset;
    view.outerHTML = this.html(cellId, { running, carried: ds?.cellChatCarried, format, model: ds?.cellChatModel || "",
                                         vision: ds?.cellChatVision === "1" ? true : ds?.cellChatVision === "0" ? false : null,
                                         speaks: ds?.cellChatSpeaks === "1", trial: ds?.cellChatTrial === "1" });
    const turns = doc.querySelector?.(`[data-cell-chat-view="${esc}"] .cw-chat-turns`);
    if (turns) turns.scrollTop = turns.scrollHeight;
    if (focus) doc.querySelector?.(`[data-cell-chat-view="${esc}"] .cw-chat-draft`)?.focus?.();
  }

  /** Once, on the document (the lanes are repainted wholesale): Send and Clear, Enter in the message (Shift+Enter is a new line,
   *  and a word still being composed by an input method is not sent), and what is typed. */
  bind(doc = globalThis.document, { format } = {}) {
    if (this.bound || !doc) return;
    this.bound = true;
    this.format = format;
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
    const clear = e.target?.closest?.("[data-cell-chat-clear]");
    if (clear) return this.clear(clear.dataset.cellChatClear, doc);
    const remove = e.target?.closest?.("[data-cell-chat-attach-remove]");
    if (remove) return this.removeAttach(remove.dataset.cellChatAttachRemove, Number(remove.dataset.attachIndex), doc);
    return null;
  }

  onKey(e, doc = globalThis.document) {
    const box = e.target?.closest?.("[data-cell-chat-draft]");
    if (!box || e.key !== "Enter" || e.shiftKey || e.isComposing) return null;
    e.preventDefault?.();
    this.draft(box.dataset.cellChatDraft, box.value);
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

  /** A picture chosen through the picker attaches like a pasted one (issue #179). The picker is repainted away by the attach,
   *  so it never keeps a chosen file of an earlier draft. */
  onChange(e, doc = globalThis.document) {
    const pick = e.target?.closest?.("[data-cell-chat-file]");
    if (!pick) return null;
    return this.attach(pick.dataset.cellChatFile, Array.from(e.target?.files || []), doc);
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
    const now = this.of(k);
    this.cells.set(k, { ...now, attachments: [...now.attachments, ...added], attachError });
    this.paint(doc, k, { format: this.format, focus: true });
    return this.of(k);
  }

  /** Takes one attachment back out of the draft (not while an answer is awaited). */
  removeAttach(cellId, index, doc = globalThis.document) {
    const k = String(cellId);
    const s = this.of(k);
    if (s.busy) return s;
    this.cells.set(k, { ...s, attachments: s.attachments.filter((_, i) => i !== index), attachError: null });
    this.paint(doc, k, { format: this.format, focus: true });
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
    if (bytes >= 1_000_000) return `${(bytes / 1_000_000).toFixed(1)} MB`;
    if (bytes >= 1_000) return `${Math.round(bytes / 1_000)} KB`;
    return `${bytes} B`;
  }
}

export const CELL_CHAT = new CellChat();
