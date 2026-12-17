import { AliasRoles } from "./alias-roles.js";
import { BuildAliasValues } from "./build-values.js";
import { DefaultCard } from "./launch-cards.js";
import { SetOnEngine } from "./launch-sets.js";
import { t } from "./i18n.js";

/** A set is named by its values, each by the alias that holds it on the launch's engine ID — never by a second table of engine flags, and
 *  never by an alias ID written here (#651 step 5.4c). The window first, by the alias that holds the role of the window: a caravan's ready
 *  aliases have IDs of their own (`u-…`), and the window read by the ID `context` was found nowhere, so the card «По умолчанию» and the
 *  card beside it both read «Basic» (finding 2 on !1149; on `main` too). A saved build's own card on fields says its window in its field
 *  of that role (`roleFields`: the role is the one tie of a field to an alias), never the model's window in its place. Then the other
 *  values in the cards' one order (DefaultCard.order:
 *  the slots and the KV cache by their roles, then the order of /params), less the ones the caravan sets under the set anyway
 *  (machine-build.js `underValues`): they tell nothing of it. */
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
    const aliases = builder?.launchAliases?.() || null;
    if (!builder || !aliases) return card.name || this.unbuilt(card, catalog || DefaultCard.catalog());
    const applied = builder.applySet(card);
    const under = builder.underValues();
    const pieces = [];
    const row = builder.row(builder.picked.engine);
    const field = Number(SetOnEngine.own(card, builder.picked.engine)[AliasRoles.field(row, AliasRoles.CONTEXT)]);
    const window = AliasRoles.holderOf(aliases.catalog, aliases.number, AliasRoles.CONTEXT);
    if (window) {
      const said = Object.hasOwn(applied.values, window.id) ? applied.values[window.id] : field > 0 ? field : under[window.id];
      const inferred = Number(builder.trained(builder.picked.quant) || builder.drawn.line?.window?.hi || builder.drawn.line?.contextLength);
      const value = Number(said) > 0 ? Number(said) : inferred > 0 ? inferred : null;
      pieces.push(t("launchShortWindow") + " " + (value ? this.number(value) : t("launchAuto")));
    } else {
      const args = row?.launcherArgs || [];
      const at = args.indexOf("--context");
      const value = field > 0 ? field : at >= 0 && Number(args[at + 1]) > 0 ? Number(args[at + 1]) : 0;
      if (value) pieces.push(t("launchShortWindow") + " " + this.number(value));
    }
    for (const id of DefaultCard.order(Object.keys(applied.values), aliases.catalog, aliases.number, null)) {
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

  /** A card's name where no builder places it on an engine ID (the set editor's buttons, the provenance of a saved build), or the aliases
   *  are not read: its window, by the alias that holds the window in `catalog` (an AliasCatalog, null while none is read), else the words
   *  of its kind. */
  static unbuilt(card, catalog) {
    const holder = catalog?.holder(AliasRoles.CONTEXT);
    const window = holder ? Number(card.values?.[holder.id]) : 0;
    return window > 0 ? t("launchShortWindow") + " " + this.number(window) : t(card.key === "defaults" ? "launchDefaults" : "launchBasic");
  }
}
