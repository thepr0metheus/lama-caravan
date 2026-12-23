// A model that loads with its own Python code (issue #154). The classes of that code are named under `auto_map`, and the controller asks
// every file transformers reads it from — config.json, the tokenizer's file, the processor's two (rust/crates/admin/src/models/model_code.rs).
// The library's rows carry the answer as `customCode` — true, false, or not there when one of those files gave no answer, which is not known
// and never "it needs none" (#172: MiniCPM-o names them in its processor's file alone). vLLM loads such a model only with --trust-remote-code,
// and that runs the model authors' code on the machine: the trust is the operator's word on each assembly, the field of the meaning
// `trust-model-code` its runner carries, offered at the Settings step with a warning and never turned on by the page. A start of such a
// model with the trust off is refused before anything is saved (machine-build.js `refusal`), as the controller refuses it
// (rust/crates/admin/src/domain/own_code.rs). The two copies of the start's rule run one table of cases, contract/model_code.json.
// A saved assembly reads the same rule before the press (`ofConfig`): its ▶ on the board and its power switch withhold a start the controller
// would refuse (issue #167), and the cell's form says it above the field of the trust. The refusal the controller answers with carries the key
// of these words (rules::AppError::said), so the operator hears one and the same sentence in their language, whoever stopped the start.
import { t } from "./i18n.js";
import { AliasRoles } from "./alias-roles.js";

export class ModelCode {
  /** What a row of the library says of the model's own code: true it needs it, false it names none, null not known — the row of a folder
   *  whose files did not all answer says nothing, and a word that is no boolean is not taken for one. */
  static need(row) {
    return typeof row?.customCode === "boolean" ? row.customCode : null;
  }

  /** The config field that tells the runner of registry row `runner` to trust a model's own code, its role's (AliasRoles): "" for a runner
   *  that keeps the role in none — it runs no such code, or a launcher of its own says the word itself. */
  static field(runner) {
    return AliasRoles.field(runner, AliasRoles.TRUST_MODEL_CODE);
  }

  /** What the model that launch's config names says of its own Python code, against what those fields say of the trust: a `ModelCode` of the
   *  library's row for that model, or null where there is nothing to say — a runner that carries no trust to give, one whose model the page is
   *  not given by name (`modelField`), a model no row of the library is (`rows`, `artifacts`: state.models and state.artifacts, arrays once
   *  read), or one whose files gave no answer. None of those is known, and nothing is refused on a guess: the controller reads the folder it
   *  finds the model in, and a folder it does not find — an HF repo id among them — refuses nothing
   *  (rust/crates/admin/src/fleet/start.rs `trusts_its_code`).
   *
   *  This asks nothing of the runner's `sharedPicker`, unlike the library's verdict on the file (`MachineModels.lack`): vLLM picks its model
   *  from the library while naming it its own way, and it is vLLM that runs a model's Python code. `modelsDir` (state.paths, or what the cell's
   *  form wrote the field with) is the controller's models folder, so a config that names the model by a path under it finds the same row as
   *  one that names its place among them.
   *
   *  A static of `ModelCode`, not of the list page: the board asks it of a cell it drew, and the cell's form asks it of the fields being
   *  edited, and both read the start's rule from the module that owns it — where the next page to ask will look. */
  static ofConfig(config, runner, rows = [], artifacts = [], modelsDir = "") {
    if (!ModelCode.field(runner) || !runner?.modelField) return null;
    const named = String(config?.[runner.modelField] ?? "").trim().replace(/\/+$/, "");
    if (!named) return null;
    const base = String(modelsDir || "").replace(/\/+$/, "");
    const place = base && named.startsWith(`${base}/`) ? named.slice(base.length + 1) : named;
    // A model of the library is the row whose path it is, by its place among the models or by the path under it; nothing else is a row, and
    // a name that is no place of the library — an HF repo id has the same shape — is not looked for among them.
    const at = (one) => !!one?.path && place === one.path;
    const row = (Array.isArray(rows) ? rows : []).find(at) || (Array.isArray(artifacts) ? artifacts.find(at) : null) || null;
    return new ModelCode(ModelCode.need(row), runner, config);
  }

  /** @param need what the library says of the model (`need`): true, false or null
   *  @param runner the registry row of the engine it is launched on
   *  @param config the fields of the launch, as a start keeps them */
  constructor(need, runner, config = {}) {
    this.need = typeof need === "boolean" ? need : null;
    this.field = ModelCode.field(runner);
    // The trust as the build says it (#650 step 3): a build on fields in its field, a build on values in its role's word; a role no alias
    // holds gives no trust, as the controller reads it (own_code.rs).
    this.on = !!this.field && AliasRoles.of(runner, config).on(AliasRoles.TRUST_MODEL_CODE);
    // The start's rule, the controller's own: a need known, an engine that runs such code only when told, and the field not on.
    this.refused = this.need === true && !!this.field && !this.on;
    // What the Settings step says: "needs" — refused until trusted; "trusted" — the code will run; "unknown" — nobody read whether it needs
    // it, and nothing trusts it; "" — nothing to say: the engine carries no trust, the model names no code, or the trust is on for a model
    // nobody read, which the field among the settings says itself.
    this.state = !this.field ? "" : this.refused ? "needs" : this.need === true ? "trusted" : this.need === null && !this.on ? "unknown" : "";
  }

  /** Why a start of this model is refused until the trust is on, in the reader's language, naming the field of the trust: "" when nothing
   *  here refuses it. `name` is the model as the page names it.
   *
   *  The key is the one the controller's answer names itself (`startCodeRefused`, rust/crates/admin/src/domain/own_code.rs), so the ▶ this
   *  page withholds and the refusal of a start that was asked anyway say it in one and the same words. The launch being built has words of
   *  its own (`launchCodeRefused`, launch-trust.js `words`): they stand beside the press that turns the trust on (issue #703). Beside a ▶ on the
   *  board and beside the Power of a saved assembly stands no such press — it is on the assembly's Settings step (settings-head.js, #752) —, so
   *  these words name the field instead: the defect #176 was about, and the reason this is a second string and not the same one. */
  refusal(name = "") {
    return this.refused ? t("startCodeRefused", { model: String(name || ""), field: this.field }) : "";
  }
}
