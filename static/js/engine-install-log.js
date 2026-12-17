// The live log of an engine's install, under its version's row in the card's «Machines and versions» (issue #227, variant А of the second
// round of mockups, the owner's choice of 2026-11-30: the log stands at its version and covers nothing). While the card shows an engine,
// every machine that reports one of its versions installing — and its install job running on that very version — is followed as the
// windows follow theirs (InstallJob, GET /api/engines/install-status): its lines a beat at a time, its start and how long it goes, the
// step of the package it is at, and, folded, its last line alone. When the install ends the machines are read again, and the row says
// how it ended; the log goes with the follower.
//
// What is not known is not drawn: a machine that does not answer is said so with its words; a package whose lines cannot be read gives
// no step, rather than a step guessed from the log; a job whose start the machine does not say has no time.
import { InstallJob } from "./engine-install-job.js";
import { errorWords, lang, t } from "./i18n.js";
import { Dating } from "./i18n-data.js";
import { Badge, Button } from "./ui-parts.js";
import { escapeHtml } from "./utils.js";

/** The steps of a package's install, by the lines a scout says before it runs them (EnginePlan::said, the `commands` of GET
 *  /api/engines/package): the source first, then one step per `$ sh -c <run>`. A log line `$ … sh -c <run>` says that step started —
 *  the scout may run the command inside a memory scope, so the line ends with it rather than equals it. A step's words are the package's
 *  `# …` line right before its command, said only once the log repeats it. A first step of no words follows the plan's own line of the
 *  last file it fetches (EnginePlan::said, «# fetch <url> as {home}/<name>; it is kept only when its SHA-256 is …»), which is no step's. */
export class InstallSteps {
  static RUN = "$ sh -c ";
  /** The plan's line of a file it fetches before its steps (rules/src/engine_install/said.rs). */
  static FETCH = /^# fetch \S+ as \{home\}\/.+; it is kept only when its SHA-256 is /;

  constructor(commands) {
    const lines = Array.isArray(commands) ? commands.map(String) : [];
    this.runs = []; this.says = [];
    lines.forEach((line, at) => {
      if (!line.startsWith(InstallSteps.RUN)) return;
      this.runs.push(line.slice(InstallSteps.RUN.length));
      const before = at > 0 ? lines[at - 1] : "";
      this.says.push(before.startsWith("# ") && !InstallSteps.FETCH.test(before) ? before : "");
    });
  }

  /** How many steps there are: the source and each command. A package of no command (pip) has no steps to count. */
  get count() { return this.runs.length ? this.runs.length + 1 : 0; }

  /** The step `lines` show the install at, 1-based: 1 while it takes its source, k + 1 once its k-th command started. */
  reached(lines) {
    let at = 0;
    for (const line of lines) {
      if (!line.startsWith("$ ")) continue;
      const step = this.runs.findIndex((run) => line.endsWith(`sh -c ${run}`));
      if (step >= 0) at = Math.max(at, step + 1);
    }
    return at + 1;
  }

  /** The words of step `at` (1-based, the source's has none here) as the package says them, once `lines` carry them; "" otherwise. */
  said(at, lines) {
    const line = at >= 2 ? this.says[at - 2] || "" : "";
    return line && lines.includes(line) ? line.slice(2) : "";
  }
}

export class InstallLog {
  static BOX = "[data-engines-install-log]";
  static LINES = "[data-engines-install-log-lines]";

  /** `call`: the page's api; `paint`: a machine's log drawn anew (its hostId); `changed`: an install ended, the machines read again;
   *  `clock`: the beat (a test's own); `now`: the moment, ms (a test's own). */
  constructor({ call, paint = () => {}, changed = async () => {}, clock = globalThis, now = () => Date.now() } = {}) {
    Object.assign(this, { call, paint, changed, clock, now });
    /** The installs followed, by machine: one install runs on a machine at a time. */
    this.followers = new Map();
    /** The steps of each engine's package, by its id: null while asked, or when its lines do not read. */
    this.steps = new Map();
  }

  /** Follows every install of `engine` its machines (`fleet`, EngineInstalled.fleet) report running on a version installing, and lets the
   *  others go: those of another engine, and those that ended. `engine` "" lets all go — the card shows none. true when a follower began:
   *  the card drawn before has no place for its log. */
  follow(engine, fleet = []) {
    const wanted = new Map();
    for (const one of engine ? fleet : []) {
      const version = (one.versions || []).find((v) => v.state === "installing" && one.job?.running === true && one.job.tag === `${engine}@${v.version}`);
      if (version) wanted.set(one.hostId, { one, version: version.version });
    }
    for (const [hostId, follower] of this.followers) {
      if (follower.engine === engine && wanted.get(hostId)?.version === follower.version) continue;
      follower.job.stop();
      this.followers.delete(hostId);
    }
    let began = false;
    for (const [hostId, { one, version }] of wanted) {
      if (this.followers.has(hostId)) continue;
      const job = new InstallJob({ call: this.call, clock: this.clock, words: errorWords, changed: () => this.changed(), paint: () => this.paint(hostId) });
      this.followers.set(hostId, { engine, version, machine: one.machine, tries: one.tries === true, job,
        folded: false, at: 0, said: "" });
      job.start(hostId, one.job);
      began = true;
    }
    if (wanted.size) this.loadSteps(engine);
    return began;
  }

  /** The follower of `engine`'s `version` on machine `hostId`, or null. */
  of(engine, hostId, version) {
    const follower = this.followers.get(hostId);
    return follower && follower.engine === engine && follower.version === version ? follower : null;
  }

  /** The lines of `engine`'s package, read once: the steps its logs are counted by. */
  async loadSteps(engine) {
    if (this.steps.has(engine)) return;
    this.steps.set(engine, null);
    try {
      const answer = await this.call(`/api/engines/package?engine=${encodeURIComponent(engine)}`);
      const commands = answer?.check?.commands;
      if (Array.isArray(commands)) this.steps.set(engine, new InstallSteps(commands));
    } catch {
      // absent-ok: a package that does not read gives no step; the log stands without one, its lines say where the install is.
    }
    for (const [hostId, follower] of this.followers) if (follower.engine === engine) this.paint(hostId);
  }

  /** Fold the log to its last line or unfold it. false for a machine this page follows no install on. */
  toggle(hostId, act) {
    const follower = this.followers.get(hostId);
    if (!follower || act !== "fold") return false;
    follower.folded = !follower.folded;
    return true;
  }

  rememberScroll(hostId, box) {
    const logWindow = this.followers.get(hostId)?.job.logWindow;
    if (!logWindow || !box) return false;
    const resume = logWindow.remember(box.querySelector(InstallLog.LINES));
    const control = box.querySelector('[data-engines-install-log-act="end"]');
    if (control) control.checked = logWindow.scroll.atEnd;
    return resume;
  }

  restoreScroll(hostId, box) {
    this.followers.get(hostId)?.job.logWindow.scroll.restore(box?.querySelector?.(InstallLog.LINES));
  }

  followEnd(hostId, box, enabled) {
    const logWindow = this.followers.get(hostId)?.job.logWindow;
    if (!logWindow) return false;
    logWindow.scroll.follow(box?.querySelector?.(InstallLog.LINES), enabled);
    return enabled && logWindow.below > 0;
  }

  /** How long ago `startedAt` (epoch seconds) was, in minutes and seconds. */
  elapsed(startedAt) {
    const seconds = Math.max(0, Math.round(this.now() / 1000 - startedAt));
    return t("enginesInstallElapsed", { min: Math.floor(seconds / 60), sec: seconds % 60 });
  }

  /** The row of the log under `engine`'s `version` on machine `one`, `cols` wide; "" where this page follows no such install. */
  rowHtml(engine, one, version, cols) {
    if (!this.of(engine, one.hostId, version)) return "";
    const host = escapeHtml(String(one.hostId));
    return `<tr class="engines-version-sub" data-t="engines-install-log-row" data-t-id="${host}"><td colspan="${cols}">`
      + `<div data-engines-install-log="${host}">${this.html(one.hostId)}</div></td></tr>`;
  }

  /** The log of the install followed on machine `hostId`: its head, its step, its lines (or the last one, folded), its foot. */
  html(hostId) {
    const follower = this.followers.get(hostId);
    if (!follower) return "";
    const { job } = follower;
    const { logWindow } = job;
    const host = escapeHtml(String(hostId));
    const started = Number.isFinite(job.job?.startedAt) ? job.job.startedAt : null;
    const facts = [follower.machine, started !== null ? t("enginesInstallSince", { time: Dating.of(lang).time(started) }) : "",
      started !== null ? this.elapsed(started) : ""].filter(Boolean).map(escapeHtml).join(" · ");
    const act = (what) => `data-engines-install-log-act="${what}" data-engines-install-log-host="${host}"`;
    const fold = new Button({ kind: "quiet", text: t(follower.folded ? "enginesInstallLogUnfold" : "enginesInstallLogFold"),
      attrs: `${act("fold")} data-engines-focus="install-log-fold:${host}" data-t="engines-install-log-fold" aria-expanded="${!follower.folded}"` }).html();
    const head = `<div class="engines-install-log-head">${new Badge({ tone: "busy", text: t("enginesInstallInstalling") }).html()}`
      + `<strong>${escapeHtml(t("enginesInstallLogTitle", { version: follower.version }))}</strong>`
      + `<span class="engines-install-log-facts" data-t="engines-install-log-facts">${facts}</span><span class="engines-install-log-acts">${fold}</span></div>`;
    const failure = job.error ? `<p class="engines-card-hint is-refused" role="alert" data-t="engines-install-log-error">`
      + `${escapeHtml(t("enginesInstallLogUnanswered", { error: job.error }))}</p>` : "";
    const lines = follower.folded ? job.lines.slice(-1) : logWindow.read(job);
    const viewport = follower.folded ? "" : " data-engines-install-log-lines";
    const body = lines.length ? `<pre class="engine-add-log engines-install-log-lines"${viewport} data-t="engines-install-log-lines">${escapeHtml(lines.join("\n"))}</pre>`
      : `<p class="engines-card-hint" data-t="engines-install-log-lines" data-t-state="reading">${escapeHtml(t("enginesInstallLogReading"))}</p>`;
    const latest = follower.folded ? "" : logWindow.latestHtml(job.lines);
    const shown = lines.length + Number(!!latest);
    const foot = follower.folded || !lines.length ? "" : `<div class="engines-install-log-foot"><span>${escapeHtml(t("enginesInstallLogShown", { n: shown, m: Math.max(job.since, shown) }))}</span>`
      + `<label class="engines-install-log-end"><input type="checkbox" ${act("end")} data-engines-focus="install-log-end:${host}" data-t="engines-install-log-end"${logWindow.scroll.atEnd ? " checked" : ""}> ${escapeHtml(t("enginesInstallLogFollowEnd"))}</label></div>`;
    const next = follower.tries && !follower.folded ? `<p class="engines-card-hint">${escapeHtml(t("enginesInstallLogNext", { version: follower.version, column: t("enginesVerTrial") }))}</p>` : "";
    return `<div class="engines-install-log" data-t="engines-install-log" data-t-id="${host}" data-t-state="${job.ended() || "asking"}">`
      + head + this.stepHtml(follower) + failure + body + latest + foot + next + `</div>`;
  }

  /** The step the install is at, as a bar of the package's steps and the step's words; "" where the package's lines are not read. */
  stepHtml(follower) {
    const steps = this.steps.get(follower.engine);
    if (!steps?.count) return "";
    const at = Math.max(follower.at, steps.reached(follower.job.lines));
    if (at !== follower.at) follower.said = "";
    follower.at = at;
    const said = steps.said(at, follower.job.lines) || follower.said;
    follower.said = said;
    const bar = Array.from({ length: steps.count }, (_, k) => {
      const state = k + 1 < at ? "done" : k + 1 === at ? "now" : "ahead";
      return `<li class="engines-install-step is-${state}"><span>${k + 1}</span></li>`;
    }).join("");
    const words = said ? `: <q>${escapeHtml(said)}</q>` : at === 1 ? `: ${escapeHtml(t("enginesInstallStepSource"))}` : "";
    return `<div class="engines-install-progress" data-t="engines-install-step" data-t-state="${at}">`
      + `<ol class="engines-install-steps" aria-label="${escapeHtml(t("enginesInstallStepsLabel"))}">${bar}</ol>`
      + `<span class="engines-install-now">${escapeHtml(t("enginesInstallStep", { at, of: steps.count }))}${words}</span></div>`;
  }
}
