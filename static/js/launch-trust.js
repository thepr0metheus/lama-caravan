// The operator's trust in the own Python code of the model being launched (issue #154, issue #703). Such a model loads with code its authors
// wrote (model-code.js), and its engine runs that code only when it is told to: the word is the operator's on each launch, and the page never
// says it by itself. Two presses say it, and both write the one alias that holds the trust on the launch's engine ID: the Settings step's,
// while the launch is open (launch-settings.js `codeHtml`), and the one in the warning beside the placed card (launch-stage.js `trustHtml`),
// which a locked launch takes without losing its lock or its place. It is a part of the builder (MachineBuild `trust`) in a module of its
// own, so that the builder's long file does not grow (#677).
import { AliasRoles } from "./alias-roles.js";
import { EngineWords } from "./engine-words.js";
import { lang, t } from "./i18n.js";
import { ModelCode } from "./model-code.js";

export class LaunchTrust {
  /** `builder` is the build window (MachineBuild): its launch, the card it holds, its draft, its lock and its plan. */
  constructor(builder) {
    this.builder = builder;
  }

  /** What the launch's model says of its own Python code, against what the launch says of the trust (ModelCode, issue #154): the quant card
   *  it was picked with, the engine's registry row and the fields — the launch's own, or `config`, what a start keeps of them. */
  code(config = null) {
    const b = this.builder, launch = b.launch();
    const card = b.held.quant && (!launch || b.held.quant.key === launch.file) ? b.held.quant : null;
    return new ModelCode(card?.customCode, b.row(launch?.runner || b.runner), config || (launch ? b.constructor.config(launch) : b.settings().fields));
  }

  /** The alias that holds the trust on the launch's engine ID (AliasRoles.holderOf): what both presses write. null where none does. */
  holder() {
    const aliases = this.builder.launchAliases();
    return aliases ? AliasRoles.holderOf(aliases.catalog, aliases.number, AliasRoles.TRUST_MODEL_CODE) : null;
  }

  /** Why `launch` does not start while the trust is off, by its engine's own name. */
  words(launch) {
    return t("launchCodeRefused", { engine: EngineWords.label(this.builder.row(launch.runner), lang, t) || launch.runner });
  }

  /** What stands between the placed launch and its start while its model's code is not trusted: the warning (`words`), the alias its one
   *  press turns the trust on in (`press`), or `why` there is no press: no alias holds the trust on this engine ID. null where no trust is
   *  wanted. The page knows it by itself (`code`), so the controller is asked nothing about a launch it would refuse. */
  wanted() {
    const launch = this.builder.launch();
    if (!launch || !this.code().refused) return null;
    const holder = this.holder();
    return { words: this.words(launch), alias: holder?.id || "",
             why: holder ? "" : t("aliasRoleNoHolder", { role: AliasRoles.name(AliasRoles.TRUST_MODEL_CODE, t) }) };
  }

  /** The warning's press: the operator trusts the model's code. The one change a locked launch takes (MachineBuild `edit` refuses it, and
   *  `changed` would take the lock and the place away): the value goes into the draft as the Settings step's press writes it, the lock
   *  closes on the launch with it, and the plan keeps the place and drops what it knew of the launch without it (MachinePlan.takes). */
  press() {
    const b = this.builder, alias = this.wanted()?.alias;
    if (!alias || !b.assembly.fixed || b.starting()) return false;
    b.makeDraft();
    b.edits[alias] = true;
    b.rememberDraft();
    b.assembly.release();
    b.assembly.fix(b.launch());
    if (b.plan?.cellId === b.constructor.KEY) b.plan.takes({ [alias]: true });
    b.panel.invalidate();
    b.redraw();
    return true;
  }
}
