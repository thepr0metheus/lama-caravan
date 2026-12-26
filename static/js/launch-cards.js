// Cards name the values they hold by their aliases (#651 step 5.4c: a set is values by alias ID), including values the selected engine ID,
// or the launch's model, takes none of.
import { AliasCatalog } from "./alias-catalog.js";
import { AliasRoles } from "./alias-roles.js";
import { AliasCatalogReader, BuildAliasValues } from "./build-values.js";
import { SetOnEngine } from "./launch-sets.js";
import { lang, t } from "./i18n.js";
import { Counting } from "./i18n-data.js";
import { SettingNumber } from "./settings-scale.js";
import { LaunchSetNames } from "./launch-set-names.js";
import { SettingRow } from "./settings-model.js";

export class LaunchCards {
  static name(card, builder = null) { return LaunchSetNames.of(card, builder); }

  /** A value as a card says it: a window of 0 as the window the model was trained for, a switch on or off, any other value its word, a number with its
   *  thousands apart. `alias`: the alias it is a value of (an alias of the catalog); null where the catalog names none, and the value is said as it is. */
  static value(value, alias = null) {
    if (LaunchCards.trainedWindow(value, alias)) return t("launchTrainedWindow");
    return typeof value === "boolean" ? t(value ? "enabled" : "disabled") : new SettingRow({ alias: alias || {} }).words(value);
  }

  /** Whether `value` of alias `alias` is the window the model was trained for: 0 in the alias that holds the window. */
  static trainedWindow(value, alias) {
    return alias?.role === AliasRoles.CONTEXT && (value === 0 || value === "0");
  }

  /** The values card `card` names, by alias ID: a set's own; of the caravan's card what its start would set here (`shown`, machine-build.js `caravanShown`),
   *  which is not what it applies. */
  static values(card) { return card.shown || card.values || {}; }

  /** The rows of card `card`: `{ id, label, value, why }`, each value named by its alias on the launch's engine ID, `why` the words of a
   *  value the launch does not send (the builder's `applySet`). The window the model was trained for and a value of nothing
   *  (SetOnEngine.empty: the engine decides, the review's Important F on 0558c3771) are said in the words the field says them in. */
  static rows(card, builder) {
    const values = LaunchCards.values(card), applied = builder.applySet({ ...card, values }), aliases = builder.launchAliases(), catalog = aliases?.catalog || null;
    const ids = catalog ? DefaultCard.order(Object.keys(values), catalog, aliases.number) : Object.keys(values);
    return ids.map((id) => {
      const alias = catalog?.alias(id) || null, value = values[id];
      const skipped = applied.skipped.find((entry) => entry.id === id);
      const engines = LaunchCards.trainedWindow(value, alias) || SetOnEngine.empty(value);
      const words = engines ? builder.defaultWord(alias) : this.value(value, alias);
      // Count in the page's language (#135), then group the figure as in the setting beside the card (#752).
      const window = engines && alias?.role === AliasRoles.CONTEXT && builder.trainedWindow();
      const shown = window > 0 ? words.replace(Counting.of(lang).figure(window), SettingNumber.spaced(window)) : words;
      return { id, label: alias?.name || id, value: shown, why: skipped ? t(skipped.why) : "" };
    });
  }

  static detail(card, builder) {
    const rows = this.rows(card, builder);
    const said = rows.map((row) => `${row.label}: ${row.value}${row.why ? ` (${row.why})` : ""}`).join(" · ") || (card.source === "cell" ? "" : card.detail) || "";
    return [said, this.rest(card, builder, rows.length > 0)].filter(Boolean).join(" · ");
  }

  /** What a launch of `card` runs with beside the values the card names (MachineBuild.settings), so that nothing it carries or takes stands
   *  unsaid on the card (issue #122: the hover named twelve values, and the launch had switches the set never had). A saved build's own card
   *  carries every field of the build (SetOnEngine.exact): how many it keeps beside its values (`omitted`). Another set that names values, on
   *  an engine of llama.cpp's config, stands over the caravan's defaults: the rest are those. "" for the caravan's own card, which names
   *  them, and for one that names nothing. */
  static rest(card, builder, named) {
    const engine = builder.runner;
    if (SetOnEngine.exact(card, engine)) {
      const more = (card.omitted || []).length;
      return more ? t("launchCardOwnFields", { n: more }) : "";
    }
    return named && card.source !== "caravan" && builder.row(engine)?.llamaConfig ? t("launchCardCaravanRest") : "";
  }

}

/**
 * The caravan's defaults as a set (#651 step 5.4d): what the caravan sets at a new start of the launch — each value of an alias with a command on the
 * engine ID, by the start's own computation (machine-build.js `caravanSet`, `{ state, id, values }`). The card shows it (`shown`) and never applies it: the
 * set taken applies its `values` (machine-build.js `defaultValues`). A launch the caravan sets no alias value for says so (`empty`), and aliases unread are
 * said as such. The order every set names its values in is kept here too (`order`).
 */
export class DefaultCard {
  /** The roles that stand first: the window, the slots, the KV cache. */
  static ROLES = [AliasRoles.CONTEXT, AliasRoles.PARALLEL, AliasRoles.KV_CACHE];

  /** Alias IDs `ids` in the order a set names its values on engine ID `id`: the holders of ROLES, then the rest in the order of /params. An ID the catalog
   *  does not name stays last, as said: none is dropped. */
  static order(ids, catalog, id) {
    const held = DefaultCard.ROLES.map((role) => AliasRoles.holderOf(catalog, id, role)?.id).filter((one) => one && ids.includes(one));
    const rest = ids.filter((one) => !held.includes(one));
    const named = BuildAliasValues.inOrder(catalog, rest.map((one) => catalog.alias(one)).filter(Boolean)).map((alias) => alias.id);
    return [...held, ...named, ...rest.filter((one) => !catalog.alias(one))];
  }

  /** What the card says where it shows no value (`said`, machine-build.js `caravanSet`): the caravan sets no alias value for this
   *  launch — none on an engine ID of values, none at all on one of fields —; the aliases are not read, or not read any more where values
   *  stand to be named by them; "" where it shows values, and for no launch. */
  static empty(said) {
    if (said?.state === "unread" || (said?.state === "values" && !DefaultCard.catalog())) return AliasCatalogReader.PAGE.unreadWords();
    if (said?.state !== "values" && said?.state !== "fields") return "";
    return Object.keys(said.values || {}).length ? "" : t("launchTileCaravanNone");
  }

  /** The page's one reading of the aliases (AliasCatalogReader.PAGE), null while it holds none. */
  static catalog() {
    const data = AliasCatalogReader.PAGE.data;
    if (!data) return null;
    try { return new AliasCatalog(data); } catch { return null; }
  }
}
