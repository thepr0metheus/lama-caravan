// The rights of an agent as the page /system shows them (#768): the things an agent may do, in words, against the records the controller keeps. The page of before
// listed the records themselves — nineteen lines of card and assembly IDs for seven rights — and gave one at a time, so «read the aliases» took thirteen forms.
//
// No screen here: which rights there are and what each is limited by is the controller's own table (`actions` with their `fields`), so a right it names and this file does not
// still has its switch, under its own ID. What a switch does is a whole new list of records: every other right stays in it as it was.
import { t } from "./i18n.js";

export class AgentRights {
  /** The groups the switches stand in, as the accepted mockup has them; a right that is in none stands in the last one. */
  static GROUPS = [
    ["look", ["catalog.read", "params.read"]],
    ["settings", ["aliases.write", "sets.write", "engine_ids.write", "engine_ids.review", "weightEndings.write", "model_fits.write"]],
    ["models", ["models.download", "nominations.write", "nominations.results"]],
    ["assemblies", ["drafts.prepare", "assemblies.start", "assemblies.startAssigned", "assemblies.stop", "assemblies.restart"]],
    ["other", []],
  ];

  static WORDS = {
    "catalog.read": "agentActCatalog", "params.read": "agentActParams", "aliases.write": "agentActAliases", "sets.write": "agentActSets",
    "engine_ids.write": "agentActEngineIdsWrite", "engine_ids.review": "agentActEngineIdsReview", "weightEndings.write": "agentActWeightEndings", "model_fits.write": "agentActModelFitsWrite",
    "models.download": "agentActDownload", "drafts.prepare": "agentActDraft", "assemblies.start": "agentActStart", "assemblies.startAssigned": "agentActStartAssigned",
    "nominations.write": "agentActNominations", "nominations.results": "agentActResults",
    "assemblies.stop": "agentActStop", "assemblies.restart": "agentActRestart",
    // No right names engines.install since #715: its word stays for the journal's old events, which are history.
    "engines.install": "agentActInstall",
  };

  /** The rights that open the text of an adapter to an agent, whole: a program, and a key may stand in it (`OPENS`, rust/crates/admin/src/routes/agent_engine_ids.rs). */
  static READS = ["engine_ids.write", "engine_ids.review"];

  /** What limits a right, by the fields of its records. */
  static KINDS = {
    "": "all", hostId: "hosts", groupId: "groups", engineId: "engines", storeId: "stores", "hostId,engineId,modelId,gpuUuids": "models",
    "hostId,engineId,modelId,gpuUuids,cellId": "assemblies", "hostId,cellId": "assemblies",
  };

  /** `account`: an agent as the controller lists it; `actions`: its table of rights, [{ id, fields }]. */
  constructor(account, actions) { Object.assign(this, { grants: account?.grants || [], actions: actions || [] }); }

  /** What a right lets an agent do, in words, and what an agent did by it; one this file has no word for keeps its ID. */
  static words(id) { return AgentRights.WORDS[id] ? t(AgentRights.WORDS[id]) : id; }

  /** A right as who gives it reads it: what it lets an agent do, and what it opens. */
  static named(id) { const right = AgentRights.words(id); return AgentRights.READS.includes(id) ? t("sysAgentsReadsAdapters", { right }) : right; }

  /** A target as one word: two records of the same things in another order are one. */
  static key(target) {
    return JSON.stringify(Object.keys(target || {}).sort().map((field) => [field, Array.isArray(target[field]) ? [...target[field]].sort() : target[field]]));
  }

  fields(id) { return this.actions.find((one) => one.id === id)?.fields || null; }

  /** What limits the right: `all` for one that holds for the whole caravan, "" for one limited by what this page cannot choose. */
  kind(id) { return AgentRights.KINDS[(this.fields(id) || ["?"]).join()] || ""; }

  /** What the right is given for: the targets of its records. */
  targets(id) { return this.grants.filter((one) => one.action === id).map((one) => one.target); }

  has(id) { return this.grants.some((one) => one.action === id); }

  /** Whether a record of the right covers the target: every thing it names, and its cards among those given. */
  covers(id, target) {
    const within = (given, asked) => (Array.isArray(given) ? Array.isArray(asked) && asked.length > 0 === given.length > 0 && asked.every((one) => given.includes(one)) : given === asked);
    return this.targets(id).some((given) => Object.keys(given).every((field) => within(given[field], target?.[field])));
  }

  /** Every right there is a switch for: the controller's, and one the agent holds that the controller does not name. */
  get ids() { return [...new Set([...this.actions.map((one) => one.id), ...this.grants.map((one) => one.action)])]; }

  get on() { return this.ids.filter((id) => this.has(id)).length; }

  /** The groups with their rights, as they are drawn; a group with none is not. */
  get groups() {
    const { ids } = this, placed = new Set(AgentRights.GROUPS.flatMap(([, list]) => list));
    return AgentRights.GROUPS.map(([group, list]) => [group, group === "other" ? ids.filter((id) => !placed.has(id)) : list.filter((id) => ids.includes(id))]).filter(([, list]) => list.length);
  }

  /** The records with this right given for exactly `targets`, a target once; none takes the right away. */
  given(id, targets) {
    const once = [...new Map(targets.map((target) => [AgentRights.key(target), target])).values()];
    return [...this.grants.filter((one) => one.action !== id), ...once.map((target) => ({ action: id, target }))];
  }

  /** What a change of the records gave and took, a right at a time: [{ id, targets }]. */
  static moved(before, after) {
    const keyed = (list) => new Map((list || []).map((one) => [`${one.action} ${AgentRights.key(one.target)}`, one])), was = keyed(before), now = keyed(after);
    const only = (from, but) => [...[...from].filter(([key]) => !but.has(key)).reduce((all, [, one]) => all.set(one.action, [...(all.get(one.action) || []), one.target]), new Map())].map(([id, targets]) => ({ id, targets }));
    return { given: only(now, was), taken: only(was, now) };
  }
}
