import { CellLines } from "./cell-lines.js";
import { CellSettings } from "./cell-settings.js";
import { BuildEdit } from "./build-edit.js";
import { ModelAdvicePlaces } from "./build-values.js";
import { t } from "./i18n.js";
import { SavedNow } from "./saved-now.js";
import { SettingsCommand } from "./settings-command.js";
import { SETTINGS_FIT } from "./settings-fit.js";
import { SettingsHead } from "./settings-head.js";
import { SettingsMain } from "./settings-main.js";
import { SettingsTable } from "./settings-table.js";
import { TrainPlaces } from "./train-places.js";
import { Icon } from "./ui-parts.js";
import { escapeHtml } from "./utils.js";

// What the «Settings» step of a saved assembly shows (issue #752, the owner's choice of 2026-12-22, «5 · Пульт в строках»): the row of facts with the
// search and what may be done; one card with the line about the whole step, the table of the settings and the details of the build; and as the card's last
// part the launch command. The parts are the ones the step of a new assembly is made of (settings-*.js); what they are told here is read from the tab
// (cell-settings.js), which holds the form, the edits and the presses. Under the card stands the bar of what is not applied (settings-bar.js).
export class CellSettingsStep {
  constructor(tab, key) {
    this.tab = tab;
    this.key = String(key);
    this.k = escapeHtml(this.key);
    this.cell = tab.cells.get(this.key) || {};
    this.reading = tab.aliases.data ? tab.reading(this.key) : null;
    this.view = tab.viewOf(this.key);
    this.held = tab.holds(this.key);
    // Whether the settings may be edited now: the form holds this build, and nothing is happening to it.
    this.open = this.held && !this.cell.shut;
    this.half = tab.half(this.key);
  }

  /** The room of the step, whole. */
  html() {
    const H = CellSettings.HOOKS;
    if (this.reading && this.half === "values") this.view.settle(this.rows, this.main);
    return `<section class="${SETTINGS_FIT.roomClass}" data-setting-room data-cell-settings-view="${this.k}" data-t="${H.view}" data-t-id="${this.k}"`
      + ` data-t-state="${this.held ? "open" : "idle"}" data-cws-half="${this.half}">${this.headHtml()}`
      + `<div class="setting-card">${this.half === "fields" ? this.backHtml() : this.saysHtml()}`
      + `<div class="setting-list" data-setting-list>${this.half === "fields" ? "" : `${this.pickerHtml()}${this.tableHtml()}${this.detailsHtml()}`}`
      + `<div class="cws-engine" id="${escapeHtml(CellSettings.engineHost(this.key))}" data-in-place="engine" data-in-place-kept data-t="${H.fieldsHost}"`
      + ` data-t-id="${this.k}" data-t-state="${this.half === "fields" ? "open" : "idle"}"></div></div>${this.commandHtml()}</div>`
      + `${this.tab.hideHtml(this.key, this.reading)}</section>`;
  }

  get rows() { return this.reading?.rows || []; }

  get main() { return new SettingsMain(this.reading.values, (id) => !!this.tab.favorites?.has(id)); }

  /** The settings `ids` in the order of their rows, for the bar under the table, which names the first of them; one with no row here comes last. */
  inOrder(ids) {
    const rows = this.rows.filter((row) => ids.includes(row.id));
    return rows.length ? [...new Set([...this.main.inOrder(rows).map((row) => row.id), ...ids])] : ids;
  }

  /** The names of what differs in the build as the operator knows them: the engine ID picked (`id`, null for none), by its words and number (the engine it
   *  brings is said by it, not by RUNNER); the build put onto values; a value by its alias's name; a field by its own; the card of a part; the cache switch. */
  named({ id = null, onto = false, values = [], fields = [], places = [], cache = false }) {
    const catalog = this.tab.catalogOfAliases();
    const names = id === null ? [] : [`${t("bvEngineId")} ${id}`.trim()];
    if (onto) names.push(t("bvOntoValues"));
    for (const one of this.inOrder(values)) names.push(catalog?.alias(one)?.name || one);
    for (const field of fields) {
      if (id !== null && field === "RUNNER") continue;
      if (!names.includes(field)) names.push(field);
    }
    for (const part of places) names.push(`${t("pathNodePlace")} · ${part === "projector" ? t("partProjector") : t("partDraft")}`);
    if (cache) names.push(t("cacheModelsTitle"));
    return names;
  }

  /** What is not applied. */
  changedNames() {
    const { tab } = this, { mine, now } = tab.edit;
    return this.named({ id: tab.idChanged() ? now.engineId : null, onto: tab.ontoValues(), values: BuildEdit.changed(tab.from, now.values), fields: tab.dirty(),
      places: tab.edit.removedPlaces(), cache: mine.cache });
  }

  /** What somebody else changed in the build the form holds: `was`, the record its words were typed over, and `is`, the one saved now (issue #787). */
  changedBetween(was, is) {
    const { fields, values, basis, id, cache } = BuildEdit.between(was, is), layout = ({ config }) => config[TrainPlaces.KEY];
    return this.named({ id: id ? is.engineId : null, onto: basis && is.values !== null, values, fields: fields.filter((field) => field !== TrainPlaces.KEY),
      places: BuildEdit.changed(layout(was), layout(is)), cache });
  }

  /** The attributes the tab hears the controls of the table by, and the tests find them by. */
  get hooks() {
    const H = CellSettings.HOOKS, { k } = this, id = escapeHtml, row = (hook, one) => `data-t="${hook}" data-t-id="${k}:${id(one)}"`;
    return {
      row: (one) => `data-cw-alias="${id(one.id)}" ${row(H.alias, one.id)} data-t-state="${one.state}"`,
      group: (one) => row(H.group, one),
      control: (one) => `id="bv-${id(one)}" data-cell-settings-value="${id(one)}"`,
      word: (one, word) => `data-cell-settings-value="${id(one)}" data-cell-settings-word="${id(word)}"`,
      advice: (one) => `data-cell-settings-advice="${id(one)}" ${row(H.advice, one)}`,
      missed: () => `data-t="${H.unplaced}" data-t-id="${k}" data-t-state="unknown"`,
      tab: (one) => row(H.tab, one),
      find: () => `id="cws-query" data-t="${H.query}" data-t-id="${k}"`,
      line: (state) => `data-t="${H.line}" data-t-id="${k}" data-t-state="${state}"`,
    };
  }

  // ── over the card ───────────────────────────────────────────────────────────────────────────────────

  headHtml() {
    const { rows, reading, half } = this;
    return SettingsHead.html({ facts: [this.idFact(), ...(reading ? [SettingsHead.setFact(rows.filter((row) => row.set).length, rows.length), SettingsHead.adviceFact(rows)] : [])],
      table: rows.length && half === "values" ? { view: this.view, total: rows.length, sources: false, hooks: this.hooks } : null, acts: this.acts() });
  }

  /** The engine ID the build is on, by its number, its engine and its version; pressed, it opens the list of the IDs a build may be put on. A build of a
   *  command of its own has none. */
  idFact() {
    const { k, open, reading, tab } = this, row = reading?.values.row, words = row ? CellSettings.engineWords(row) : this.cell.engineId || "—";
    const said = `<bdi>${escapeHtml(words)}</bdi>`, picks = open && !!reading && (!!row || !!tab.recovery), listed = tab.picking && this.held && this.half === "values";
    const press = `<button type="button" class="setting-id" data-cell-settings-picker="${k}" data-t="${CellSettings.HOOKS.engineId}" data-t-id="${k}" data-t-state="${listed ? "open" : "closed"}"`
      + ` aria-expanded="${listed}" title="${escapeHtml(t("bvIdPickTip"))}">${said}${Icon.svg("down", 12)}</button>`;
    return { id: "engine-id", word: t("bvEngineId"), text: words, html: picks ? press : said, state: row ? "known" : "none" };
  }

  /** What is done with the settings as a whole; none of it while they are only read. Where there are none, none are saved, and the way to make one stands
   *  beside the words that say so (`SettingsTable.noneHtml`). */
  acts() {
    const { tab, k, open } = this, H = CellSettings.HOOKS, admin = tab.admin() && this.rows.length > 0;
    if (!open) return [];
    return [
      admin && tab.editor ? SettingsHead.saveSet({ attrs: `data-cell-settings-save-set="${k}" data-t="${H.saveSet}" data-t-id="${k}"` }) : "",
      admin ? SettingsHead.act({ icon: "add", word: t("bvAddAlias"), tip: t("bvAddAliasTip"), href: "/params", attrs: `data-t="${H.add}" data-t-id="${k}"` }) : "",
      this.half === "values" ? SettingsHead.act({ icon: "settings", word: t("bvServiceHead"), tip: t("bvFieldsNow"), attrs: `data-cell-settings-fields="${k}" data-t="${H.fields}" data-t-id="${k}" data-t-state="idle"` }) : "",
    ].filter(Boolean);
  }

  // ── the card's first line ───────────────────────────────────────────────────────────────────────────

  /** What is said of the step as a whole, first of all: why nothing may be changed, that the settings are only read here, that the build starts by its
   *  fields; what the model's own code asks for; and that somebody else put the build on another engine ID while this one was picked. */
  saysHtml() {
    const { cell, held, k, reading } = this, H = CellSettings.HOOKS, met = reading?.met.id ?? null;
    const lines = [];
    if (cell.shut) lines.push(SettingsHead.sayHtml({ icon: "locked", words: t(cell.shut), attrs: `data-t="${H.shut}" data-t-id="${k}" data-t-state="${escapeHtml(cell.shut)}"` }));
    const state = this.tab.draftState(this.key, reading), fields = state === "fields";
    if (!held && !cell.shut) {
      lines.push(SettingsHead.sayHtml({ icon: fields ? "warn" : "locked", tone: fields ? "warn" : "", words: t(fields ? "bvOnFields" : "bvIdle"),
        act: SettingsHead.pressHtml(`data-cell-settings-open="${k}" data-t="${H.open}" data-t-id="${k}"`, t("cwSetOpen")) }));
    } else if (fields) lines.push(SettingsHead.sayHtml({ icon: "warn", tone: "warn", words: t("bvOnFieldsShut") }));
    if (state !== "none" && !fields) lines.push(this.draftHtml(state));
    if (reading) lines.push(this.codeHtml());
    if (met !== null) lines.push(`<div class="setting-say is-warn"><div>${Icon.svg("warn", 15)}<span>${escapeHtml(t("bvEngineId"))}: ${SavedNow.html(this.key, "engine-id", SavedNow.words(met))}</span></div></div>`);
    return lines.join("");
  }

  /** What the model's own code asks of the build; the press where the build can say the trust: by an alias, or, on its fields, by the field. */
  codeHtml() {
    const { reading, open, k } = this, says = !reading.held || !!CellSettings.trustOf(reading);
    return SettingsHead.codeHtml(CellSettings.codeOf(reading), CellSettings.engineName(reading.engine),
      { press: open && says ? `data-cell-settings-trust="${k}" data-t="${CellSettings.HOOKS.trust}" data-t-id="${k}"` : "", attrs: `data-t="${CellSettings.HOOKS.code}" data-t-id="${k}"` });
  }

  /** The line of a build that keeps no values (`draftState`): its engine starts every build by its fields, or it is still on them — then what they say, why
   *  the caravan left it there, and the press that puts it onto these values. */
  draftHtml(state) {
    const { k, open } = this, { draft } = this.tab;
    const why = draft.reasons.length ? `<p>${escapeHtml(t("bvDraftWhy"))}</p><ul>${draft.reasons.map((one) => `<li>${escapeHtml(one)}</li>`).join("")}</ul>` : "";
    const said = {
      engine: () => ({ icon: "info", words: t("bvEngineFields", { engine: CellSettings.engineName(this.reading.engine) }) }),
      asking: () => ({ tone: "warn", icon: "warn", words: t("bvDraftAsking") }),
      failed: () => ({ tone: "warn", icon: "warn", words: t("bvDraftFailed", { error: draft.error || "—" }), act: SettingsHead.pressHtml(`data-cell-settings-draft-retry="${k}"`, t("cloudTryAgain")) }),
      ready: () => ({ tone: "warn", icon: "warn", words: t("bvDraftReady"), more: why || `<p>${escapeHtml(t("bvDraftSame"))}</p>`,
                      act: open ? SettingsHead.pressHtml(`data-cell-settings-draft-take="${k}"`, t("bvDraftTake")) : "" }),
      taken: () => ({ icon: "done", words: t("bvDraftTaken"), more: why }),
    }[state]();
    return SettingsHead.sayHtml({ ...said, attrs: `data-t="${CellSettings.HOOKS.draft}" data-t-id="${k}" data-t-state="${state}"` });
  }

  /** Over the service fields, which stand in the table's place: the way back to it. */
  backHtml() {
    const { k } = this, H = CellSettings.HOOKS;
    return `<div class="setting-back"><button type="button" class="ui-btn" data-cell-settings-fields="${k}" data-t="${H.fields}" data-t-id="${k}" data-t-state="open">`
      + `${Icon.svg("back", 14)}<span>${escapeHtml(t("bvFieldsClose", { n: this.rows.length }))}</span></button><b>${escapeHtml(t("bvFieldsNow"))}</b></div>`;
  }

  // ── what scrolls ────────────────────────────────────────────────────────────────────────────────────

  /** The list of the engine IDs the build may be put on, and what the one tried would change, over the table. */
  pickerHtml() { return this.open && this.reading && this.tab.picking ? `<div class="setting-picker" data-in-place="picker">${this.tab.pickerHtml(this.key, this.reading)}</div>` : ""; }

  tableHtml() {
    const { reading, tab, k, open } = this;
    const say = (words, act = "") => `<p class="setting-nothing" role="status">${escapeHtml(words)}${act ? ` ${act}` : ""}</p>`;
    if (!reading) {
      return tab.aliasAsk || !tab.aliases.data && tab.aliases.asking ? say(t("bvCatalogReading"))
        : say(t("bvCatalogUnread"), `<button type="button" class="setting-press" data-cell-settings-retry="${k}">${escapeHtml(t("cloudTryAgain"))}</button>`);
    }
    const engine = CellSettings.engineName(reading.engine || this.cell.engine), adds = open && tab.admin();
    const table = new SettingsTable({ rows: reading.rows, main: this.main, view: this.view, catalog: reading.catalog, lists: SETTINGS_FIT.lists, hooks: this.hooks, adds,
      star: (row) => tab.starHtml(this.key, row), key: this.key, number: reading.number, trained: reading.window, unplaced: this.unplaced });
    if (reading.rows.length) return table.html();
    return (reading.number ? table.noneHtml(engine) : say(t("bvNoIds", { engine }))) + table.missedHtml("unplaced", "bvGroupUnplaced", table.unplaced);
  }

  /** The model's advice no setting of the engine ID takes: its flag, its value and why. */
  get unplaced() {
    const { reading } = this;
    return reading.advice.unplaced.map((one) => ({ name: one.words[0], value: one.words.slice(1).join(" "), why: ModelAdvicePlaces.why(one, reading.number) }));
  }

  /** One detail of a build, `{ id, word, html, changed }`: `changed` — it holds words typed and not saved, and says so. */
  static detailHtml({ id, word, html, changed }) {
    return `<div${changed ? ' class="is-changed"' : ""} data-in-place="${id}"><dt>${CellSettingsStep.namedHtml(word, changed)}</dt><dd>${html}</dd></div>`;
  }

  static namedHtml(word, changed) { return escapeHtml(changed ? `${word} ${t("cmdNotSavedYet")}` : word); }

  /** The details of the build, folded: its state, the set its values were taken from, its note and the comment of its model. Folded, they still say that one
   *  of them is not saved. */
  detailsHtml() {
    const { view, k } = this, open = view.details, rows = [...(this.cell.details || [])];
    const set = this.tab.provenanceHtml(this.key);
    if (set) rows.splice(1, 0, { id: "set", word: t("bvSet"), html: set });
    if (!rows.length || view.searched) return "";
    const name = CellSettingsStep.namedHtml(t("bvDetails"), !open && rows.some((row) => row.changed));
    const head = `<button type="button" class="setting-fold" data-setting-fold="details" aria-expanded="${open}">${name}${Icon.svg(open ? "up" : "down", 11)}</button>`;
    return `<section class="setting-group is-details" role="group" aria-label="${escapeHtml(t("bvDetails"))}" data-in-place="details" data-t="${CellSettings.HOOKS.details}" data-t-id="${k}" data-t-state="${open ? "open" : "folded"}">`
      + `<p class="setting-group-head">${head}</p>${open ? `<dl data-cell-command="${k}">${rows.map(CellSettingsStep.detailHtml).join("")}</dl>` : ""}</section>`;
  }

  // ── the card's last part ────────────────────────────────────────────────────────────────────────────

  commandHtml() {
    const { reading, tab } = this, said = tab.lineOf(this.key, reading);
    return new SettingsCommand({ said, open: this.view.command, fresh: this.held && tab.pending(), gap: CellLines.gap(said), hooks: this.hooks }).html();
  }
}
