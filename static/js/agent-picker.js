// Choosing what a right is given for (#768, the owner's choice «1 · Выключатели»): everything by its name, a press each, saved in one go. The page of before asked for the ID of
// a machine, an engine, a model and a card in five fields, and gave one record at a time: «read the aliases of all thirteen groups» was thirteen forms.
//
// The picker holds what is chosen until it is saved, and draws itself inside the row of its right. What may be chosen comes from AgentPlaces; the target of a right to start a
// kept assembly comes from the controller as it is (`resources.assemblies`): which cards an assembly lands on is worked out there, and nowhere else.
import { AgentPlaces } from "./agent-places.js";
import { AgentRights } from "./agent-rights.js";
import { t } from "./i18n.js";
import { Button, Pill } from "./ui-parts.js";
import { escapeHtml } from "./utils.js";

export class AgentPicker {
  static WHERE = { hosts: "sysAgentsWhichHosts", groups: "sysAgentsWhichGroups", engines: "sysAgentsWhichEngines", stores: "sysAgentsWhichStores", models: "sysAgentsWhichModels", assemblies: "sysAgentsWhichAssemblies" };

  /** From how many things on there is one chip for them all. */
  static ALL = 4;

  /** `account`: the agent as it stood when the choice was shown — what is saved is a change of that; `right`, `kind`, `fields`: which right and what limits it; `places()`: the
   *  names of what may be chosen, as they were read last; `held`: what it is given for, null for a right that is not given; `near`: targets of the agent's other rights, offered
   *  unchosen; `wanted`: a target a refusal asked for, chosen from the start. */
  constructor({ account, right, kind, fields, places, held = null, near = [], wanted = null }) {
    Object.assign(this, { account, right, kind, fields, held, wanted, named: places, offered: new Map(), chosen: new Map(), adding: null });
    const all = this.listed;
    // A list is offered whole; of models and assemblies there are hundreds, and those the agent has to do with already are offered first.
    for (const target of [...(held || []), ...(AgentPlaces.FIELDS[kind] ? [] : near)]) this.offer(target);
    for (const target of held || []) this.choose(target);
    // The groups of parameters are asked for whole: all of them are on from the start. One thing to choose from is chosen. What a refusal asked for is chosen alone.
    if (wanted) this.choose(wanted);
    else if (!held && all && (kind === "groups" || all.length === 1)) for (const one of all) this.choose(this.target(one.id));
  }

  /** The names as of now: a list that is read while a person chooses is in the open form with the next drawing. */
  get places() { return this.named(); }

  /** The things of the list this right is limited by, [{ id, name }]; null for a right of models or assemblies, and for a list the controller did not read. */
  get listed() { return AgentPlaces.FIELDS[this.kind] ? this.places.choices(this.kind) : null; }

  target(id) { return { [AgentPlaces.FIELDS[this.kind]]: id }; }

  /** A target as this right names it, from one of another right or of a refusal: its own fields and no other — the same assembly is named by five of them to be started and by two to
   *  be stopped —, the rest of an assembly's as the controller works them out. Null where they are not all known. */
  of(target) {
    const whole = this.places.whole(target);
    return this.fields.every((field) => (whole[field] ?? "") !== "") ? Object.fromEntries(this.fields.map((field) => [field, whole[field]])) : null;
  }

  offer(target) { const one = this.of(target); if (one) this.offered.set(AgentRights.key(one), one); }

  choose(target) { const one = this.of(target); if (one) { this.offer(one); this.chosen.set(AgentRights.key(one), one); } }

  get targets() { return [...this.chosen.values()]; }

  // ── what a person does
  pressed(act, id) {
    if (act === "chip") { if (this.chosen.has(id)) this.chosen.delete(id); else this.chosen.set(id, this.offered.get(id) || this.target(JSON.parse(id)[0][1])); }
    else if (act === "all") this.everything();
    else if (act === "more") this.adding = this.adding ? null : this.begun();
    else if (act === "host") Object.assign(this.adding, this.begun(id), { engine: this.adding.engine, find: this.adding.find });
    else if (act === "card") { if (this.adding.cards.has(id)) this.adding.cards.delete(id); else this.adding.cards.add(id); } else if (act === "cpu") this.adding.cards.clear();
    else if (act === "model") this.choose({ hostId: this.adding.host, engineId: this.engine, modelId: id, gpuUuids: [...this.adding.cards].sort() });
    else if (act === "assembly") this.choose({ cellId: id });
  }

  everything() {
    const all = this.listed.map((one) => this.target(one.id)), whole = all.every((one) => this.chosen.has(AgentRights.key(one)));
    this.chosen.clear();
    if (!whole) for (const one of all) this.choose(one);
  }

  /** The form of one more model or assembly: its engine, and the words of its search, which stand while the engine changes. */
  changed(act, value) { if (this.adding && act === "engine") this.adding.engine = value; }
  typed(act, words) { if (this.adding && act === "find") this.adding.find = words; }

  /** The start of adding one: the machine, and its first card where it has any. */
  begun(host = this.places.resources.hosts?.[0]?.id || "") {
    const card = this.places.host(host)?.gpus?.[0]?.id;
    return { host, cards: new Set(card ? [card] : []), engine: "", find: "" };
  }

  /** The engines a model can be chosen for. */
  get engines() { return (this.places.choices("engines") || []).filter((one) => this.places.takes(one.id).length); }

  /** The engine of the form: the one a person chose while it is among them, else the first. */
  get engine() { const { engines } = this; return (engines.find((one) => one.id === this.adding.engine) || engines[0])?.id || ""; }

  // ── the drawing
  /** `waits`: a change of the agent is on its way, and the next one waits for its answer. */
  html(waits = false) {
    const { listed } = this, chips = this.chips();
    const unread = (AgentPlaces.FIELDS[this.kind] ? listed : this.places.hasLists) ? "" : `<p class="is-todo">${escapeHtml(t("sysAgentsUnread"))}</p>`;
    return `<div class="sys-picker" data-t="system-right-picker" data-t-id="${escapeHtml(this.right)}"><p class="sys-soft">${escapeHtml(t(AgentPicker.WHERE[this.kind]))}</p>${unread}`
      + `<div class="sys-chips" role="group" aria-label="${escapeHtml(t(AgentPicker.WHERE[this.kind]))}">${chips.join("")}${listed || unread ? "" : new Button({ text: t(this.kind === "models" ? "sysAgentsAddModel" : "sysAgentsAddAssembly"), attrs: `data-sys-act="pick-more" aria-expanded="${!!this.adding}" data-t="system-right-more"` }).html()}</div>`
      + `${this.adding && !unread ? this.form() : ""}<div class="sys-buttons">${new Button({ kind: "main", text: t("save"), disabled: waits || !this.chosen.size, attrs: `data-sys-act="right-save" data-sys-id="${escapeHtml(this.right)}" data-t="system-right-save"` }).html()}`
      + `${new Button({ text: t("cancel"), attrs: `data-sys-act="right-shut" data-sys-id="${escapeHtml(this.right)}" data-t="system-right-shut"` }).html()}</div></div>`;
  }

  chip(key, words) { return new Pill({ text: words, on: this.chosen.has(key), attrs: `data-sys-act="pick-chip" data-sys-id="${escapeHtml(key)}" data-t="system-right-chip" data-t-id="${escapeHtml(words)}"` }).html(); }

  chips() {
    const { listed } = this;
    if (!listed) return [...this.offered].map(([key, target]) => this.chip(key, AgentPlaces.FIELDS[this.kind] ? String(this.places.name(this.kind, target[AgentPlaces.FIELDS[this.kind]])) : this.places.chip(this.kind, target)));
    const rows = listed.map((one) => [AgentRights.key(this.target(one.id)), one.name]), known = new Set(rows.map(([key]) => key));
    // What the right is given for and the caravan has no more stands beside the rest: it can be taken off, and is not lost by a save.
    const gone = [...this.offered].filter(([key]) => !known.has(key)).map(([key, target]) => [key, String(this.places.name(this.kind, target[AgentPlaces.FIELDS[this.kind]]))]);
    const all = listed.length >= AgentPicker.ALL ? new Pill({ text: t("sysAgentsEvery", { n: listed.length }), on: rows.every(([key]) => this.chosen.has(key)), attrs: 'data-sys-act="pick-all" data-t="system-right-all"' }).html() : "";
    return [all, ...[...rows, ...gone].map(([key, words]) => this.chip(key, words))];
  }

  form() { return this.kind === "models" ? this.modelForm() : this.finds(this.assembliesFound(), "assembly"); }

  modelForm() {
    const { host, cards } = this.adding, { engine } = this, { unread, library } = this.places, hosts = this.places.resources.hosts || [], pill = (act, id, words, on) => new Pill({ text: words, on, attrs: `data-sys-act="pick-${act}" data-sys-id="${escapeHtml(id)}" data-t="system-right-${act}" data-t-id="${escapeHtml(id)}"` }).html();
    const line = (key, html) => `<div class="agent-line"><span>${escapeHtml(t(key))}</span><div class="sys-chips" role="group" aria-label="${escapeHtml(t(key))}">${html}</div></div>`;
    const gpus = this.places.host(host)?.gpus || [];
    return `<div class="agent-more" data-in-place="more">${hosts.length > 1 ? line("sysDriverMachine", hosts.map((one) => pill("host", one.id, one.name || one.id, one.id === host)).join("")) : ""}`
      + line("sysAgentsCards", gpus.map((one) => pill("card", one.id, String(this.places.card(host, one.id)), cards.has(one.id))).join("") + pill("cpu", "cpu", t("sysAgentsCpuOnly"), !cards.size))
      // Which engines take a model, and which models there are, the controller's settings alone say.
      + (unread ? `<p class="sys-soft">${escapeHtml(unread)}</p>` : "") + (library ? `<label class="agent-line"><span>${escapeHtml(t("sysAgentsEngine"))}</span><select data-sys-change="pick-engine" data-t="system-right-engine">${this.engines.map((one) => `<option value="${escapeHtml(one.id)}"${one.id === engine ? " selected" : ""}>${escapeHtml(one.name)}</option>`).join("")}</select></label>${this.finds(this.modelsFound(), "model")}` : "") + "</div>";
  }

  /** What a list keeps of its things by the words typed: each of them somewhere in the name. */
  found(rows) {
    const words = this.adding.find.toLowerCase().split(/\s+/).filter(Boolean);
    return rows.filter((one) => words.every((word) => `${one.name} ${one.more || ""}`.toLowerCase().includes(word)));
  }

  modelsFound() {
    const { host, cards } = this.adding, { engine } = this, key = (id) => AgentRights.key({ hostId: host, engineId: engine, modelId: id, gpuUuids: [...cards] });
    return this.found(this.places.models(engine)).map((one) => ({ ...one, on: this.chosen.has(key(one.id)) }));
  }

  /** The kept assemblies; one the controller cannot name the cards of has no right to be started, and says why. */
  assembliesFound() {
    const row = (one) => {
      const target = this.of(one);
      return { id: one.cellId, name: String(this.places.assembly(one.cellId)), more: String(this.places.name("hosts", one.hostId)), why: target ? "" : t(AgentPlaces.unnamed(one)), on: !!target && this.chosen.has(AgentRights.key(target)) };
    };
    return this.found(this.places.assemblies.map(row)).sort((a, b) => a.name.localeCompare(b.name));
  }

  finds(rows, act) {
    const words = t(act === "model" ? "sysFreeFind" : "sysAgentsFindAssembly");
    const row = (one) => `<li><button type="button" data-sys-act="pick-${act}" data-sys-id="${escapeHtml(one.id)}" data-t="system-right-find" data-t-id="${escapeHtml(one.id)}" aria-pressed="${!!one.on}"${one.why ? " disabled" : ""}><bdi>${escapeHtml(one.name)}</bdi>${one.more ? ` <span class="sys-soft"><bdi>${escapeHtml(one.more)}</bdi></span>` : ""}${one.why ? ` <span class="sys-soft">${escapeHtml(one.why)}</span>` : ""}</button></li>`;
    return `<div class="agent-finds" data-in-place="finds"><input type="search" value="${escapeHtml(this.adding.find)}" data-sys-type="pick-find" data-t="system-right-type" placeholder="${escapeHtml(words)}" aria-label="${escapeHtml(words)}" autocomplete="off">`
      + `${rows.length ? `<ul>${rows.map(row).join("")}</ul>` : `<p class="sys-soft">${escapeHtml(t("sysFreeNothingFound"))}</p>`}</div>`;
  }
}
