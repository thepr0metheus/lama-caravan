import { ModelAdvicePlaces } from "./build-values.js";
import { CellLines } from "./cell-lines.js";
import { EngineWords } from "./engine-words.js";
import { lang, t } from "./i18n.js";
import { IsolatedWords } from "./isolated-words.js";
import { LaunchFlags } from "./launch-flags.js";
import { LaunchLine } from "./launch-line.js";
import { PathLine } from "./launch-path-line.js";
import { LaunchRows } from "./launch-rows.js";
import { LaunchSetNames } from "./launch-set-names.js";
import { SetOnEngine } from "./launch-sets.js";
import { SettingsBar } from "./settings-bar.js";
import { SettingsCommand } from "./settings-command.js";
import { SETTINGS_FIT } from "./settings-fit.js";
import { SettingsHead } from "./settings-head.js";
import { SettingsMain } from "./settings-main.js";
import { SetTiles } from "./settings-set-tiles.js";
import { SettingsTable } from "./settings-table.js";
import { escapeHtml } from "./utils.js";

// What the «Settings» step of a new build shows (issue #752, the owner's choice of 2026-12-22, «5 · Пульт в строках»): the row of facts — the set it is taken
// from, with how many values it starts and whose they are, the memory it is held to — with the search and what may be done; one card with the line about
// the whole step, the sets as tiles, the table of the settings by where each value came from; as the card's last part the launch command; and, after a
// change, the bar under it. The parts are the ones the step of a saved assembly is made of (settings-*.js, cell-settings-step.js); what stands in them is read
// off the build window (launch-rows.js, launch-line.js). The presses are the panel's (launch-settings.js).
export class LaunchSettingsStep {
  /** The names the tests find the parts of the step by (docs/testability.md), with the ID of a setting where a part is of one. */
  static HOOKS = { row: "machine-build-alias", group: "machine-build-group", control: "machine-build-setting", missed: "machine-build-missed", tab: "machine-build-settings-tab", query: "machine-build-query",
                   line: "machine-build-command", star: "machine-build-star", flags: "machine-build-flags", unsent: "machine-build-not-sent" };

  /** `panel`: the step's presses (launch-settings.js), with the build window it is of, how the person has the table open, and what the controller says. */
  constructor(panel) {
    const { builder, view } = panel;
    Object.assign(this, { panel, builder, view, aliases: builder.launchAliases(), launch: builder.launch(), open: builder.editable(), admin: !!panel.deps.admin?.() });
    view.tab ||= "set";
    this.said = panel.line.said(this.launch);
    this.at = new LaunchRows(builder, { line: (id) => CellLines.of(this.said, id), editable: this.open });
  }

  /** The settings there are to set: none on an engine ID that starts from its fields, and while the aliases are not read. */
  get rows() { return this.aliases?.fromCommands ? this.at.rows : []; }

  get engine() { return EngineWords.label(this.builder.row(this.builder.runner), lang, t) || this.builder.runner; }

  html() {
    const { rows, view } = this, table = rows.length ? { view, total: rows.length, sources: true, hooks: this.hooks } : null;
    return `<section class="${SETTINGS_FIT.roomClass}" data-setting-room data-launch-settings data-t="machine-build-settings" data-t-state="${this.open ? "open" : "shut"}">${SettingsHead.html({ facts: this.facts, table, acts: this.acts })}`
      + `<div class="setting-card">${this.saysHtml()}<div class="setting-list" data-setting-list>${this.listHtml()}</div>${this.commandHtml()}</div></section>`;
  }

  /** The attributes the panel hears the controls of the table by, and the tests find them by. */
  get hooks() {
    const H = LaunchSettingsStep.HOOKS, id = escapeHtml, named = (hook, one) => `data-t="${hook}" data-t-id="${id(one)}"`;
    return {
      row: (one) => `data-launch-field="${id(one.id)}" ${named(H.row, one.id)} data-t-state="${one.state}"`,
      group: (one) => named(H.group, one),
      control: (one) => `id="lv-${id(one)}" data-launch-value="${id(one)}" ${named(H.control, one)}`,
      word: (one, word) => `data-launch-set="${id(one)}" data-launch-word="${id(word)}"`,
      advice: () => "",   // a new build has the maker's numbers as a set, and none beside a field
      missed: (one) => named(H.missed, one),
      tab: (one) => named(H.tab, one),
      find: () => `id="lv-query" data-t="${H.query}"`,
      line: (state) => `data-t="${H.line}" data-t-state="${state}"`,
      warning: (hook) => `data-t="${hook}"`,
      add: "data-launch-catalog",
    };
  }

  // ── over the card ───────────────────────────────────────────────────────────────────────────────────

  get facts() {
    const { builder, launch, panel } = this;
    if (!builder.runner) return [this.setFact];
    const { state, text, tip } = this.aliases ? panel.line.ceiling(launch) : { state: "unread", text: t(builder.aliasesRead().asking ? "launchCeilingAsks" : "launchCeilingUnknown"), tip: this.unread };
    return [this.setFact, this.startsFact, { id: "ceiling", word: t("launchCeiling"), text, tip, state: state === "ceiling" ? "known" : state }];
  }

  /** Why there are no aliases yet: without them there is no launch to ask the controller of, whatever is picked. */
  get unread() { return this.builder.aliasesRead().unreadWords(); }

  /** The set the launch is taken from. A long name goes to its end under the mouse, as on its tile. */
  get setFact() {
    const { builder } = this, card = builder.held.params, name = LaunchSetNames.of(card, builder), base = card?.source === "draft" ? builder.draft.base().card : null;
    if (!card) return { id: "set", word: t("bvSet"), text: t("launchNotPicked"), state: "none" };
    return { id: "set", word: t("bvSet"), text: name, html: `<span class="set-fact">${PathLine.html(name)}</span>`, state: "known",
             tip: base ? IsolatedWords.text("launchDraftTip", { name: LaunchSetNames.of(base, builder) }) : name };
  }

  /** How many values the launch starts with, whose they are, and how many of the set's do not go. Nothing is counted where no value of an alias goes at all,
   *  or nobody knows which do. */
  get startsFact() {
    if (!this.aliases?.fromCommands) return null;
    const { counts: { edit, set, caravan }, lost } = this.at, n = edit + set + caravan, missed = lost.length ? t("launchNotIn", { n: lost.length }) : "";
    const words = n ? t("launchStartsCount", { n }) : t("launchStartsAlone");
    const whose = [["launchOfSet", set], ["launchOfYou", edit], ["launchOfCaravan", caravan]].filter(([, of]) => of).map(([key, of]) => t(key, { n: of })).join(", ");
    return { id: "starts", word: t(n ? "launchStartsWith" : "launchStarts"), text: [words, missed].filter(Boolean).join(" · "), state: n ? "known" : "none", tip: whose || t("launchNoValues"),
             html: missed && `<bdi>${escapeHtml(words)}</bdi> <span class="setting-fact-more">· ${escapeHtml(missed)}</span>` };
  }

  /** What is done with the settings as a whole; none of it while they are only read. «Clear the pick» never goes, so that the search keeps its place. */
  get acts() {
    const { admin, builder, open } = this;
    if (!open || !builder.runner) return [];
    return [
      ...(admin ? [SettingsHead.saveSet({ attrs: 'data-launch-save data-t="machine-build-save-set"', shut: !this.saves }),
                   SettingsHead.act({ icon: "add", word: t("launchNewSet"), attrs: 'data-launch-new data-t="machine-build-new-set"' })] : []),
      SettingsHead.act({ icon: "close", word: t("machineBuildEmptyIt"), attrs: 'data-build-empty="params" data-machine-own data-t="machine-build-empty" data-t-id="params"', shut: !builder.picked.params }),
    ];
  }

  /** Whether there is a set to save: a value of the set or of the person, and none of them wrong. */
  get saves() { return !this.at.wrong && Object.values(this.builder.application().values).some((value) => !SetOnEngine.empty(value)); }

  // ── the card's first line ───────────────────────────────────────────────────────────────────────────

  /** What is said of the step as a whole, first of all: that no engine is picked, and then nothing else; why nothing may be changed; what the model's own code
   *  asks for; that the engine starts its builds by their fields; and what became of the saved sets. */
  saysHtml() {
    const { aliases, builder, open } = this, say = SettingsHead.sayHtml;
    if (!builder.runner) {
      return say({ icon: "info", words: t("machineBuildEngineFirst"), attrs: 'data-t="machine-build-none" data-t-id="params"',
        act: SettingsHead.pressHtml('data-build-step="engine" data-t="machine-build-to-engine"', t("launchToEngine")) });
    }
    return [
      open ? "" : say({ icon: "locked", words: t(builder.starting() ? "bvShutStart" : "launchFixedHere"), attrs: 'data-t="machine-build-locked"' }),
      this.codeHtml(),
      aliases && !aliases.fromCommands ? say({ icon: "info", words: t("bvEngineFields", { engine: this.engine }) }) : "",
      this.setsHtml(),
    ].join("");
  }

  /** What the model's own code asks of the launch; the press where an alias of the engine ID holds the trust. */
  codeHtml() {
    const { trust } = this.builder, holder = this.open ? trust.holder() : null;
    return SettingsHead.codeHtml(trust.code(), this.engine, { press: holder ? `data-launch-trust="${escapeHtml(holder.id)}" data-t="machine-build-trust-code"` : "", attrs: 'data-t="machine-build-model-code"' });
  }

  /** The saved sets are being read, or could not be; some of them could not. While they are read again the tiles stand, and nothing is said. */
  setsHtml() {
    const { builder } = this, { read } = builder;
    if (read !== "read" && builder.setsKnown) return "";
    return builder.setsWords().map((words, at) => SettingsHead.sayHtml({ tone: read === "" || read === "asking" ? "" : "warn", icon: read === "" || read === "asking" ? "info" : "warn", words,
      attrs: `data-t="machine-build-none" data-t-id="params${at ? `-${at}` : ""}"`, act: read === "read" ? "" : LaunchSettingsStep.retryHtml("ui-btn setting-say-press") })).join("");
  }

  static retryHtml(cls) { return `<button type="button" class="${cls}" data-launch-retry data-t="machine-build-retry">${escapeHtml(t("cloudTryAgain"))}</button>`; }

  // ── what scrolls ────────────────────────────────────────────────────────────────────────────────────

  get main() { return new SettingsMain(this.aliases, (id) => !!this.builder.favorites()?.has(id)); }

  listHtml() {
    const { admin, aliases, at, builder, open, rows, view } = this, say = (words, act = "") => `<p class="setting-nothing" role="status">${escapeHtml(words)}${act ? ` ${act}` : ""}</p>`;
    if (!builder.runner) return "";
    if (!aliases) return say(this.unread, LaunchSettingsStep.retryHtml("setting-press"));
    const tiles = new SetTiles(builder).html();
    const table = new SettingsTable({ rows, main: this.main, view, catalog: aliases.catalog, sources: true, lost: at.lost, unplaced: this.unplaced,
      lists: SETTINGS_FIT.lists, star: (row) => this.starHtml(row), hooks: this.hooks, adds: admin && open, key: LaunchLine.KEY, number: aliases.number, trained: builder.trainedWindow() });
    if (rows.length) return tiles + table.html();
    return tiles + (aliases.fromCommands ? table.noneHtml(this.engine) : "") + table.missedHtml("lost", "bvGroupLost", at.lost);
  }

  starHtml({ id, alias }) {
    return this.builder.favorites()?.star(id, "data-launch-star", this.admin, `data-t="${LaunchSettingsStep.HOOKS.star}" data-t-id="${escapeHtml(id)}"`, { tip: t("bvStarTip"), label: `${t("bvStar")}: ${alias.name}` }) || "";
  }

  /** The maker's flags no setting of the engine ID takes, while the maker's set stands, or a draft of it. */
  get unplaced() {
    const { builder } = this, { params: card } = builder.held, maker = card?.source === "draft" ? builder.draft.base().card : card;
    const set = maker?.source === "maker" ? builder.cards("params").find((one) => one.source === "maker") : null;
    return set ? set.skipped.map((one) => ({ name: one.words[0], value: one.words.slice(1).join(" "), why: ModelAdvicePlaces.why(one, set.engineId) })) : [];
  }

  // ── the card's last part, and the bar under the card ────────────────────────────────────────────────

  commandHtml() {
    const { aliases, at, builder, launch, said, view } = this, H = LaunchSettingsStep.HOOKS;
    if (!builder.runner) return "";
    const flags = new LaunchFlags(builder, at.rows), warnings = [...(flags.warning ? [{ words: flags.warning, state: H.flags }] : []), ...this.panel.line.unsent(launch).map((words) => ({ words, state: H.unsent }))];
    return new SettingsCommand({ said, open: view.command, fresh: at.changed.length > 0, gap: launch ? CellLines.gap(said) : aliases ? t("machineBuildNeeds") : this.unread, warnings, aside: flags.source, hooks: this.hooks }).html();
  }

  /** What the person changed over the set, and what may be done with it: the launch takes it as it is, so it is not «not applied» as over a saved assembly. A
   *  value that is not taken is said here too, for its row may be scrolled away. "" while nothing is changed: no bar, and no room kept for it. */
  footHtml() {
    const { admin, at: { changed, wrong }, builder, open } = this;
    if (!open || !changed.length) return "";
    const named = this.main.inOrder(changed), refused = named.find((row) => row.refusal);
    const said = SettingsBar.names(refused ? "launchDirtyWrong" : "launchDirty", named.map((row) => row.alias.name),
      { why: refused ? SettingsBar.reason(refused, named.length) : "", then: builder.preferences.state === "failed" ? t("launchPreferencesFailed") : "" });
    return SettingsBar.barHtml(said, `data-t="machine-build-dirty" data-t-state="${wrong ? "refused" : "dirty"}"`, SettingsBar.buttonHtml("cwDirtyDiscard", 'data-launch-undo data-t="machine-build-undo"')
      + (admin ? SettingsBar.buttonHtml("bvSaveSet", 'data-launch-save data-t="machine-build-save-changed"', { main: true, shut: !!wrong }) : ""));
  }
}
