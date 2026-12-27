import { AliasRoles } from "./alias-roles.js";
import { boardCell } from "./remote-cells.js";
import { SavedRun } from "./saved-run.js";
import { topology, TOPOLOGY_READINGS } from "./state.js";

// «Saved», and «Saved, and the process still runs on what it was started with», for the settings of an assembly (issue #652). When the page says it and
// when it stops is the page's one memory (saved-run.js); what that memory compares is told here.
//
// Two records of the board cannot be compared as they are. A field typed and brought back stays in the record as an empty word or as the default it
// was shown by, and the form reads both records alike. To the operator these are the same settings, and nothing waits for a restart. So a
// record and what the form reads of it are kept as the same settings, and so are what the form saved and the record that came of it.

/** The settings of one saved assembly, as the memory of its process is told them. */
export class SettingsRun {
  static PLACE = "settings";
  static kept = new Map();

  /** The one of the assembly in the board's row `server`, for every hand that asks. */
  static of(server) {
    const run = SavedRun.of(server.clientId, String(server.cellId));
    if (!SettingsRun.kept.has(run)) SettingsRun.kept.set(run, new SettingsRun(run));
    return SettingsRun.kept.get(run);
  }

  /** A reading of the board landed. Every assembly is followed, shown or not: what a process runs is known from the first reading that names it. */
  static follow() {
    for (const node of topology?.nodes || []) for (const server of node.servers || []) SettingsRun.of(server).read(server);
  }

  /** The form was filled with assembly `key` and reads it as `form` ({config, values, engineId}). */
  static filled(key, form) {
    const server = boardCell(key);
    if (server) SettingsRun.of(server).same(SettingsRun.recorded(server), SettingsRun.ofForm(server.slotConfig, form));
  }

  /** The controller took `record` as the settings of assembly `key`, and the form reads it as `form`; `pending` is what its answer says of a restart
   *  (SavedRun.save). The answer is the line to say of it (`line`). */
  static saved(key, record, form = record, pending = null) {
    const server = boardCell(key);
    if (server) SettingsRun.of(server).save(SettingsRun.words(record), SettingsRun.ofForm(record.config, form), pending);
    return SettingsRun.line(key);
  }

  /** Whether the board's row of assembly `key` may still be of before the last save here: no reading that set out after the controller's answer has come. */
  static waits(key) {
    const server = boardCell(key);
    return !!server && SettingsRun.of(server).sent !== null;
  }

  /** The dictionary's key of the line under the settings of assembly `key`: saved here, and whether that waits for a restart. "" is no line: nothing was
   *  saved here since its launch. */
  static line(key, dismiss) {
    const server = boardCell(key);
    return server ? SettingsRun.of(server).run.line(SettingsRun.PLACE, dismiss) : "";
  }

  /** Settings in one string. An empty field, or an empty list of the train's places, is no field, and the order says nothing. The role words are the
   *  controller's reading of the values. */
  static words({ config, values, engineId }) {
    const empty = (word) => (word ?? "") === "" || (typeof word === "object" && !Object.keys(word).length);
    const said = (map) => Object.entries(map || {}).filter(([key, word]) => key !== AliasRoles.KEY && !empty(word)).sort(([a], [b]) => (a < b ? -1 : 1));
    return JSON.stringify([said(config), values ? said(values) : null, engineId || ""]);
  }

  /** What the form reads of a record, with the lists of the record's `config` it has no field for: a projector the train moved to another card is another
   *  start, though the form reads both records alike (#750). */
  static ofForm(config, form) {
    const lists = Object.entries(config || {}).filter(([, word]) => word && typeof word === "object");
    return SettingsRun.words({ ...form, config: { ...form.config, ...Object.fromEntries(lists) } });
  }

  static recorded({ slotConfig, slotValues, engineId }) {
    return SettingsRun.words({ config: slotConfig, values: slotValues, engineId });
  }

  constructor(run) {
    this.run = run;
    // Sets of words, each set of the same settings.
    this.alike = [];
    // What was saved here and no reading has shown yet: its words, and the number of the last reading that had set out by then. Null: nothing.
    this.sent = null;
  }

  read(server) {
    this.run.see(server);
    // A reading that set out before the controller's answer may say the settings of before the save.
    if (this.sent && TOPOLOGY_READINGS.held <= this.sent.asked) return;
    const words = SettingsRun.recorded(server);
    if (this.sent) this.same(words, this.sent.words);
    this.sent = null;
    this.note(words);
  }

  save(words, read, pending) {
    this.same(words, read);
    this.sent = { words, asked: TOPOLOGY_READINGS.asked };
    this.run.save(SettingsRun.PLACE, pending);
    this.note(words);
  }

  same(words, others) {
    const met = this.alike.filter((one) => one.has(words) || one.has(others));
    this.alike = [...this.alike.filter((one) => !met.includes(one)), new Set([words, others, ...met.flatMap((one) => [...one])])];
  }

  /** What is saved now, told to the memory. The same settings are told in the words the process was first heard to run by. */
  note(words) {
    const runs = this.run.said.get(SettingsRun.PLACE)?.runs;
    this.run.note(SettingsRun.PLACE, this.alike.some((one) => one.has(words) && one.has(runs)) ? runs : words);
  }
}
