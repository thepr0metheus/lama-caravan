// The guide of «＋ Add by link» on /engines (issue #254, part of the epic #220): the five steps of the window and what to check on each,
// with a picture of the window where there is one; then how to write the package with an agent (#232); then the ways a package installs,
// on the catalog's own packages — a release's archive
// pinned by its SHA-256 and found by the package's `repository` (Basalt), git by a tag pinned to its commit, one link that is two
// packages (Strata and Strata · DeepSeek), pip at exact versions in a Python of its own (moonshine) —, what a copy on the NAS does and
// what «Remove from the caravan» keeps. It stands over the window's steps (EngineAdd.guideOpen), which stay where the person left them.
//
// The guide calls each control of the window by the window's own words — the keys EngineAddView and the card draw it with —, so a control
// renamed is renamed here too, in every language. It names a package by the part the package plays in it (`{archiveName}`, `{gitLink}`),
// never by its id, so its words in the six tables carry no engine's id (#387). The packages' facts it shows (PACKAGES) are held to
// engines/<id>/engine.toml by scripts/test_js_engine_add_guide.py: a package that moves turns that test red instead of leaving the guide
// behind. The pictures are files of static/img/, served by the controller's GET /img/{file}, their sizes held to the files by the same
// test; a step with no picture yet (the machine, the install: they wait for the window's look of #248 and #249) is said in words alone.
import { EngineWords } from "./engine-words.js";
import { EngineAdd } from "./engine-add.js";
import { lang, t } from "./i18n.js";
import { escapeHtml } from "./utils.js";

export class EngineAddGuide {
  /** Where the pictures are served from. */
  static IMG = "/img/";
  /** The folder a scout installs a version into, as the guide says it. */
  static HOME = "~/engines/<id>/<version>";
  /** The machine the pictures show, which the example's install names: a neutral name, as the guide goes to the public copy too. */
  static MACHINE = "sierra";

  /** The catalog's packages the guide shows: the repository a link finds them by (`engine.repository`), the source section
   *  with its fields in the file's order;
   *  Strata · DeepSeek's tag and that it is frozen at it (`[frozen]`); the licence and the version of the example the pictures show
   *  (EXAMPLE: `license.spdx`, and the version of its pin, which names its folder). */
  static PACKAGES = {
    basalt: { repository: "https://github.com/jesdga95/basalt",
              source: ["source.archive", [["url", "https://github.com/jesdga95/basalt/releases/download/v0.5.5/basalt-v0.5.5-linux-x64.tar.gz"],
                                          ["sha256", "89da792322248de80d9866dea87f2869fe595ed8311008572405fd3cea5b9c08"], ["version", "0.5.5"]]] },
    strata: { repository: "https://github.com/Niko1221/Strata",
              source: ["source.git", [["url", "https://github.com/Niko1221/Strata.git"], ["tag", "v0.2.19"],
                                      ["commit", "c6f6427d9de9016fd92d13e29740f65625261df7"]]] },
    "strata-ds": { repository: "https://github.com/Niko1221/Strata", tag: "v0.2.13.1", frozen: true },
    moonshine: { repository: "https://github.com/moonshine-ai/moonshine", license: "MIT", version: "0.1.6",
                 source: ["source.pip", [["packages", ["moonshine-voice==0.1.6"]]]] },
  };

  /** The package the pictures show at the window's steps: its link is the one pasted at step 1, its licence and version the ones the
   *  window says of it. The package each way of installing is shown on is the way's own (WAYS). */
  static EXAMPLE = "moonshine";
  /** The second package of git's one link, the one that stays at its tag. */
  static FROZEN = "strata-ds";

  /** Each step of the window, by EngineAdd.STEPS: what the person does there, what to check, and the picture of the window at it — its
   *  file and its size, so the page keeps its place while it loads; none for a step whose picture is still to be taken. */
  static STEPS = {
    link: { does: "engineAddGuideLinkDo", checks: ["engineAddGuideLinkWhy", "engineAddGuideLinkRuns", "engineAddGuideLinkSeveral"],
            shot: { file: "engine-add-link.webp", width: 889, height: 306 } },
    describe: { does: "engineAddGuideDescribeDo",
                checks: ["engineAddGuideDescribeWhere", "engineAddGuideDescribeCommit", "engineAddGuideDescribeLicense",
                         "engineAddGuideDescribeReads", "engineAddGuideDescribeGaps"],
                shot: { file: "engine-add-describe.webp", width: 889, height: 633 } },
    license: { does: "engineAddGuideLicenseDo",
               checks: ["engineAddGuideLicenseModels", "engineAddGuideLicenseCommands", "engineAddGuideLicenseNeeds", "engineAddGuideLicenseRecorded"],
               shot: { file: "engine-add-license.webp", width: 889, height: 598 } },
    machine: { does: "engineAddGuideMachineDo", checks: ["engineAddGuideMachineWhy", "engineAddGuideMachineRoom"], shot: null },
    install: { does: "engineAddGuideInstallDo", checks: ["engineAddGuideInstallDone", "engineAddGuideInstallFailed", "engineAddGuideInstallCard"],
               shot: null },
  };

  /** The ways a package installs, each on a package of the catalog: its name, its sentences, and the package it is shown on — whose
   *  source it shows, and whose name and link its sentences say (`{archiveName}`, `{gitLink}`, `{pipLink}`). */
  static WAYS = [
    { way: "archive", title: "engineAddGuideArchiveTitle", lines: ["engineAddGuideArchiveSum", "engineAddGuideArchiveFound"], package: "basalt" },
    { way: "git", title: "engineAddGuideGitTitle", lines: ["engineAddGuideGitCommit", "engineAddGuideGitTwo", "engineAddGuideGitFrozen"],
      package: "strata" },
    { way: "pip", title: "engineAddGuidePipTitle", lines: ["engineAddGuidePipVenv", "engineAddGuidePipFound"], package: "moonshine" },
  ];

  /** What «Remove from the caravan» leaves standing. */
  static KEEPS = ["engineAddGuideRemoveKeepAssemblies", "engineAddGuideRemoveKeepCopy", "engineAddGuideRemoveKeepCatalog"];

  /** Writing the package with an agent (#232): what its words are, where its facts come from, who checks what. The agent part stands
   *  right after the five steps, because it is the same five steps done with somebody else writing the file. */
  static AGENT = ["engineAddGuideAgentWords", "engineAddGuideAgentFlags", "engineAddGuideAgentPin", "engineAddGuideAgentCheck",
    "engineAddGuideAgentRuns", "engineAddGuideAgentYou"];

  /** `stepWords`: the words of each step's name, as the window's row of steps says them (EngineAddView.STEP_WORDS). */
  constructor({ stepWords, rows = () => [] } = {}) {
    if (!stepWords) throw new Error("EngineAddGuide: needs the words of the steps");
    this.stepWords = stepWords;
    this.rows = rows;
  }

  /** The words the guide's sentences name, by their holes: the window's and the card's own words for their controls, and the packages
   *  by the part they play — the example the pictures show (EXAMPLE, as the window says it at each step), the package each way of
   *  installing is shown on (WAYS), git's second, frozen at its tag (FROZEN) — with their names, links and tag. */
  words() {
    const packages = EngineAddGuide.PACKAGES;
    const shown = packages[EngineAddGuide.EXAMPLE];
    const example = { license: shown.license, version: shown.version };
    const rows = this.rows();
    const name = (id) => EngineWords.label(rows.find((row) => row.id === id), lang, t) || id;
    const exampleName = name(EngineAddGuide.EXAMPLE);
    const shownOn = Object.fromEntries(EngineAddGuide.WAYS.map((each) => [each.way, each.package]));
    return {
      forkSetting: "cell.llama_config = true", startSection: "[start]", commandSetting: "cell.command_path",
      url: t("engineAddUrl"), tag: t("engineAddTag"), lookOn: t("engineAddLookOn"), look: t("engineAddLook"), next: t("engineAddNext"),
      agent: t("engineAddAgent"), reads: t("engineAddReads", { name: exampleName, ...example }), commands: t("engineAddCommands"),
      needs: t("engineAddNeeds"), agree: t("engineAddAgree", example), add: t("engineAddAdd"), installOn: t("engineAddInstallOn"),
      install: t("engineAddInstall"), done: t("engineAddInstalled", { engine: exampleName, version: example.version, machine: EngineAddGuide.MACHINE }),
      stepLink: t(this.stepWords.link), machines: t("enginesTabMachines"), about: t("enginesTabAbout"), save: t("enginesCopySave"),
      deleteCopy: t("enginesCopyDelete"), home: EngineAddGuide.HOME, exampleLink: shown.repository,
      archiveName: name(shownOn.archive), archiveLink: packages[shownOn.archive].repository,
      gitName: name(shownOn.git), gitLink: packages[shownOn.git].repository,
      frozenName: name(EngineAddGuide.FROZEN), frozenTag: packages[EngineAddGuide.FROZEN].tag,
      pipExample: name(shownOn.pip), pipLink: packages[shownOn.pip].repository,
    };
  }

  /** The guide, whole: the steps, the agent that writes the file, the ways a package installs, the copy on the NAS, the way out. */
  html() {
    const words = this.words();
    const say = (key) => escapeHtml(t(key, words));
    return `<div class="engine-add-guide" data-t="engine-add-guide">`
      + `<p class="engine-add-guide-text">${say("engineAddGuideIntro")}</p>`
      + `<ol class="engine-add-guide-steps">${EngineAdd.STEPS.map((step, at) => this.stepHtml(step, at, say)).join("")}</ol>`
      + this.agentHtml(say) + this.waysHtml(say) + this.copyHtml(say) + this.removeHtml(say) + `</div>`;
  }

  /** Writing the package with an agent (#232): the words the window hands the agent, where the agent takes its flags from, what stays
   *  the person's own work on the board. */
  agentHtml(say) {
    return `<section class="engine-add-guide-part" data-t="engine-add-guide-agent"><h3 class="engine-add-guide-head">`
      + `${say("engineAddGuideAgentTitle")}</h3><p class="engine-add-guide-text">${say("engineAddGuideAgentIntro")}</p>`
      + `<ul class="engine-add-guide-list">${EngineAddGuide.AGENT.map((key) => `<li>${say(key)}</li>`).join("")}</ul></section>`;
  }

  /** Step `step`, at place `at` of the window's row: its number and name as the row draws them, what to do, what to check, its picture.
   *  A step the guide has no words for is refused, not drawn blank: the window's steps and the guide's are one list. */
  stepHtml(step, at, say) {
    const plan = EngineAddGuide.STEPS[step];
    if (!plan) throw new Error(`EngineAddGuide: no words for the step "${step}"`);
    const name = t(this.stepWords[step]);
    const shot = plan.shot
      ? `<img class="engine-add-guide-shot" src="${EngineAddGuide.IMG}${plan.shot.file}" width="${plan.shot.width}" height="${plan.shot.height}"`
        + ` alt="${escapeHtml(t("engineAddGuideShot", { n: at + 1, step: name }))}" loading="lazy" data-t="engine-add-guide-shot" data-t-id="${step}">`
      : "";
    return `<li class="engine-add-guide-step" data-t="engine-add-guide-step" data-t-id="${step}">`
      + `<h3 class="engine-add-guide-head"><span class="engine-add-num" aria-hidden="true">${at + 1}</span>${escapeHtml(name)}</h3>`
      + `<p class="engine-add-guide-text">${say(plan.does)}</p><p class="engine-add-sub">${say("engineAddGuideCheck")}</p>`
      + `<ul class="engine-add-guide-list">${plan.checks.map((key) => `<li>${say(key)}</li>`).join("")}</ul>${shot}</li>`;
  }

  /** The section of package `id`'s source as its engine.toml writes it: the guide shows the package's own words. */
  static sourceToml(id) {
    const [table, fields] = EngineAddGuide.PACKAGES[id].source;
    return [`[${table}]`, ...fields.map(([field, value]) => `${field} = ${JSON.stringify(value)}`)].join("\n");
  }

  waysHtml(say) {
    const ways = EngineAddGuide.WAYS.map(({ way, title, lines, package: id }) => `<section class="engine-add-guide-way"`
      + ` data-t="engine-add-guide-way" data-t-id="${way}"><h4>${say(title)}</h4>${lines.map((key) => `<p class="engine-add-guide-text">${say(key)}</p>`).join("")}`
      + `<pre class="engine-add-commands">${escapeHtml(EngineAddGuide.sourceToml(id))}</pre></section>`).join("");
    return `<section class="engine-add-guide-part" data-t="engine-add-guide-ways"><h3 class="engine-add-guide-head">${say("engineAddGuideWaysTitle")}</h3>`
      + `<p class="engine-add-guide-text">${say("engineAddGuideWaysIntro")}</p>${ways}</section>`;
  }

  copyHtml(say) {
    return `<section class="engine-add-guide-part" data-t="engine-add-guide-copy"><h3 class="engine-add-guide-head">${say("enginesCopyTitle")}</h3>`
      + ["engineAddGuideCopyWhere", "engineAddGuideCopyPieces", "engineAddGuideCopyFirst", "engineAddGuideCopyWhy"]
        .map((key) => `<p class="engine-add-guide-text">${say(key)}</p>`).join("") + `</section>`;
  }

  removeHtml(say) {
    return `<section class="engine-add-guide-part" data-t="engine-add-guide-remove"><h3 class="engine-add-guide-head">${say("enginesRemove")}</h3>`
      + `<p class="engine-add-guide-text">${say("engineAddGuideRemoveWhere")}</p><p class="engine-add-guide-text">${say("engineAddGuideRemoveGoes")}</p>`
      + `<p class="engine-add-guide-text">${say("engineAddGuideRemoveKeeps")}</p>`
      + `<ul class="engine-add-guide-list">${EngineAddGuide.KEEPS.map((key) => `<li>${say(key)}</li>`).join("")}</ul></section>`;
  }
}
