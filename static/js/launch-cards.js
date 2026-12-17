// Cards name the values they hold by their aliases (#651 step 5.4c: a set is values by alias ID), including values the selected engine ID,
// or the launch's model, takes none of.
import { AliasCatalog } from "./alias-catalog.js";
import { AliasRoles } from "./alias-roles.js";
import { AliasCatalogReader, BuildAliasValues } from "./build-values.js";
import { SetOnEngine } from "./launch-sets.js";
import { t } from "./i18n.js";
import { escapeHtml } from "./utils.js";
import { LaunchSetNames } from "./launch-set-names.js";

export class LaunchCards {
  static name(card, builder = null) { return LaunchSetNames.of(card, builder); }

  /** A value as a card says it: a window of 0 as the window the model was trained for, a switch on or off, any other value its word.
   *  `alias`: the alias it is a value of (an alias of the catalog); null where the catalog names none, and the value is said as it is. */
  static value(value, alias = null) {
    if (LaunchCards.trainedWindow(value, alias)) return t("launchTrainedWindow");
    return typeof value === "boolean" ? t(value ? "enabled" : "disabled") : String(value);
  }

  /** Whether `value` of alias `alias` is the window the model was trained for: 0 in the alias that holds the window. */
  static trainedWindow(value, alias) {
    return alias?.role === AliasRoles.CONTEXT && (value === 0 || value === "0");
  }

  /** The rows of card `card`: `{ id, label, value, why }`, each value named by its alias on the launch's engine ID, `why` the words of a
   *  value the launch does not send (the builder's `applySet`). The window the model was trained for and a value of nothing
   *  (SetOnEngine.empty: the engine decides, the review's Important F on 0558c3771) are said in the words the field says them in. */
  static rows(card, builder) {
    if (card.key === "defaults") return DefaultCard.rows(card, builder);
    const applied = builder.applySet(card);
    const catalog = builder.launchAliases()?.catalog || null;
    return Object.entries(card.values || {}).map(([id, value]) => {
      const alias = catalog?.alias(id) || null;
      const skipped = applied.skipped.find((entry) => entry.id === id);
      const engines = LaunchCards.trainedWindow(value, alias) || SetOnEngine.empty(value);
      return { id, label: alias?.name || id, value: engines ? builder.defaultWord(alias) : this.value(value, alias), why: skipped ? t(skipped.why) : "" };
    });
  }

  static detail(card, builder) {
    const rows = this.rows(card, builder);
    const said = rows.map((row) => `${row.label}: ${row.value}${row.why ? ` (${row.why})` : ""}`).join(" · ") || card.detail || "";
    return [said, this.rest(card, builder, rows.length > 0)].filter(Boolean).join(" · ");
  }

  /** What a launch of `card` runs with beside the values the card names (MachineBuild.settings), so that nothing it carries or takes stands
   *  unsaid on the card (issue #122: the hover named twelve values, and the launch had switches the set never had). A saved build's own card
   *  carries every field of the build (SetOnEngine.exact): how many it keeps beside its values (`omitted`). Another set that names values, on
   *  an engine of llama.cpp's config, stands over the caravan's defaults: the rest are those. "" for the caravan's own card, which names
   *  them, and for one that names nothing. */
  static rest(card, builder, named) {
    const engine = builder.picked.engine;
    if (SetOnEngine.exact(card, engine)) {
      const more = (card.omitted || []).length;
      return more ? t("launchCardOwnFields", { n: more }) : "";
    }
    return named && card.key !== "defaults" && builder.row(engine)?.llamaConfig ? t("launchCardCaravanRest") : "";
  }

  static summary(card, builder) {
    if (card.key === "defaults") return DefaultCard.summary(card, builder);
    const rows = this.rows(card, builder);
    return rows.slice(0, 3).map((row) => `<span${row.why ? ` class="is-off" title="${escapeHtml(row.why)}"` : ""}>${escapeHtml(row.label)} ${escapeHtml(row.value)}</span>`).join(" · ")
      + (rows.length > 3 ? ` <span>${escapeHtml(t("launchMore", { n: rows.length - 3 }))}</span>` : "") || escapeHtml(card.detail || "");
  }
}

/**
 * The card «По умолчанию» (#651 step 5.4d, mock-up variant 3, the coordinator's mail): what the caravan sets at a new
 * start of the launch — each value of an alias with a command on the engine ID, by the start's own computation (machine-build.js
 * `caravanSet`: the card's `atStart`, `{ state, id, values }`). It is shown, never applied: the card picked applies its `values`
 * (machine-build.js `defaultValues`). The order is the card's alone: the starred first (alias-favorites.js `first`), then
 * the window, the slots and the KV cache by their roles, then the rest in the order of /params (BuildAliasValues.inOrder). A star changes
 * what the card shows first, never a value: the card's values and the start stay as they are. Up to three on the card and «+N»; the open
 * card says them all (LaunchCards.rows). A launch the caravan sets no alias value for says so (`empty`), and aliases unread are said as such.
 */
export class DefaultCard {
  /** The roles that stand first after the stars: the window, the slots, the KV cache. */
  static ROLES = [AliasRoles.CONTEXT, AliasRoles.PARALLEL, AliasRoles.KV_CACHE];

  /** How many values the card shows before «+N». */
  static SHOWN = 3;

  /** The rows of card `card` in its order: `{ id, label, value, why }`, each named by its alias. None while the aliases are not read. */
  static rows(card, builder) {
    const catalog = DefaultCard.catalog();
    const said = card?.atStart || { id: "", values: {} };
    const values = said.values || {};
    if (!catalog) return [];
    return DefaultCard.order(Object.keys(values), catalog, String(said.id || ""), builder.favorites?.() || null)
      .map((id) => ({ id, label: catalog.alias(id)?.name || id, value: LaunchCards.value(values[id], catalog.alias(id)), why: "" }));
  }

  /** Alias IDs `ids` in the card's order on engine ID `id`: the starred first (`favorites`, an AliasFavorites; null: none), then the
   *  holders of ROLES, then the rest in the order of /params. An ID the catalog does not name stays last, as said: none is dropped. */
  static order(ids, catalog, id, favorites) {
    const held = DefaultCard.ROLES.map((role) => AliasRoles.holderOf(catalog, id, role)?.id).filter((one) => one && ids.includes(one));
    const rest = ids.filter((one) => !held.includes(one));
    const named = BuildAliasValues.inOrder(catalog, rest.map((one) => catalog.alias(one)).filter(Boolean)).map((alias) => alias.id);
    const ordered = [...held, ...named, ...rest.filter((one) => !catalog.alias(one))];
    return favorites ? favorites.first(ordered, (one) => one) : ordered;
  }

  /** The card under its name: the first SHOWN values and «+N», or what it says where it shows none (`card.detail`). */
  static summary(card, builder) {
    const rows = DefaultCard.rows(card, builder);
    if (!rows.length) return escapeHtml(card.detail || "");
    return rows.slice(0, DefaultCard.SHOWN).map((row) => `<span>${escapeHtml(row.label)} ${escapeHtml(row.value)}</span>`).join(" · ")
      + (rows.length > DefaultCard.SHOWN ? ` <span>${escapeHtml(t("launchMore", { n: rows.length - DefaultCard.SHOWN }))}</span>` : "");
  }

  /** What the card says where it shows no value (`said`, machine-build.js `caravanSet`): the caravan sets no alias value for this
   *  launch — none on an engine ID of values, none at all on one of fields —; the aliases are not read, or not read any more where values
   *  stand to be named by them (`rows` makes none then); "" where it shows values, and for no launch. */
  static empty(said) {
    if (said?.state === "unread" || (said?.state === "values" && !DefaultCard.catalog())) return AliasCatalogReader.PAGE.unreadWords();
    if (said?.state !== "values" && said?.state !== "fields") return "";
    return Object.keys(said.values || {}).length ? "" : t("launchCardCaravanNone");
  }

  /** The page's one reading of the aliases (AliasCatalogReader.PAGE), null while it holds none. */
  static catalog() {
    const data = AliasCatalogReader.PAGE.data;
    if (!data) return null;
    try { return new AliasCatalog(data); } catch { return null; }
  }
}
