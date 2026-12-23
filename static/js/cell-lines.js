import { AliasRoles } from "./alias-roles.js";
import { BuildLineSources } from "./build-values.js";
import { NewCellDefaults } from "./cell-defaults.js";
import { t } from "./i18n.js";

/**
 * The launch command of the saved builds, as the controller builds it for each of them (#651, #752). The page builds no command of its own: until #651
 * the panel of a server rewrote the builder in JS, and drew a line no start runs.
 *
 * A build is asked about as it stands: the one the form holds as «Apply» would save it, any other as it is saved. The controller names each word's source
 * by trying the build's fields one by one (`CellCommand::token_owners`), so it is asked once a build as it stands (`basis`), and a moment after the last
 * change of it. An answer to an older question is let go; until the new one comes the words the build had stand where they stood.
 */
export class CellLines {
  /** The wait before a build that changed is asked about, ms: one question for a number carried along its slider, not one a point. */
  static WAIT = 250;
  /** How long a command nobody could be asked for stands so before the next drawing asks again, ms. */
  static PATIENCE = 15000;

  /** `ask(config, hostId, engineId, values)`: the asking (BuildLineSources.ask); `now()`: the clock. */
  constructor({ ask = (...said) => BuildLineSources.ask(...said), now = () => Date.now() } = {}) {
    this.ask = ask;
    this.now = now;
    /** The build's key → its last question: { basis, reply, asking, at }. */
    this.kept = new Map();
  }

  /** The build as it is asked about: its fields, without the role words the controller lays over them for the page (AliasRoles.KEY, never saved) and with
   *  the machine's own folder of models where the record names none, as the rest of the page has it (NewCellDefaults); its machine; its engine ID ("" for
   *  none); and its values by alias ID, null for a build that keeps none — a build on values starts from its values, and is asked so. */
  static build(config, hostId, engineId, values = null) {
    const fields = NewCellDefaults.housed({ ...(config || {}) });
    delete fields[AliasRoles.KEY];
    const kept = values && typeof values === "object" && !Array.isArray(values) ? { ...values } : null;
    return { config: fields, hostId: String(hostId || ""), engineId: String(engineId || ""), values: kept };
  }

  static basis(build) { return JSON.stringify([build.config, build.hostId, build.engineId, build.values]); }

  /** Asks for the command of `build`, unless it is asked for or answered already; `drawn()` is told of the answer. Whether it asks. One that is not a saved
   *  build says what its question is of, and how it is put (`basis`, `ask`: launch-line.js). */
  follow(key, build, drawn, { basis = CellLines.basis(build), ask = () => this.ask(build.config, build.hostId, build.engineId, build.values) } = {}) {
    const kept = this.kept.get(key);
    if (kept?.basis === basis && (kept.asking || kept.reply || this.now() - kept.at < CellLines.PATIENCE)) return false;
    clearTimeout(kept?.timer);
    const line = { basis, reply: kept?.reply ?? null, asking: true, at: 0, timer: null };
    this.kept.set(key, line);
    line.timer = setTimeout(async () => {
      const reply = await Promise.resolve().then(ask).catch(() => null);
      if (this.kept.get(key) !== line) return;
      Object.assign(line, { reply, asking: false, at: this.now() });
      drawn();
    }, CellLines.WAIT);
    return true;
  }

  /** The next drawing asks for the command of build `key` again, and its words stand until then: what it is built by was read anew. */
  again(key) {
    const line = this.kept.get(key);
    if (line) line.basis = null;
  }

  /** The words of build `key` are let go: they are another build's now. */
  forget(key) {
    clearTimeout(this.kept.get(key)?.timer);
    this.kept.delete(key);
  }

  /** What is known of the command of build `key`: `{ state, words }` as BuildLineSources.said has it — with the words it had while a new one is asked
   *  for —, and `named`: whether the answer tells which alias each word is of. `owners`, `flags`: how a line of fields is read (BuildLineSources.words). */
  said(key, owners = new Map(), flags = []) {
    const line = this.kept.get(key);
    if (!line || (line.asking && !line.reply)) return { state: "asking", words: [], named: false };
    const said = BuildLineSources.said(line.reply, owners, flags), named = !!said.words.length && line.reply.aliases?.length === said.words.length;
    return line.asking ? { state: "asking", words: said.words, command: said.command, named } : { ...said, named };
  }

  /** The words of alias `id` in the command `said`; none for a value the command says nothing of; null where nobody can tell: it is being built, or its
   *  answer names no alias. */
  static of(said, id) {
    const words = said.words.filter((one) => one.alias === id).map((one) => one.word);
    if (words.length) return words;
    return said.state === "ready" && said.named ? [] : null;
  }

  /** What stands in the place of a command that is not there: that it is asked for, the controller's refusal in the page's words, that there is nothing to
   *  build it of, or that the controller could not be asked. */
  static gap(said) {
    if (said.state === "refused") return BuildLineSources.refusalWords(said);
    return t({ asking: "bvLineAsking", unavailable: "commandPreviewUnavailable" }[said.state] || "bvLineNone");
  }
}
