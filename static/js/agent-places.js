// What an agent's right is limited to, by its names (#768): machines, their cards, groups of parameters, engines, stores, models, assemblies. The controller keeps a right by
// IDs, and the page of before showed them and asked a person to type them. A thing the caravan has no more keeps its ID, and is said to be gone: a right is never hidden.
import { CellName } from "./cell-name.js";
import { EngineGroups } from "./engine-groups.js";
import { t } from "./i18n.js";
import { IsolatedPhrase, IsolatedWords } from "./isolated-words.js";
import { LibraryPath, ModelTable } from "./library-path.js";
import { runnerAvailability } from "./llama-edit.js";
import { ModelCopy } from "./model-copy.js";
import { ParamGroupEditor } from "./param-group-editor.js";
import { QuantFile } from "./quant-file.js";
import { SystemParts } from "./system-row.js";
import { escapeHtml } from "./utils.js";

export class AgentPlaces {
  /** `resources`: what the controller checks a right against; `nodes`: the board's picture; `library`: the controller's state, with its `runners`, `models` and `artifacts`; each
   *  null while it is not known; `unread`: why the library is not known now, in words, "" for one that is; `sure`: whether what the first two have not is no more. */
  constructor({ resources, nodes = null, library = null, unread = "", sure = false }) { Object.assign(this, { resources: resources || {}, nodes, library, unread, sure }); }

  static LISTS = { hosts: "hosts", groups: "groups", engines: "engines", stores: "stores" };
  static FIELDS = { hosts: "hostId", groups: "groupId", engines: "engineId", stores: "storeId" };

  /** What a thing of a list is called: an engine by the owner's name or its package's, a group by its word. */
  static named(kind, row) {
    if (kind === "engines") return EngineGroups.label(row) || row.id;
    if (kind === "groups") return ParamGroupEditor.label(row);
    return row.name || row.id;
  }

  /** What may be chosen of a kind, [{ id, name }]; null where the controller could not read its list. */
  choices(kind) {
    const rows = this.resources[AgentPlaces.LISTS[kind]];
    return Array.isArray(rows) ? rows.map((row) => ({ id: row.id, name: AgentPlaces.named(kind, row) })) : null;
  }

  /** The name of one of them; its ID while the list is not read, and its ID said to be gone where the list has it not. */
  name(kind, id) {
    const rows = this.choices(kind), found = rows?.find((one) => one.id === id);
    return found ? found.name : rows ? this.gone(id) : id;
  }

  gone(id) { return this.sure ? new IsolatedPhrase("sysAgentsGone", { name: id }) : id; }

  /** Whether the controller's lists are known at all. */
  get hasLists() { return !!this.resources.hosts; }

  // ── cards
  host(id) { return (this.resources.hosts || []).find((one) => one.id === id) || null; }

  /** A card's name, without its maker's: what stands on the board. Two alike of one machine are told by their place. */
  card(host, uuid) {
    const cards = this.host(host)?.gpus || [], at = cards.findIndex((one) => one.id === uuid);
    if (at < 0) return this.gone(uuid);
    const name = (one) => String(one.name || one.id).replace(/^NVIDIA (GeForce )?/, "");
    return cards.filter((one) => name(one) === name(cards[at])).length > 1 ? `${name(cards[at])} №${at + 1}` : name(cards[at]);
  }

  // ── models
  runner(engine) { return (this.library?.runners || []).find((one) => one.id === engine) || null; }

  /** The models of the library that an engine is given by their paths, each path with its row: a model of several files is its first one, as everywhere. */
  get files() {
    const whole = (one) => (one.kind || "model") === "model" && (ModelCopy.part(one.path)?.index ?? 1) === 1;
    return (this.known ??= new Map([...(this.library?.models || []).filter(whole), ...(this.library?.artifacts || [])].map((one) => [one.path, one])));
  }

  /** A model of the library by its folders: the model, and the quant it lies in. */
  static called(path) {
    const at = new LibraryPath(path);
    return [at.listed() || path, at.quant()].filter(Boolean).join(" ");
  }

  /** What tells a model from the others of the library its folders call the same: its author where they are several, and the words of its file's name where one folder holds
   *  several; "" for one that is alone. */
  apart(path) {
    this.alike ??= Map.groupBy(this.files.keys(), AgentPlaces.called);
    const author = (one) => one.split("/")[1] || "", same = this.alike.get(AgentPlaces.called(path)) || [], beside = same.filter((one) => author(one) === author(path)), at = beside.indexOf(path);
    return [new Set(same.map(author)).size > 1 ? author(path) : "", beside.length > 1 && at >= 0 ? QuantFile.apart(beside.map((one) => new QuantFile(one).title))[at] || new QuantFile(path).title : ""].filter(Boolean).join(" · ");
  }

  /** A model as its engine names it: a word of the engine's own table, or a model of the library. */
  model(engine, id) {
    const table = ModelTable.of(this.runner(engine));
    if (table) return table.pick(id)?.label || id;
    const apart = this.apart(id);
    return `${AgentPlaces.called(id)}${apart ? ` (${apart})` : ""}`;
  }

  /** What an engine can be given for its model: the words of its own table, else the library's models the page's one check lets it run (runnerAvailability), and what its kept
   *  assemblies run besides — a model that lies in no library of the caravan is known by them alone. None for an engine that takes no model. */
  takes(engine) {
    this.taken ??= new Map();
    if (!this.taken.has(engine)) this.taken.set(engine, this.found(this.runner(engine)));
    return this.taken.get(engine);
  }

  found(runner) {
    const table = ModelTable.of(runner);
    if (!runner?.modelField) return [];
    if (table) return table.rows.map((row) => row.word);
    const rowOf = (path) => this.files.get(path), held = this.assemblies.filter((one) => one.engineId === runner.id && one.modelId).map((one) => one.modelId);
    return [...new Set([...(runner.sharedPicker === "ignored" ? [] : [...this.files.keys()].filter((path) => runnerAvailability(runner, "", path, rowOf).ok)), ...held])];
  }

  /** The same with their names, [{ id, name }]. */
  models(engine) { return this.takes(engine).map((id) => ({ id, name: this.model(engine, id) })); }

  // ── assemblies
  /** The kept assemblies with the target a right to start each of them holds, as the controller works it out: an assembly it cannot name the cards of has none of it but its
   *  machine and its ID. */
  get assemblies() { return this.resources.assemblies || []; }

  /** A target with what the controller knows of its assembly beside what it says itself: a refusal and a right to stop name an assembly by its ID alone. */
  whole(target) { return { ...this.assemblies.find((one) => one.cellId === target?.cellId), ...target }; }

  /** Why no right can name an assembly to be started, the key of its words: its cards are not known, or it names no model. */
  static unnamed(one) { return Array.isArray(one.gpuUuids) ? (one.modelId ? "" : "sysAgentsNoModel") : "sysAgentsNoCards"; }

  /** An assembly by the name the board calls it; its ID while the picture is not known, and its ID said to be gone where the caravan has it not. */
  assembly(id) {
    if (!this.nodes) return id;
    const row = this.nodes.flatMap((one) => one.servers || []).find((one) => one.cellId === id);
    return row ? new CellName(row).title : this.gone(id);
  }

  // ── a right's limits in one line
  static join(parts) { return parts.join(" · "); }

  /** A list of names, each kept apart from the words around it. */
  static listed(names) { return names.map((one) => (one instanceof IsolatedPhrase ? one.html() : `<bdi>${escapeHtml(one)}</bdi>`)).join(", "); }

  /** `targets` of a right of this kind, as markup: names, the models of an engine beside one another before their cards, and all of a machine after its name. */
  said(kind, targets) {
    if (kind === "all") return IsolatedWords.html("sysAgentsWhole", {});
    if (AgentPlaces.FIELDS[kind]) return this.some(kind, targets.map((one) => one[AgentPlaces.FIELDS[kind]]));
    if (kind !== "models" && kind !== "assemblies") return AgentPlaces.listed(targets.map((one) => JSON.stringify(one)));
    const hosts = [...new Set(targets.map((one) => one.hostId))], of = (host) => targets.filter((one) => one.hostId === host);
    const what = (host) => (kind === "models" ? this.placed(of(host)) : AgentPlaces.listed(of(host).map((one) => this.assembly(one.cellId))));
    return AgentPlaces.join(hosts.map((host) => `${AgentPlaces.listed([this.name("hosts", host)])}: ${what(host)}`));
  }

  some(kind, ids) {
    const all = this.choices(kind);
    if (kind === "groups" && all?.length > 1 && ids.length === all.length && all.every((one) => ids.includes(one.id))) return IsolatedWords.html("sysAgentsAllGroups", {}, { n: all.length });
    return AgentPlaces.listed(ids.map((id) => this.name(kind, id)));
  }

  /** The models of one machine: those of one engine on the same cards are said once. */
  placed(targets) {
    const lines = new Map();
    for (const one of targets) {
      const key = AgentPlaces.join([one.engineId, ...[...one.gpuUuids].sort()]);
      lines.set(key, { ...one, models: [...(lines.get(key)?.models || []), this.model(one.engineId, one.modelId)] });
    }
    return AgentPlaces.join([...lines.values()].map((one) => {
      const what = `${AgentPlaces.listed([this.name("engines", one.engineId)])} ${AgentPlaces.listed(one.models)}`;
      const cards = AgentPlaces.listed(one.gpuUuids.map((uuid) => this.card(one.hostId, uuid)));
      return cards ? SystemParts.filled("sysAgentsOnCards", { what, cards }) : SystemParts.filled("sysAgentsOnCpu", { what });
    }));
  }

  /** A target as the words of one chip, without markup: its engine, its model and its cards, or an assembly's name; the machine where the caravan has several. */
  chip(kind, target) {
    const several = this.resources.hosts?.length <= 1 ? [] : [this.name("hosts", target.hostId)];
    const cards = target.gpuUuids?.length ? target.gpuUuids.map((uuid) => String(this.card(target.hostId, uuid))).join(" + ") : t("sysAgentsCpu");
    return AgentPlaces.join([...(kind === "assemblies" ? [this.assembly(target.cellId)] : [this.name("engines", target.engineId), this.model(target.engineId, target.modelId), cards]), ...several].map(String));
  }
}
