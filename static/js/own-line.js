import { t } from "./i18n.js";

/** An engine ID that starts by its own line (#719), as the controller tells the build window (#721): `ownLine` of the ID's row of
 *  GET /api/aliases — why a start on the line is refused now (`refusal`: the start's own answer, `LineRefusal`; null while it may start)
 *  and the build field the model file goes in (`modelField`), which the start reads the file from. The controller starts a build on such
 *  an ID by the line whether or not its code describes the engine as a runner (`ScoutStart::engine_id_launch_part`): the window offers the
 *  ID by what this says, and works out no refusal of its own. An ID without `ownLine` starts by its engine's runner alone. */
export class OwnLine {
  /** The words of each refusal the controller names (`LineRefusal::word`). */
  static WORDS = Object.freeze({ noAdapter: "engineIdLineNoAdapter", unreviewed: "engineIdLineUnreviewed" });

  /** The line of engine ID row `idRow` as the controller said it; null for an ID that starts by its runner alone. */
  static of(idRow) {
    const said = idRow?.ownLine;
    return said && typeof said === "object" && !Array.isArray(said) ? new OwnLine(idRow, said) : null;
  }

  /** Ordinary and planned starts obey the current row, never the outcome of a past attempt. */
  static refusalOf(server) {
    return OwnLine.of(server)?.why() || "";
  }

  /** The line's row (`row`) of engine ID `number` of engine `engine` in the page's aliases `data`; null where that ID has no line of its
   *  own, or the aliases are not read. */
  static rowOf(data, number, engine) {
    const rows = Array.isArray(data?.engineIds) ? data.engineIds : [];
    return OwnLine.of(rows.find((one) => one?.number === number && one?.engine === engine))?.row() || null;
  }

  constructor(idRow, said) {
    this.idRow = idRow;
    this.said = said;
  }

  /** Permission to try a text request, not a declaration of protocol support. */
  get trial() {
    return this.said.tryTextChat === true;
  }

  /** Whether a start on the line goes now: the controller said it names no refusal. A line it said nothing of does not start. */
  get starts() {
    return Object.hasOwn(this.said, "refusal") && this.said.refusal === null;
  }

  /** Why a start on the line is refused, in the reader's words; "" while it starts. A refusal the page has no words of is said as a refusal
   *  all the same (`engineIdLineRefused`), never as a start. */
  why() {
    return this.starts ? "" : t(OwnLine.WORDS[this.said.refusal] || "engineIdLineRefused");
  }

  /** The stand-in of the registry's row for a build on the line (`RunnerOffer`, `LaunchModel.config`, `LaunchConfig.parts`, and a plan's
   *  Start: build-values.js PlannedBuild): the engine's id, the field the model file goes in — all of the model the line takes (`{model}`)
   *  —, the weight formats the ID declares its engine reads (`formatWhy`), and the fields the line's runner keeps each role in
   *  (`roleFields`), by which a plan of the machine's map places a build on the line (the review of !1202, finding 1). The controller says
   *  those as it says a registry row's (`OwnLine::form`); a controller that says none gives the row none, and the plan refuses such a build
   *  in words, as it refuses one whose registry row the page has not read. No other rule of a runner rides it: the line is the start. */
  row() {
    const field = typeof this.said.modelField === "string" ? this.said.modelField : "";
    const formats = Array.isArray(this.idRow.weightFormats) ? this.idRow.weightFormats.map(String) : [];
    const roles = this.said.roleFields;
    return { id: String(this.idRow.engine || ""), modelField: field, modelFiles: field ? [field] : [], weightFormats: formats, ownLine: true,
             ...(roles && typeof roles === "object" && !Array.isArray(roles) ? { roleFields: roles } : {}) };
  }

  /** Why the Quant step does not offer build `build` (machine-models.js MachineModels.build) for the engine of row `row` (#721): `row` is
   *  the stand-in of an engine ID's own line (`row()`), its ID declares the weight formats its engine reads (`weightFormats`, the “Weight
   *  formats” of the ID on the Engines page, #719 step 4), and the controller's word for the build's file (`format`) is none of them. ""
   *  where the build is offered: an ID that declares none reads the caravan's formats — every file the library counts as a model, refused
   *  by no name, as for any engine since #720 —, and a row of the registry is no stand-in: its engine finds out at its start (#720). */
  static formatWhy(row, build) {
    const formats = row?.ownLine && Array.isArray(row.weightFormats) ? row.weightFormats : [];
    if (!formats.length || formats.includes(build?.format)) return "";
    return t("launchQuantIdFormats", { formats: OwnLine.formats(row) });
  }

  /** The weight formats of `row` in words: «.safetensors, .gguf». */
  static formats(row) { return row.weightFormats.map((word) => `.${word}`).join(", "); }
}
