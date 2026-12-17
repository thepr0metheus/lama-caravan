// «＋ Add by link» on /engines (issue #224, the mockup «Добавить движок по ссылке»): five steps over the page — the link and the machine
// whose scout looks at it; the description found (the caravan's catalog, the repository's own caravan-engine.toml, or the caravan's draft
// with its gaps) in an editor the server checks, with the words for an agent that finishes it; the licence and the lines the scout will
// run, agreed to; the machine it is installed on; the install's own log, live. Every step is the server's — a look (POST
// /api/engines/inspect), a check (POST /api/engines/check), an add (POST /api/engines/add), an install (POST /api/engines/install) and its
// log (GET /api/engines/install-status) —: this class holds where the person is and what came back, EngineAddView draws it. A card opens
// it at the step its engine needs (`startFor`): the licence of an engine of the catalog not added yet, the machine of one added. Its guide
// (issue #254, engine-add-guide.js) stands over the steps while it is open (`guideOpen`), and the steps wait where the person left them.
import { EngineIconField } from "./engine-icon-field.js";
import { InstallJob } from "./engine-install-job.js";
import { TrialFollow } from "./engine-trial-follow.js";
import { errorWords } from "./i18n.js";

export class EngineAdd {
  /** The steps, in their order. */
  static STEPS = ["link", "describe", "license", "machine", "install"];
  /** How often the install's log is asked while the install runs: the follower's own beat (engine-install-job.js). */
  static FOLLOW_MS = InstallJob.FOLLOW_MS;

  /** `call`: the page's api; `machines`: the machines as /api/engines/installed says them; `needs`: the version of the scout a look or an
   *  install takes (`looks` | `installs`), as the same answer says it, null when it does not; `changed`: the page reads its rows again
   *  after an add or an install; `paint`: the dialog drawn anew; `clock`: what sets the beat of the log (a test's own). */
  constructor({ call, machines = () => [], needs = () => null, changed = () => {}, paint = () => {}, clock = globalThis } = {}) {
    Object.assign(this, { call, machines, needs, changed, paint, clock });
    // The install's job and its log are the follower's, which the update window follows its installs by too (#306): a beat that fails
    // says its words in the dialog's own error line.
    this.installJob = new InstallJob({ call, clock, words: errorWords, changed: () => this.installEnded(),
      paint: () => { if (this.installJob.error) this.error = this.installJob.error; this.paint(); } });
    // The version's trial (#223), which the machine's scout starts by itself once the install stood whole: followed as the update window
    // follows it.
    this.trials = new TrialFollow({ call, clock, changed: () => this.changed(), paint: () => this.paint() });
    this.reset();
  }

  /** The install ended: the page reads its rows again, and once the version stands whole its trial is followed. */
  installEnded() {
    this.changed();
    if (this.ended() === "installed") this.trials.begin(this.installHost);
  }

  /** The tag of the version the dialog installs, `engine@version`: the trial it follows. */
  trialTag() {
    return `${this.engine}@${this.check?.version || ""}`;
  }

  /** The install's job record, its log, the line the log is read from and the beat — the follower's (`InstallJob`). */
  get job() { return this.installJob.job; }
  set job(job) { this.installJob.job = job; }
  get lines() { return this.installJob.lines; }
  set lines(lines) { this.installJob.lines = lines; }
  get since() { return this.installJob.since; }
  set since(since) { this.installJob.since = since; }
  get timer() { return this.installJob.timer; }

  reset() {
    this.installJob.reset();
    this.trials?.reset();
    this.icon = new EngineIconField();
    Object.assign(this, { open: false, step: "link", url: "", tag: "", lookHost: "", look: null, toml: "", check: null, busy: "",
      error: "", agreed: false, briefOpen: false, answer: "", installHost: "", engine: "", added: false,
      chosen: "", guideOpen: false });
  }

  /** The guide over the steps (#254): they stand while it is read — a look, a check or an install on its way goes on behind it. Asked
   *  with the dialog closed (the list's «How it works»), the dialog opens at its first step, the guide over it. */
  showGuide() {
    if (!this.open) this.start();
    this.guideOpen = true;
    this.paint();
  }

  /** The step the person was at, again. */
  hideGuide() {
    this.guideOpen = false;
    this.paint();
  }

  toggleGuide() {
    if (this.guideOpen) this.hideGuide();
    else this.showGuide();
  }

  /** The dialog, at its first step. */
  start() {
    this.reset();
    this.open = true;
    this.lookHost = this.lookers()[0]?.hostId || "";
    this.paint();
  }

  /** The dialog for engine `row` of the catalog, at the step it needs: its licence while it is not added, or while its version's licence
   *  is not agreed to; else the machine. Its package's facts come from GET /api/engines/package; an engine of the program that is no
   *  package yet says no licence and installs nothing. */
  async startFor(row) {
    this.reset();
    Object.assign(this, { open: true, engine: row.id, added: row.added || false, busy: "package" });
    this.paint();
    try {
      const answer = await this.call(`/api/engines/package?engine=${encodeURIComponent(row.id)}`);
      this.look = { found: answer.from === "link" ? "link" : "catalog", editable: false };
      this.toml = answer.toml || "";
      this.check = answer.check;
    } catch (error) {
      if (error?.status !== 404) { this.fail(error); return; }
      this.look = { found: "program", editable: false };
      this.check = { ok: true, engine: row.id, license: null, version: null, commands: [] };
    }
    this.busy = "";
    this.step = this.consented() ? "machine" : "license";
    this.paint();
  }

  close() { this.reset(); this.paint(); }

  fail(error) { this.busy = ""; this.error = errorWords(error); this.paint(); }

  /** The machines whose scout looks at a repository; the rest are drawn with why not. */
  lookers() { return (this.machines() || []).filter((machine) => machine.looks); }

  /** The machines whose scout installs an engine. */
  installers() { return (this.machines() || []).filter((machine) => machine.installs); }

  /** The link the package was read from, as the add and the check hold it to. */
  link() {
    const look = this.look?.look;
    return look ? { url: look.url, tag: look.tag, commit: look.commit } : null;
  }

  /** Step 1: the repository looked at, by the scout of the machine chosen; `engine` the one of the catalog's engines made there to read.
   *  A repository that is several engines of the catalog, looked at with none chosen, stays at this step for the choice (`choices`). */
  async inspect(engine = "") {
    if (this.busy || !this.url.trim() || !this.lookHost) return;
    this.busy = "look"; this.error = ""; this.paint();
    try {
      const body = { hostId: this.lookHost, url: this.url.trim() };
      if (this.tag.trim()) body.tag = this.tag.trim();
      if (engine) body.engine = engine;
      const answer = await this.call("/api/engines/inspect", { method: "POST", body });
      this.icon = new EngineIconField();
      const choose = !engine && (answer.engines || []).length > 1;
      Object.assign(this, { look: answer, toml: answer.toml || "", check: answer.check, engine: answer.engine || "",
        added: answer.added || false, chosen: answer.engine || "", busy: "", step: choose ? "link" : "describe", briefOpen: false, answer: "" });
      this.paint();
    } catch (error) { this.fail(error); }
  }

  /** The engines of the catalog the repository looked at is, when it is more than one: one is added at a time — each has its licence
   *  and its consent. None before a look, after another link is typed, or for a repository of one engine. */
  choices() {
    const engines = this.look?.look?.url === this.url.trim() ? this.look?.engines || [] : [];
    return engines.length > 1 ? engines : [];
  }

  /** Whether every engine of the repository is in the caravan already: then there is none to add, and the dialog says so. */
  allAdded() { return this.choices().length > 0 && this.choices().every((one) => one.added); }

  /** Engine `id` of the choice taken: one in the caravan already is not. */
  choose(id) {
    if (this.busy || !this.choices().some((one) => one.id === id && !one.added)) return;
    this.chosen = id;
  }

  /** The engine chosen read, and on to its description: looked at again when it is not the one read already. */
  async proceed() {
    if (!this.can("proceed")) return;
    if (this.chosen === this.engine) { this.step = "describe"; this.error = ""; this.paint(); return; }
    await this.inspect(this.chosen);
  }

  /** Step 2: the package as it stands in the editor, checked as an add would hold it. */
  async recheck() {
    if (this.busy || !this.look?.editable) return;
    this.busy = "check"; this.error = ""; this.paint();
    try {
      const answer = await this.call("/api/engines/check", { method: "POST", body: { toml: this.toml, link: this.link(), ...this.packageIcon() } });
      this.check = answer.check;
      if (answer.check?.ok) this.engine = answer.check.engine;
      if (this.look) this.look.brief = answer.brief;
      this.busy = ""; this.paint();
    } catch (error) { this.fail(error); }
  }

  packageIcon() {
    const packageIconFile = this.look?.packageIconFile;
    return packageIconFile ? { packageIconFile } : {};
  }

  /** The agent's answer put in the editor, and checked. */
  async useAnswer() {
    if (!this.answer.trim()) return;
    this.toml = this.answer; this.answer = ""; this.briefOpen = false;
    await this.recheck();
  }

  /** Whether the licence the check says is agreed to already for the version it installs — or, of an engine that says none, whether the
   *  engine is added: then the licence step has nothing to record. */
  consented() {
    const added = this.added;
    if (!added) return false;
    const spdx = this.check?.license || null;
    if (!spdx) return true;
    const version = this.check?.version ?? null;
    return (added.agreed || []).some((said) => said.spdx === spdx && (said.version ?? null) === version);
  }

  /** Step 3: the engine added, its licence agreed to as it was shown; one agreed to already goes on to the machine. */
  async add() {
    if (this.busy) return;
    if (this.consented()) { this.step = "machine"; this.paint(); return; }
    const spdx = this.check?.license || null;
    if (spdx && !this.agreed) return;
    this.busy = "add"; this.error = ""; this.paint();
    const license = spdx ? { spdx, version: this.check?.version ?? null } : null;
    const own = this.look?.editable;
    const body = own ? { toml: this.toml, link: this.link(), license, ...this.packageIcon() } : { engine: this.engine, license };
    if (!own && this.link()) body.link = this.link();
    try {
      Object.assign(body, await this.icon.payload());
      const answer = await this.call("/api/engines/add", { method: "POST", body });
      Object.assign(this, { added: answer.added, engine: answer.engine, busy: "", step: "machine" });
      this.installHost = this.installers()[0]?.hostId || "";
      this.paint();
      this.changed();
    } catch (error) { this.fail(error); }
  }

  /** Whether the package says where the engine comes from: a scout installs nothing else. */
  installable() { return (this.check?.commands || []).length > 0; }

  /** Step 4: the version installed on the machine chosen, by its scout; its log followed from its first line. */
  async install() {
    if (this.busy || !this.installHost || !this.installable()) return;
    this.busy = "install"; this.error = ""; this.paint();
    try {
      const answer = await this.call("/api/engines/install", { method: "POST", body: { hostId: this.installHost, engine: this.engine } });
      this.installJob.reset();
      Object.assign(this, { job: answer.job || null, busy: "", step: "install" });
      this.trials.installed(answer.trial);
      this.paint();
      this.follow();
    } catch (error) { this.fail(error); }
  }

  /** Step 5: the log, a beat at a time, until the install ends (`InstallJob`). */
  follow() {
    this.installJob.hostId = this.installHost;
    this.installJob.follow();
  }

  stopFollow() {
    this.installJob.stop();
  }

  /** Where the install stands, by the follower's one reading (`InstallJob.ended`). */
  ended() {
    return this.installJob.ended();
  }

  /** Whether `act` can be done now: what each button of the dialog is drawn disabled by, and what a key in a box re-asks. */
  can(act) {
    if (this.busy) return false;
    switch (act) {
      case "inspect": return !!this.url.trim() && this.lookers().some((machine) => machine.hostId === this.lookHost);
      case "proceed": return this.choices().some((one) => one.id === this.chosen && !one.added);
      case "recheck": return !!this.look?.editable;
      case "answer": return !!this.answer.trim();
      case "next": return !!this.check?.ok;
      case "add": return this.consented() || !this.check?.license || this.agreed;
      case "install": return this.installable() && this.installers().some((machine) => machine.hostId === this.installHost);
      default: return true;
    }
  }

  /** A step back, where the steps let one: the description from the licence, the link from the description. */
  back() {
    const at = EngineAdd.STEPS.indexOf(this.step);
    if (this.busy || at <= 0 || this.step === "install" || (this.step === "machine" && this.added)) return;
    this.step = EngineAdd.STEPS[at - 1]; this.error = ""; this.paint();
  }

  /** The description to the licence, once it reads. */
  next() {
    if (this.step === "describe" && this.check?.ok && !this.busy) { this.step = "license"; this.error = ""; this.paint(); }
  }
}
