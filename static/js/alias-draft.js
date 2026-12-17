// An alias as it stands in the editor before «Save» (#649): what the person typed, kept apart from what the controller stores. The draft
// knows how to say whether it differs from the stored alias, what is still missing before it can be saved, and what the controller's
// `put` takes. It decides no rule of the alias — the controller refuses what does not fit (POST /api/aliases/preview and /put); the
// draft only names what is empty, so «Save» does not send what nobody wrote.
import { AliasCommandText } from "./alias-command-text.js";

export class AliasDraft {
  /** A value type is chosen by the person; until then the draft names it missing, not «number». */
  static NO_TYPE = null;

  constructor({ id = null, name = "", comment = "", group = "", role = null, part = null, type = AliasDraft.NO_TYPE, number = {}, extensions = "", typed = {}, tabs = [] } = {}) {
    Object.assign(this, { id, name, comment, group, role, type, tabs: [...tabs] });
    this.number = { integer: !!number.integer, min: number.min ?? "", max: number.max ?? "", unit: number.unit ?? "" };
    this.extensions = extensions;
    this.part = part && JSON.parse(JSON.stringify(part));
    this.typed = typed;                       // engine ID number → what is typed for it (AliasCommandText.typed)
    this.heldRole = role;                     // the role the controller has on record for this alias
    this.saved = this.fingerprint();
  }

  /** The draft of a stored alias (`row` of `GET /api/aliases`). */
  static of(row) {
    const type = row.template?.type ?? AliasDraft.NO_TYPE;
    const typed = {};
    for (const [number, command] of Object.entries(row.commands || {})) typed[number] = AliasCommandText.typed(type, command);
    return new AliasDraft({
      id: row.id, name: row.name, comment: row.comment, group: row.group, role: row.role ?? null, part: row.part, type,
      number: type === "number" ? row.template : {}, extensions: type === "file" ? (row.template.extensions || []).join(" ") : "",
      typed, tabs: Object.keys(row.commands || {}),
    });
  }

  /** The draft of a new alias: nothing typed, in `group`. */
  static blank(group) { return new AliasDraft({ group }); }

  get isNew() { return this.id === null; }

  fingerprint() {
    return JSON.stringify([this.name, this.comment, this.group, this.role, this.part, this.type, this.number, this.extensions, this.commandsJson(), [...this.tabs].sort()]);
  }

  /** Whether the person changed anything since the draft was made or saved. */
  get dirty() { return this.fingerprint() !== this.saved; }
  markSaved() { this.heldRole = this.role; this.saved = this.fingerprint(); }

  /** A role chosen, or cleared with "": the role fixes the type and the whole-number rule, so the draft takes them from the role's `template`
   *  (the controller's) at once, before «Save». The role gives the outer bounds of a number: a bound the alias has already, inside them,
   *  stays (an alias may narrow the bounds, never widen them); one that is empty or outside becomes the role's own. */
  claimRole(role, template) {
    this.role = role || null;
    if (!role || !template) return;
    this.setType(template.type);
    if (template.type !== "number") return;
    this.number.integer = !!template.integer;
    for (const key of ["min", "max"]) if (!AliasDraft.within(this.number[key], template)) this.number[key] = template[key];
  }

  /** Whether the bound `raw` is a number inside the outer bounds of a number role `template`. */
  static within(raw, template) {
    const text = String(raw ?? "").trim(), value = Number(text);
    return text !== "" && Number.isFinite(value) && value >= template.min && value <= template.max;
  }

  // ── the type ──────────────────────────────────────────────────────────────────────────────────────

  /** Another type: the typed words stay for the types that read them the same way; a boolean and the others do not share a line. */
  setType(type) {
    if (type === this.type) return;
    const boolean = (kind) => kind === "boolean";
    for (const number of this.tabs) {
      const now = this.typed[number];
      const line = now?.line ?? now?.on ?? "";
      this.typed[number] = boolean(type) ? { on: "", off: "" } : type === "list" ? { line: boolean(this.type) ? "" : line, choices: now?.choices ?? [] } : { line: boolean(this.type) ? "" : line };
      if (now?.places) this.typed[number].places = now.places;
    }
    if (!["number", "list"].includes(type)) this.part = null;
    if (type === "list" && this.part) delete this.part.unit;
    this.type = type;
  }

  /** Only an explicit removal clears the alternatives. Leaving the file editor alone keeps the old command shape. */
  selectPart(enabled) {
    this.part = enabled ? this.part || { masks: [] } : null;
    if (!enabled) for (const command of Object.values(this.typed)) delete command.places;
  }

  placeLine(number, place, line) {
    const command = this.typed[number];
    const places = command.places ||= { card: [], ram: [], ssd: [] };
    places[place] = AliasCommandText.split(line);
    if (!Object.values(places).some((words) => words.length)) delete command.places;
  }

  templateJson() {
    if (this.type === "number") {
      const out = { type: "number", integer: this.number.integer };
      for (const key of ["min", "max"]) if (String(this.number[key]).trim() !== "") out[key] = Number(this.number[key]);
      if (String(this.number.unit).trim() !== "") out.unit = String(this.number.unit).trim();
      return out;
    }
    if (this.type === "file") return { type: "file", extensions: this.extensions.split(/[\s,]+/).filter(Boolean) };
    return this.type ? { type: this.type } : null;
  }

  // ── the commands ──────────────────────────────────────────────────────────────────────────────────

  commandsJson() {
    const out = {};
    for (const number of this.tabs) {
      const command = AliasCommandText.store(this.type, this.typed[number] || {});
      if (!command) continue;
      if (this.type !== "file" && !this.part) delete command.places;
      out[number] = command;
    }
    return out;
  }

  addTab(number, from = null) {
    if (this.tabs.includes(number)) return;
    this.tabs.push(number);
    this.typed[number] = from && this.typed[from] ? JSON.parse(JSON.stringify(this.typed[from])) : AliasCommandText.typed(this.type, null);
  }

  removeTab(number) { this.tabs = this.tabs.filter((n) => n !== number); delete this.typed[number]; }

  copyCommand(from, to) {
    if (!this.typed[from]) return;
    if (!this.tabs.includes(to)) this.tabs.push(to);
    this.typed[to] = JSON.parse(JSON.stringify(this.typed[from]));
  }

  // ── what is missing, what is sent ─────────────────────────────────────────────────────────────────

  /** The names of what is still empty: «name», «comment», «group», «type», «command». The page says each in words. */
  get missing() {
    const out = [];
    if (!this.name.trim()) out.push("name");
    if (!this.comment.trim()) out.push("comment");
    if (!this.group) out.push("group");
    if (!this.type) out.push("type");
    else if (Object.keys(this.commandsJson()).length === 0) out.push("command");
    return out;
  }

  /** Read a part for one model. Pass the preview through verbatim, including errors, unknown bytes and a measured zero.
   *  Neither the selected path nor the result belongs in the saved alias. */
  previewPart(write, modelPath) {
    return write("/api/aliases/preview", { ...this.payload(), modelPath });
  }

  /** The body of `POST /api/aliases/put` (or `/preview`). A free role is claimed by it; a role already held moves only by /api/aliases/role. */
  payload() {
    const body = { name: this.name.trim(), comment: this.comment.trim(), group: this.group, template: this.templateJson(), commands: this.commandsJson() };
    if (this.part) body.part = this.part;
    if (this.id !== null) body.id = this.id;
    if (this.role && this.role !== this.heldRole) body.role = this.role;
    return body;
  }
}
