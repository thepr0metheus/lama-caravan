// What `GET /api/aliases` answers, held as one object (#649): the groups in order, the aliases, the 34 roles and who holds each,
// and the engine IDs. The page reads every fact about them from here — which alias holds a role, which engine IDs an alias has a command for,
// which aliases a search finds — so a fact is written in one place. The answer is trusted as the controller wrote it (#648); a shape
// that is not the answer's is refused, not drawn as an empty list.
import { ParamGroupEditor } from "./param-group-editor.js";
import { EngineIdLabel } from "./engine-id-label.js";
import { t } from "./i18n.js";

export class AliasCatalog {
  static TYPES = ["number", "boolean", "file", "list", "text"];

  constructor(data) {
    for (const key of ["groups", "aliases", "roles", "engineIds"]) {
      if (!Array.isArray(data?.[key])) throw new Error(`AliasCatalog: the answer has no ${key}`);
    }
    if (!Number.isInteger(data.unread)) throw new Error("AliasCatalog: the answer has no count of unread aliases");
    this.groups = data.groups; this.aliases = data.aliases; this.roles = data.roles; this.engineIds = data.engineIds;
    this.unread = data.unread;                // the stored rows the controller could not read: the page names them, never draws the list as all there is
  }

  /** No alias at all: the caravan is new (the button «Take the ready aliases» shows then). */
  get empty() { return this.aliases.length === 0; }

  alias(id) { return this.aliases.find((row) => row.id === id) || null; }
  group(id) { return this.groups.find((row) => row.id === id) || null; }
  engineId(number) { return this.engineIds.find((row) => row.number === number) || null; }
  groupName(id) { const row = this.group(id); return row ? ParamGroupEditor.label(row) : id; }
  aliasesOf(group) { return this.aliases.filter((row) => row.group === group); }

  /** The alias holding `role`, or null when the role is free. */
  holder(role) { const id = this.roles.find((row) => row.id === role)?.holder; return id ? this.alias(id) : null; }
  /** The template `role` requires of its holder — the controller's, from `contract/alias_roles.json`; null where the answer names none. */
  roleTemplate(role) { return this.roles.find((row) => row.id === role)?.template ?? null; }
  get freeRoles() { return this.roles.filter((row) => !row.holder).map((row) => row.id); }
  get heldRoles() { return this.roles.filter((row) => row.holder).length; }

  /** The name of a role in the screen's language, and what it does. */
  static roleName(role) { return t(`aliasRoles.${role}.name`); }
  static roleDoes(role) { return t(`aliasRoles.${role}.does`); }

  /** The engine ID a build of engine `engine` is on: the one it says (`said`) while that ID's engine is still the build's, else the first ID
   *  of its engine — the one the controller gives a build that says none. "" where the engine has no ID (a command of the operator's own).
   *  The Settings tab and the build's engine step read it here, one rule. */
  buildId(said, engine) {
    const row = said ? this.engineId(String(said)) : null;
    if (row && row.engine === engine) return row.number;
    return this.engineIds.find((one) => one.engine === engine)?.number || "";
  }

  /** The engine IDs `alias` has a command for, in the order of the IDs. */
  idsOf(alias) { return this.engineIds.filter((row) => alias.commands && alias.commands[row.number]); }

  /** The command words of `alias` for one engine ID, joined, so the search can read them. */
  static commandWords(alias) {
    const parts = [];
    for (const command of Object.values(alias.commands || {})) parts.push(...(command.words || []), ...(command.on || []), ...(command.off || []));
    return parts.join(" ");
  }

  /** Whether the search `query` finds `alias`: in its name, its ID, its comment, its role's name and its commands, in any case. */
  matches(alias, query) {
    const words = String(query || "").trim().toLowerCase().split(/\s+/).filter(Boolean);
    if (!words.length) return true;
    const hay = [alias.name, alias.id, alias.comment, alias.role ? `${alias.role} ${AliasCatalog.roleName(alias.role)}` : "", AliasCatalog.commandWords(alias)]
      .join("\n").toLowerCase();
    return words.every((word) => hay.includes(word));
  }

  /** The label of an engine ID: «E2 · probe». */
  label(number) { const row = this.engineId(number); return row ? new EngineIdLabel(row).text : number; }
}
