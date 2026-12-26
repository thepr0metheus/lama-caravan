// The window «Move the assemblies of …» on /engines (issue #760): the builds of an engine put on another of its versions, all of them at once. The new version is
// chosen when it opens and the builds of the old ones are ticked; the versions a build cannot start on stand in the list with the reason. What would be lost is
// the controller's answer (…/preview, the same code that writes the move): a build that loses a setting, that would be the same as another, that its on-demand
// group would put on no card, or that cannot go stands apart under «Check these yourself», not ticked, with the reason. A setting the old version made nothing of
// and the new one begins to act by is said at its build, which loses nothing and stays ticked. Running builds restart one at a time (#767). What the person saw goes with the write, so a build somebody changed meanwhile refuses it all (409): the window reads
// the list again, keeps the ticks that still say what they said and adds none by itself. A version that is gone while the window stands open stays chosen in it, and
// the window says why nothing can be moved there.
import { CellSettings } from "./cell-settings.js";
import { EngineAges } from "./engine-ages.js";
import { EngineTicksWindow } from "./engine-ticks-window.js";
import { t } from "./i18n.js";
import { IsolatedWords } from "./isolated-words.js";
import { OnDemandTalk } from "./on-demand-talk.js";
import { PartPlace } from "./part-places.js";
import { PressAnswer } from "./press-answer.js";
import { escapeHtml } from "./utils.js";

export class EngineMoveWindow extends EngineTicksWindow {
  /** From how many builds on the list has a search. */
  static SEARCH = 10;
  static REFUSALS = { noAdapter: "engineMoveWinNoAdapter", unreviewed: "engineMoveWinUnreviewed" };

  /** The window of `engine`, on the engine ID `last` — where the last move went and some builds did not — or on the new version. `hand`: the boxes a person set, each
   *  build with what was said of it at its tick, "" for one without. `tried`: whether they have asked for a move already. */
  open(engine, last = null) {
    this.engine = engine;
    const { newest } = this.ages, to = this.fit(last) || { version: newest, id: EngineAges.target(newest) };
    Object.assign(this, { to: EngineMoveWindow.asked(to), plan: null, takes: true, ticks: new Set(), hand: new Map(), tried: false, query: "" });
    this.show(engine, { title: IsolatedWords.text("engineMoveWinTitle", { engine: this.engineName }), hook: "engine-move", closeHook: "engine-move-close" });
    return this.bar ? null : this.read();
  }

  /** The engine's IDs, the newest version first; `bar`: why none of its builds can be put on it now. */
  get choices() {
    const bar = (one, id) => EngineMoveWindow.REFUSALS[id.refusal] || (!one.folders.length ? "engineMoveWinAbsent" : !EngineAges.whole(one) ? "engineMoveWinNotWhole" : id.offers ? "engineMoveWinOffers" : "");
    return this.ages.versions.flatMap((version) => version.ids.map((id) => ({ version, id, bar: bar(version, id) })));
  }

  /** The choice builds can be moved to: engine ID `last` on its version, another ID of that version, one of the new version. Null where none takes a build. */
  fit(last = null) {
    const fit = this.choices.filter((one) => !one.bar), on = (version) => fit.filter((one) => one.version.version === version);
    return on(last?.version).find((one) => one.id.rowId === last.rowId) || on(last?.version)[0] || on(this.ages.newest?.version)[0] || null;
  }

  /** The choice the window stands on; null once its engine ID is deleted or is of another version. */
  get chosen() { return this.choices.find((one) => one.id.rowId === this.to.rowId && one.version.version === this.to.version) || null; }

  /** Why no build can be put on it by now, "" where one can. */
  get bar() { return this.chosen ? this.chosen.bar : "engineMoveWinIdGone"; }

  /** `{number, rowId, version}`, as the controller is asked. */
  static asked({ version, id }) { return { number: id.number, rowId: id.rowId, version: version.version }; }

  short(version) { return this.ages.short(version); }

  /** What each build of the engine would lose on the chosen version. The list that stands meanwhile is of the version before, so nothing can be written by it. */
  async read(kept = null) {
    const mine = ++this.token, into = { version: this.to.version, ids: [this.to] };
    this.reading = true; this.repaint();
    // Whether the version's start line writes settings at all. A caravan put back to the release before, under a page that is open still, says nothing of it.
    let plan = null, takes = true, error = null;
    try { ({ builds: plan, takesSettings: takes = true } = await this.moves.preview(this.engine, this.to)); } catch (refusal) { error = refusal; }
    if (mine !== this.token) return;
    this.reading = false; this.takes = takes;
    // Without it the window has nothing to say: it stays till another version is chosen.
    if (error) this.answer = new PressAnswer({ error });
    // A caravan put back to the release before, under a page that is open still, says nothing of `woken`.
    this.plan = plan?.map((build) => ({ woken: [], ...build, version: build.from.version, doubt: !!(build.lost.length || build.same || build.refused || EngineMoveWindow.nowhere(build)),
      older: EngineAges.older(this.ages.of(build.from.version) || { version: build.from.version, ids: [build.from] }, into) })) || null;
    const { seen } = EngineMoveWindow, older = this.rows.some((build) => build.older);
    // A box the person emptied stays empty on every version, and one they ticked stands wherever the same is said of its build. The rest the window ticks itself, till
    // they ask for a move.
    const own = (build, hand) => hand !== "" && (hand === seen(build) || (older && !build.doubt && (hand || !this.tried)));
    const ticked = (build) => (kept ? kept.get(build.cellId) === seen(build) : own(build, this.hand.get(build.cellId)));
    this.ticks = new Set(this.rows.filter((build) => !build.refused && ticked(build)).map((build) => build.cellId));
    // What lost its tick with a refusal waits for the person's own.
    if (kept) for (const build of this.rows) if (!this.ticks.has(build.cellId)) this.hand.set(build.cellId, "");
    this.repaint();
  }

  /** Whether the build is an on-demand group's that none of the group's cards takes after the move. */
  static nowhere({ cardFit }) { return !!cardFit && !cardFit.takes.length; }

  /** What a person ticked a build by. */
  static seen({ from, lost, woken, same, cardFit }) { return JSON.stringify([from, lost, woken, same, cardFit]); }

  /** After a refusal: the versions and the list as they are now, and of the ticks those whose builds are what they were. A version that takes no build by now stays
   *  chosen, with the list as it was: another one is the person's to choose, or the next press would move the builds where nobody asked. */
  async again() {
    const kept = new Map(this.ticked.map((build) => [build.cellId, EngineMoveWindow.seen(build)]));
    if (await super.again() && this.stands && !this.bar) await this.read(kept);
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
    for (const build of this.rows.filter((one) => (key === "all" ? !one.doubt : one.cellId === key))) {
      if (target.checked) this.ticks.add(build.cellId); else this.ticks.delete(build.cellId);
      this.hand.set(build.cellId, target.checked ? EngineMoveWindow.seen(build) : "");
    }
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
    const aliases = (settings) => settings.map((one) => one.alias);
    const { engine, ticked } = this, builds = ticked.map((build) => ({ cellId: build.cellId, rowId: build.from.rowId, lost: aliases(build.lost), woken: aliases(build.woken), same: build.same?.cellId ?? null }));
    // The builds asked for are the person's choice: after a refusal they stay ticked and no other joins them, on whatever version the person looks at next.
    this.tried = true;
    for (const build of ticked) this.hand.set(build.cellId, EngineMoveWindow.seen(build));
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
    return this.refusalHtml() + this.barHtml() + this.toHtml() + list;
  }

  /** What stands in the way of every build: the main button is off by it. */
  barHtml() {
    const to = [this.short(this.to.version), this.to.number].join(" · ");
    return this.bar ? `<p class="alias-refusal" role="alert" dir="auto" data-t="engine-move-gone">${IsolatedWords.html("engineMoveWinGone", { to, why: t(this.bar) })}</p>` : "";
  }

  toHtml() {
    const { chosen, to } = this, newest = this.ages.newest?.version, stands = (this.ages.of(to.version)?.folders || []).filter((folder) => folder.state === "installed").map((folder) => folder.name);
    const option = ({ version, number, value, bar, on }) => {
      const words = [this.short(version), number, version === newest ? t("engineMoveWinNewest") : "", bar ? t(bar) : ""].filter(Boolean).join(" · ");
      return `<option value="${escapeHtml(value)}"${on ? " selected" : ""}${bar ? " disabled" : ""}>${escapeHtml(words)}</option>`;
    };
    // The engine ID that is gone stands there still: the select names the one the window speaks of.
    const options = [...(chosen ? [] : [{ ...to, value: "", bar: this.bar, on: true }]),
      ...this.choices.map((one) => ({ version: one.version.version, number: one.id.number, value: one.id.rowId, bar: one.bar, on: one.id === chosen?.id }))];
    return `<div class="engine-move-to"><label for="engineMoveTo">${escapeHtml(t("engineMoveWinTo"))}</label><select id="engineMoveTo" data-engine-ticks="to" data-t="engine-move-to">${options.map(option).join("")}</select>`
      + `${stands.length ? `<span class="engine-move-stands" dir="auto">${IsolatedWords.html("engineMoveWinStands", { machines: stands })}</span>` : ""}</div>`;
  }

  rowsHtml() {
    const doubts = this.rows.filter((build) => build.doubt), sure = this.rows.filter((build) => !build.doubt), on = sure.filter((build) => this.ticks.has(build.cellId)).length;
    const list = (builds) => (builds.length ? `<ul>${builds.map((build) => this.buildHtml(build)).join("")}</ul>` : "");
    const words = t(doubts.length ? "engineMoveWinAllSafe" : this.rows.some((build) => build.older) ? "engineMoveWinAllOld" : "engineMoveWinAll");
    return (doubts.length ? `<p class="engine-ticks-cap" dir="auto">${escapeHtml(t("engineMoveWinCheck", { n: doubts.length }))}</p>${list(doubts)}` : "")
      + (sure.length > 1 ? this.allHtml({ words, on, all: sure.length }) : "") + list(sure);
  }

  /** What a build does now, beside its version. Of a silent machine nobody knows it, whatever that one said last; `starts`: the caravan stopped it on its version, and it
   *  did not start (#772). */
  static does({ running, silent, starts }) { return silent ? "pbRowSilent" : running ? "engineMoveWinRuns" : starts ? "launchPowerFailed" : ""; }

  buildHtml(build) {
    const { name, cell } = this.ages.called(build), version = `<bdi>${escapeHtml(this.short(build.version))}</bdi>`, does = EngineMoveWindow.does(build);
    return this.rowHtml({ key: build.cellId, ticked: this.ticks.has(build.cellId), off: !!build.refused, state: build.refused ? "refused" : build.doubt ? "doubt" : "sure", hidden: !this.found(build),
      name: `<bdi>${escapeHtml(name)}</bdi>${cell ? ` <small>${escapeHtml(cell)}</small>` : ""}`, side: does ? `${escapeHtml(t(does))} · ${version}` : version, lit: build.running && !build.silent, why: this.whys(build), news: this.news(build) });
  }

  /** What begins to act on the new version: each setting the old one made nothing of. */
  news({ woken, running, healthSeconds, name, cellId }) {
    const news = woken.map((one) => this.settingHtml("engineMoveWinBegins", one));
    if (running && Number.isFinite(healthSeconds)) news.push(IsolatedWords.html("engineRestartTime", { name: name || cellId, seconds: Math.ceil(healthSeconds) }));
    return news;
  }

  /** `key` said of a setting on the new version, with its name and its value: a switch's on or off, a part of the model with the place it is laid in. */
  settingHtml(key, { name, value }) {
    const place = value?.place && !value.followLayers ? PartPlace.words(value.place, value.card) : "";
    return IsolatedWords.html(key, { version: this.short(this.to.version), name, value: [CellSettings.valueWords(value), place].filter(Boolean).join(" · ") });
  }

  /** Why a person looks at the build before it goes: each setting it loses, the build it would be the same as, no card for it in its group, what holds it. */
  whys({ lost, same, cardFit, refused }) {
    const version = this.short(this.to.version);
    // A start line that writes no setting is the one reason for all of them, whatever command a setting has there.
    const says = this.takes || !lost.length ? lost.map((one) => this.settingHtml(one.known ? "engineMoveNotTaken" : "engineMoveWinNoCommand", one))
      : [IsolatedWords.html("engineMoveWinNoSettings", { version, names: lost.map((one) => one.name) })];
    if (same) says.push(IsolatedWords.html(same.stands ? "engineMoveWinSame" : "engineMoveWinTwin", { version, name: same.name || same.cellId }));
    if (EngineMoveWindow.nowhere({ cardFit })) says.push(escapeHtml(t("engineMoveWinNoCard", { why: OnDemandTalk.missed(cardFit) })));
    if (refused) says.push(escapeHtml(this.words.why(refused)));
    return says;
  }

  notes() {
    const { ticked } = this, version = this.short(this.to.version), count = (test) => ticked.filter(test).length, notes = [];
    const losing = count((build) => build.lost.length), runs = ticked.filter((build) => (build.running || build.starts) && !build.silent), unheard = ticked.filter((build) => build.running && build.silent), grouped = count((build) => !build.running && build.cardFit && !EngineMoveWindow.nowhere(build));
    const commands = (number) => Number(this.ids.row(number)?.commands) || 0, to = commands(this.to.number);
    const was = [...new Set(ticked.map((build) => commands(build.from.number)))].filter((n) => n < to).sort((a, b) => b - a);
    if (losing) notes.push([escapeHtml(t("engineMoveWinLose", { n: losing })), true]);
    else if (this.rows.some((build) => build.doubt)) notes.push([escapeHtml(t("engineMoveWinKeepTicked"))]);
    else notes.push([escapeHtml(t("engineMoveWinKeep")) + (was.length ? ` ${IsolatedWords.html("engineMoveWinMore", { to, was })}` : "")]);
    const waking = count((build) => build.woken.length);
    if (waking) notes.push([IsolatedWords.html("engineRestartWakes", { n: waking })]);
    notes.push([runs.length ? IsolatedWords.html("engineMoveWinRunsOn", { version, n: runs.length }) : IsolatedWords.html("engineMoveWinNext", { version })]);
    if (unheard.length) notes.push([IsolatedWords.html("engineMoveWinUnheard", { machines: [...new Set(unheard.map((build) => build.silent))], version }, { n: unheard.length })]);
    if (grouped) notes.push([IsolatedWords.html("engineMoveWinGrouped", { version }, { n: grouped })]);
    return notes;
  }

  deed() {
    const n = this.ticks.size;
    return { kind: "main", ready: !!n && !this.bar, text: n ? t("engineMoveWinDo", { n }) : t("engineMoveWinNone") };
  }
}
