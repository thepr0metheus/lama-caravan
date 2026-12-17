import { CaravanIcon } from "./caravan-icons.js";
// The update window (issue #306) as it is drawn from what EngineUpdate holds: a row of its three steps, then the step — the versions the
// package offers beside its own, each marked when it is the package's version, when the machine holds it (one held whole is not offered
// again) or when its archive is not pinned yet; the licence of the version chosen — its words first when they differ from the last
// licence agreed to, the question only when nobody agreed to it for that exact version, and a licence the caravan cannot name said as a
// refusal, with no install; the install's log and how it ended; then the version's trial (#223) — that it comes after the install, while
// it runs its last line, then passed, failed or refused with why and what it weighed, or that this machine's scout runs none —, and
// once the trial has ended, the two ways on (#649): the engine ID chooses the version, so the window offers «Reassign an engine ID…» for
// an ID of this engine and «＋ Engine ID with <version>» for a new one, each opening the windows of the block «Engine IDs». The window wears the dialog «＋ Add by link»'s frame and footer (engine-add-view.js),
// so its buttons stay at its bottom edge, and since #307 its head has the same «How it works»: the guide (engine-update-guide.js) stands
// in place of the step, which waits where the person left it.
import { EngineAddView } from "./engine-add-view.js";
import { EngineCard } from "./engine-card.js";
import { EngineUpdateGuide } from "./engine-update-guide.js";
import { EngineTrialView } from "./engine-trial-view.js";
import { EngineIdLabel } from "./engine-id-label.js";
import { EngineUpdate } from "./engine-update.js";
import { lang, t } from "./i18n.js";
import { Dating } from "./i18n-data.js";
import { Badge, Button } from "./ui-parts.js";
import { escapeHtml } from "./utils.js";

export class EngineUpdateView {
  static LOG = 'data-t="engine-update-log"';
  /** The words of each step's name. */
  static STEP_WORDS = { pick: "engineUpdateStepPick", license: "engineUpdateStepLicense", install: "engineUpdateStepInstall" };
  /** Why a version cannot be chosen, in words, by `EngineUpdate.choices` `why`. */
  static WHY_WORDS = { held: "engineUpdateHeld", unpinned: "engineUpdateUnpinned" };


  /** `update`: EngineUpdate; `ids`: the engine IDs (EngineIds: `known`, `admin()`, `takers(engine, version)`, `of(engine)`). */
  constructor(update, { ids = { known: false, admin: () => false, takers: () => [], of: () => [] } } = {}) {
    this.update = update; this.ids = ids;
    this.guide = new EngineUpdateGuide({ stepWords: EngineUpdateView.STEP_WORDS });
    this.log = update.job.logWindow;
  }

  html() {
    const up = this.update;
    if (!up.open || !up.row) return "";
    const words = { engine: up.name(up.row.id), machine: up.machineNow()?.machine || up.hostId };
    const head = `<header class="dlg-head"><h2 id="engineUpdateTitle">${escapeHtml(t("engineUpdateTitle", words))}</h2>`
      + `<div class="engine-add-head-tools">`
      + new Button({ kind: "quiet", icon: "book", text: t("engineAddGuideOpen"),
        attrs: `data-engine-update-act="guide" data-t="engine-update-guide-toggle" aria-expanded="${up.guideOpen}"` }).html()
      + new Button({ kind: "icon", icon: "close", label: t("close"), attrs: 'data-engine-update-close data-t="engine-update-close"' })
        .html() + `</div></header>`;
    // The guide stands in place of the step, whose buttons leave the window with it: «How it works» in the head says it is open,
    // and the footer's one button gives the step back (issue #307, as the add window's guide does, #254).
    if (up.guideOpen) {
      return head + this.guide.html() + EngineAddView.actions(new Button({ kind: "main", text: t("engineAddGuideClose"),
        attrs: 'data-engine-update-act="guide" data-t="engine-update-guide-close"' }).html());
    }
    const at = EngineUpdate.STEPS.indexOf(up.step);
    const steps = EngineUpdate.STEPS.map((step, index) => {
      const state = index === at ? "current" : index < at ? "done" : "ahead";
      return `<li class="engine-add-step is-${state}" data-t="engine-update-step" data-t-id="${step}" data-t-state="${state}"${index === at ? ' aria-current="step"' : ""}>`
        + `<span class="engine-add-num" aria-hidden="true">${index + 1}</span>${escapeHtml(t(EngineUpdateView.STEP_WORDS[step]))}</li>`;
    }).join("");
    const error = up.error ? `<p class="engine-add-error" role="alert" data-t="engine-update-error">${escapeHtml(up.error)}</p>` : "";
    const trial = EngineTrialView.windowHtml(up.trials, up.tag(), up.ended(), { ...words, version: up.chosen || "—", need: up.needs("trials") || "?" },
                                             { line: "engine-update-trial", figures: "engine-update-trial-figures", caches: "engine-update-trial-caches" });
    const part = up.step === "pick" ? this.pick() : up.step === "license" ? this.license() : this.install();
    return head + `<ol class="engine-add-steps" data-t="engine-update-steps">${steps}</ol>`
      + `<div class="engine-add-body" data-t="engine-update-body" data-t-id="${up.step}" data-t-state="${up.busy ? "busy" : "ready"}"`
      + `${up.busy ? ' aria-busy="true"' : ""}>${part.body}${trial}</div>${error}${part.foot}`;
  }

  /** The footer's way out. */
  closeButton(main = false) {
    return new Button({ kind: main ? "main" : "quiet", text: t("close"), attrs: 'data-engine-update-close data-t="engine-update-done"' }).html();
  }

  /** Step 1: the versions, or what stands in their place — the reading on its way, why this machine cannot take one, a frozen package's
   *  reason, that the catalog names none, that the repository has no tag. */
  pick() {
    const up = this.update, offer = up.offer();
    const hint = (hook, words, state = "") => `<p class="engine-add-hint" data-t="${hook}"${state ? ` data-t-state="${state}"` : ""}>${escapeHtml(words)}</p>`;
    const next = new Button({ kind: "main", text: t("engineAddNext"), attrs: 'data-engine-update-act="next" data-t="engine-update-next"',
                              disabled: !up.can("next") }).html();
    const foot = EngineAddView.actions(this.closeButton(), next);
    if (up.busy === "package") return { body: hint("engine-update-reading", t("engineUpdateReading")), foot };
    if (up.busy === "look") return { body: hint("engine-update-reading", t("engineUpdateLooking", { machine: up.machineNow()?.machine || up.hostId })), foot };
    const cannot = up.cannot();
    if (cannot) return { body: hint("engine-update-cannot", cannot), foot };
    if (!offer || offer.from === "frozen") {
      const words = offer ? t("enginesOfferFrozen", { version: up.row.version || "—", why: offer.why || "—" }) : t("engineUpdateNothing");
      return { body: hint("engine-update-frozen", words), foot };
    }
    const choices = up.choices();
    if (!choices.length) {
      const words = offer.from === "tags" ? t("engineUpdateNoTags") : t("enginesOfferCatalog", { version: up.row.version || "—" });
      return { body: hint("engine-update-none", words, offer.from), foot };
    }
    const legend = offer.from === "tags" ? t("engineUpdateTags") : t("engineUpdateNewer", { version: up.row.version || "—" });
    const more = offer.from === "tags" && up.moreTags > 0 ? hint("engine-update-more", t("engineUpdateMoreTags")) : "";
    const body = `<fieldset class="engine-add-machines" data-t="engine-update-versions" data-t-state="${offer.from}"><legend>${escapeHtml(legend)}</legend>`
      + `${choices.map((one) => this.choiceHtml(one)).join("")}</fieldset>${more}`;
    return { body, foot };
  }

  /** One version as a choice: its word in mono, its marks — the package's own, how the machine holds it —, its day and notes where the
   *  package says them; one that cannot be chosen is drawn with why. */
  choiceHtml(one) {
    const up = this.update, version = escapeHtml(one.version);
    const marks = [];
    if (one.pin) marks.push(new Badge({ tone: "good", text: t("engineUpdatePin") }).html());
    if (one.why) marks.push(`<span class="engine-add-why">— ${escapeHtml(t(EngineUpdateView.WHY_WORDS[one.why]))}</span>`);
    else if (one.held) marks.push(`<span class="engine-add-why">— ${escapeHtml(t(EngineCard.INSTALL_WORDS[one.held] || "enginesInstallUnreadable"))}</span>`);
    const said = [one.released, one.notes].filter(Boolean).join(" · ");
    const state = one.free ? "free" : one.why;
    return `<label class="engine-add-machine${one.free ? "" : " is-off"}"><input type="radio" name="engine-update-version" value="${version}"`
      + ` data-engine-update-version data-t="engine-update-version" data-t-id="${version}" data-t-state="${state}"`
      + `${one.version === up.chosen && one.free ? " checked" : ""}${one.free ? "" : " disabled"}>`
      + `<span class="engine-add-choice-text"><code>${version}</code> ${marks.join(" ")}`
      + `${said ? `<span class="engine-add-choice-about">${escapeHtml(said)}</span>` : ""}</span></label>`;
  }

  /** Step 2: the licence of the version chosen and the consent to it, or why it cannot be installed. */
  license() {
    const up = this.update, version = up.chosen, spdx = up.licence();
    const back = new Button({ kind: "quiet", icon: "back", text: t("engineAddBack"), attrs: 'data-engine-update-act="back" data-t="engine-update-back"',
                              disabled: !!up.busy }).html();
    const sub = `<h3 class="engine-add-sub">${escapeHtml(t("engineUpdateLicense", { version }))}</h3>`;
    if (!up.nameable()) {
      const file = up.seen?.license?.file;
      const words = file ? t("engineUpdateLicenseUnknown", { version, file }) : t("engineUpdateLicenseNone", { version });
      return { body: `${sub}<p class="engine-add-check is-refused" role="alert" data-t="engine-update-license" data-t-state="${file ? "unknown" : "missing"}">`
        + `${escapeHtml(words)}</p>`, foot: EngineAddView.actions(back, this.closeButton()) };
    }
    const file = up.seen?.license?.file;
    const said = !spdx ? t("engineAddNoLicenseSaid") : file ? t("engineAddLicenseFile", { file, spdx }) : t("engineUpdateLicensePackage", { license: spdx });
    const chip = spdx ? `${new Badge({ tone: spdx.includes("GPL") ? "busy" : "good", text: spdx }).html()} ` : "";
    let consent = "";
    if (spdx && up.consented()) {
      consent = `<p class="engine-add-hint" data-t="engine-update-agreed">${escapeHtml(t("engineAddAgreedAlready", this.agreedBy(spdx, version)))}</p>`;
    } else if (spdx) {
      const last = up.lastConsent();
      const differs = up.differs();
      const about = !last ? t("engineUpdateLicenseFirst", { license: spdx })
        : differs ? t("engineUpdateLicenseDiffers", { license: spdx, last: last.spdx, lastVersion: last.version || "—" })
          : t("engineUpdateLicenseSame", { license: spdx, lastVersion: last.version || "—" });
      const models = differs && up.check?.licenseModels
        ? `<p class="engine-add-hint">${escapeHtml(t("engineAddModelsLicense", { text: up.check.licenseModels }))}</p>` : "";
      const copyleft = differs && spdx.includes("GPL") ? `<p class="engine-add-hint">${escapeHtml(t("engineAddCopyleft"))}</p>` : "";
      consent = `<p class="engine-add-hint${differs ? " is-warn" : ""}" data-t="engine-update-differs" data-t-state="${differs ? "differs" : "same"}">`
        + `${escapeHtml(about)}</p>${models}${copyleft}`
        + `<label class="engine-add-agree"><input type="checkbox" data-engine-update-field="agreed" data-t="engine-update-agree"${up.agreed ? " checked" : ""}>`
        + `${escapeHtml(t("engineAddAgree", { license: spdx, version }))}</label>`
        + `<p class="engine-add-hint">${escapeHtml(t("engineAddAgreeRecorded"))}</p>`;
    }
    const body = `${sub}<p class="engine-add-chips" data-t="engine-update-license" data-t-state="${spdx ? "said" : "none"}">${chip}${escapeHtml(said)}</p>`
      + `${consent}<p class="engine-add-hint">${escapeHtml(t("engineUpdateSteps"))}</p>`;
    const install = new Button({ kind: "main", text: up.busy === "install" ? t("engineAddInstalling") : t("engineUpdateInstall", { version }),
      attrs: 'data-engine-update-act="install" data-t="engine-update-install"', disabled: !up.can("install") }).html();
    return { body, foot: EngineAddView.actions(back, install) };
  }

  /** Who agreed to the licence at this version, and when, as the engine's row keeps it. */
  agreedBy(spdx, version) {
    const said = this.update.consents().find((one) => one.spdx === spdx && (one.version ?? null) === version);
    const day = Number.isFinite(said?.at) ? Dating.of(lang).date(said.at) : "";
    return { license: spdx, version, by: said?.by || "", day };
  }

  /** Step 3: the install's log and how it ended (the words of «＋ Add by link», one reading of the job); installed and its trial over,
   *  what an engine ID does with the version (`afterHtml`). */
  install() {
    const up = this.update, ended = up.ended() || "running";
    const machine = up.machineNow()?.machine || up.hostId;
    const words = { engine: up.name(up.row.id), version: up.chosen, machine, error: up.job.job?.error || "" };
    const [look, role, key] = EngineAddView.ENDED[ended];
    const after = up.settled() ? this.afterHtml() : "";
    const body = `<p class="${look}" role="${role}" data-t="engine-update-ended" data-t-state="${ended}">${ended === "installed" ? `${CaravanIcon.html("done")} ` : ""}`
      + `${escapeHtml(t(key, words))}</p>${after}` + this.log.dialogHtml(up.job, EngineUpdateView.LOG);
    return { body, foot: EngineAddView.actions(this.closeButton(!after)) };
  }

  /** After a version stands (#649): that the assemblies do not take it on their own, who takes it, and the two ways on — an ID of this
   *  engine reassigned to it, or a new ID on it. Where the IDs were not read it says so and offers neither. */
  afterHtml() {
    const up = this.update, ids = this.ids, version = up.chosen, engine = up.row.id;
    const lead = (taken) => `<div class="engine-update-after" data-t="engine-update-after">${taken ? "" : `<b>${escapeHtml(t("engineUpdateAfter"))}</b> `}`;
    if (!ids.known) return `${lead(false)}<span class="engine-add-hint" data-t="engine-update-after-why" data-t-state="unread">${escapeHtml(t("enginesVerTakesUnread"))}</span></div>`;
    const takers = ids.takers(engine, version);
    const why = takers.length ? t("engineUpdateAfterTaken", { ids: takers.map((row) => new EngineIdLabel(row).text).join(", ") }) : t("engineUpdateAfterWhy", { version });
    const head = lead(takers.length > 0);
    if (!ids.admin()) return `${head}<span class="engine-add-hint" data-t="engine-update-after-why" data-t-state="${takers.length ? "taken" : "none"}">${escapeHtml(why)}</span></div>`;
    const name = up.name(engine);
    const reassign = ids.of(engine).map((row) => new Button({ text: t("engineUpdateReassignBtn", { id: new EngineIdLabel(row).text }),
      attrs: `data-engine-update-act="reassign" data-engine-update-id="${escapeHtml(row.number)}" data-t="engine-update-reassign" data-t-id="${escapeHtml(row.number)}"` }).html()).join("");
    const reassignCard = reassign ? `<div class="engine-update-card" data-t="engine-update-reassign-card"><h3>${escapeHtml(t("engineUpdateReassignTitle"))}</h3>`
      + `<p>${escapeHtml(t("engineUpdateReassignText", { engine: name, version }))}</p><div class="engine-update-card-acts">${reassign}</div></div>` : "";
    const newCard = `<div class="engine-update-card" data-t="engine-update-new-card"><h3>${CaravanIcon.html("add")} ${escapeHtml(t("engineUpdateNewTitle"))}</h3>`
      + `<p>${escapeHtml(t("engineUpdateNewText", { engine: name, version }))}</p><div class="engine-update-card-acts">`
      + new Button({ kind: reassign ? "plain" : "main", icon: "plus", text: t("engineUpdateNewBtn", { version }), attrs: 'data-engine-update-act="new-id" data-t="engine-update-new-id"' }).html() + `</div></div>`;
    return `${head}<span class="engine-add-hint" data-t="engine-update-after-why" data-t-state="${takers.length ? "taken" : "none"}">${escapeHtml(why)}</span></div>`
      + `<div class="engine-update-cards" data-t="engine-update-cards">${reassignCard}${newCard}</div>`;
  }
}
