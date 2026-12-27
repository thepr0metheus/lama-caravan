// A window of /engines that writes through EngineMoves (issue #760): the builds of an engine that go to another version (EngineMoveWindow) and the old versions
// that are deleted (EngineRemoveWindow), both with a list to tick, and one version deleted (EngineVersionWindow), with none. What they share is here: the window
// itself, a row with its box, the row that ticks them all, the notes under the list, a refusal said over it, and a drawing in place that keeps the keyboard,
// the place the list is scrolled to and what is typed. The list scrolls by itself, so the
// buttons under it are always in sight. The window writes when its main button is pressed, and only then: there is no second question, so it writes what it shows.
import { AliasWindow } from "./alias-window.js";
import { EngineIdLaunchView } from "./engine-id-launch-view.js";
import { t } from "./i18n.js";
import { IsolatedWords } from "./isolated-words.js";
import { PressAnswer } from "./press-answer.js";
import { Button } from "./ui-parts.js";
import { escapeHtml, isConflict } from "./utils.js";

export class EngineTicksWindow {
  /** `ids`: EngineIds; `words`: EngineMovesWords; `closed`: called with the engine when the window goes, by any way. */
  constructor({ doc, moves, ids, words, closed }) {
    Object.assign(this, { doc, moves, ids, words, closed });
    this.win = new AliasWindow(doc);
    this.engine = ""; this.answer = null; this.drawn = ""; this.owed = "";
    // Whether the list of the window is on its way from the caravan, and the number of that reading: one that a later one overtook ends nothing.
    this.reading = false; this.token = 0;
  }

  get isOpen() { return this.win.isOpen; }

  /** The engine as it was read last; null once the caravan has no such engine. */
  get ages() { return this.moves.of(this.engine); }

  /** Whether what the window speaks of is still there. */
  get stands() { return !!this.ages; }

  get engineName() { return this.words.engineName(this.engine); }

  /** The window of `engine`. `look`: its title and the hooks of the window and its ✕, each written whole by the caller. What the window before was still reading is not
   *  this one's: its answer ends nothing here (issue #787). */
  show(engine, look) {
    this.engine = engine; this.answer = null; this.owed = ""; this.reading = false; this.token++;
    this.win.open({ ...look, cls: `engine-id-window engine-ticks-window ${look.cls || ""}`, body: this.bodyHtml(), foot: this.footHtml(),
      click: (target) => { if (target.closest?.('[data-engine-ticks="do"]')) this.pressed(); else this.rowPress?.(target); }, change: (target) => this.changed(target), input: (target) => this.typed(target),
      closed: () => this.closed(engine) });
    this.drawn = this.markup();
  }

  markup() { return this.bodyHtml() + this.footHtml(); }

  /** The window drawn anew where it says another thing by now: the list stays where it was scrolled, the keyboard on the control it was on. */
  repaint() {
    if (!this.isOpen || (this.markup() === this.drawn && !this.owed)) return;
    const at = this.doc.activeElement?.closest?.("[data-engine-ticks], [data-win-close]"), key = at ? at.dataset.engineTicks : this.owed, caret = at?.selectionStart;
    const scrolled = this.win.find("[data-engine-ticks-scroll]")?.scrollTop || 0;
    this.win.paint({ body: this.bodyHtml(), foot: this.footHtml() });
    this.drawn = this.markup();
    const list = this.win.find("[data-engine-ticks-scroll]");
    if (list) list.scrollTop = scrolled;
    // The button pressed is shut while an answer is on its way: the keyboard comes back to it if the window stays. One that is gone leaves it on the ✕.
    const waits = this.moves.busy || this.reading;
    this.owed = waits ? key : "";
    const control = key && this.win.find(`[data-engine-ticks="${CSS.escape(key)}"]`);
    if (control && !control.disabled) {
      control.focus({ preventScroll: true });
      if (key === "find") control.setSelectionRange(caret, caret);
    }
    else if (key && !waits) this.win.find("[data-win-close]").focus();
  }

  /** The main button. Where the answer that came since the window was drawn says another thing, the person sees it before anything is written by it. */
  pressed() {
    if (this.stands && this.markup() === this.drawn) void this.go(); else this.follow();
  }

  /** The answer the window stands on was read again while it is open. */
  follow() {
    if (!this.isOpen) return;
    if (this.stands) this.repaint(); else this.win.close();
  }

  typed() {}

  /** What a write came to: done, the window goes and the line says it; refused, the window stays and says why — or the line does, if the person has shut it. */
  async after(engine, { done, error }) {
    const open = this.isOpen && this.engine === engine;
    if (done && open) this.win.close();
    if (!error) return;
    if (!open) { await this.moves.refuse(engine, error); return; }
    const answer = this.answer = new PressAnswer({ error });
    if (isConflict(error)) await this.again(); else this.repaint();
    answer.settle(this.ages);
  }

  /** What the window stands on read again: when it opens, after a refusal that speaks of it. Nothing is written meanwhile by what it still shows. False where the window was
   *  opened anew meanwhile, or asked for another list: that reading ends it. */
  async again() {
    const mine = ++this.token;
    this.reading = true; this.repaint();
    await this.moves.renew();
    if (mine !== this.token) return false;
    this.reading = false; this.repaint();
    return true;
  }

  // ── what the two draw alike
  /** A row: `key` tells its box from the others and is its id for a test, `name`, `side`, each of `why` and each of `news` — which warns of nothing — are markup. */
  rowHtml({ key, ticked, off = false, name, side, lit = false, why = [], news = [], soft = false, state = "", hidden = false, action = "" }) {
    const line = (words, quiet) => `<span class="engine-ticks-why${quiet ? " is-soft" : ""}" dir="auto">${words}</span>`;
    return `<li class="engine-ticks-row${off ? " is-off" : ""}" data-t="engine-ticks-row" data-t-id="${escapeHtml(key)}"${state ? ` data-t-state="${state}"` : ""}${hidden ? " hidden" : ""}><label>`
      + `<input type="checkbox" data-engine-ticks="${escapeHtml(key)}"${ticked ? " checked" : ""}${off ? " disabled" : ""}><span class="engine-ticks-name">${name}</span>`
      + `<span class="engine-ticks-side${lit ? " is-lit" : ""}" dir="auto">${side}</span>${why.map((one) => line(one, soft)).join("")}${news.map((one) => line(one, true)).join("")}</label>${action}</li>`;
  }

  /** The row over a list that ticks all of it, whatever a search shows of it. */
  allHtml({ words, on, all }) {
    return `<div class="engine-ticks-row is-all" data-t="engine-ticks-all" data-t-state="${on === all ? "all" : on ? "some" : "none"}"><label><input type="checkbox" data-engine-ticks="all"${on === all ? " checked" : ""}>`
      + `<span class="engine-ticks-name">${escapeHtml(words)}</span><span class="engine-ticks-side" dir="auto">${escapeHtml(t("engineMoveWinOf", { n: on, all }))}</span></label></div>`;
  }

  listHtml(rows) { return `<div class="engine-ticks-list"><div class="engine-ticks-scroll" data-engine-ticks-scroll>${rows}</div></div>`; }

  /** `[words, warns]` of each note, the words as markup. */
  notesHtml(notes) {
    return `<div class="engine-ticks-notes">${notes.map(([words, warns]) => `<p${warns ? ' class="is-warn"' : ""} dir="auto" data-t="engine-ticks-note">${words}</p>`).join("")}</div>`;
  }

  /** The notes on what the caravan loses with the versions `ones`: their engine IDs with the commands, and what those start by. */
  idsNotes(ones) {
    const ids = ones.flatMap((one) => one.ids), rows = ids.map((id) => this.ids.rows.find((row) => row.rowId === id.rowId)).filter(Boolean);
    if (!ids.length) return [];
    return [IsolatedWords.html("engineRemoveWinIds", { ids: ids.map((id) => id.number) }, { n: ids.length }), ...EngineIdLaunchView.goes(rows)].map((words) => [words]);
  }

  refusalHtml() {
    return this.answer?.stands(this.ages) ? `<p class="alias-refusal" role="alert" dir="auto" data-t="engine-ticks-refusal">${escapeHtml(this.words.why(this.answer.error))}</p>` : "";
  }

  footHtml() {
    const { kind, text, ready } = this.deed();
    return new Button({ text: t("cancel"), attrs: 'dir="auto" data-win-close data-engine-ticks="cancel" data-t="engine-ticks-cancel"' }).html()
      + new Button({ kind, text, disabled: !ready || this.reading || this.moves.busy, attrs: 'dir="auto" data-engine-ticks="do" data-t="engine-ticks-do"' }).html();
  }
}
