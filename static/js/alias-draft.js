// An alias as it stands in the editor before «Save» (#649): what the person typed, kept apart from what the controller stores. The draft
// knows how to say whether it differs from the stored alias, what is still missing before it can be saved, and what the controller's
// `put` takes. It decides no rule of the alias — the controller refuses what does not fit (POST /api/aliases/preview and /put); the
// draft only names what is empty, so «Save» does not send what nobody wrote.
import { AliasCommandText } from "./alias-command-text.js";

export class AliasDraft {
  /** A value type is chosen by the person; until then the draft names it missing, not «number». */
  static NO_TYPE = null;

  constructor({ id = null, name = "", comment = "", group = "", role = null, part = null, type = AliasDraft.NO_TYPE, number = {}, extensions = "", typed = {}, tabs = [], notes = [] } = {}) {
    Object.assign(this, { id, name, comment, group, role, type, tabs: [...tabs] });
    this.number = { integer: !!number.integer, min: number.min ?? "", max: number.max ?? "", unit: number.unit ?? "" };
    this.extensions = extensions;
    this.part = part && JSON.parse(JSON.stringify(part));
    this.typed = typed;                       // engine ID number → what is typed for it (AliasCommandText.typed)
    this.notes = notes.map((row) => ({ value: String(row.value ?? ""), note: String(row.note ?? "") }));   // `valueNotes`: what each value is for, one note to a value for every engine ID (#692)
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
      typed, tabs: Object.keys(row.commands || {}), notes: row.valueNotes || [],
    });
  }

  /** The draft of a new alias: nothing typed, in `group`. */
  static blank(group) { return new AliasDraft({ group }); }

  get isNew() { return this.id === null; }

  fingerprint() {
    return JSON.stringify([this.name, this.comment, this.group, this.role, this.part, this.type, this.number, this.extensions, this.commandsJson(), [...this.tabs].sort(), this.notesJson()]);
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
    this.notes = [];                          // a note belongs to a value of the old type: it is not read as one of the new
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

  // ── the notes of the values (#692) ────────────────────────────────────────────────────────────────

  /** What the controller takes of a row, so the page does not let through what it refuses in English: 64 rows, 80 characters for a word of a
   *  list, 400 for a note, no control character (a line break is the box's own, a note of the agent's may have one). */
  static ROWS_MAX = 64;
  static WORD_MAX = 80;
  static NOTE_MAX = 400;

  /** A line typed or pasted into a box: control characters become spaces, the rest is cut at `max` characters. */
  static line(text, max) {
    return Array.from(String(text).replace(/[\u0000-\u001f\u007f-\u009f]/g, " ")).slice(0, max).join("");
  }

  get hintsFull() { return this.notes.length >= AliasDraft.ROWS_MAX; }
  choicesFull(number) { return (this.typed[number]?.choices || []).length >= AliasDraft.ROWS_MAX; }

  /** The words of a value: "" for a value nobody explained. The note is the alias's, one for every engine ID. */
  noteOf(value) { return this.notes.find((row) => row.value === value)?.note ?? ""; }

  /** A note set for a value of a list or a switch: the row stands with its words, and goes when they are cleared. A row of a value no engine
   *  ID names any more stays — the controller keeps it and the page does not show it — until the person clears its words. */
  setNote(value, note) {
    const row = this.notes.find((one) => one.value === value);
    if (row) row.note = note;
    else if (note.trim() !== "") this.notes.push({ value, note });
    this.notes = this.notes.filter((one) => one.note.trim() !== "" || !["list", "boolean"].includes(this.type));
  }

  /** The hints of a number, a file or a text: rows in the order written. */
  addHint() { this.notes.push({ value: "", note: "" }); }
  removeHint(index) { this.notes.splice(index, 1); }
  setHint(index, key, text) { if (this.notes[index]) this.notes[index][key] = text; }

  /** A variant typed in the tab of engine ID `number`: a blank row stands until a word is written. */
  addChoice(number) { (this.typed[number].choices ||= []).push(""); }
  removeChoice(number, index) { this.typed[number].choices.splice(index, 1); }

  /** The word of a variant changed: its note goes with it where no other engine ID names the old word, and is copied where one does. A word
   *  that has a note of its own keeps it. */
  renameChoice(number, index, word) {
    const choices = this.typed[number].choices, old = choices[index];
    choices[index] = word;
    const taken = this.notes.find((row) => row.value === old);
    if (!taken || old.trim() === "" || word.trim() === "" || this.notes.some((row) => row.value === word)) return;
    const used = this.tabs.some((other) => (this.typed[other]?.choices || []).includes(old));
    if (used) this.notes.push({ value: word, note: taken.note });
    else taken.value = word;
  }

  /** The rows as the controller takes them: no row without a word, and for a list or a switch no row without words of its own. */
  notesJson() {
    const named = this.notes.map((row) => ({ value: row.value.trim(), note: row.note.trim() })).filter((row) => row.value !== "");
    return ["list", "boolean"].includes(this.type) ? named.filter((row) => row.note !== "") : named;
  }

  /** What stops «Save» before the controller is asked: a value written twice — in the hints or in the variants of one engine ID —, or
   *  words with no value beside them. `{key, value}` (the words of `paramsNotes…`), or null. */
  get noteProblem() {
    if (this.notesJson().length > AliasDraft.ROWS_MAX) return { key: "paramsNotesTooMany", value: "" };
    if (this.type === "list") {
      for (const number of this.tabs) {
        const seen = new Set();
        for (const word of (this.typed[number]?.choices || []).map((one) => one.trim()).filter(Boolean)) {
          if (seen.has(word)) return { key: "paramsNotesTwice", value: word };
          seen.add(word);
        }
      }
      return null;
    }
    if (this.type === "boolean") return null;
    const seen = new Set();
    for (const row of this.notes) {
      const value = row.value.trim();
      if (value === "") { if (row.note.trim() !== "") return { key: "paramsNotesNoValue", value: "" }; continue; }
      if (seen.has(value)) return { key: "paramsNotesTwice", value };
      seen.add(value);
    }
    return null;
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
    const notes = this.notesJson();
    body.valueNotes = notes;   // the whole list, every time, with the rows the page does not show — an empty list is what clears; a save without the field keeps (#692)
    if (this.id !== null) body.id = this.id;
    if (this.role && this.role !== this.heldRole) body.role = this.role;
    return body;
  }
}
