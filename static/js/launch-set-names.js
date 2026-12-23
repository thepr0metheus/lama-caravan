import { AliasRoles } from "./alias-roles.js";
import { BuildAliasValues } from "./build-values.js";
import { DefaultCard } from "./launch-cards.js";
import { SetOnEngine } from "./launch-sets.js";
import { t } from "./i18n.js";

/** What a set is called, wherever it is named: its tile, the row of facts, the path, the details of a build, the set editor. The name a person gave it
 *  first; else what it is (issue #752) — the maker's, the draft, the caravan's defaults, a saved build's, by that build's quant and number: such a set was
 *  called by its first two values, and nobody saw whose it was. A person's own set with no name is told by its values, each by the alias that holds it on
 *  the launch's engine ID, never by an alias ID written here (#651 step 5.4c): the window first, by its role, then the others in the cards' one order
 *  (DefaultCard.order), less the ones the caravan sets under the set anyway (machine-build.js `underValues`): they tell nothing of it. */
export class LaunchSetNames {
  static number(value) {
    const n = Number(value);
    return n > 0 && n % 1024 === 0 ? String(n / 1024) + "k" : String(value);
  }

  /** The name of card `card`: its own, or its values' on the builder's launch; `catalog` (an AliasCatalog) names the values of a card no
   *  builder places — the page's reading of the aliases where none is given. */
  static of(card, builder = null, catalog = null) {
    if (!card) return "";
    const alias = builder?.preferences?.name(builder.model, card.key);
    if (alias) return alias;
    if (card.source === "draft") return t("launchDraft");
    if (card.source === "owner" && card.name?.trim()) return card.name;
    if (card.source === "maker") return t("machineBuildMaker");
    if (card.source === "caravan") return t("launchDefaults");
    if (card.source === "cell") return t("launchFromBuild", { build: [card.detail, card.cellId].filter(Boolean).join(" · ") });
    const aliases = builder?.launchAliases?.() || null;
    if (!builder || !aliases) return card.name || this.unbuilt(card, catalog || DefaultCard.catalog());
    const applied = builder.applySet(card);
    const under = builder.underValues();
    const pieces = [];
    const row = builder.row(builder.runner);
    const window = AliasRoles.holderOf(aliases.catalog, aliases.number, AliasRoles.CONTEXT);
    if (window) {
      const said = Object.hasOwn(applied.values, window.id) ? applied.values[window.id] : under[window.id];
      const value = Number(said) > 0 ? Number(said) : builder.trainedWindow();
      pieces.push(t("launchShortWindow") + " " + (value ? this.number(value) : t("launchAuto")));
    } else {
      const args = row?.launcherArgs || [];
      const at = args.indexOf("--context");
      const value = at >= 0 && Number(args[at + 1]) > 0 ? Number(args[at + 1]) : 0;
      if (value) pieces.push(t("launchShortWindow") + " " + this.number(value));
    }
    for (const id of DefaultCard.order(Object.keys(applied.values), aliases.catalog, aliases.number)) {
      if (id === window?.id) continue;
      const value = applied.values[id];
      // A value of nothing names nothing: the engine decides (SetOnEngine.empty, the review's Important F on 0558c3771).
      if (SetOnEngine.empty(value)) continue;
      if (Object.hasOwn(under, id) && String(under[id]) === String(BuildAliasValues.stored({ [id]: value })[id])) continue;
      const named = aliases.catalog.alias(id);
      const word = named?.role === AliasRoles.GPU_MEMORY ? Math.round(Number(value) * 100) + "%"
        : typeof value === "boolean" ? t(value ? "enabled" : "disabled") : String(value);
      pieces.push((named?.name || id) + " " + word);
      if (pieces.length >= 2) break;
    }
    return pieces.join(" · ") || t("launchBasic");
  }

  /** The name of a set with none where no builder places it on an engine ID (the set editor's buttons, the provenance of a saved build), or the aliases are
   *  not read: its window, by the alias that holds the window in `catalog` (an AliasCatalog, null while none is read). */
  static unbuilt(card, catalog) {
    const holder = catalog?.holder(AliasRoles.CONTEXT);
    const window = holder ? Number(card.values?.[holder.id]) : 0;
    return window > 0 ? t("launchShortWindow") + " " + this.number(window) : t("launchBasic");
  }
}
