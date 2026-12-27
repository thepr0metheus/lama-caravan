// The window «Принять команды» of an engine ID on /engines (#714, the owner's word of 2026-12-20: «Агент предлагает, я принимаю кнопкой»):
// the commands an agent offered for the ID's aliases, alias → command, each that can be written with a box, checked. «Принять» writes the
// checked ones into the dictionary of aliases, all of them or none (POST /api/engine-ids/commands/take with the digest of the rows shown);
// «Отклонить все» declines every offer that waits (…/offers/decline). The rows are the controller's (…/commands/preview, `from: "offers"`):
// a row the ID has a command for already, a row of no command and a refused one are said with their reason and cannot be chosen. When the
// offers moved while the window stood (409), the window reads them again and says so: nothing was written, and the ticks stay the person's.
import { AliasCommandText } from "./alias-command-text.js";
import { AliasRefusal, EngineIdRefusal, ReadingRefusal } from "./alias-refusal.js";
import { AliasWindow } from "./alias-window.js";
import { EngineIdLabel } from "./engine-id-label.js";
import { t } from "./i18n.js";
import { IsolatedWords } from "./isolated-words.js";
import { Button } from "./ui-parts.js";
import { escapeHtml, isConflict, toast } from "./utils.js";

export class EngineOffersWindow {
  static PREVIEW = "/api/engine-ids/commands/preview";
  static FROM = "offers";

  /** `ids`: EngineIds, which writes and reads the list again after a write. */
  constructor({ doc, ids }) {
    Object.assign(this, { doc, ids });
    this.win = new AliasWindow(doc);
    this.token = 0;
    this.number = ""; this.rowId = ""; this.rows = []; this.digest = ""; this.chosen = new Set(); this.state = "reading"; this.error = null; this.moved = false;
  }

  get isOpen() { return this.win.isOpen; }

  close() { this.win.close(); }

  /** The window of row `number`'s offers, as the row was shown: its key goes with every call, so a row made again is not written. */
  open(number) {
    const row = this.ids.row(number);
    if (!row) return undefined;
    this.number = row.number; this.rowId = row.rowId || ""; this.moved = false;
    this.win.open({ title: t("engineOffersTitle", { id: new EngineIdLabel(row).text }), hook: "engine-offers", closeHook: "engine-offers-close",
      cls: "engine-id-window engine-offers-window", body: this.bodyHtml(), foot: this.footHtml(),
      click: (target) => this.clicked(target), change: (target) => this.toggled(target) });
    return this.read();
  }

  /** The rows as the controller builds them now, each ready one checked. `kept`: after a refusal, what was checked, each with the command it was checked at: only that
   *  stands, and what the person emptied, what is offered anew and what is another command by now wait for theirs. */
  async read(kept = null) {
    const mine = ++this.token;
    this.state = "reading"; this.error = null; this.repaint();
    try {
      const shown = await this.ids.call(EngineOffersWindow.PREVIEW, { method: "POST", body: { number: this.number, rowId: this.rowId, from: EngineOffersWindow.FROM } });
      if (mine !== this.token) return;
      this.rows = Array.isArray(shown?.rows) ? shown.rows : [];
      this.digest = String(shown?.digest || "");
      const checked = (row) => (kept ? kept.get(row.alias) === JSON.stringify(row.source) : row.checked === true);
      this.chosen = new Set(this.rows.filter((row) => row.status === "ready" && checked(row)).map((row) => row.alias));
      this.state = "read";
    } catch (error) {
      if (mine !== this.token) return;
      this.state = "failed"; this.error = error;
    }
    this.repaint();
  }

  toggled(target) {
    const alias = target?.dataset?.engineOffersAlias;
    if (!alias) return;
    if (target.checked) this.chosen.add(alias); else this.chosen.delete(alias);
    this.win.paint({ foot: this.footHtml() });
  }

  clicked(target) {
    const act = target.closest?.("[data-engine-offers-act]")?.dataset?.engineOffersAct;
    if (act === "take") return this.take();
    if (act === "decline") return this.decline();
    return undefined;
  }

  /** The checked rows written, in the order shown, with the digest of the rows shown. */
  async take() {
    const aliases = this.rows.map((row) => row.alias).filter((alias) => this.chosen.has(alias));
    return this.write("commands/take", { number: this.number, rowId: this.rowId, from: EngineOffersWindow.FROM, aliases, digest: this.digest });
  }

  decline() { return this.write("offers/decline", { number: this.number, rowId: this.rowId }); }

  /** A write the window that stands asks for. Done, it closes; a conflict reads the rows again and says the data changed; another refusal stays in the window. Once the
   *  person shut it, a late answer touches no window opened since, and the page says the refusal (issue #787). */
  async write(path, body) {
    const { dialog } = this.win, { done, error } = await this.ids.write(path, body);
    if (this.win.dialog !== dialog) { if (error) toast(new EngineIdRefusal(error).words); return; }
    if (done) { this.win.close(); return; }
    if (isConflict(error)) {
      this.moved = true;
      await this.read(new Map(this.rows.filter((row) => this.chosen.has(row.alias)).map((row) => [row.alias, JSON.stringify(row.source)])));
      return;
    }
    this.error = error; this.repaint();
  }

  repaint() { this.win.paint({ body: this.bodyHtml(), foot: this.footHtml() }); }

  /** A command in the dictionary's form as one line: a switch by its two lines, a list with its choices. */
  static commandText(command) {
    if (!command) return "";
    if (Array.isArray(command.on)) {
      const off = command.off?.length ? AliasCommandText.join(command.off) : t("engineOffersNothing");
      return `${t("engineOffersOn")} ${AliasCommandText.join(command.on)} · ${t("engineOffersOff")} ${off}`;
    }
    const line = AliasCommandText.join(command.words || []);
    return command.choices?.length ? `${line} (${command.choices.join(", ")})` : line;
  }

  static commandHtml(command) { return `<code dir="ltr">${escapeHtml(EngineOffersWindow.commandText(command))}</code>`; }

  /** A command's variants by place, every place said, the one it has no command for too: the person takes the command whole, and two
   *  commands that differ only there look different (review I3 of !1205). A command with no places says nothing more. */
  static placesHtml(command) {
    if (!command?.places) return "";
    const rows = AliasCommandText.PLACES.map(({ place, word, key }) => {
      const words = command.places[place];
      const said = words?.length ? `<code>${escapeHtml(AliasCommandText.join(words))}</code>`
        : `<span class="engine-offers-none" dir="auto">${escapeHtml(t("engineOffersPlaceNone"))}</span>`;
      return `<div><span class="engine-offers-place" dir="auto">${escapeHtml(key ? t(key) : word)}</span> ${said}</div>`;
    }).join("");
    return `<div class="engine-offers-places">${rows}</div>`;
  }

  rowHtml(row) {
    const alias = escapeHtml(row.alias), ready = row.status === "ready";
    const box = ready ? `<input type="checkbox" data-engine-offers-alias="${alias}" data-t="engine-offers-check" data-t-id="${alias}"${this.chosen.has(row.alias) ? " checked" : ""}>`
      : `<span class="engine-offers-nobox" aria-hidden="true">—</span>`;
    const command = row.source ? EngineOffersWindow.commandHtml(row.source) : "";
    let why = "";
    if (row.status === "none") why = `<span class="engine-offers-why" dir="auto">${IsolatedWords.html("engineOffersNone", { words: row.none || "" })}</span>`;
    else if (row.status === "exists") why = `<span class="engine-offers-why" dir="auto">${escapeHtml(t("engineOffersExists"))} ${EngineOffersWindow.commandHtml(row.target)}</span>`
      + EngineOffersWindow.placesHtml(row.target);
    else if (row.status === "refused") why = new AliasRefusal(row.refusal || "").html('data-t="engine-offers-refusal"');
    return `<li class="engine-offers-row${ready ? "" : " is-off"}" data-t="engine-offers-row" data-t-id="${alias}" data-t-state="${escapeHtml(row.status)}">`
      + `<label>${box}<span class="engine-offers-name">${escapeHtml(row.name || row.alias)}</span>${command ? `<span class="engine-offers-arrow" aria-hidden="true">→</span>${command}` : ""}</label>${EngineOffersWindow.placesHtml(row.source)}${why}</li>`;
  }

  bodyHtml() {
    const moved = this.moved ? `<p class="engine-offers-moved" role="alert" dir="auto" data-t="engine-offers-changed">${escapeHtml(t("engineOffersChanged"))}</p>` : "";
    if (this.state === "reading") return `${moved}<p class="engine-id-note" dir="auto" data-t="engine-offers-reading">${escapeHtml(t("engineOffersReading"))}</p>`;
    if (this.state === "failed") return `${moved}${new ReadingRefusal(this.error).html('data-t="engine-offers-refusal"')}`;
    const refused = this.error ? new EngineIdRefusal(this.error).html('data-t="engine-offers-refusal"') : "";
    if (!this.rows.length) return `${moved}${refused}<p class="engine-id-note" dir="auto" data-t="engine-offers-empty">${escapeHtml(t("engineOffersEmpty"))}</p>`;
    return `${moved}${refused}<ul class="engine-offers-list" data-t="engine-offers-list">${this.rows.map((row) => this.rowHtml(row)).join("")}</ul>`;
  }

  footHtml() {
    const busy = !!this.ids.busy || this.state !== "read";
    return new Button({ kind: "plain", text: t("engineOffersDecline"), attrs: 'dir="auto" data-engine-offers-act="decline" data-t="engine-offers-decline"', disabled: busy || !this.rows.length }).html()
      + new Button({ kind: "main", text: t("engineOffersTake"), attrs: 'dir="auto" data-engine-offers-act="take" data-t="engine-offers-take"', disabled: busy || !this.chosen.size }).html();
  }
}
