// «Update…» of an engine on one machine (issue #306), the window over /engines: the versions its package offers beside its own — the tags
// of its repository newest first, as the machine's scout lists them (POST /api/engines/inspect), or exactly the versions the package names
// past its pin (`[[newer]]`, the catalog row's `versions`) —, each marked when it is the package's version or the machine holds it; the
// licence of the version chosen, read for a tag from that tag's own licence file, and the consent to it when nobody gave it for that exact
// version (POST /api/engines/consent); the install beside the versions there (POST /api/engines/install with `tag`), its log followed as
// every install is (engine-install-job.js); then the version's trial (#223), which the machine's scout runs by itself as soon as the
// version stands whole — followed as the install was, by its own status —; and, installed, once its trial has ended, the way on (#649): the
// version is chosen by an engine ID and not by the machine, so the window offers «Reassign an engine ID…» and «＋ Engine ID with <version>»
// (the block «Engine IDs», engine-id-windows.js) in place of «Use». A frozen package offers no version and the card offers it no
// «Update…». A scout that runs no trial is said with the version it needs, and a trial refused before any machine was asked is said with
// why: neither is drawn as a trial that passed. This class holds where the person is and what came back; EngineUpdateView draws it.
import { InstallJob } from "./engine-install-job.js";
import { TrialFollow } from "./engine-trial-follow.js";
import { errorWords, t } from "./i18n.js";

export class EngineUpdate {
  /** The steps, in their order: the version, its licence, its install. */
  static STEPS = ["pick", "license", "install"];

  /** `call`: the page's api; `machine`: (engine, hostId) → the machine as EngineInstalled.fleet says it, or null; `needs`: the version of
   *  the scout a look or an install takes (`looks` | `installs`), as the controller says it; `name`: an engine's id → its name;
   *  `changed`: the machines read again after an install or a choice (awaited); `paint`: the window drawn anew; `clock`: the beat of
   *  the install's log (a test's own). */
  constructor({ call, machine = () => null, needs = () => null, name = (id) => id, changed = async () => {}, paint = () => {},
                clock = globalThis } = {}) {
    Object.assign(this, { call, machine, needs, name, changed, paint });
    this.job = new InstallJob({ call, clock, words: errorWords, changed: () => this.installEnded(), paint: () => this.paint() });
    this.trials = new TrialFollow({ call, clock, changed: () => this.changed(), paint: () => this.paint() });
    this.reset();
  }

  reset() {
    this.job.reset();
    this.trials.reset();
    Object.assign(this, { open: false, row: null, hostId: "", step: "pick", busy: "", error: "", check: null, tags: [], moreTags: 0,
      chosen: "", seen: null, agreed: false, guideOpen: false });
  }

  /** The window's guide (#307, engine-update-guide.js): it stands in place of the step, which waits where the person left it —
   *  the same as the guide of «＋ Add by link» (#254). It writes nothing, so it is shown and hid whatever is on its way. */
  showGuide() { this.guideOpen = true; this.paint(); }

  hideGuide() { this.guideOpen = false; this.paint(); }

  toggleGuide() { if (this.guideOpen) this.hideGuide(); else this.showGuide(); }

  /** The install ended: the machines read again, and once the version stands whole the trial its install handed the scout is followed. */
  installEnded() {
    this.changed();
    if (this.ended() === "installed") this.trials.begin(this.hostId);
  }

  /** The tag of the version chosen, `engine@version`: the trial the window follows. */
  tag() {
    return `${this.row?.id}@${this.chosen}`;
  }

  /** Where the version's trial stands (#223, `TrialFollow.state`). */
  trial() {
    return this.trials.state(this.tag(), this.ended());
  }

  /** The window for engine `row` of the catalog on machine `hostId`, at its first step: the package's facts read, and for a package from
   *  git the tags of its repository, by the machine's own scout. */
  async start(row, hostId) {
    this.reset();
    Object.assign(this, { open: true, row, hostId, busy: "package" });
    this.paint();
    try {
      const answer = await this.call(`/api/engines/package?engine=${encodeURIComponent(row.id)}`);
      this.check = answer.check || null;
      if (this.offer()?.from === "tags" && !this.cannot()) {
        this.busy = "look"; this.paint();
        const body = { hostId, url: this.offer().url };
        if (row.package === "catalog") body.engine = row.id;
        const look = await this.call("/api/engines/inspect", { method: "POST", body });
        this.tags = Array.isArray(look?.look?.tags) ? look.look.tags : [];
        this.moreTags = Number.isInteger(look?.look?.moreTags) ? look.look.moreTags : 0;
      }
      this.busy = "";
      this.chosen = this.choices().find((one) => one.free)?.version || "";
      this.paint();
    } catch (error) { this.fail(error); }
  }

  close() { this.reset(); this.paint(); }

  fail(error) { this.busy = ""; this.error = errorWords(error); this.paint(); }

  /** What the package offers beside its version, as the catalog's row says it (`versions`); null where it says none. */
  offer() {
    const offer = this.row?.versions;
    return offer && typeof offer === "object" ? offer : null;
  }

  /** The machine, as the page reads it now. */
  machineNow() { return this.row ? this.machine(this.row.id, this.hostId) : null; }

  /** Why this machine cannot take a version now, in words; "" when it can: it is away, its scout only reports, or it is older than what
   *  a look (a tag) or an install takes. */
  cannot() {
    const machine = this.machineNow();
    if (!machine) return t("headerMachinesNone");
    if (!machine.online) return t("engineAddMachineAway");
    const what = this.offer()?.from === "tags" ? "looks" : "installs";
    if (!machine.installs || (what === "looks" && !machine.looks)) {
      return t("engineAddMachineOldScout", { version: machine.scoutVersion || "?", need: this.needs(what) || "?" });
    }
    return "";
  }

  /** The versions the window offers, newest first: `{version, released, notes, pin, held, free, why}` — `pin` the package's own, `held`
   *  how the machine holds it (its install's state, "" for none), `free` whether it can be chosen: one the machine holds whole is there
   *  already, and an archive's version its package does not pin is not installed. */
  choices() {
    const machine = this.machineNow();
    const held = (version) => (machine?.versions || []).find((one) => one.version === version)?.state || "";
    const pin = this.row?.version || "";
    const offer = this.offer();
    const listed = offer?.from === "tags" ? this.tags.map((one) => ({ version: String(one?.tag || ""), installs: true }))
      : offer?.from === "newer" ? (offer.newer || []).map((one) => ({ ...one, version: String(one?.version || "") })) : [];
    return listed.filter((one) => one.version).map((one) => {
      const state = held(one.version);
      const why = state === "installed" ? "held" : one.installs === false ? "unpinned" : "";
      return { version: one.version, released: one.released || "", notes: one.notes || "", pin: one.version === pin, held: state, free: !why, why };
    });
  }

  /** The version chosen, among those that can be. */
  choose(version) {
    if (this.busy || !this.choices().some((one) => one.version === version && one.free)) return;
    this.chosen = version;
  }

  /** Step 2: the licence of the version chosen — for a tag, read from that tag's own licence file by the machine's scout. */
  async next() {
    if (!this.can("next")) return;
    this.error = ""; this.agreed = false; this.seen = null;
    if (this.offer()?.from !== "tags") { this.step = "license"; this.paint(); return; }
    this.busy = "tag"; this.paint();
    try {
      const body = { hostId: this.hostId, url: this.offer().url, tag: this.chosen };
      if (this.row.package === "catalog") body.engine = this.row.id;
      const look = await this.call("/api/engines/inspect", { method: "POST", body });
      this.seen = { license: look?.look?.license || null, commit: String(look?.look?.commit || "") };
      Object.assign(this, { busy: "", step: "license" });
      this.paint();
    } catch (error) { this.fail(error); }
  }

  back() {
    if (this.busy || this.step !== "license") return;
    Object.assign(this, { step: "pick", error: "", seen: null, agreed: false });
    this.paint();
  }

  /** The licence the chosen version is under: a tag's own file, as the scout read it (null when the caravan cannot name it — then the
   *  version is not installed, and the window says why); a version of `[[newer]]`, the package's. */
  licence() {
    if (this.offer()?.from === "tags") return this.seen?.license?.spdx || null;
    return this.check?.license || null;
  }

  /** Whether the version chosen can be installed as its licence stands: a tag whose licence file the caravan does not recognize, or
   *  that has none, cannot — nobody could agree to it. */
  nameable() {
    return this.offer()?.from !== "tags" || !!this.licence();
  }

  /** The consents of the engine, as the catalog's row keeps them. */
  consents() {
    const agreed = this.row?.added?.agreed;
    return Array.isArray(agreed) ? agreed : [];
  }

  /** Whether the licence of the version chosen is agreed to already, for that exact version. */
  consented() {
    const spdx = this.licence();
    if (!spdx) return this.nameable();
    return this.consents().some((one) => one.spdx === spdx && (one.version ?? null) === this.chosen);
  }

  /** The last consent given to a licence of this engine, by its moment (one of no moment counts as the oldest); null for none. */
  lastConsent() {
    const at = (one) => (Number.isFinite(one?.at) ? one.at : -Infinity);
    return this.consents().reduce((last, one) => (!last || at(one) > at(last) ? one : last), null);
  }

  /** Whether the licence of the version chosen differs from the last one agreed to: then its words are shown before the question. */
  differs() {
    const last = this.lastConsent();
    return !last || last.spdx !== this.licence();
  }

  /** Step 3: the consent recorded when it is missing, then the install beside the machine's versions; its log followed. */
  async install() {
    if (!this.can("install")) return;
    this.busy = "install"; this.error = ""; this.paint();
    try {
      const engine = this.row.id;
      if (!this.consented()) {
        const answer = await this.call("/api/engines/consent", { method: "POST", body: { engine, version: this.chosen, spdx: this.licence() } });
        if (answer?.added && typeof answer.added === "object") this.row = { ...this.row, added: answer.added };
      }
      const answer = await this.call("/api/engines/install", { method: "POST", body: { hostId: this.hostId, engine, tag: this.chosen } });
      Object.assign(this, { busy: "", step: "install" });
      this.trials.installed(answer?.trial);
      this.job.start(this.hostId, answer?.job || null);
      this.paint();
    } catch (error) { this.fail(error); }
  }

  /** Where the install stands (`InstallJob.ended`). */
  ended() { return this.job.ended(); }

  /** Whether the version stands installed and its trial is over: only then the window says what an engine ID does with it. */
  settled() {
    return this.step === "install" && this.ended() === "installed" && !this.trials.going(this.tag(), this.ended());
  }

  /** Whether `act` can be done now: what each button of the window is drawn disabled by. */
  can(act) {
    if (this.busy) return false;
    switch (act) {
      case "next": return this.step === "pick" && !this.cannot() && this.choices().some((one) => one.version === this.chosen && one.free);
      case "install": return this.step === "license" && this.nameable() && (this.consented() || this.agreed);
      default: return true;
    }
  }
}
