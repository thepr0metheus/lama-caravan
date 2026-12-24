// The window «Delete … v0.2.13.1» on /engines (issue #760): one version of an engine, from an opened row of the table — the way to delete what the strip does not
// offer, the only version of an engine among it. It says what goes — the folder from every machine that holds it, the engine IDs with their commands —, what
// stays, and that there is no way back. The version goes the way the strip's window sends it, by the same question: whether somebody needs it. One that somebody
// took while the window stood open is not deleted, and the window says by whom.
import { EngineAges } from "./engine-ages.js";
import { EngineMoves } from "./engine-moves.js";
import { EngineMovesWords } from "./engine-moves-words.js";
import { EngineTicksWindow } from "./engine-ticks-window.js";
import { EngineVersionNeed } from "./engine-version-need.js";
import { t } from "./i18n.js";
import { IsolatedWords } from "./isolated-words.js";
import { escapeHtml } from "./utils.js";

export class EngineVersionWindow extends EngineTicksWindow {
  version = "";

  /** `noted`: whether a person left a note on an engine, which outlives its row. */
  constructor({ noted, ...more }) { super(more); this.noted = noted; }

  /** The window of `version` of `engine`, by what was read last, and read again at once. */
  open(engine, version) {
    Object.assign(this, { engine, version });
    this.show(engine, { title: IsolatedWords.text("engineVersionTitle", { engine: this.engineName, version: this.ages.short(version) }), hook: "engine-version-window", closeHook: "engine-version-close", cls: "is-danger" });
    return this.again();
  }

  get one() { return this.ages?.of(this.version) || null; }

  get stands() { return !!this.one; }

  get state() { return new EngineVersionNeed(this.ages).state(this.one); }

  bodyHtml() { return this.refusalHtml() + this.notesHtml(this.notes()); }

  notes() {
    const { ages, one, state: { state, off, why } } = this, html = IsolatedWords.html, said = [];
    if (ages.going) return [[html("engineMovesRemoving", { engine: this.engineName, version: ages.short(ages.going.version) }), true]];
    if (off) return [[why[0], true]];
    said.push([html("engineRemoveWinFolders", { machines: EngineVersionNeed.machines([one]), versions: ages.short(one.version) }, { n: 1 })]);
    said.push(...this.idsNotes([one]));
    if (why.length) said.push([why[0], true]);
    if (state === "left") said.push([html("engineRemoveWinNowhere", { version: new EngineVersionNeed(ages).startsOn([one]) }), true]);
    said.push(...this.stays(one));
    if (state !== "left") said.push([escapeHtml(t("engineRemoveWinNoReturn", { n: 1 }))]);
    return said;
  }

  /** What is left of the engine: its other folders, and whether the table has a row of it still. */
  stays(one) {
    const rest = this.ages.versions.filter((each) => each !== one && each.folders.length), gone = one.ids.map((id) => id.rowId);
    const listed = this.ids.rows.some((row) => row.engine === this.engine && !gone.includes(row.rowId)), said = [];
    if (rest.length) said.push([IsolatedWords.html("engineVersionStays", { machines: EngineVersionNeed.machines(rest), versions: rest.map((each) => this.ages.short(each.version)) })]);
    if (gone.length && !listed) said.push([escapeHtml(t(rest.length ? "engineVersionLast" : "engineVersionOnly") + (this.noted(this.engine) ? ` ${t("engineVersionStaysNote")}` : ""))]);
    return said;
  }

  deed() {
    return { kind: "danger", ready: !this.state.off && !this.ages.going && this.one.folders.length > 0, text: EngineMovesWords.sized(t("enginesVerDelete"), EngineAges.bytes([this.one])) };
  }

  async go() {
    const { engine } = this;
    await this.after(engine, await this.moves.write(engine, "remove", EngineMoves.removal(engine, this.ages, [this.version])));
  }
}
