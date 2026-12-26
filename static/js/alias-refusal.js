// The controller's refusals of alias and engine ID writes (#648) say their reason in English and carry no `key`. A page in another
// language must not print them as they are (bug #494), so this class reads the reasons the page knows from the words the controller uses,
// and says each in the screen's language. A reason it does not know is said in one general translated sentence, and the controller's own
// words go to the hover `title` only, so a person who reads English can still find them. The words of the controller are matched in one
// table, here: when the controller changes a sentence, this table and `scripts/test_js_params_page.py` change with it.
//
// Nothing said by the controller is no refusal of it: the way there broke, or a gateway answered instead. The class says so by itself, and what a person does then
// depends on what was asked: a write may have been done (AliasRefusal on /params, EngineIdRefusal on /engines), a reading changed nothing (ReadingRefusal).
import { errorWords, t } from "./i18n.js";
import { escapeHtml, isUnanswered } from "./utils.js";

export class AliasRefusal {
  /** The key of what is said where no answer came. */
  static SILENT = "paramsNoAnswer";

  /** [pattern of the controller's sentence, the key of the words, the names of the groups of the pattern that fill the words]. */
  static KNOWN = [
    [/^name .+ already belongs to alias \S+$/, "paramsRefuseNameTaken", []],
    [/^an alias with this name already exists/, "paramsRefuseNameTaken", []],
    [/^name (is required|must be|cannot contain)/, "paramsRefuseName", []],
    [/^comment (is required|must be|cannot contain)/, "paramsRefuseComment", []],
    [/^(unknown parameter group|unknown group)$/, "paramsRefuseGroup", []],
    [/first word of \w+ must start with '-'/, "paramsRefuseFlag", []],
    [/must contain at least one \{v\} placeholder/, "paramsRefuseNeedValue", []],
    [/boolean \w+ cannot contain \{v\}/, "paramsRefuseBooleanValue", []],
    [/flag (\S+) is reserved by Caravan/, "paramsRefuseReserved", ["flag"]],
    [/^role \S+ is already held by alias/, "paramsRefuseRoleHeld", []],
    [/^role \S+ requires /, "paramsRefuseRoleType", []],
    [/^alias holds role \S+; transfer or clear it/, "paramsRefuseRoleMove", []],
    [/holds role \S+; transfer or clear the role before removing/, "paramsRefuseRoleHolder", []],
    [/^alias \S+ is used in (.+)$/, "paramsRefuseUsed", ["where"]],
    [/^((?:assemblies|launch sets) with values on both aliases: [^;]*(?:; launch sets with values on both aliases: [^;]*)?)/, "paramsRefuseRoleConflict", ["where"]],
    [/^group is used by (\d+) parameters/, "paramsRefuseGroupUsed", ["count"]],
    [/^changed template would invalidate launch set "(.*?)": /, "paramsRefuseTemplateSet", ["set"]],
    [/^template\./, "paramsRefuseTemplate", []],
    [/^(file template requires|invalid file extension)/, "paramsRefuseTemplate", []],
    [/list command requires 1.\d+ choices|choice|duplicate choice/, "paramsRefuseChoices", []],
    [/must contain at least one word|cannot exceed \d+ words|command word .* cannot contain spaces/, "paramsRefuseWords", []],
    [/^ready aliases can only be loaded into an empty caravan/, "paramsRefuseReadyFull", []],
    [/^no alias /, "paramsRefuseGone", []],
    [/^no engine id /, "paramsRefuseEngineIdGone", []],
    [/^engine id name .+ already belongs to (\S+)$/, "paramsRefuseEngineIdName", ["number"]],
    [/^engine id name (must be|cannot contain)/, "paramsRefuseEngineIdNameBad", []],
    [/^engine id \S+ is used by assemblies: (.+)$/, "paramsRefuseEngineIdUsed", ["where"]],
    [/^exact version .* names no folder/, "paramsRefuseEngineIdFolder", []],
    [/ (runs from package versions|has no package versions)/, "paramsRefuseEngineIdVersion", []],
    [/^unknown engine /, "paramsRefuseEngineIdEngine", []],
    [/^engine ids changed: reload/, "paramsRefuseEngineIdOrder", []],
    [/^engine id list is full/, "paramsRefuseEngineIdFull", []],
    [/add \{commands\} to the launch line first/, "engineOffersRefuseNoCommands", []],
  ];

  /** `error`: what api() threw (or the answer itself). */
  constructor(error) {
    this.raw = String(error?.message ?? error?.data?.error ?? error?.error ?? error ?? "");
    this.error = error;
  }

  /** Whether no answer of the caravan's own came. Its words alone, or an answer with no error thrown over it, are the caravan's. */
  get unanswered() { return this.error instanceof Error && isUnanswered(this.error); }

  /** The reason in the screen's language. */
  get words() {
    if (this.unanswered) return t(this.constructor.SILENT);
    // An answer that carries a key is said by its key, like every page does (errorWords).
    if (this.error?.data?.key || this.error?.key) return errorWords(this.error);
    for (const [pattern, key, names] of AliasRefusal.KNOWN) {
      const found = pattern.exec(this.raw);
      if (!found) continue;
      const params = {};
      names.forEach((name, i) => { params[name] = found[i + 1]; });
      // The controller names where an alias is used in English («assemblies: a, b; launch sets: c»): the two nouns are said in the screen's language.
      if (params.where) params.where = params.where.replace("assemblies:", `${t("paramsUsedAssemblies")}:`).replace("launch sets:", `${t("paramsUsedSets")}:`)
        .replace("assemblies with values on both aliases:", `${t("paramsUsedAssemblies")}:`).replace("launch sets with values on both aliases:", `${t("paramsUsedSets")}:`);
      return t(key, params);
    }
    return t("paramsRefuseOther");
  }

  /** Whether the reason is one this page knows (the general sentence is not). */
  get known() { return this.words !== t("paramsRefuseOther"); }

  /** The words as a paragraph: the reason, and the controller's own sentence in its hover. */
  html(attrs = "") {
    return `<p class="alias-refusal" role="alert" dir="auto" title="${escapeHtml(this.raw)}"${attrs ? ` ${attrs}` : ""}>${escapeHtml(this.words)}</p>`;
  }
}

/** Why a write of an engine ID was not done. Nobody answered: it may have been, and the table, read again, tells. */
export class EngineIdRefusal extends AliasRefusal {
  static SILENT = "engineIdsNoAnswer";
}

/** Why something asked of the caravan was not read. Nobody answered: nothing was written, so it is asked again without harm. */
export class ReadingRefusal extends AliasRefusal {
  static SILENT = "refuseReadNoAnswer";
}
