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
import { t } from "./i18n.js";
import { IsolatedWords } from "./isolated-words.js";
import { escapeHtml } from "./utils.js";

export class EngineRemoveWindow extends EngineTicksWindow {
  /** What a row says of a version that can go, each asking more of the person than the one before it: only the ID goes, nobody needs it, its folder is not whole, builds left
   *  it and have nowhere else to start yet. */
  static STATES = ["absent", "free", "partial", "left"];
  /** Those the window ticks by itself. */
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

  get rows() { return this.ages.olds().map((one) => { const row = this.state(one); return { one, ...row, ticked: this.holds(one.version, row.state) }; }); }

  get ticked() { return this.rows.filter((row) => row.ticked).map((row) => row.one); }

  /** Whether the tick of `version` stands: its row says `state` by now, and that asks no more than what it was ticked by. */
  holds(version, state) {
    const { STATES } = EngineRemoveWindow, asks = STATES.indexOf(state);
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

  /** What becomes of version `one`: `state` — what its row says of it, `off` — it cannot go, `why` — the words, `soft` where they are no warning. */
  state(one) {
    const names = (builds) => EngineMovesWords.builds(this.ages, builds), html = IsolatedWords.html, n = (list) => ({ n: list.length });
    const row = (state, why, more) => ({ state, why: [why], ...more }), needed = (state, why) => row(state, why, { off: true });
    if (one.builds.length) return needed("builds", html("engineRemoveWinBuilds", {}, n(one.builds)));
    if (one.runs.length) return needed("runs", html("engineRemoveWinRuns", { names: names(one.runs) }, n(one.runs)));
    if (one.named.length) return needed("named", html("engineRemoveWinNamed", { who: this.namers(one) }, n(this.namers(one))));
    if (one.left.length) return row("left", html("engineRemoveWinLeft", { version: this.ages.short(this.provedOn) }, n(one.left)));
    if (!one.folders.length) return row("absent", html("engineRemoveWinNoFolder", { machines: this.machines }, n(one.ids)), { soft: true });
    // Its folder may be on its way to the machine right now: an agent installs it.
    if (!EngineAges.whole(one)) return row("partial", escapeHtml(t("engineRemoveWinNotWhole")));
    return { state: "free", why: [] };
  }

  /** The version the builds that left an old one have still to start on. */
  get provedOn() { return this.ages.last?.to.version || this.ages.newest.version; }

  /** Who names the folder: the builds that do it in their settings, and the engine IDs that do it in their line or commands. */
  namers(one) { return one.named.flatMap(({ number, builds }) => (number ? [number] : builds.map((build) => EngineMovesWords.build(this.ages, build)))); }

  /** The machines that hold a version of the engine. */
  get machines() { return EngineRemoveWindow.holders(this.ages.versions); }

  static holders(versions) { return [...new Set(versions.flatMap((one) => one.folders.map((folder) => folder.name)))]; }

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
    return this.rowHtml({ ...row, key: one.version, name: `<code>${escapeHtml(one.version)}</code> <small>${escapeHtml(ids)}</small>`, side: bytes ? escapeHtml(EngineMovesWords.size(bytes)) : "—" });
  }

  notes(rows) {
    const { going } = this.ages, go = rows.filter((row) => row.ticked), html = IsolatedWords.html;
    if (going) return [[html("engineMovesRemoving", { engine: this.engineName, version: this.ages.short(going.version) }), true]];
    const held = go.filter((row) => row.one.folders.length), ids = go.flatMap((row) => row.one.ids.map((id) => id.number)), notes = [];
    if (held.length) notes.push([html("engineRemoveWinFolders", { machines: EngineRemoveWindow.holders(held.map((row) => row.one)) }, { n: held.length })]);
    if (ids.length) notes.push([html("engineRemoveWinIds", { ids }, { n: ids.length })]);
    if (go.some((row) => row.state === "left")) notes.push([html("engineRemoveWinNowhere", { version: this.ages.short(this.provedOn) }), true]);
    else if (go.length) notes.push([escapeHtml(t("engineRemoveWinNoReturn", { n: go.length }))]);
    return notes;
  }

  deed() {
    const go = this.ticked, bytes = EngineAges.bytes(go), words = go.length ? t("engineRemoveWinDo", { n: go.length }) : t("engineRemoveWinNone");
    return { kind: "danger", ready: !!go.length && !this.ages.going, text: bytes ? `${words} · ${EngineMovesWords.size(bytes)}` : words };
  }
}
