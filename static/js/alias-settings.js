// One alias of a launch (#651 step 5.4c, the remainder's R0: a launch's settings are values by alias ID, and a role is the only tie between a field and an
// alias): what the engine decides where it says no value, the flags of its command, and a word said in its row read as the value the launch keeps. Its
// row is the table's of the «Settings» step (settings-model.js, settings-row.js, issue #752).
//
// Kept as a class of static faces, as SetOnEngine and LaunchCards are: a rule without state.
import { AliasCommandText } from "./alias-command-text.js";
import { AliasRoles } from "./alias-roles.js";
import { t } from "./i18n.js";

export class AliasSettings {
  /** What the engine leaves to be decided where alias `alias` is left unset, the engine named `engine`: the window the model was trained
   *  for (`trained`; 0 where the model says none — said unknown, never 0) for the alias that holds the window; the threads the place gives
   *  (placement.js LaunchThreads, issue #127) for the holders of the threads; else the engine's own word. */
  static defaultWord(alias, { engine = "", trained = 0 } = {}) {
    const role = String(alias?.role || "");
    // The number itself, never a string formatted here: the string counts it in the page's language (issue #135).
    if (role === AliasRoles.CONTEXT) return trained > 0 ? t("launchTrained", { n: trained }) : t("launchWindowUnknown");
    if (role === AliasRoles.THREADS || role === AliasRoles.BATCH_THREADS) return t("launchPlaceThreads");
    return t("launchEngineDecides", { engine });
  }

  /** The flags the command `command` of an alias writes (its words, a switch's on and off words), each once, as the controller reads a flag
   *  (AliasCommandText.flag). */
  static flags(command) {
    const words = [...(command?.words || []), ...(command?.on || []), ...(command?.off || [])];
    return [...new Set(words.map((word) => AliasCommandText.flag(word)).filter(Boolean))];
  }

  /** A word typed into alias `alias`'s field, or pressed among its words, as the value the launch keeps: a number as its number, a switch's «1» and «0» as
   *  on and off, any other word as it is. An empty window is the window the model was trained for, 0, on an engine of llama.cpp's config (`llama`), which
   *  reads a window of 0 as the model's own (Runner::zero_window); another engine reads 0 as said, so its empty window is no value. */
  static value(alias, word, { llama = false } = {}) {
    const text = String(word ?? "");
    if (alias?.template?.type === "boolean") return text === "" ? "" : text === "1";
    if (alias?.role === AliasRoles.CONTEXT && !text.trim()) return llama ? 0 : "";
    if (alias?.template?.type === "number") return text.trim() && Number.isFinite(Number(text)) ? Number(text) : text;
    return text;
  }
}
