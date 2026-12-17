// The guide of an engine's update on /engines (issue #307, part of the epic #220): the three steps of «Update…» and what to check on
// each, the way on once the new version stands (an engine ID reassigned to it or added on it, #649, and the card's «Delete version»), and the other
// way an engine changes on a machine — llama.cpp of the install of before, whose build the machine's scout compiles itself and keeps.
// It stands in place of the window's steps (EngineUpdate.guideOpen), which stay where the person left them, and in the card's
// «Machines and versions», where «Update…» is asked for (EngineUpdateGuide.open()).
//
// Like the add window's guide (#254), the guide calls each control by the window's, the card's and the panel's own words — the keys
// EngineUpdateView, EngineCard and LlamaBuildPanel draw it with —, so a control renamed is renamed here too, in every language. Its
// facts are held to their sources by scripts/test_js_engine_update_guide.py: the steps to EngineUpdate.STEPS and their names to
// EngineUpdateView.STEP_WORDS, the example to engines/<id>/engine.toml, the figure of kept builds to update-llama.sh, the words to the
// six tables, the pictures to the files of static/img — served by GET /img/{file}, their sizes kept so the page holds the place while
// a picture loads. A part of the guide with no picture yet (the install: its log is different every time) is said in words alone.
import { EngineUpdate } from "./engine-update.js";
import { t } from "./i18n.js";
import { escapeHtml } from "./utils.js";

export class EngineUpdateGuide {
  /** Where the pictures are served from. */
  static IMG = "/img/";
  /** The example the guide's sentences name, as the catalog says it: Basalt, the package that names a version past its own — the one the
   *  caravan has pinned, the one it offers beside it, and the licence of both. Its consent is what the licence step asks for. */
  static EXAMPLE = { engine: "basalt", from: "0.5.5", to: "0.6.0", license: "MIT" };
  /** How many earlier llama.cpp builds a scout keeps on a machine (update-llama.sh, LLAMA_BUILDS_KEEP). */
  static KEEPS = 5;

  /** Each step of the window, by `EngineUpdate.STEPS`: what the person does there, what to check, and the picture of the window at it —
   *  its file and its size, so the page keeps its place while it loads; none for a step the guide has no picture of. */
  static STEPS = {
    pick: { does: "engineUpdateGuidePickDo",
            checks: ["engineUpdateGuidePickTag", "engineUpdateGuidePickMarks", "engineUpdateGuidePickUnpinned", "engineUpdateGuidePickScout"],
            shot: { file: "engine-update-pick.webp", width: 1932, height: 793 } },
    license: { does: "engineUpdateGuideLicenseDo",
               checks: ["engineUpdateGuideLicenseTag", "engineUpdateGuideLicenseDiffers", "engineUpdateGuideLicenseRecorded",
                        "engineUpdateGuideLicenseRefused"],
               shot: { file: "engine-update-license.webp", width: 1932, height: 1003 } },
    install: { does: "engineUpdateGuideInstallDo", checks: ["engineUpdateGuideInstallBeside", "engineUpdateGuideInstallTrial"], shot: null },
  };

  /** The way on, once the new version stands: the engine ID that takes it (the block «Engine IDs»), and the card's act on a machine's
   *  versions, in the card's words. */
  static BACK = ["engineUpdateGuideBackIds", "engineUpdateGuideBackDelete"];

  /** llama.cpp of the install of before: the panel's own steps, in their order, and the panel's picture. The package's window has
   *  none of them — the scout there installs, it does not compile. */
  static LLAMA = {
    steps: ["engineUpdateGuideLlamaUpdate", "engineUpdateGuideLlamaAsk", "engineUpdateGuideLlamaBuild",
            "engineUpdateGuideLlamaNow", "engineUpdateGuideLlamaRestore"],
    shot: { file: "engine-update-llama.webp", width: 928, height: 1034 },
  };

  /** `stepWords`: the words of each step's name, as the window's row of steps says them (EngineUpdateView.STEP_WORDS).
   *  `open` is the card's block — whether the guide stands there under «How it works»; the window keeps its own state
   *  (EngineUpdate.guideOpen) and does not read this one. */
  constructor({ stepWords } = {}) {
    if (!stepWords) throw new Error("EngineUpdateGuide: needs the words of the steps");
    this.stepWords = stepWords;
    this.shown = false;
  }

  /** Where the block stands: the card's tab asks with `open()`, the window keeps its own answer (EngineUpdate.guideOpen). */
  show() { this.shown = true; }

  hide() { this.shown = false; }

  toggle() { this.shown = !this.shown; }

  open() { return this.shown; }

  /** The words the guide's sentences name, by their holes: the window's, the card's and the panel's own words for their controls, and the
   *  example the catalog says — Basalt 0.5.5 and the 0.6.0 it names past it, with the licence of both. A hole no sentence asks for is a
   *  word the guide does not say, and scripts/test_js_engine_update_guide.py counts them both ways. */
  words() {
    const example = EngineUpdateGuide.EXAMPLE;
    return {
      update: t("enginesVerUpdate"), machines: t("enginesTabMachines"), ids: t("engineIdsTitle"), del: t("enginesVerDelete"),
      tags: t("engineUpdateTags"), newer: t("engineUpdateNewer", { version: example.from }),
      pin: t("engineUpdatePin"), held: t("engineUpdateHeld"), unpinned: t("engineUpdateUnpinned"),
      agree: t("engineAddAgree", { license: example.license, version: example.to }),
      install: t("engineUpdateInstall", { version: example.to }),
      llamaUpdate: t("llamaPanelUpdate"), go: t("llamaPanelUpdateGo"), now: t("llamaPanelNow"),
      archive: t("llamaPanelArchive"), restore: t("llamaPanelRestore"), keeps: EngineUpdateGuide.KEEPS,
    };
  }

  /** The guide, whole: the window's steps, the way back, and the build the machine compiles. */
  html() {
    const words = this.words();
    const say = (key) => escapeHtml(t(key, words));
    return `<div class="engine-add-guide" data-t="engine-update-guide">`
      + `<p class="engine-add-guide-text">${say("engineUpdateGuideIntro")}</p>`
      + `<ol class="engine-add-guide-steps">${EngineUpdate.STEPS.map((step, at) => this.stepHtml(step, at, say)).join("")}</ol>`
      + this.backHtml(say) + this.llamaHtml(say) + `</div>`;
  }

  /** Step `step`, at place `at` of the window's row: its number and name as the row draws them, what to do, what to check, its picture.
   *  A step the guide has no words for is refused, not drawn blank: the window's steps and the guide's are one list. */
  stepHtml(step, at, say) {
    const plan = EngineUpdateGuide.STEPS[step];
    if (!plan) throw new Error(`EngineUpdateGuide: no words for the step "${step}"`);
    const name = t(this.stepWords[step]);
    return `<li class="engine-add-guide-step" data-t="engine-update-guide-step" data-t-id="${step}">`
      + this.headHtml(at + 1, name)
      + `<p class="engine-add-guide-text">${say(plan.does)}</p><p class="engine-add-sub">${say("engineAddGuideCheck")}</p>`
      + `<ul class="engine-add-guide-list">${plan.checks.map((key) => `<li>${say(key)}</li>`).join("")}</ul>`
      + this.shotHtml(plan.shot, step, t("engineAddGuideShot", { n: at + 1, step: name })) + `</li>`;
  }

  /** The way back: the card's acts on a machine's versions, in the card's words, under the card's own names for them. */
  backHtml(say) {
    return `<section class="engine-add-guide-part" data-t="engine-update-guide-back">`
      + `<h3 class="engine-add-guide-head">${say("engineUpdateGuideBackTitle")}</h3>`
      + `<ul class="engine-add-guide-list">${EngineUpdateGuide.BACK.map((key) => `<li>${say(key)}</li>`).join("")}</ul></section>`;
  }

  /** The panel's steps, numbered as the window's are, and the panel's picture under them. Its alt says what the panel shows, and not that
   *  it is a step of a window: the panel is the machine's own, standing in the card's tab. */
  llamaHtml(say) {
    const steps = EngineUpdateGuide.LLAMA.steps.map((key, at) => `<li class="engine-add-guide-step" data-t="engine-update-guide-llama-step"`
      + ` data-t-id="${key}"><p class="engine-add-guide-text">`
      + `<span class="engine-add-num" aria-hidden="true">${at + 1}</span>${say(key)}</p></li>`).join("");
    return `<section class="engine-add-guide-part" data-t="engine-update-guide-llama">`
      + `<h3 class="engine-add-guide-head">${say("engineUpdateGuideLlamaTitle")}</h3>`
      + `<p class="engine-add-guide-text">${say("engineUpdateGuideLlamaIntro")}</p>`
      + `<ol class="engine-add-guide-steps">${steps}</ol>`
      + this.shotHtml(EngineUpdateGuide.LLAMA.shot, "llama", t("engineUpdateGuideLlamaShot")) + `</section>`;
  }

  /** A part's heading: its number, then its name. */
  headHtml(at, name) {
    return `<h3 class="engine-add-guide-head"><span class="engine-add-num" aria-hidden="true">${at}</span>${escapeHtml(name)}</h3>`;
  }

  /** A picture of the window or the panel, `alt` saying what is on it for who does not see it; "" where the part has none, so the part is
   *  said in words alone and nothing stands empty. */
  shotHtml(shot, id, alt) {
    if (!shot) return "";
    return `<img class="engine-add-guide-shot" src="${EngineUpdateGuide.IMG}${shot.file}" width="${shot.width}" height="${shot.height}"`
      + ` alt="${escapeHtml(alt)}" loading="lazy" data-t="engine-update-guide-shot" data-t-id="${id}">`;
  }
}
