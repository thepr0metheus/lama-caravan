// The window «Move the assemblies of …» on /engines (issue #760): the builds of an engine put on another of its versions, all of them at once. The new version is
// chosen when it opens and the builds of the old ones are ticked; the versions a build cannot start on stand in the list with the reason. What would be lost is
// the controller's answer (…/preview, the same code that writes the move): a build that loses a setting, that would be the same as another, that its on-demand
// group would put on no card, or that cannot go stands apart under «Check these yourself», not ticked, with the reason. Nothing is stopped or started: a build
// takes the version when it starts next. What the person saw goes with the write, so a build somebody changed meanwhile refuses it all (409): the window reads
// the list again and keeps the ticks that still say what they said.
import { EngineAges } from "./engine-ages.js";
import { EngineTicksWindow } from "./engine-ticks-window.js";
import { t } from "./i18n.js";
import { IsolatedWords } from "./isolated-words.js";
import { OnDemandTalk } from "./on-demand-talk.js";
import { PressAnswer } from "./press-answer.js";
import { escapeHtml } from "./utils.js";

export class EngineMoveWindow extends EngineTicksWindow {
  /** From how many builds on the list has a search. */
  static SEARCH = 10;
  static REFUSALS = { noAdapter: "engineMoveWinNoAdapter", unreviewed: "engineMoveWinUnreviewed" };

  token = 0;

  /** The window of `engine`, on `version` — where the last move went and some builds did not — or on the new one. */
  open(engine, version = "") {
    this.engine = engine;
    Object.assign(this, { to: this.toVersion(version), plan: null, ticks: new Set(), query: "" });
    this.show(engine, { title: IsolatedWords.text("engineMoveWinTitle", { engine: this.engineName }), hook: "engine-move", closeHook: "engine-move-close" });
    return this.read();
  }

  /** The engine's IDs, the newest version first; `bar`: why none of its builds can be put on it now. */
  get choices() {
    const bar = (one, id) => EngineMoveWindow.REFUSALS[id.refusal] || (!one.folders.length ? "engineMoveWinAbsent" : !EngineAges.whole(one) ? "engineMoveWinNotWhole" : id.offers ? "engineMoveWinOffers" : "");
    return this.ages.versions.flatMap((version) => version.ids.map((id) => ({ version, id, bar: bar(version, id) })));
  }

  /** The engine ID builds go to on `version`, or on the new one where none of that version takes them: `{number, rowId, version}`, as the controller is asked. */
  toVersion(version) {
    const on = (name) => this.choices.filter((one) => one.version.version === name), fits = (one) => !one.bar, { newest } = this.ages;
    return EngineMoveWindow.asked(on(version).find(fits) || on(newest.version).find(fits) || { version: newest, id: EngineAges.target(newest) });
  }

  static asked({ version, id }) { return { number: id.number, rowId: id.rowId, version: version.version }; }

  short(version) { return this.ages.short(version); }

  /** What each build of the engine would lose on the chosen version. The list that stands meanwhile is of the version before, so nothing can be written by it. */
  async read(kept = null) {
    const mine = ++this.token, into = { version: this.to.version, ids: [this.to] };
    this.reading = true; this.repaint();
    let plan = null, error = null;
    try { plan = (await this.moves.preview(this.engine, this.to)).builds; } catch (refusal) { error = refusal; }
    if (mine !== this.token) return;
    this.reading = false;
    // Without it the window has nothing to say: it stays till another version is chosen.
    if (error) this.answer = new PressAnswer({ error });
    this.plan = plan?.map((build) => ({ ...build, version: build.from.version, doubt: !!(build.lost.length || build.same || build.refused || EngineMoveWindow.nowhere(build)),
      older: EngineAges.older(this.ages.of(build.from.version) || { version: build.from.version, ids: [build.from] }, into) })) || null;
    const older = this.rows.some((build) => build.older), ticked = (build) => (kept ? kept.get(build.cellId) === EngineMoveWindow.seen(build) : older && !build.doubt);
    this.ticks = new Set(this.rows.filter((build) => !build.refused && ticked(build)).map((build) => build.cellId));
    this.repaint();
  }

  /** Whether the build is an on-demand group's that none of the group's cards takes after the move. */
  static nowhere({ cardFit }) { return !!cardFit && !cardFit.takes.length; }

  /** What a person ticked a build by. */
  static seen({ from, lost, same, cardFit }) { return JSON.stringify([from, lost, same, cardFit]); }

  /** After a refusal: the versions and the list as they are now, and of the ticks those whose builds are what they were. */
  async again() {
    const kept = new Map(this.ticked.map((build) => [build.cellId, EngineMoveWindow.seen(build)]));
    await super.again();
    if (!this.ages?.newest) { this.win.close(); return; }
    if (!this.choices.some((one) => one.id.rowId === this.to.rowId && !one.bar)) this.to = this.toVersion("");
    await this.read(kept);
  }

  /** The builds on versions older than the chosen one; where there are none, all the others: the way to an older version. */
  get rows() {
    const older = (this.plan || []).filter((build) => build.older);
    return older.length ? older : this.plan || [];
  }

  get ticked() { return this.rows.filter((build) => this.ticks.has(build.cellId)); }

  changed(target) {
    const key = target.dataset.engineTicks;
    if (key === "to") {
      this.to = EngineMoveWindow.asked(this.choices.find((one) => one.id.rowId === target.value)); this.answer = null;
      void this.read();
      return;
    }
    const cells = key === "all" ? this.rows.filter((build) => !build.doubt).map((build) => build.cellId) : [key];
    for (const cell of cells) if (target.checked) this.ticks.add(cell); else this.ticks.delete(cell);
    this.repaint();
  }

  /** The search hides rows in their places, and shows what it finds from the first of them: nothing is drawn anew under the person's typing. */
  typed(target) {
    if (target.dataset.engineTicks !== "find") return;
    this.query = target.value;
    const shown = new Set(this.rows.filter((build) => this.found(build)).map((build) => build.cellId));
    for (const row of this.win.dialog.querySelectorAll("li.engine-ticks-row")) row.hidden = !shown.has(row.querySelector("input").dataset.engineTicks);
    this.win.find("[data-engine-ticks-none]").hidden = !!shown.size;
    this.win.find("[data-engine-ticks-scroll]").scrollTop = 0;
    this.drawn = this.markup();
  }

  found(build) { return `${build.name} ${build.cellId}`.toLowerCase().includes(this.query.trim().toLowerCase()); }

  async go() {
    const { engine, ticked } = this, builds = ticked.map((build) => ({ cellId: build.cellId, rowId: build.from.rowId, lost: build.lost.map((one) => one.alias), same: build.same?.cellId ?? null }));
    const said = await this.moves.write(engine, "move", { engine, to: this.to, newest: this.ages.newest.version, builds });
    // Of a build deleted meanwhile the caravan knows the cell alone: the person saw its name.
    const params = said.error?.data?.params, gone = ticked.find((build) => build.cellId === params?.build);
    if (gone) params.build = `${gone.name} (${gone.cellId})`;
    await this.after(engine, said);
  }

  // ── what it draws
  bodyHtml() {
    const { rows } = this, none = rows.length && !rows.some((build) => this.found(build));
    const find = rows.length >= EngineMoveWindow.SEARCH ? `<input type="search" class="engine-ticks-find" data-engine-ticks="find" value="${escapeHtml(this.query)}" placeholder="${escapeHtml(t("engineMoveWinFind"))}"`
      + ` aria-label="${escapeHtml(t("engineMoveWinFind"))}" autocomplete="off" spellcheck="false" data-t="engine-move-find">` : "";
    const said = (words, state) => `<p class="engine-id-note" dir="auto" data-t="engine-move-says" data-t-state="${state}">${words}</p>`;
    const list = !this.plan ? (this.reading ? said(escapeHtml(t("engineIdsMoveReading")), "reading") : "")
      : !rows.length ? said(IsolatedWords.html("engineMoveWinEmpty", { version: this.short(this.to.version) }), "empty")
        : find + this.listHtml(this.rowsHtml()) + `<p class="engine-id-note" dir="auto" data-engine-ticks-none${none ? "" : " hidden"}>${escapeHtml(t("paramsNoMatch"))}</p>` + this.notesHtml(this.notes());
    return this.refusalHtml() + this.toHtml() + list;
  }

  toHtml() {
    const newest = this.ages.newest?.version, stands = (this.ages.of(this.to.version)?.folders || []).filter((folder) => folder.state === "installed").map((folder) => folder.name);
    const option = ({ version, id, bar }) => {
      const words = [this.short(version.version), id.number, version.version === newest ? t("engineMoveWinNewest") : "", bar ? t(bar) : ""].filter(Boolean).join(" · ");
      return `<option value="${escapeHtml(id.rowId)}"${id.rowId === this.to.rowId ? " selected" : ""}${bar ? " disabled" : ""}>${escapeHtml(words)}</option>`;
    };
    return `<div class="engine-move-to"><label for="engineMoveTo">${escapeHtml(t("engineMoveWinTo"))}</label><select id="engineMoveTo" data-engine-ticks="to" data-t="engine-move-to">${this.choices.map(option).join("")}</select>`
      + `${stands.length ? `<span class="engine-move-stands" dir="auto">${IsolatedWords.html("engineMoveWinStands", { machines: stands })}</span>` : ""}</div>`;
  }

  rowsHtml() {
    const doubts = this.rows.filter((build) => build.doubt), sure = this.rows.filter((build) => !build.doubt), on = sure.filter((build) => this.ticks.has(build.cellId)).length;
    const list = (builds) => (builds.length ? `<ul>${builds.map((build) => this.buildHtml(build)).join("")}</ul>` : "");
    const words = t(doubts.length ? "engineMoveWinAllSafe" : this.rows.some((build) => build.older) ? "engineMoveWinAllOld" : "engineMoveWinAll");
    return (doubts.length ? `<p class="engine-ticks-cap" dir="auto">${escapeHtml(t("engineMoveWinCheck", { n: doubts.length }))}</p>${list(doubts)}` : "")
      + (sure.length > 1 ? this.allHtml({ words, on, all: sure.length }) : "") + list(sure);
  }

  buildHtml(build) {
    const { name, cell } = this.ages.called(build), version = `<bdi>${escapeHtml(this.short(build.version))}</bdi>`;
    return this.rowHtml({ key: build.cellId, ticked: this.ticks.has(build.cellId), off: !!build.refused, state: build.refused ? "refused" : build.doubt ? "doubt" : "sure", hidden: !this.found(build),
      name: `<bdi>${escapeHtml(name)}</bdi>${cell ? ` <small>${escapeHtml(cell)}</small>` : ""}`, side: build.running ? `${escapeHtml(t("engineMoveWinRuns"))} · ${version}` : version, lit: build.running, why: this.whys(build) });
  }

  /** Why a person looks at the build before it goes: each setting it loses, the build it would be the same as, no card for it in its group, what holds it. */
  whys({ lost, same, cardFit, refused }) {
    const version = this.short(this.to.version), says = lost.map((one) => (one.known
      ? IsolatedWords.html("engineMoveWinNotTaken", { version, name: one.name, value: one.value }) : IsolatedWords.html("engineMoveWinNoCommand", { version, name: one.name })));
    if (same) says.push(IsolatedWords.html(same.stands ? "engineMoveWinSame" : "engineMoveWinTwin", { version, name: same.name || same.cellId }));
    if (EngineMoveWindow.nowhere({ cardFit })) says.push(escapeHtml(t("engineMoveWinNoCard", { why: OnDemandTalk.missed(cardFit) })));
    if (refused) says.push(escapeHtml(this.words.why(refused)));
    return says;
  }

  notes() {
    const { ticked } = this, version = this.short(this.to.version), count = (test) => ticked.filter(test).length, notes = [];
    const losing = count((build) => build.lost.length), runs = count((build) => build.running), grouped = count((build) => build.cardFit && !EngineMoveWindow.nowhere(build));
    const commands = (number) => Number(this.ids.row(number)?.commands) || 0, to = commands(this.to.number);
    const was = [...new Set(ticked.map((build) => commands(build.from.number)))].filter((n) => n < to).sort((a, b) => b - a);
    if (losing) notes.push([escapeHtml(t("engineMoveWinLose", { n: losing })), true]);
    else if (this.rows.some((build) => build.doubt)) notes.push([escapeHtml(t("engineMoveWinKeepTicked"))]);
    else notes.push([escapeHtml(t("engineMoveWinKeep")) + (was.length ? ` ${IsolatedWords.html("engineMoveWinMore", { to, was })}` : "")]);
    notes.push([runs ? IsolatedWords.html("engineMoveWinRunsOn", { version }, { n: runs }) : IsolatedWords.html("engineMoveWinNext", { version })]);
    if (grouped) notes.push([IsolatedWords.html("engineMoveWinGrouped", { version }, { n: grouped })]);
    return notes;
  }

  deed() {
    const n = this.ticks.size;
    return { kind: "main", ready: !!n, text: n ? t("engineMoveWinDo", { n }) : t("engineMoveWinNone") };
  }
}
