import { SettingsMeaning } from "./settings-meaning.js";

// Which settings stand first on the «Settings» step, in the group «Главное» (issue #752): the seven a person looks for, in one order for every engine,
// then the ones they starred themselves. A setting the engine ID has no command for has no row, so the group of a small engine is short.
export class SettingsMain {
  static FIRST = ["window", "requests", "cache", "temperature", "topP", "topK", "minP"];

  /** `aliases`: the BuildAliasValues of the engine ID; `starred(id)`: whether the person starred the alias. */
  constructor(aliases, starred = () => false) {
    // Alias ID → what the setting is («window»), "" for a starred one the page knows nothing more of. The order is the group's.
    this.kinds = new Map();
    for (const id of SettingsMain.FIRST) for (const alias of SettingsMeaning.aliasesFor(id, aliases)) if (!this.kinds.has(alias.id)) this.kinds.set(alias.id, id);
    for (const alias of aliases.aliases) if (starred(alias.id) && !this.kinds.has(alias.id)) this.kinds.set(alias.id, "");
  }

  has(id) { return this.kinds.has(id); }

  /** What setting `id` is, "" for one that is only starred, or not of the group. */
  meaning(id) { return this.kinds.get(id) || ""; }

  /** The rows of the group out of `rows`, in its order. */
  of(rows) {
    const byId = new Map(rows.map((row) => [row.id, row]));
    return [...this.kinds.keys()].map((id) => byId.get(id)).filter(Boolean);
  }

  /** `rows` as a person meets them down the table: the group's first, then the others as they come. */
  inOrder(rows) { return [...new Set([...this.of(rows), ...rows])]; }
}
