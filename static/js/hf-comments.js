import { CaravanIcon } from "./caravan-icons.js";
// The owner's own comment on a model, written on /hf where the model is looked at and where it downloads (the owner, 2026-11-08:
// "while I look at a model or while it downloads, I want to write my own comment about it right there").
//
// It is the comment /models shows beside the description and the developer's parameters, not a second one: the controller keeps it
// in the admin document by the model's folder (rust/crates/admin/src/models/notes.rs, ModelFields `comment`, `POST /api/model-notes`),
// one for all its quants. A repository's model is the folder its download lands in (HfDownloads.modelOf). A model not downloaded
// yet keeps its comment under that same folder's name, which the controller takes whether the folder is there or not, so /models
// shows it the moment the download lands: nothing waits anywhere else and nothing is moved.
//
// Until the page has read the comments it offers no box: an empty box over a comment it did not read would save over it. A box
// being typed in keeps its words through every redraw (HfPaint). What was typed is saved when the box is let go — Enter or a click
// elsewhere — Shift+Enter starts a new line, and Escape puts back what is kept. The box says how its last save went: saving, saved,
// or not saved and why, with the words still in it.
import { escapeHtml } from "./utils.js";
import { HfDownloads } from "./hf-downloads.js";
import { HfPaint } from "./hf-paint.js";
import { hfT } from "./hf-text.js";

export class HfComments {
  /** The text of a model this box writes (ModelFields). */
  static FIELD = "comment";
  /** How long "saved" stays beside a box. */
  static SAVED_MS = 4000;
  /** The two places a box stands, each with its own hooks, spelled whole here for scripts/testability_names.py. */
  static PLACES = {
    repo: { box: 'data-t="hf-repo-comment"', input: 'data-t="hf-repo-comment-input"' },
    job: { box: 'data-t="hf-download-comment"', input: 'data-t="hf-download-comment-input"' },
  };

  // `postJson(url, body)` answers what the controller said; `later(fn, ms)` runs fn after ms; `onChange()` draws the page again.
  constructor({ postJson, later, onChange } = {}) {
    this.postJson = postJson;
    this.later = later || ((fn, ms) => setTimeout(fn, ms));
    this.onChange = onChange || (() => {});
    // What the page read: not yet, read, or not read and why.
    this.read = "reading";
    this.error = "";
    this.comments = new Map();
    // The longest comment the controller keeps, as it said; 0 when it did not say.
    this.limit = 0;
    // Per model: the words typed and not saved yet, the words on their way, the words to send once those land, and the last save.
    this.drafts = new Map();
    this.sending = new Map();
    this.queued = new Map();
    this.outcome = new Map();
  }

  // ── what the page read ────────────────────────────────────────────────────
  /** Takes the answer of GET /api/model-notes. One that carries no comments is a reading that failed. */
  take(answer) {
    const comments = answer && answer.ok ? answer.comments : null;
    if (!comments || typeof comments !== "object" || Array.isArray(comments)) {
      this.lost((answer && answer.error) || hfT("errorWord"));
      return;
    }
    this.comments = new Map(Object.entries(comments).filter(([, text]) => typeof text === "string" && text));
    const most = Number(answer.limits && answer.limits.comment);
    this.limit = Number.isInteger(most) && most > 0 ? most : 0;
    this.read = "ok";
    this.error = "";
  }

  /** A reading that failed. After one that succeeded the comments read then stay: they change rarely, and a box being typed in must
   *  not go because a later look missed. */
  lost(error) {
    if (this.read === "ok") return;
    this.read = "unknown";
    this.error = String((error && error.message) || error || hfT("errorWord"));
  }

  // ── what a model has ──────────────────────────────────────────────────────
  /** The comment the controller keeps on `model`, "" for none. */
  kept(model) {
    return this.comments.get(model) || "";
  }

  /** What a box of `model` holds: the words typed and not saved yet, else the comment kept. */
  shown(model) {
    return this.drafts.has(model) ? this.drafts.get(model) : this.kept(model);
  }

  /** One word for a box of `model`: reading | unknown (the comments were not read) | saving | saved | removed | failed (the last
   *  save) | editing (words typed, not sent yet) | kept | empty. */
  state(model) {
    if (this.read !== "ok") return this.read;
    if (this.sending.has(model)) return "saving";
    const outcome = this.outcome.get(model);
    if (outcome) return outcome.kind;
    if (this.drafts.has(model)) return "editing";
    return this.kept(model) ? "kept" : "empty";
  }

  // ── the box ───────────────────────────────────────────────────────────────
  /** The box of the model `repoId` downloads into, at `place` (repo | job), found by its hooks with `id` (the model by default). */
  html(repoId, place, id = "") {
    const model = HfDownloads.modelOf(String(repoId || ""));
    const where = HfComments.PLACES[place];
    if (!model || !where) return "";
    const state = this.state(model);
    const tid = escapeHtml(String(id || model));
    const mark = `<span class="hfp-comment-mark" title="${escapeHtml(hfT("mdlFieldComment"))}" aria-hidden="true">${CaravanIcon.html("comment")}</span>`;
    const box = `<div class="hfp-comment is-${state}" ${where.box} data-t-id="${tid}" data-t-state="${state}">${mark}`;
    if (state === "reading") return `${box}<span class="hfp-comment-note">${escapeHtml(hfT("commentReading"))}</span></div>`;
    if (state === "unknown") {
      return `${box}<span class="hfp-comment-note hfp-bad">${escapeHtml(hfT("commentUnknown", { error: this.error }))}</span></div>`;
    }
    const failed = state === "failed";
    const most = this.limit ? ` maxlength="${this.limit}"` : "";
    const name = escapeHtml(model);
    return `${box}<textarea class="hfp-comment-input" ${HfPaint.KEEP} data-comment-model="${name}" ${where.input} data-t-id="${tid}" rows="1"${most}`
      + ` placeholder="${escapeHtml(hfT("mdlCommentPlaceholder"))}" aria-label="${escapeHtml(hfT("commentLabel", { model }))}"`
      + ` title="${escapeHtml(hfT("commentHint", { model }))}"${failed ? ' aria-invalid="true"' : ""}>${escapeHtml(this.shown(model))}</textarea>`
      + `${this.stateHtml(model, state)}</div>`;
  }

  /** What stands beside a box: how its last save went, or nothing while there is nothing to say. */
  stateHtml(model, state) {
    switch (state) {
      case "saving": return `<span class="hfp-comment-state" role="status">${escapeHtml(hfT("commentSaving"))}</span>`;
      case "saved": return `<span class="hfp-comment-state" role="status">${CaravanIcon.html("done")} ${escapeHtml(hfT("mdlNoteSaved"))}</span>`;
      case "removed": return `<span class="hfp-comment-state" role="status">${CaravanIcon.html("done")} ${escapeHtml(hfT("mdlNoteGone"))}</span>`;
      case "failed": {
        const error = this.outcome.get(model).error;
        return `<span class="hfp-comment-state" role="alert">${CaravanIcon.html("error")} ${escapeHtml(hfT("commentFailed", { error }))}</span>`;
      }
      default: return "";
    }
  }

  // ── typing ────────────────────────────────────────────────────────────────
  /** The box an event happened in, or null. */
  static boxOf(target) {
    return target && typeof target.closest === "function" ? target.closest("[data-comment-model]") : null;
  }

  /** A word typed: kept as typed, so a redraw or a save that fails does not lose it. The last save's word goes — it was said of other
   *  words — but one on its way stays until it lands. */
  onInput(ev) {
    const box = HfComments.boxOf(ev.target);
    if (!box) return;
    const model = box.dataset.commentModel;
    this.drafts.set(model, String(box.value ?? ""));
    if (this.outcome.delete(model)) this.changed();
  }

  /** Enter lets the box go, which saves it; Shift+Enter and an input method's Enter stay in it. Escape puts back what is kept. */
  onKeydown(ev) {
    const box = HfComments.boxOf(ev.target);
    if (!box) return;
    if (ev.key === "Enter" && !ev.shiftKey && !ev.isComposing && ev.keyCode !== 229) {
      ev.preventDefault();
      box.blur();
      return;
    }
    if (ev.key !== "Escape") return;
    const model = box.dataset.commentModel;
    this.drafts.delete(model);
    this.outcome.delete(model);
    box.value = this.kept(model);
    box.blur();
  }

  /** The box let go: what was typed goes to the controller, unless it is what is kept already. Words not touched since the box
   *  opened send nothing: the box may show a comment older than a reading that landed meanwhile, and must not write it back. The
   *  page draws again either way, after the focus has settled — a container that waited for the box catches up, and a press in
   *  another box is not drawn away from under the pointer. */
  onFocusout(ev) {
    const box = HfComments.boxOf(ev.target);
    if (!box) return;
    const model = box.dataset.commentModel;
    if (this.drafts.has(model)) {
      const text = String(box.value ?? "");
      if (text === this.kept(model)) {
        this.drafts.delete(model);
        this.outcome.delete(model);
      } else {
        this.save(model, text);
      }
    }
    this.changed();
  }

  // ── saving ────────────────────────────────────────────────────────────────
  /** Sends `text` as the comment on `model`; empty takes it away. One save of a model at a time, so the controller keeps the words
   *  sent last: words let go while one is on its way wait for it, and only the newest of them goes. */
  async save(model, text) {
    if (this.sending.has(model)) {
      this.queued.set(model, text);
      return;
    }
    this.sending.set(model, text);
    this.outcome.delete(model);
    this.changed();
    let answer;
    try {
      answer = await this.postJson("/api/model-notes", { model, field: HfComments.FIELD, note: text });
    } catch (error) {
      answer = { ok: false, error: error.message };
    }
    this.sending.delete(model);
    if (answer && answer.ok && typeof answer.note === "string") {
      if (answer.note) this.comments.set(model, answer.note);
      else this.comments.delete(model);
      // Words typed after these were sent are newer than what the controller now keeps: they stay in the box.
      if (this.drafts.get(model) === text) this.drafts.delete(model);
      this.settle(model, answer.note ? "saved" : "removed");
    } else {
      this.settle(model, "failed", (answer && answer.error) || hfT("errorWord"));
    }
    const next = this.queued.get(model);
    this.queued.delete(model);
    if (next !== undefined) this.save(model, next);
    this.changed();
  }

  /** How the last save of `model` went. "Saved" goes after a while; a failure stays until the box is typed in or saved again. */
  settle(model, kind, error = "") {
    const outcome = { kind, error };
    this.outcome.set(model, outcome);
    if (kind === "failed") return;
    this.later(() => {
      if (this.outcome.get(model) !== outcome) return;
      this.outcome.delete(model);
      this.changed();
    }, HfComments.SAVED_MS);
  }

  /** The page draws again, on the next turn: after an event's focus has moved on. */
  changed() {
    this.later(() => this.onChange(), 0);
  }
}
