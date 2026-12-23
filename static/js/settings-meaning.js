import { AliasRoles } from "./alias-roles.js";
import { AliasSettings } from "./alias-settings.js";

// What an alias is to a build, for the places of the page that name a few settings by themselves: the words under «3 · Settings» of the path
// (settings-line.js, #737) and the group «Главное» of the step (settings-main.js, #752). A setting is known by the role its alias holds, or — no role
// names it — by the flags its command writes. It is never known by the alias's ID or its name: an ID is the controller's («u-…»), a name is the owner's to
// change. One table for both places: an engine that writes a flag another way is added here once.
export class SettingsMeaning {
  static get ALL() {
    return {
      window: { role: AliasRoles.CONTEXT }, requests: { role: AliasRoles.PARALLEL }, cache: { role: AliasRoles.KV_CACHE }, batch: { role: AliasRoles.BATCH },
      temperature: { flags: ["--temp", "--temperature"] }, topP: { flags: ["--top-p"] }, topK: { flags: ["--top-k"] }, minP: { flags: ["--min-p"] },
    };
  }

  /** The aliases of setting `id` on the build's engine ID (`aliases`, a BuildAliasValues): the holder of its role, or those whose command there writes one
   *  of its flags; none where the ID has no command for it. */
  static aliasesFor(id, aliases) {
    const { role, flags } = SettingsMeaning.ALL[id];
    if (!role) return aliases.aliases.filter((alias) => AliasSettings.flags(aliases.command(alias)).some((flag) => flags.includes(flag)));
    const holder = aliases.catalog.holder(role);
    return holder && aliases.command(holder) ? [holder] : [];
  }
}
