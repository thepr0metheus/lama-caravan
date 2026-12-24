// The window «Delete old versions of …» on /engines (issue #760): the versions older than the new one, each with its engine IDs and the size of its folder. A
// version nobody needs is ticked by the window itself, once: when it was read at its opening. From then on a hand alone ticks: a version that grew old or was
// freed while the window stands open is not ticked, and a tick whose row asks more of the person by now goes. One that is needed cannot be ticked, and the row
// says by whom; one that builds have left and not yet proved the new version is left to the person, with a warning. The folder goes from every machine that
// holds it and the version's engine IDs go with their commands: the window says both, and that there is no way back. It is the only question: its button names
// what goes. The controller asks who needs a version once more before it deletes it, so what the window shows is never what holds a version.
import { EngineAges } from "./engine-ages.js";
import { EngineMoves } from "./engine-moves.js";
import { EngineMovesWords } from "./engine-moves-words.js";
import { EngineTicksWindow } from "./engine-ticks-window.js";
import { EngineVersionNeed } from "./engine-version-need.js";
import { t } from "./i18n.js";
import { IsolatedWords } from "./isolated-words.js";
import { Button } from "./ui-parts.js";
import { escapeHtml } from "./utils.js";

export class EngineRemoveWindow extends EngineTicksWindow {
  /** What a row says of a version that the window ticks by itself: only its ID goes, or nobody needs it. */
  static OWN = ["absent", "free"];

  /** The versions that go, each with what its row said when the person last saw the tick. */
  ticks = new Map();
  /** While the window is read at its opening: `touched`, the versions a hand ticked or unticked meanwhile. */
  opening = null;

  /** The window of `engine`, by what was read last, and read again at once: a version somebody took since is not offered. */
  async open(engine) {
    const opening = this.opening = { touched: new Set() };
    this.engine = engine; this.ticks = new Map();
    this.show(engine, { title: IsolatedWords.text("engineRemoveWinTitle", { engine: this.engineName }), hook: "engine-remove", closeHook: "engine-remove-close", cls: "is-danger" });
    await this.again();
    if (this.opening === opening) this.opening = null;
  }

  /** What is known of who needs a version. */
  get need() { return new EngineVersionNeed(this.ages); }

  get rows() { return this.ages.olds().map((one) => { const row = this.need.state(one); return { one, ...row, ticked: this.holds(one.version, row.state) }; }); }

  get ticked() { return this.rows.filter((row) => row.ticked).map((row) => row.one); }

  /** Whether the tick of `version` stands: its row says `state` by now, and that asks no more than what it was ticked by. */
  holds(version, state) {
    const { STATES } = EngineVersionNeed, asks = STATES.indexOf(state);
    return asks >= 0 && asks <= STATES.indexOf(this.ticks.get(version));
  }

  /** The ticks by the answer read last: those that stand, and at the opening the window's own. One that went does not come back by itself. */
  keep() {
    const own = ({ one, state }) => !!this.opening && !this.opening.touched.has(one.version) && EngineRemoveWindow.OWN.includes(state);
    this.ticks = new Map(this.rows.filter((row) => row.ticked || own(row)).map(({ one, state }) => [one.version, state]));
  }

  repaint() {
    if (this.isOpen) this.keep();
    super.repaint();
  }

  changed(target) {
    const version = target.dataset.engineTicks, row = this.rows.find(({ one }) => one.version === version);
    this.opening?.touched.add(version);
    if (target.checked && row) this.ticks.set(version, row.state); else this.ticks.delete(version);
    this.repaint();
  }

  async go() {
    const { engine } = this;
    await this.after(engine, await this.moves.write(engine, "remove", EngineMoves.removal(engine, this.ages, this.ticked.map((one) => one.version))));
  }

  // ── what it draws
  bodyHtml() {
    const { rows } = this;
    if (!rows.length) return `${this.refusalHtml()}<p class="engine-id-note" dir="auto" data-t="engine-ticks-note">${escapeHtml(t("engineRemoveWinEmpty"))}</p>`;
    return this.refusalHtml() + this.listHtml(`<ul>${rows.map((row) => this.versionHtml(row)).join("")}</ul>`) + this.notesHtml(this.notes(rows));
  }

  versionHtml({ one, ...row }) {
    const bytes = EngineAges.bytes([one]), ids = one.ids.map((id) => id.number).join(", ") || t("engineRemoveWinNoId");
    const action = one.runs.map((run) => this.restartHtml(run, one.runs.length > 1)).join("");
    return this.rowHtml({ ...row, action, key: one.version, name: `<code>${escapeHtml(one.version)}</code> <small>${escapeHtml(ids)}</small>`, side: bytes ? escapeHtml(EngineMovesWords.size(bytes)) : "—" });
  }

  restartHtml(run, many) {
    const { cellId } = run, name = EngineMovesWords.build(this.ages, run);
    const to = this.ages.destination(cellId);
    if (!to) return "";
    const text = IsolatedWords.text("engineRestartDo", { version: this.ages.short(to.version) });
    const button = new Button({ text, label: `${name} · ${text}`, disabled: this.moves.busy || this.ages.pendingRestarts.some((job) => !job.silent || job.cellId === cellId),
      attrs: `dir="auto" data-engine-restart="${escapeHtml(cellId)}" data-engine-ticks="restart-${escapeHtml(cellId)}" data-t="engine-restart"` }).html();
    return `<div class="engine-restart-action">${many ? `<bdi>${escapeHtml(name)}</bdi>` : ""}${button}</div>`;
  }

  async rowPress(target) {
    const restart = target.closest?.("[data-engine-restart]")?.dataset.engineRestart, { engine } = this;
    if (!restart) return;
    const to = this.ages.destination(restart);
    if (to) await this.after(engine, await this.moves.write(engine, "move", { engine, restart, to }));
  }

  notes(rows) {
    const { going } = this.ages, go = rows.filter((row) => row.ticked), html = IsolatedWords.html;
    if (going) return [[html("engineMovesRemoving", { engine: this.engineName, version: this.ages.short(going.version) }), true]];
    const held = go.filter((row) => row.one.folders.length), notes = [];
    if (held.length) notes.push([html("engineRemoveWinFolders", { machines: EngineVersionNeed.machines(held.map((row) => row.one)), versions: held.map((row) => this.ages.short(row.one.version)) }, { n: held.length })]);
    notes.push(...this.idsNotes(go.map((row) => row.one)));
    const left = go.filter((row) => row.state === "left").map((row) => row.one);
    if (left.length) notes.push([html("engineRemoveWinNowhere", { version: this.need.startsOn(left) }), true]);
    else if (go.length) notes.push([escapeHtml(t("engineRemoveWinNoReturn", { n: go.length }))]);
    return notes;
  }

  deed() {
    const go = this.ticked, words = go.length ? t("engineRemoveWinDo", { n: go.length }) : t("engineRemoveWinNone");
    return { kind: "danger", ready: !!go.length && !this.ages.going, text: EngineMovesWords.sized(words, EngineAges.bytes(go)) };
  }
}
