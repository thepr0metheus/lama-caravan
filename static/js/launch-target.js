// What the plan's Start does with the launch built under the map (machine-build.js): the config a start keeps of it, and the controller's
// word on which saved assembly that config is (issue #110, #122). The decision is here; the cell form, the controller and the words to the
// operator are handed in.
import { CellMake } from "./cell-make.js";
import { PlannedBuild } from "./build-values.js";
import { errorWords, lang, t } from "./i18n.js";
import { LaunchModel } from "./launch-model.js";
import { runnerRegistry } from "./llama-edit.js";
import { MachineMap } from "./machine-head.js";
import { OwnLine } from "./own-line.js";
import { OnDemand } from "./on-demand.js";
import { MachinePlanStart } from "./machine-plan.js";

/**
 * A machine keeps one copy of an assembly (issue #110). Whether the launch built under the map is one it keeps is the controller's to say —
 * by the one rule its save refuses a second copy with (ServerCells::same_assembly, contract/assembly.json) — of the very config a start
 * keeps of it (MachineBuild.kept), on the engine ID the build window put it on: the ID its save names, and another ID is another
 * assembly (issue #724). The page held a copy of that rule and compared the config the hidden cell form made, switches the set
 * never had written "0" into it, and started another assembly than the card showed (issue #122); it holds none now. The answer decides:
 *   - no kept cell: a new assembly is made on the machine, after the plan's own question;
 *   - a kept cell that stands: that cell starts where the plan lays the launch, and none is made — the question says which, by its record
 *     number, and why;
 *   - a kept cell that works or is on its way, or still stops as the page reads it (issue #124): said by its number, and nothing starts;
 *   - no answer, or a kept cell this page does not show: said, and nothing starts — never a second copy made on a guess.
 * Before any of it, a launch whose start the controller would refuse for its model's own code (issue #154: MachineBuild.refusal) is said
 * and nothing is saved: a refused start made a stopped assembly nobody asked for. The page asks nothing of such a launch and offers no start
 * of it (issue #703: LaunchTrust.wanted), so this is the last gate, not the one the operator meets.
 */
export class LaunchTarget {
  /**
   * @param launch () → the launch built under the map (MachineBuild.launch), null while it is not whole
   * @param changed () → release a changed draft and say why it cannot start
   * @param config (launch) → {config, cacheModels, values, build}: what a start keeps of it — the cell form's config, its exact settings
   *   kept, the form's checks passed (main.js `launchConfig`) —, the values by alias ID it is saved with where its engine ID starts from
   *   them, null else, and the build the plan's Start saves (build-values.js PlannedBuild.made, #651 step 5.4c); or null; a refusal is
   *   thrown in words
   * @param same (hostId, config, values, engineId) → the controller's answer (POST /api/topology/server-cell/same-assembly): `{cellId}`,
   *   the cell of that machine that keeps the assembly of the config with those values on that engine ID — the one rule its save keeps
   *   by —, or null for none; thrown when it cannot be had. Asked of the build the save sends, the plan laid over it (`of`); `engineId`
   *   "" where the build names none, and then the controller asks of the ID its save keeps it on
   * @param map (plan) → the machine's map with the launch laid on it (machine-head.js MachineMap): its cells, its names, its questions
   * @param seen (cellId) → that cell of the machine as its page reads it (topology-nodes.js machinePageView: one whose stop is under way
   *   is "stopping" until its machine frees its memory, issue #124), or null when the page shows none
   * @param notify (words) → said to the operator
   * @param refused (config) → why a start of the launch with this config is refused before anything is saved, in words; "" for none
   * @param build (server, cellId) → the kept cell as the plan's Start saves it (build-values.js PlannedBuild, #651 step 5: its values kept,
   *   the plan's roles placed in them), at once or as a promise; its `refusal` is said, and nothing starts
   * @param read () → the board read anew: what `seen` goes by from then on
   */
  constructor({ launch, changed, config, same, map, seen, notify, refused = () => "", build = null, read }) {
    Object.assign(this, { launch, changed, config, same, map, seen, notify, refused, build, read });
  }

  /** A kept record as a start of the launch goes by it: saved or started by somebody meanwhile, it is another. null for none. */
  static recordOf(kept) {
    return kept && [MachineMap.phase(kept), kept.slotConfig, kept.slotValues, kept.engineId, kept.cacheModels];
  }

  /** The controller determines assembly identity. Keep the inputs and saved state of that reading only to
   *  invalidate a question if either side changed while it was open. */
  async match(plan, notify = this.notify) {
    const launch = this.launch();
    if (!launch) return null;
    const draft = JSON.stringify(launch);
    let filled;
    try { filled = await this.config(launch); } catch (error) { notify(String(error?.message || error)); return null; }
    if (!filled) return null;
    // A launch on values is refused by its values (the trust of its model's code): read in the role words laid on its config (`view`).
    const refused = String(this.refused(filled.view || filled.config) || "");
    if (refused) { notify(refused); return null; }
    const proposal = plan.forecast || plan.train;
    if (proposal) {
      if (!filled.build || filled.build.engineId !== proposal.engineId) { notify(t("trainReload")); return null; }
      filled = { ...filled, config: proposal.config, values: proposal.values, build: filled.build.placed(proposal) };
    }
    const made = filled.build || null;
    if (made?.refusal) { notify(made.refusal); return null; }
    // The controller is asked of the very build the save sends: the plan's fields laid over it, its roles placed in its values
    // (PlannedBuild.laid, as MachinePlanStart.run lays them). Asked of the build before the plan, a copy kept on the plan's card went
    // unnamed, a neighbour was stopped for nothing, and the save met 409 (the reader's Important 1 on !1149).
    let laid;
    try { laid = (made || PlannedBuild.onFields(filled.config)).laid({ ...(plan.launchFields ?? plan.fields) }); } catch (error) {
      notify(String(error?.message || error));
      return null;
    }
    const answer = await this.asked(launch.host, laid.config, laid.values, laid.engineId, notify);
    if (answer === null) return null;
    const sameId = String(answer.cellId ?? "").trim();
    const kept = sameId ? this.seen(sameId) : null;
    const known = JSON.stringify(LaunchTarget.recordOf(kept));
    const matchKey = JSON.stringify([laid.config, laid.values, laid.engineId, launch.set, filled.cacheModels, known]);
    return { launch, draft, filled, sameId, kept, matchKey, known };
  }

  /** What the plan's Start needs (MachinePlanStart.bind `target`): {makeOn, config, build | reuse, build, anew; cacheModels, setProvenance,
   *  room, question}, or null when nothing starts, the reason said. The launch made on the machine goes with the build the builder placed
   *  its values in (#651 step 5.4c), the plan's roles laid in them as in a kept one's, and what the plan leaves unwritten said before the
   *  question; a launch on fields with its config alone. A matched cell keeps its values unless a complete train proposal replaces them.
   *  `setProvenance` is the mark of the set the launch is taken from (issue #205), kept beside the cell's config by the save — on a reuse
   *  too: the operator launched from this set now, and the cell keeps the last set launched from, whatever set its config was saved with
   *  before. null when the launch is from no saved set: the save keeps the mark already there. */
  async of(plan) {
    const match = await this.match(plan);
    if (!match) return null;
    const { launch, filled, sameId, kept } = match;
    const made = filled.build || null;
    const setProvenance = launch.set || null;
    if (!sameId) {
      const where = this.map(plan);
      const question = where.planQuestion(where.launch);
      const target = { makeOn: launch.host, matchKey: match.matchKey, build: made, config: filled.config, cacheModels: filled.cacheModels, setProvenance, room: where.node,
                       question: made ? made.asked(plan.launchFields ?? plan.fields, question) : question };
      target.anew = () => this.anew(target, match, plan);
      return target;
    }
    if (!kept) { this.notify(t("machineBuildSameUnseen", { id: sameId })); return null; }
    if (!MachinePlanStart.letGo(MachineMap.phase(kept))) { this.notify(this.map(plan).sameRuns(sameId)); return null; }
    let build;
    try { build = await this.build(kept, sameId); } catch (error) { this.notify(String(error?.message || error)); return null; }
    if (build.refusal) { this.notify(build.refusal); return null; }
    // The match, the record and the name on the last drawing must still name one file after the alias read.
    const fresh = this.map(plan);
    if (!this.sameRecord(match, fresh)) return null;
    // Reuse the record, not its old placement. The proposal is the assembly we just matched.
    if (plan.forecast || plan.train) build = made;
    const target = { reuse: sameId, matchKey: match.matchKey, host: launch.host, build, cacheModels: kept.cacheModels, setProvenance, room: fresh.node,
                     question: build.asked(plan.launchFields ?? plan.fields, fresh.sameQuestion(fresh.launch, sameId)) };
    target.anew = () => this.anew(target, match, plan);
    target.changed = () => this.notify(t("buildRecoveryChanged"));
    return target;
  }

  /** A neighbour can take time to leave. Check the draft after the last read, even when there is no kept record (#772).
   *  MachineBuild.launch returns null for a file known to be gone, but keeps an unread library distinct from an empty one. */
  async anew(target, match, plan) {
    if (target.reuse) {
      try { await this.read(); } catch (error) { this.notify(errorWords(error)); return null; }
    }
    if (JSON.stringify(this.launch()) !== match.draft) {
      this.notify(this.changed?.() || t("buildRecoveryChanged"));
      return null;
    }
    return !target.reuse || this.sameRecord(match, this.map(plan)) ? target : null;
  }

  sameRecord({ sameId: id, known, launch }, where) {
    const server = this.seen(id);
    const reason = OwnLine.refusalOf(server);
    if (reason) { this.notify(reason); return false; }
    const word = LaunchModel.word(runnerRegistry().find(row => row.id === launch.runner), launch.file);
    if (word && JSON.stringify(LaunchTarget.recordOf(server)) === known && SavedTarget.matches(where, id, server, word)) return true;
    this.notify(t("buildRecoveryChanged"));
    return false;
  }

  /** The controller's answer, or null when there is none to go by — said. An answer that names no `cellId` at all is not the controller's
   *  "none" (which is null): it is no answer. `values`: the launch's by alias ID, null for a launch on fields; `engineId`: the ID the
   *  build is put on, "" for none. */
  async asked(hostId, config, values = null, engineId = "", notify = this.notify) {
    let answer;
    try { answer = await this.same(hostId, config, values ?? null, String(engineId || "")); } catch (error) {
      notify(t("machineBuildSameUnread", { error: String(error?.message || error) }));
      return null;
    }
    if (answer && answer.ok !== false && (answer.cellId === null || (typeof answer.cellId === "string" && answer.cellId.trim()))
        && (answer.hostId == null || OnDemand.hostKey(answer.hostId) === OnDemand.hostKey(hostId))) return answer;
    notify(t("machineBuildSameUnread", { error: t("machineBuildSameNoWord") }));
    return null;
  }
}

/** What the plan's Start needs of a saved assembly laid on another place (MachinePlanStart): its record, with the plan's fields to go over it. Somebody — an agent, another
 *  tab — may save the assembly while the operator is asked or a neighbour is stopped, and a Start that wrote what it had read before would write over them (#750). */
export class SavedTarget {
  /**
   * @param map (plan) → the machine's map with the plan on it, of what the board says now (machine-head.js MachineMap)
   * @param build (server, cellId) → the record as the Start saves it (build-values.js PlannedBuild); its `refusal` is said, and nothing starts
   * @param read () → the board read anew
   * @param notify (words) → said to the operator
   * @param refused (plan) → the controller asked once more about the start of the plan: why nothing may be stopped or started for it, in words, "" where it goes on
   */
  constructor({ map, build, read, notify, refused = async () => "" }) {
    Object.assign(this, { map, build, read, notify, refused });
  }

  /** The board can advance before the drawing. A missing drawing cannot authorize a start either (#772). */
  static matches(where, id, server, file) {
    return !!server && CellMake.modelWord(server) === file && where.cells.get(id)?.modelWord === file;
  }

  async of(plan, asked) {
    const id = plan.cellId, server = this.map(plan).serverOf(id);
    if (!server && asked === undefined) return null;
    const file = server && CellMake.modelWord(server);
    if (!server || (asked !== undefined && asked !== file)) { this.notify(t("buildRecoveryChanged")); return null; }
    const kept = await this.build(server, id), laid = plan.forecast || plan.train;
    // What the controller laid is the whole build (issue #753), and not the plan's fields over the record.
    const build = laid && !kept.refusal ? kept.placed(laid) : kept;
    const where = this.map(plan), current = where.serverOf(id);
    const reason = OwnLine.refusalOf(current) || build.refusal;
    if (reason) { this.notify(reason); return null; }
    if (!SavedTarget.matches(where, id, current, file) || plan.outdated(current)) {
      this.notify(t("buildRecoveryChanged"));
      return null;
    }
    return { build, cacheModels: server.cacheModels, room: where.node, question: build.asked(plan.fields, where.planQuestion(current)),
             verify: () => this.verify(plan), anew: () => this.anew(plan, file) };
  }

  /** Nothing is stopped for a start the machine would refuse, nor for one nobody spoke of (issue #753): the question may have stood long, and what was free then may be taken. */
  async verify(plan) {
    const why = await this.refused(plan);
    if (why) this.notify(why);
    return !why;
  }

  async anew(plan, asked) {
    try { await this.read(); } catch (error) { this.notify(errorWords(error)); return null; }
    return this.of(plan, asked);
  }
}

/** The draft has no cell ID until same-assembly answers. Only its preview is cached.
 * A press reads the match again. Enabling the group never falls through to save/start. */
export class LaunchGroup {
  constructor({ demand, match, confirm, redraw }) {
    Object.assign(this, { demand, match, confirm, redraw });
  }

  status({ host, reuse }) {
    if (!reuse) return null;
    const unknown = { words: t("onDemandListSwitchUnknown"), label: t("unknown") };
    const rows = this.demand.read()?.answer?.groups;
    if (!Array.isArray(rows) || rows.some(row => !row?.hostId || row.unreadable)) return unknown;
    const groups = this.demand.groups().forHost(host);
    if (groups.some(group => !group.launchKey)) return unknown;
    const owners = groups.filter(group => group.member(reuse));
    if (!owners.length) return null;
    const [group] = owners;
    if (owners.length !== 1 || group.member(reuse).gone) return unknown;
    const { launchKey: key, cards } = group;
    if (group.on) return { key, cards, off: false };
    // A person knows the build by its name in the list and the group by its cards: neither code stands on the page (#787).
    return { key, id: group.id, cards, off: true, words: t("onDemandStartGroupOff", { cell: group.name(reuse), group: group.cardWords }),
             label: t("pathEnableGroup"), refusal: this.demand.switchRefusal(group.id) };
  }

  /** What a group says of the launch as it is laid; null for one no group keeps. `off` false: the group is on, and starts it itself. `asking` while the controller
   *  has not said which kept assembly it is. */
  preview(plan, launch) {
    // The reason is kept in words, so the page's language is a part of the question: a reason said in the last one is asked for anew.
    const key = JSON.stringify([lang, plan.key(), launch]);
    if (this.previewKey !== key) {
      this.previewKey = key;
      this.current = this.reason = null;
      const request = this.match(plan, (words) => { if (this.request === request) this.reason = words; });
      this.request = request;
      request.then((match) => {
        if (request !== this.request) return;
        this.current = match;
        this.redraw();
      });
    }
    if (!this.current) return { words: this.reason ?? t("loading"), label: t("unknown"), retry: true, asking: this.reason === null };
    return this.status({ host: launch.host, reuse: this.current.sameId });
  }

  async enable(plan, id) {
    if (!plan?.on || plan.busy || !this.current || this.asking) return;
    this.asking = true;
    try {
      const target = { host: this.current.launch.host, reuse: this.current.sameId, matchKey: this.current.matchKey };
      if (this.status(target)?.id === id) await this.allow(plan, target);
    } finally {
      this.asking = false;
    }
  }

  /** Re-read the controller's match after either question, including a proposed new assembly. If a copy
   *  appeared, a group changed or a reading failed, the old question no longer authorizes any write. */
  async verify(plan, target, expected, key) {
    if (key !== plan.key() || !this.demand.admin()) return false;
    const match = await this.match(plan);
    const fresh = !target.reuse || await this.demand.refresh();
    const now = this.status(target);
    const changed = match && (match.sameId !== (target.reuse || "") || match.matchKey !== target.matchKey);
    if (key !== plan.key() || !fresh || !this.demand.admin() || !match || match.launch.host !== (target.host || target.makeOn) || changed
        || (now && !now.key) || now?.key !== expected?.key) {
      if (changed) target.changed?.();
      this.previewKey = null;
      this.redraw();
      return false;
    }
    if (!now?.off) return true;
    await this.demand.switchGroup(now.id, "switch", "", true);
    this.redraw();
    return false;
  }

  async allow(plan, target) {
    if (!this.demand.admin()) return null;
    const group = this.status(target);
    if (group && !group.key) return null;
    const key = plan.key();
    const verify = () => this.verify(plan, target, group, key);
    if (!group?.off) return { ...target, verify };
    if (await this.confirm(group.words)) await verify();
    return null;
  }
}
