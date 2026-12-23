import { BuildAliasValues } from "./build-values.js";
import { t } from "./i18n.js";
import { IsolatedWords } from "./isolated-words.js";
import { LaunchCards } from "./launch-cards.js";
import { PathLine } from "./launch-path-line.js";
import { LaunchSetNames } from "./launch-set-names.js";
import { SetOnEngine } from "./launch-sets.js";
import { SettingsMeaning } from "./settings-meaning.js";
import { SettingRow } from "./settings-model.js";
import { SettingNumber } from "./settings-scale.js";
import { Menu } from "./ui-parts.js";
import { escapeHtml } from "./utils.js";

// The sets a new build may be taken from, as tiles over its table (issue #752; the owner's choice of 2026-12-22, «5 · Пульт в строках»). A tile is two lines
// of one height whatever the set holds: its name (launch-set-names.js) and the main of its values, or why it cannot be taken. All of it stands in the tip.
// A press takes the set, or takes it off; a hand carries it to the path (machine-build.js `down`); its «⋯» holds what else may be done with it, which the
// panel of the step does (launch-settings.js): the window of a set, where these were buttons until #752, is gone.

/** One set on its tile. */
export class SetTile {
  /** What a tile names first of a set, in this order; the other values go after them as /params has them. */
  static FIRST = ["window", "requests", "cache", "temperature", "topP", "topK"];
  /** So many values are named all; of more, only so many, and the rest are counted. */
  static ALL = 3;
  static SOME = 2;

  /** What may be done with a set beside taking it, and its words. */
  static ACTS = { restore: "launchRestoreMaker", edit: "launchEditSet", fill: "launchFillMaker", text: "launchMakerRead", rename: "launchRename", save: "launchSaveAs", remove: "deleteAction",
                  discard: "launchForgetDraft" };
  /** Of these, what changes nothing of what everybody sees: the name one gives a set in one's own browser, the maker's words, one's own draft. */
  static OWN = ["text", "rename", "discard"];

  /** The settings that have a short name here. Any other is called by its own. */
  static get SHORT() {
    return { window: t("launchShortWindow"), requests: t("launchTileRequests"), cache: "KV", temperature: t("launchTileTemperature"), topP: "top-p", topK: "top-k", batch: "batch" };
  }

  /** `card`: a set as the build window offers it (machine-build.js `params`); `builder`: that window, whose engine ID and model take the values. */
  constructor(card, builder) {
    this.card = card;
    this.builder = builder;
  }

  /** The values of the set the launch would take, by alias ID. */
  get values() {
    const { card, builder } = this;
    return card.source === "caravan" ? LaunchCards.values(card) : builder.applySet(card).values;
  }

  /** Those values in the order of the tile: `{ name, value, plain }`, `plain` false for a switch. A value of nothing names nothing: the engine decides. */
  get rows() {
    const { builder, values } = this, aliases = builder.launchAliases();
    if (!aliases) return [];
    const kinds = new Map(Object.keys(SetTile.SHORT).flatMap((kind) => SettingsMeaning.aliasesFor(kind, aliases).map((alias) => [alias.id, kind])));
    const place = (alias) => { const at = SetTile.FIRST.indexOf(kinds.get(alias.id)); return at < 0 ? SetTile.FIRST.length : at; };
    const said = Object.keys(values).filter((id) => !SetOnEngine.empty(values[id])).map((id) => aliases.catalog.alias(id)).filter(Boolean);
    return BuildAliasValues.inOrder(aliases.catalog, said).sort((a, b) => place(a) - place(b)).map((alias) => {
      const value = BuildAliasValues.stored(values)[alias.id], row = new SettingRow({ alias, command: aliases.command(alias), value }), kind = kinds.get(alias.id);
      return { name: SetTile.SHORT[kind] || alias.name, value: kind === "window" && value === "0" ? this.window : row.words(value), plain: typeof value !== "boolean" };
    });
  }

  /** The window of 0 is the one the model was trained for: its number, where anybody knows it. */
  get window() { return SettingNumber.spaced(this.builder.trainedWindow() || "") || t("launchAuto"); }

  /** Whether the maker gives other numbers now than the ones the owner changed. */
  get warns() {
    const { card, builder } = this, now = builder.makerNow[card.model];
    return card.source === "maker" && !!card.edited && !!now && builder.constructor.setKey(card.seed) !== builder.constructor.setKey(now);
  }

  /** What stands in the second line, part by part: `{ text, html }`. A number stands apart from the word before it, for a line written from right to left. */
  get said() {
    const { card } = this, plainly = (text) => [{ text, html: escapeHtml(text) }];
    if (!card.ok) return plainly(card.why || card.detail);
    if (card.source === "draft") return this.drafted;
    if (this.warns) return plainly(t("launchTileMakerMoved"));
    const { rows } = this;
    if (!rows.length) return plainly(this.none);
    const plain = rows.filter((row) => row.plain), named = plain.length < SetTile.ALL ? rows : plain, shown = named.slice(0, rows.length > SetTile.ALL ? SetTile.SOME : SetTile.ALL);
    const values = shown.map(({ name, value }) => ({ text: `${name} ${value}`, html: `<bdi>${escapeHtml(name)} <bdi>${escapeHtml(value)}</bdi></bdi>` }));
    return [...(card.edited ? plainly(t("launchTileMakerMine")) : []), ...values, ...(rows.length > shown.length ? plainly(t("launchTileMore", { n: rows.length - shown.length })) : [])];
  }

  /** The draft says no values but what it is of: the set it grew from, and how many settings it says otherwise — or that the saved sets are not read, and
   *  the one it grew from may be among them. */
  get drafted() {
    const { draft } = this.builder, { state, card } = draft.base(), n = draft.changes().length;
    if (state === "unread") return this.builder.setsWords().map((text) => ({ text, html: escapeHtml(text) }));
    const key = { set: "launchDraftOf", none: "launchDraftAlone", gone: "launchDraftGone", unsaid: "launchDraftChanged" }[state], words = card ? { name: LaunchSetNames.of(card, this.builder) } : {};
    return [{ text: t(key, { n, ...words }), html: IsolatedWords.html(key, words, { n }) }];
  }

  /** Why the tile of a set that may be taken names no value: the caravan sets none for this engine, the launch takes none of them, the build it is from keeps
   *  its settings in fields, or the set has none. */
  get none() {
    const { card, builder } = this;
    if (card.source === "caravan") return card.detail || t("launchTileCaravanNone");
    const [skipped] = builder.applySet(card).skipped;
    if (skipped) return t(skipped.why);
    return card.omitted?.length ? t("launchCardOwnFields", { n: card.omitted.length }) : t("launchNoValues");
  }

  get words() { return this.said.map(({ text }) => text).join(" · "); }

  get wordsHtml() { return this.said.map(({ html }) => html).join(" · "); }

  // ── the tile itself ─────────────────────────────────────────────────────────────────────────────────

  get name() { return LaunchSetNames.of(this.card, this.builder); }

  /** All of the set, in words: its values with what stands under them and why one of them does not go (launch-cards.js); for the maker's one the owner has
   *  changed, when that was, and the numbers the maker gives now where they are others. */
  get tip() {
    const { card, builder } = this, all = card.ok ? LaunchCards.detail(card, builder) : card.why || card.detail;
    const said = [card.ok && card.source === "draft" ? this.words : "", all, card.edited ? t("launchMakerEdited", { date: card.editedAt }) : "", this.warns ? `${t("launchMakerChanged")}: ${this.moved}` : ""].filter(Boolean);
    return `${this.name}: ${said.join(" · ") || this.none}`;
  }

  /** The maker's numbers of now, by the names of the settings. */
  get moved() {
    return LaunchCards.rows({ values: this.builder.makerNow[this.card.model] }, this.builder).map(({ label, value }) => `${label}: ${value}`).join(" · ");
  }

  /** What may be done with this one, the names of ACTS in the order of its menu. */
  get acts() {
    const { card, builder } = this, read = card.text ? ["text"] : [];
    const acts = {
      maker: () => (card.ok ? [...(card.edited && builder.makerNow[card.model] ? ["restore"] : []), "edit", ...read, "rename"] : ["fill", ...read]),
      caravan: () => ["rename"],
      owner: () => ["rename", "edit", "remove"],
      cell: () => [...(Object.keys(card.values || {}).length ? ["save"] : []), "rename"],
      draft: () => (card.ok ? ["save", "discard"] : []),
    }[card.source]();
    return builder.admin() ? acts : acts.filter((act) => SetTile.OWN.includes(act));
  }

  menuHtml() {
    const { acts } = this, key = escapeHtml(this.card.key), label = t("launchSetMenuOf", { name: this.name });
    const items = acts.map((act) => ({ text: t(SetTile.ACTS[act]), danger: act === "remove", attrs: `data-set-act="${act}" data-set-of="${key}" data-t="machine-build-set-act" data-t-id="${key}:${act}"` }));
    return items.length ? new Menu({ label, items, over: true, toggle: `title="${escapeHtml(label)}" data-t="machine-build-set-menu" data-t-id="${key}"` }).html() : "";
  }

  /** `open`: whether the launch may be changed now. While it may not, the tiles say what it is taken from, and nothing is done with them. */
  html(open) {
    const { card, builder } = this, key = escapeHtml(card.key), on = builder.picked.params === card.key;
    return `<div class="set-tile${card.source === "draft" ? " is-draft" : ""}${on ? " is-on" : ""}" data-in-place="set ${key}"><button type="button" class="set-tile-press${card.ok ? "" : " is-dim"}" data-build-card="params" data-build-key="${key}"`
      + ` data-t="machine-build-card" data-t-id="params:${key}" data-t-state="${builder.constructor.cardState(card, on)}" aria-pressed="${on}"${card.ok && open ? "" : ' aria-disabled="true"'} title="${escapeHtml(this.tip)}">`
      + `${PathLine.html(this.name)}<small${this.warns ? ' class="is-warn"' : ""}>${this.wordsHtml}</small></button>${open ? this.menuHtml() : ""}</div>`;
  }
}

/** All of them, one after another. */
export class SetTiles {
  constructor(builder) { this.builder = builder; }

  /** The sets the build window offers, the draft always last: without a change its place is kept, with nothing to take. */
  get cards() {
    const cards = this.builder.cards("params");
    return !cards.length || cards.at(-1).source === "draft" ? cards : [...cards, { kind: "params", key: "draft", source: "draft", ok: false, detail: t("launchDraftNone") }];
  }

  /** How many of `n` tiles stand beside one another: all of them on a wide stage, though no more than seven; on a narrower one up to five are one row, up to
   *  eight two rows, and more stand by four. The stylesheet knows which stage is wide (settings-step.css). */
  static across(n) { return { narrow: n < 6 ? n : n < 9 ? Math.ceil(n / 2) : 4, wide: Math.min(n, 7) }; }

  /** "" while no engine is picked: a set is of its engine. */
  html() {
    const { builder, cards } = this, { narrow, wide } = SetTiles.across(cards.length), open = builder.editable();
    if (!cards.length) return "";
    return `<div class="set-tiles" role="group" aria-label="${escapeHtml(t("launchSets"))}" data-in-place="sets" data-t="machine-build-sets" style="--tiles:${narrow};--tiles-wide:${wide}">`
      + `${cards.map((card) => new SetTile(card, builder).html(open)).join("")}</div>`;
  }
}
