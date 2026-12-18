import { CaravanIcon } from "./caravan-icons.js";
// The dialog of «＋ Add by link» (issue #224) as it is drawn, step by step, from what EngineAdd holds: a row of the five steps — the one
// the person is at, the ones behind, the ones ahead —, then the step itself. What the server said is said in its words: the description
// found and where, the gaps of a draft, a refusal of the package by its place, the licence and the lines the scout will run, why a machine
// cannot be chosen, the install's log. Nothing is drawn that does not work yet: an engine that installs nothing has no install button,
// and the acceptance of an install (a test start, #223) is named as the step to come, not drawn as done. «How it works» in the head
// shows the window's guide (issue #254, engine-add-guide.js) in place of the step, and the way back to it.
// Each step is drawn in the window's two places: its body, which is what scrolls when the step does not fit the window, and its footer
// with the buttons, which does not — a step longer than the window keeps its buttons where the person can press them (issue #249).
import { EngineMark } from "./engine-mark.js";
import { EngineAdd } from "./engine-add.js";
import { EngineAddGuide } from "./engine-add-guide.js";
import { EngineWords } from "./engine-words.js";
import { lang, t } from "./i18n.js";
import { Dating } from "./i18n-data.js";
import { JOB_LABELS } from "./model-jobs.js";
import { Badge, Button } from "./ui-parts.js";
import { EngineTrialView } from "./engine-trial-view.js";
import { escapeHtml } from "./utils.js";

export class EngineAddView {
  static LOG = 'data-t="engine-add-log"';
  /** The words of each step's name. */
  static STEP_WORDS = { link: "engineAddStepLink", describe: "engineAddStepDescribe", license: "engineAddStepLicense",
                        machine: "engineAddStepMachine", install: "engineAddStepInstall" };
  /** Where the description was found, in words. */
  static FOUND_WORDS = { catalog: "engineAddFoundCatalog", repository: "engineAddFoundRepository", draft: "engineAddFoundDraft",
                         link: "engineAddFoundLink", program: "engineAddFoundProgram" };

  constructor(add, rows) {
    this.add = add;
    this.guide = new EngineAddGuide({ stepWords: EngineAddView.STEP_WORDS, rows });
    this.log = add.installJob.logWindow;
  }

  html() {
    const add = this.add;
    if (!add.open) return "";
    const head = `<header class="dlg-head"><h2 id="engineAddTitle">${escapeHtml(t("engineAddTitle"))}</h2><div class="engine-add-head-tools">`
      + new Button({ kind: "quiet", icon: "book", text: t("engineAddGuideOpen"),
        attrs: `data-engine-add-act="guide" data-t="engine-add-guide-toggle" aria-expanded="${add.guideOpen}"` }).html()
      + new Button({ kind: "icon", icon: "close", label: t("close"), attrs: 'data-engine-add-close data-t="engine-add-close"' }).html() + `</div></header>`;
    if (add.guideOpen) {
      return head + this.guide.html() + EngineAddView.actions(new Button({ kind: "main", text: t("engineAddGuideClose"),
        attrs: 'data-engine-add-act="guide" data-t="engine-add-guide-close"' }).html());
    }
    const at = EngineAdd.STEPS.indexOf(add.step);
    const steps = EngineAdd.STEPS.map((step, index) => {
      const state = index === at ? "current" : index < at ? "done" : "ahead";
      return `<li class="engine-add-step is-${state}" data-t="engine-add-step" data-t-id="${step}" data-t-state="${state}"${index === at ? ' aria-current="step"' : ""}>`
        + `<span class="engine-add-num" aria-hidden="true">${index + 1}</span>${escapeHtml(t(EngineAddView.STEP_WORDS[step]))}</li>`;
    }).join("");
    const error = add.error ? `<p class="engine-add-error" role="alert" data-t="engine-add-error">${escapeHtml(add.error)}</p>` : "";
    const part = this.stepParts();
    return head + `<ol class="engine-add-steps" data-t="engine-add-steps">${steps}</ol>`
      + `<div class="engine-add-body" data-t="engine-add-body" data-t-id="${add.step}" data-t-state="${add.busy ? "busy" : "ready"}"`
      + `${add.busy ? ' aria-busy="true"' : ""}>${part.body}</div>${error}${part.foot}`;
  }

  /** The step the window is on, in the window's two places: `body` is what scrolls in it, `foot` holds the step's buttons and stands
   *  outside the body, at the window's bottom edge (issue #249: in a short window the buttons of the licence step were cut by the
   *  window's lower edge — the whole window scrolled, so they came into view only at the very end of a long step). */
  stepParts() {
    switch (this.add.step) {
      case "link": return this.link();
      case "describe": return this.describe();
      case "license": return this.license();
      case "machine": return this.machine();
      default: return this.install();
    }
  }

  /** A step's buttons, in the window's footer. */
  static actions(...buttons) {
    return `<footer class="engine-add-actions">${buttons.join("")}</footer>`;
  }

  /** A machine as a choice, or why it cannot be one: its scout too old for what is asked, a scout that only reports, a machine away. */
  machineOption(machine, { name, chosen, can, why }) {
    const id = escapeHtml(machine.hostId);
    const reason = can ? "" : ` <span class="engine-add-why">— ${escapeHtml(why)}</span>`;
    return `<label class="engine-add-machine${can ? "" : " is-off"}"><input type="radio" name="${name}" value="${id}" data-engine-add-host="${name}"`
      + ` data-t="engine-add-machine" data-t-id="${id}"${chosen ? " checked" : ""}${can ? "" : " disabled"}>`
      + `${escapeHtml(machine.name || machine.hostId)}${reason}</label>`;
  }

  /** Why machine `machine` cannot do `what` (looks | installs), in words; `need` is the scout it takes, as the controller says it. */
  static why(machine, what, need) {
    if (!machine.online) return t("engineAddMachineAway");
    if (what === "installs" && machine.cells === false) return t("engineAddMachineReportsOnly");
    return t("engineAddMachineOldScout", { version: machine.scoutVersion || "?", need: need || "?" });
  }

  link() {
    const add = this.add;
    const machines = (add.machines() || []).map((machine) => this.machineOption(machine,
      { name: "look", chosen: machine.hostId === add.lookHost, can: !!machine.looks, why: EngineAddView.why(machine, "looks", add.needs("looks")) })).join("");
    const none = machines ? "" : `<p class="engine-add-none">${escapeHtml(t("headerMachinesNone"))}</p>`;
    const body = `<label class="engine-add-field"><span>${escapeHtml(t("engineAddUrl"))}</span>`
      + `<input type="url" data-engine-add-field="url" data-t="engine-add-url" value="${escapeHtml(add.url)}" placeholder="https://github.com/…" spellcheck="false" autocomplete="off"></label>`
      + `<p class="engine-add-hint">${escapeHtml(t("engineAddUrlHint"))}</p>`
      + `<label class="engine-add-field"><span>${escapeHtml(t("engineAddTag"))}</span>`
      + `<input data-engine-add-field="tag" data-t="engine-add-tag" value="${escapeHtml(add.tag)}" placeholder="${escapeHtml(t("engineAddTagNewest"))}" spellcheck="false" autocomplete="off"></label>`
      + `<p class="engine-add-hint">${escapeHtml(t("engineAddTagHint"))}</p>`
      + `<fieldset class="engine-add-machines"><legend>${escapeHtml(t("engineAddLookOn"))}</legend>${machines}${none}</fieldset>`
      + this.choiceHtml();
    const buttons = [new Button({ kind: add.choices().length ? "plain" : "main",
      text: add.busy === "look" ? t("engineAddLooking") : t("engineAddLook"), attrs: 'data-engine-add-act="inspect" data-t="engine-add-look"',
      disabled: !add.can("inspect") }).html()];
    if (add.choices().length) buttons.push(new Button({ kind: "main", text: t("engineAddNext"),
      attrs: 'data-engine-add-act="proceed" data-t="engine-add-proceed"', disabled: !add.can("proceed") }).html());
    return { body, foot: EngineAddView.actions(...buttons) };
  }

  /** The engines of the catalog one repository is, when it is more than one: one to add — each by its name, what it is and its version;
   *  one in the caravan already is offered, said so, and not chosen. All of them in the caravan: said so plainly. */
  choiceHtml() {
    const add = this.add, choices = add.choices();
    if (!choices.length) return "";
    const options = choices.map((one) => {
      const name = EngineWords.of(one.name, lang) || (one.labelKey ? t(one.labelKey) : "") || one.id;
      const about = EngineWords.of(one.about, lang) || (one.aboutKey ? t(one.aboutKey) : "");
      const mark = one.added ? ` <span class="engine-add-why">— ${escapeHtml(t("engineAddChoiceAdded"))}</span>` : "";
      return `<label class="engine-add-machine engine-add-choice${one.added ? " is-off" : ""}"><input type="radio" name="engine"`
        + ` value="${escapeHtml(one.id)}" data-engine-add-engine data-t="engine-add-choice-engine" data-t-id="${escapeHtml(one.id)}"`
        + ` data-t-state="${one.added ? "added" : "free"}"${one.id === add.chosen && !one.added ? " checked" : ""}${one.added ? " disabled" : ""}>`
        + `<span class="engine-add-choice-text"><strong>${EngineMark.from(one).html()} ${escapeHtml(name)}</strong>`
        + ` <span class="engine-add-why">${escapeHtml(t("engineAddChoiceVersion", { version: one.version || "—" }))}</span>${mark}`
        + `${about ? `<span class="engine-add-choice-about" title="${escapeHtml(about)}">${escapeHtml(about)}</span>` : ""}</span></label>`;
    }).join("");
    const all = add.allAdded()
      ? `<p class="engine-add-hint" role="status" data-t="engine-add-choice-all-added">${escapeHtml(t("engineAddChoiceAllAdded"))}</p>` : "";
    return `<fieldset class="engine-add-machines" data-t="engine-add-choice"><legend>${escapeHtml(t("engineAddChoiceLegend"))}</legend>`
      + `${options}</fieldset>${all}`;
  }

  /** What the look found, the editor of the package, its check, the words for an agent. */
  describe() {
    const add = this.add, look = add.look?.look || {};
    const found = `<p class="engine-add-found" data-t="engine-add-found" data-t-state="${escapeHtml(add.look?.found || "")}">`
      + `${new Badge({ tone: add.look?.found === "draft" ? "busy" : "good", text: t(EngineAddView.FOUND_WORDS[add.look?.found] || "engineAddFoundDraft") }).html()} `
      + `${escapeHtml(t("engineAddAt", { tag: look.tag || "", commit: String(look.commit || "").slice(0, 12) }))}</p>`;
    const licenseFile = look.license
      ? t(look.license.spdx ? "engineAddLicenseFile" : "engineAddLicenseUnknown", { file: look.license.file, spdx: look.license.spdx || "" })
      : t("engineAddLicenseNone");
    const facts = `<p class="engine-add-hint" data-t="engine-add-look-facts">${escapeHtml(licenseFile)}</p>`;
    const gaps = (add.look?.gaps || []).length
      ? `<div class="engine-add-gaps" data-t="engine-add-gaps"><strong>${escapeHtml(t("engineAddGaps"))}</strong><ul>`
        + add.look.gaps.map((gap) => `<li><code>${escapeHtml(gap.at)}</code> — ${escapeHtml(gap.says)}</li>`).join("") + `</ul></div>` : "";
    const editable = !!add.look?.editable;
    const editor = `<label class="engine-add-field"><span>${escapeHtml(t(editable ? "engineAddEditor" : "engineAddEditorCatalog"))}</span>`
      + `<textarea class="engine-add-editor" data-engine-add-field="toml" data-t="engine-add-editor" rows="16" spellcheck="false"`
      + `${editable ? "" : " readonly"}>${escapeHtml(add.toml)}</textarea></label>`;
    const tools = editable
      ? new Button({ text: add.busy === "check" ? t("engineAddChecking") : t("engineAddCheck"), attrs: 'data-engine-add-act="recheck" data-t="engine-add-check-run"', disabled: !add.can("recheck") }).html()
        + new Button({ kind: "quiet", text: t("engineAddAgent"), attrs: `data-engine-add-act="brief" data-t="engine-add-agent" aria-expanded="${add.briefOpen}"` }).html()
      : "";
    // No `address`: this window adds an engine, and the controller refuses an icon by address there (#723).
    const body = found + facts + gaps + add.icon.html(add.check, { disabled: !!add.busy }) + editor + this.checkHtml() + `<div class="engine-add-tools">${tools}</div>` + this.briefHtml();
    const foot = EngineAddView.actions(this.backButton(), new Button({ kind: "main", text: t("engineAddNext"),
      attrs: 'data-engine-add-act="next" data-t="engine-add-next"', disabled: !add.can("next") }).html());
    return { body, foot };
  }

  /** The server's word on the package: it reads, with its name, licence and version — or it is refused, at its place. */
  checkHtml() {
    const check = this.add.check;
    if (!check) return "";
    if (check.ok) {
      const name = EngineWords.of(check.name, lang) || check.engine;
      const said = t("engineAddReads", { name, license: check.license || t("engineAddNoLicense"), version: check.version || "—" });
      return `<p class="engine-add-check is-ok" role="status" data-t="engine-add-check" data-t-state="ok">${CaravanIcon.html("done")} ${escapeHtml(said)}</p>`;
    }
    const at = check.at ? `<code>${escapeHtml(check.at)}</code> ` : "";
    return `<p class="engine-add-check is-refused" role="alert" data-t="engine-add-check" data-t-state="refused">${escapeHtml(t("engineAddRefused"))} ${at}${escapeHtml(check.error || "")}</p>`;
  }

  /** The words for an agent, with a way to copy them and a box for the agent's answer. */
  briefHtml() {
    const add = this.add;
    if (!add.briefOpen) return "";
    return `<div class="engine-add-brief" data-t="engine-add-brief"><p class="engine-add-hint">${escapeHtml(t("engineAddAgentHint"))}</p>`
      + `<textarea class="engine-add-editor" readonly rows="10" data-engine-add-brief data-t="engine-add-brief-text">${escapeHtml(add.look?.brief || "")}</textarea>`
      + new Button({ icon: "copy", text: t("engineAddAgentCopy"), attrs: 'data-engine-add-act="copy" data-t="engine-add-brief-copy"' }).html()
      + `<label class="engine-add-field"><span>${escapeHtml(t("engineAddAgentAnswer"))}</span>`
      + `<textarea class="engine-add-editor" rows="8" data-engine-add-field="answer" data-t="engine-add-answer" spellcheck="false">${escapeHtml(add.answer)}</textarea></label>`
      + new Button({ text: t("engineAddAgentUse"), attrs: 'data-engine-add-act="answer" data-t="engine-add-answer-use"', disabled: !add.can("answer") }).html()
      + `</div>`;
  }

  /** The licence, what the engine does, what the scout will run and what the machine must have; the consent and the add. */
  license() {
    const add = this.add, check = add.check || {};
    const chips = [check.license ? new Badge({ tone: check.copyleft ? "busy" : "good", text: check.license }).html() : ""]
      .concat((check.jobs || []).map((job) => (JOB_LABELS[job] ? new Badge({ text: t(JOB_LABELS[job]) }).html() : ""))).join(" ");
    const copyleft = check.copyleft ? `<p class="engine-add-hint" data-t="engine-add-copyleft">${escapeHtml(t("engineAddCopyleft"))}</p>` : "";
    const models = check.licenseModels ? `<p class="engine-add-hint">${escapeHtml(t("engineAddModelsLicense", { text: check.licenseModels }))}</p>` : "";
    const commands = (check.commands || []).length
      ? `<pre class="engine-add-commands" data-t="engine-add-commands">${escapeHtml(check.commands.join("\n"))}</pre>`
      : `<p class="engine-add-hint" data-t="engine-add-commands" data-t-state="none">${escapeHtml(t("engineAddNothingToRun"))}</p>`;
    const needs = this.needsHtml(check.needs);
    const done = add.consented();
    const consent = !check.license ? `<p class="engine-add-hint">${escapeHtml(t("engineAddNoLicenseSaid"))}</p>`
      : done ? `<p class="engine-add-hint" data-t="engine-add-agreed">${escapeHtml(t("engineAddAgreedAlready", this.agreedBy(check)))}</p>`
        : `<label class="engine-add-agree"><input type="checkbox" data-engine-add-field="agreed" data-t="engine-add-agree"${add.agreed ? " checked" : ""}>`
          + `${escapeHtml(t("engineAddAgree", { license: check.license, version: check.version || "—" }))}</label>`
          + `<p class="engine-add-hint">${escapeHtml(t("engineAddAgreeRecorded"))}</p>`;
    const text = done ? t("engineAddNext") : add.busy === "add" ? t("engineAddAdding") : t("engineAddAdd");
    const body = `<p class="engine-add-chips" data-t="engine-add-license">${chips}</p>${copyleft}${models}`
      + `<h3 class="engine-add-sub">${escapeHtml(t("engineAddCommands"))}</h3>${commands}${needs}${consent}`;
    const foot = EngineAddView.actions(this.backButton(), new Button({ kind: "main", text,
      attrs: 'data-engine-add-act="add" data-t="engine-add-add"', disabled: !add.can("add") }).html());
    return { body, foot };
  }

  /** Who agreed to the licence at this version, and when, as the set keeps it. */
  agreedBy(check) {
    const said = (this.add.added?.agreed || []).find((one) => one.spdx === check.license && (one.version ?? null) === (check.version ?? null));
    const day = Number.isFinite(said?.at) ? Dating.of(lang).date(said.at) : "";
    return { license: check.license, version: check.version || "—", by: said?.by || "", day };
  }

  /** What the machine must have, as the package says it; nothing said is nothing drawn. */
  needsHtml(needs) {
    if (!needs || typeof needs !== "object") return "";
    const said = [];
    if ((needs.tools || []).length) said.push(t("engineAddNeedsTools", { tools: needs.tools.join(", ") }));
    if (needs.cuda) said.push(t("engineAddNeedsCuda", { version: needs.cuda }));
    if (needs.python) said.push(t("engineAddNeedsPython", { version: needs.python }));
    if (needs.notes) said.push(needs.notes);
    if (!said.length) return "";
    return `<h3 class="engine-add-sub">${escapeHtml(t("engineAddNeeds"))}</h3><ul class="engine-add-needs" data-t="engine-add-needs">`
      + said.map((line) => `<li>${escapeHtml(line)}</li>`).join("") + `</ul><p class="engine-add-hint">${escapeHtml(t("engineAddNeedsOwner"))}</p>`;
  }

  /** The machine to install on, or the words that there is nothing to install; the install, or the way out. */
  machine() {
    const add = this.add;
    if (!add.installable()) {
      return { body: `<p class="engine-add-hint" data-t="engine-add-not-installable">${escapeHtml(t("engineAddNotInstallable"))}</p>`,
               foot: EngineAddView.actions(new Button({ kind: "main", text: t("close"), attrs: 'data-engine-add-close data-t="engine-add-done"' }).html()) };
    }
    const machines = (add.machines() || []).map((machine) => this.machineOption(machine,
      { name: "install", chosen: machine.hostId === add.installHost, can: !!machine.installs, why: EngineAddView.why(machine, "installs", add.needs("installs")) })).join("");
    const body = `<fieldset class="engine-add-machines"><legend>${escapeHtml(t("engineAddInstallOn"))}</legend>${machines || escapeHtml(t("headerMachinesNone"))}</fieldset>`
      + `<p class="engine-add-hint">${escapeHtml(t("engineAddNeedsOwner"))}</p>`;
    const foot = EngineAddView.actions(new Button({ kind: "main", text: add.busy === "install" ? t("engineAddInstalling") : t("engineAddInstall"),
      attrs: 'data-engine-add-act="install" data-t="engine-add-install"', disabled: !add.can("install") }).html());
    return { body, foot };
  }

  /** How the install's band is drawn by where it stands (`EngineAdd.ended()`): its look, its role, its words. */
  static ENDED = {
    installed: ["engine-add-check is-ok", "status", "engineAddInstalled"],
    failed: ["engine-add-check is-refused", "alert", "engineAddInstallFailed"],
    lost: ["engine-add-check is-refused", "alert", "engineAddInstallLost"],
    unanswered: ["engine-add-check is-busy", "status", "engineAddInstallUnanswered"],
    running: ["engine-add-hint", "status", "engineAddInstallRunning"],
  };

  /** The install's log, and how it ended; then the version's trial (#223), which its scout runs by itself once the install stands whole:
   *  while it runs, and how it ended — never drawn as passed before it has. A machine that does not answer and a job its scout no longer
   *  says are said so, not drawn as an install that runs. */
  install() {
    const add = this.add, ended = add.ended() || "running";
    const machine = (add.machines() || []).find((one) => one.hostId === add.installHost);
    const words = { engine: add.engine, version: add.check?.version || "", machine: machine?.name || add.installHost, error: add.job?.error || "" };
    const [look, role, key] = EngineAddView.ENDED[ended];
    const done = ended === "installed";
    const trialWords = { ...words, version: words.version || "—", need: add.needs("trials") || "?" };
    const next = done ? EngineTrialView.windowHtml(add.trials, add.trialTag(), add.ended(), trialWords,
      { line: "engine-add-trial", figures: "engine-add-trial-figures", caches: "engine-add-trial-caches" }) : "";
    const body = `<p class="${look}" role="${role}" data-t="engine-add-ended" data-t-state="${ended}">${done ? `${CaravanIcon.html("done")} ` : ""}${escapeHtml(t(key, words))}</p>${next}`
      + this.log.dialogHtml(add.installJob, EngineAddView.LOG);
    const foot = EngineAddView.actions(new Button({ kind: ended === "running" || ended === "unanswered" ? "plain" : "main", text: t("close"),
      attrs: 'data-engine-add-close data-t="engine-add-done"' }).html());
    return { body, foot };
  }

  backButton() {
    return new Button({ kind: "quiet", icon: "back", text: t("engineAddBack"), attrs: 'data-engine-add-act="back" data-t="engine-add-back"',
      disabled: !!this.add.busy }).html();
  }
}
