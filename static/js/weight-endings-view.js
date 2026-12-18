// The block «Weight endings» under the engine IDs and over the list and the card of /engines (issue #722, step 3): the endings the
// operator adds to what the caravan counts as weights of one file. Each word is a tag with its own «×»; the field under the list adds a
// word, and a refusal of it stays in red with the word in it. A word the caravan already knows is saved all the same and stands marked,
// with a yellow line under the list saying what it already means and that the same field takes it back — a warning is not a refusal, and
// drawing it red would tell the operator the write failed when it did not. Reading, failed and empty are three different pictures, never
// one empty box; a list that did not come offers «Read again» — the same reading the page did when it opened — instead of asking the
// person to reload the page. A person who is not an administrator sees the list, the counter and the note, and has no field, no «×», no «Add».
// What it draws is WeightEndings' (the list) and the controller's (its warnings and the endings the rule counts by now); it writes nothing itself.
import { Dating, Counting } from "./i18n-data.js";
import { errorWords, lang, t } from "./i18n.js";
import { Button } from "./ui-parts.js";
import { escapeHtml } from "./utils.js";

export class WeightEndingsView {
  /** The hook the block is drawn into (engines.html #enginesEndings), and the field's hook, written whole for the presses to find it. */
  static HOOK = "enginesEndings";
  static FIELD = '[data-weight-endings-field="word"]';
  static FORM = "[data-weight-endings-form]";
  /** The controller's code of a warning → the words this page says it by. A code none of them names is said by the general one, which
   *  promises nothing the page does not know. */
  static WARN = {
    own: "weightEndingsWarnOwn", folder: "weightEndingsWarnFolder", package: "weightEndingsWarnPackage",
    framework: "weightEndingsWarnFramework", service: "weightEndingsWarnService", beside: "weightEndingsWarnBeside",
  };
  /** A snapshot has no keyboard to put back where it was. */
  static NO_FOCUS = { take: () => "", give: () => {} };

  /** `endings`: WeightEndings; `doc`: the page's document; `focus`: the page's PageFocus, the keyboard of a block drawn anew. */
  constructor(endings, { doc = globalThis.document, focus = WeightEndingsView.NO_FOCUS } = {}) {
    Object.assign(this, { endings, doc, focus });
  }

  /** The block drawn anew in its place; the control the keyboard was on is found again. No hook, no drawing (a bare page). */
  paint() {
    const root = this.doc.getElementById?.(WeightEndingsView.HOOK);
    if (!root) return;
    const key = this.focus.take();
    root.innerHTML = this.html();
    this.focus.give(key);
  }

  html() {
    const ends = this.endings, folded = ends.folded;
    const fold = new Button({ kind: "icon", icon: folded ? "right" : "down", label: t(folded ? "weightEndingsFoldOpen" : "weightEndingsFoldShut"),
      attrs: `data-weight-endings-act="fold" aria-expanded="${!folded}" data-engines-focus="weight-endings-fold" data-t="weight-endings-fold"` }).html();
    const add = ends.admin() && ends.known ? new Button({ kind: "main", icon: "plus", text: t("weightEndingsAdd"),
      attrs: 'data-weight-endings-act="add" data-engines-focus="weight-endings-add" data-t="weight-endings-add"' }).html() : "";
    const sub = ends.known ? `<small>${escapeHtml(Counting.of(lang).figure(ends.words.length))}</small>` : "";
    return `<section class="weight-ends${folded ? " is-folded" : ""}" id="weight-endings" data-t="weight-endings" data-t-state="${ends.state}"`
      + ` data-t-fold="${folded ? "folded" : "open"}" aria-label="${escapeHtml(t("weightEndingsTitle"))}">`
      + `<div class="weight-ends-head">${fold}<h2>${escapeHtml(t("weightEndingsTitle"))}</h2>${sub}<span class="weight-ends-grow"></span>${add}</div>`
      + (folded ? "" : `<div class="weight-ends-body">${this.bodyHtml()}</div>`) + `</section>`;
  }

  bodyHtml() {
    const ends = this.endings;
    // The one phrase of what the list is for stands under the title in every state, an empty list and a list that failed among them:
    // those are exactly the states where the block is easy to read wrong.
    const note = `<p class="weight-ends-note" data-t="weight-endings-note">${escapeHtml(t("weightEndingsNote"))}</p>`;
    const say = (state, words) => `<p class="weight-ends-state" data-t="weight-endings-state" data-t-state="${state}">${escapeHtml(words)}</p>`;
    if (ends.state === "asking") return note + say("reading", t("weightEndingsReading"));
    if (ends.state === "failed") return note + say("failed", ends.error || t("weightEndingsUnread")) + this.retryHtml();
    // What the person asked for a moment ago is not what stands now: the list under a refusal is the saved one, and so is the list a warning came with.
    const list = ends.words.length ? `<div class="weight-ends-words" data-t="weight-endings-words">${ends.words.map((word) => this.wordHtml(word)).join("")}</div>`
      : say("empty", t("weightEndingsEmpty"));
    const refused = ends.refused ? `<p class="weight-ends-refused" data-t="weight-endings-refused">${escapeHtml(errorWords(ends.refused))}</p>` : "";
    const warned = ends.words.filter((word) => ends.warning(word));
    return `${note}${list}${this.warnHtml(warned)}${refused}${ends.admin() ? this.formHtml() : ""}${this.footHtml()}`;
  }

  /** «Read again» for a list that did not come: the same reading the page did when it opened, offered to the person instead of a reload.
   *  It is disabled while an answer is on its way, so a second press cannot put two readings on the wire. A viewer is offered it too:
   *  reading asks nothing of the person's right to write. */
  retryHtml() {
    return `<div class="weight-ends-retry">`
      + `${new Button({ kind: "main", text: t("weightEndingsRetry"), disabled: !!this.endings.reading,
        attrs: 'data-weight-endings-act="retry" data-engines-focus="weight-endings-retry" data-t="weight-endings-retry"' }).html()}</div>`;
  }

  /** One word as a tag: the ending with its dot, and the «×» that takes it back. A warned word is marked; its reason is said under the list. */
  wordHtml(word) {
    const warn = this.endings.warning(word);
    const off = this.endings.admin() ? new Button({ kind: "icon", icon: "close", label: t("weightEndingsRemove", { ending: `.${word}` }),
      title: t("weightEndingsRemove", { ending: `.${word}` }),
      attrs: `data-weight-endings-act="remove" data-weight-endings-word="${escapeHtml(word)}" data-t="weight-endings-remove" data-t-id="${escapeHtml(word)}"`,
      disabled: !!this.endings.busy }).html() : "";
    return `<span class="weight-ends-word${warn ? " is-warned" : ""}" data-t="weight-endings-word" data-t-id="${escapeHtml(word)}"`
      + ` data-t-warn="${warn ? escapeHtml(String(warn.code)) : "none"}">.${escapeHtml(word)}${off}</span>`;
  }

  /** The warning of every warned word, one line each, and once the sentence that says the same field undoes it. No warned word, no lines:
   *  a warning is what the controller found, not something the block invents for a word it has no reason to know. */
  warnHtml(words) {
    if (!words.length) return "";
    const line = (word) => {
      const warn = this.endings.warning(word);
      const key = WeightEndingsView.WARN[String(warn?.code)] || "weightEndingsWarnOther";
      return `<li data-t="weight-endings-warn" data-t-state="${escapeHtml(String(warn?.code || "other"))}">`
        + `${escapeHtml(t(key, { ending: `.${word}` }))}</li>`;
    };
    return `<div class="weight-ends-warn" data-t="weight-endings-warns">`
      + `<ul>${words.map((word) => line(word)).join("")}</ul>`
      + `<p class="weight-ends-warn-undo">${escapeHtml(t("weightEndingsWarnUndo"))}</p></div>`;
  }

  /** The field and its «Add»: one word at a time, sent whole. The button is the form's own, so Enter in the field is the same press. */
  formHtml() {
    const busy = !!this.endings.busy;
    const field = `<input type="text" class="weight-ends-field" data-weight-endings-field="word" data-engines-focus="weight-endings-word"`
      + ` value="${escapeHtml(this.endings.draft)}" placeholder="wts" autocomplete="off" spellcheck="false"`
      + ` aria-label="${escapeHtml(t("weightEndingsField"))}"${busy ? " disabled" : ""}>`;
    const send = new Button({ kind: "main", text: t("weightEndingsAdd"), submit: true, disabled: busy,
      attrs: 'data-t="weight-endings-send"' }).html();
    return `<form class="weight-ends-form" data-weight-endings-form data-t="weight-endings-form">${field}${send}</form>`
      + `<p class="weight-ends-hint" data-t="weight-endings-hint">${escapeHtml(t("weightEndingsHint"))}</p>`;
  }

  /** What the rule counts by now — the caravan's own formats and the words here — and who saved the list last. A caravan that never saved
   *  the list has no one who did, and the line of an author is then not drawn at all. */
  footHtml() {
    const ends = this.endings;
    const counts = ends.formats.length ? `<span data-t="weight-endings-counts">${escapeHtml(t("weightEndingsCounts", { endings: ends.formats.join(", ") }))}</span>` : "";
    const author = WeightEndingsView.author(ends.changedBy);
    const saved = author && ends.changedBy.at ? `<span data-t="weight-endings-saved" data-t-kind="${escapeHtml(String(ends.changedBy.kind || ""))}">`
      + `${escapeHtml(t("weightEndingsSavedBy", { who: author, when: Dating.of(lang).dateTime(Number(ends.changedBy.at)) }))}</span>` : "";
    return counts || saved ? `<div class="weight-ends-foot">${counts}${saved}</div>` : "";
  }

  /** Who saved the list last, in the one shape the controller writes an author: an operator by its user, an agent by the name the
   *  administrator gave it. Nobody, or a shape this page has never seen: "", and no line is drawn. */
  static author(changed) {
    if (!changed || typeof changed !== "object") return "";
    return String(changed.kind === "agent" ? (changed.name || changed.agentId || "") : (changed.user || ""));
  }

  /** A press in the block: the arrow folds it, «Add» opens it and puts the keyboard in the field, «×» takes a word back, «Read again»
   *  reads the list anew. A press that starts a reading draws the block anew at once, so its own button greys while the answer is away. */
  clicked(target) {
    const press = target?.closest?.("[data-weight-endings-act]");
    if (!press) return false;
    const { weightEndingsAct: act, weightEndingsWord: word } = press.dataset;
    if (act === "fold") this.endings.toggleFold();
    else if (act === "add") { this.endings.folded = false; this.paint(); this.doc.querySelector?.(WeightEndingsView.FIELD)?.focus?.(); }
    else if (act === "remove") this.endings.remove(word);
    else if (act === "retry") { this.endings.retry(); this.paint(); }
    else return false;
    return true;
  }

  /** What is typed in the field: kept as it is, and the block is NOT drawn anew (it would take the cursor away). */
  input(target) {
    if (!target?.matches?.(WeightEndingsView.FIELD)) return false;
    this.endings.draft = String(target.value ?? "");
    return true;
  }

  /** The field sent (its button or Enter in it): the word is written whole, the page is never reloaded. */
  submitted(form) {
    if (!form?.matches?.(WeightEndingsView.FORM)) return false;
    this.endings.add();
    return true;
  }
}
