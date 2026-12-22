// The line the "Settings" step of a saved build says (#737 remark 7, #652 step 7): what the build launches with, in the words of its flags.
import { AliasCatalogReader } from "./build-values.js";
import { AliasRoles } from "./alias-roles.js";
import { AliasSettings } from "./alias-settings.js";

/** Kept as a class of static faces: a rule without state. The build's engine ID decides where its settings are kept (BuildAliasValues): an ID
 *  that starts from alias commands starts from the build's values by alias ID, any other from its fields. In both the build says only what
 *  its engine ID has a command for: a field or a value left over for another engine (Basalt has no batch) is no setting of this build. */
export class SettingsLine {
  /** What the line says, in order: the meaning, the field a build on fields keeps it in, and its word. A meaning is a role, or — no role
   *  names it — the flags llama.cpp reads it by (`aliasesFor`). The parallel requests are not among them (the owner, 2026-12-22). */
  static MORE = [[{ role: AliasRoles.BATCH }, "BATCH_SIZE", "batch"],
    [{ flags: ["--temp", "--temperature"] }, "TEMPERATURE", "temp"], [{ flags: ["--top-p"] }, "TOP_P", "top_p"],
    [{ flags: ["--top-k"] }, "TOP_K", "top_k"], [{ flags: ["--min-p"] }, "MIN_P", "min_p"]];

  /** The aliases that hold `meaning` on the build's engine ID: the holder of its role, or those whose command there writes one of its
   *  flags; none where the ID has no command for it. Never found by an alias's ID or name: an ID is the controller's («u-…»), a name the
   *  owner's to change. */
  static aliasesFor(meaning, aliases) {
    if (!meaning.role) return aliases.aliases.filter((alias) => AliasSettings.flags(aliases.command(alias)).some((flag) => meaning.flags.includes(flag)));
    const holder = aliases.catalog.holder(meaning.role);
    return holder && aliases.command(holder) ? [holder] : [];
  }

  /** The line of saved build `server` on engine ID `aliases` (a BuildAliasValues, null while the aliases are not read: the line says so).
   *  "" where the build keeps nothing to say — a build of an ID that starts from values, that keeps none: the page makes up no values. */
  static of(server, aliases) {
    if (!server) return "";
    if (!aliases) return AliasCatalogReader.PAGE.unreadWords();
    const values = server.slotValues && typeof server.slotValues === "object" && !Array.isArray(server.slotValues) ? server.slotValues : null;
    if (aliases.fromCommands && !values) return "";
    const config = server.slotConfig || {};
    const said = SettingsLine.MORE.map(([meaning, field, word]) => {
      const held = SettingsLine.aliasesFor(meaning, aliases);
      const value = aliases.fromCommands ? held.map((alias) => AliasRoles.valueWord(values[alias.id])).find(Boolean)
        : held.length ? config[field] : "";
      return [word, String(value ?? "").trim()];
    });
    return said.filter(([, value]) => value).map(([word, value]) => `${word} ${value}`).join(" · ");
  }
}
