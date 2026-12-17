// A set is values by alias ID (#651 step 5.4c, the remainder's R0 and R1): it goes onto the engine ID a launch of its engine is put on, as
// that ID's aliases take them, and only where that ID starts from its aliases' commands. No field is written from a set: an engine whose
// builds start from their fields takes none of its values, and each is named. One table of cases: scripts/fixtures/set-on-alias-cases.json.
import { BuildAliasValues } from "./build-values.js";

/** Kept as a class of static faces: a rule without state, like LaunchCards — the state (which set is held, which aliases are read)
 *  belongs to the host that asks, the launch builder (machine-build.js) and the cell window's Settings tab (cell-settings.js). */
export class SetOnEngine {
  /** The reasons `why` gives only for an alias the engine ID has a command for: a value not sent for one of them still has a field to
   *  stand in (machine-build.js `fields`). */
  static FIELDED = new Set(["launchNoValue", "launchNotForModel"]);

  static word(value) { return typeof value === "boolean" ? (value ? "1" : "0") : String(value); }

  /** Whether `value` says no value — an empty word, or none: where it stands the engine decides (issue #122), as on main, where an emptied
   *  field went to the start as no flag (the review's Important F on 0558c3771). A switch off is a value. Read as the controller keeps a value
   *  (BuildAliasValues.stored), and a value of nothing takes the alias's value away where it is written (BuildAliasValues.written). */
  static empty(value) { return BuildAliasValues.stored({ value }).value === ""; }

  static matches(set, runner) { return !set?.engine || set.engine === runner; }

  /** `set`'s values as engine ID `aliases` takes them — a BuildAliasValues of the ID a launch of `runner` is put on, its engine's first;
   *  null while the page has not read the aliases. `{ values, skipped, applied }`: the values that go on, each value that does not with
   *  why (`skipped`: `{ id, value, why }`, `why` a key of the page's words), and each one applied with its alias and its command on the
   *  ID. `takes(id)` is a host's word of the model the launch is of — a value the ID takes and that model takes none of is skipped too
   *  (machine-build.js `applySet`, #561). The stored set is never changed: what is skipped stays in it, for where it does apply. */
  static apply(set, runner, aliases, takes = () => true) {
    const values = {}, skipped = [], applied = [];
    for (const [id, value] of Object.entries(set?.values || {})) {
      const why = SetOnEngine.why(set, runner, aliases, id, value, takes);
      if (why) { skipped.push({ id, value, why }); continue; }
      const alias = aliases.catalog.alias(id);
      values[id] = value;
      applied.push({ id, value, alias, command: aliases.command(alias) });
    }
    return { values, skipped, applied };
  }

  /** Why value `value` of alias `id` does not go on, "" where it does. In this order: a set made for another engine says nothing here; while
   *  the aliases are not read nothing is known; an engine ID that starts from its fields — or an engine with no ID — takes no value of a
   *  set (R1); an alias the catalog does not name, or with no command on the ID; a word its template or its command's list refuses, read
   *  as the controller keeps it (BuildAliasValues.stored) — an empty word is none: the engine decides (`empty`), on a number, a text, a
   *  list and a switch alike —; a value the launch's model takes none of. */
  static why(set, runner, aliases, id, value, takes) {
    if (!SetOnEngine.matches(set, runner)) return "launchNoCarrier";
    if (!aliases) return "launchAliasesUnread";
    if (!aliases.fromCommands) return "launchSetOnFields";
    const alias = aliases.catalog.alias(id);
    if (!alias) return "launchUnknownMeaning";
    if (!aliases.command(alias)) return "launchNoCarrier";
    if (!SetOnEngine.empty(value) && aliases.refusal(alias, BuildAliasValues.stored({ [id]: value })[id])) return "launchNoValue";
    if (!takes(id)) return "launchNotForModel";
    return "";
  }

  /** Whether `set` is a saved assembly's own card (a cell's), or a draft made of one, for the engine it was taken from: such a set says
   *  the whole of what a launch of it runs with — its values and its own fields —, so nothing stands under it (machine-build.js `settings`,
   *  issue #122). */
  static exact(set, runner) {
    return ["cell", "draft"].includes(set?.source) && set.runner === runner && (set.source === "cell" || !!set.fields && Object.keys(set.fields).length > 0);
  }

  /** The fields an exact set (`exact`) carries of its own for `runner`: the assembly's settings as its config keeps them. {} for a set of
   *  values alone (the maker's, a saved set, the caravan's) and for another engine. */
  static own(set, runner) {
    return ["cell", "draft"].includes(set?.source) && set.runner === runner && set.fields ? set.fields : {};
  }
}
