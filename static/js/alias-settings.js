// One alias of a launch, shown to a person in the launch builder's Settings step (launch-settings.js): where its value came from, the row
// that draws and edits it, the values a card or an edit leaves unsent, and a word typed into its control read as the value the launch keeps
// (#651 step 5.4c, the remainder's R0: a launch's settings are values by alias ID, and a role is the only tie between a field and an alias).
// It takes the place of the drawing of the dictionary's meanings (MeaningSettings, gone with the dictionary): what a row says is the
// alias's own — its name, its comment, its template, the words of its command on the engine ID —, and no field of the build stands behind
// it. A saved build's Settings tab draws its aliases by its own rows (cell-settings.js `aliasRow`).
//
// Kept as a class of static faces, as SetOnEngine and LaunchCards are: a rule without state. The builder holds which card is picked and
// what was edited, and brings them.
import { AliasCommandText } from "./alias-command-text.js";
import { AliasRoles } from "./alias-roles.js";
import { LaunchCards } from "./launch-cards.js";
import { LaunchFields } from "./launch-fields.js";
import { SetOnEngine } from "./launch-sets.js";
import { Icon } from "./ui-parts.js";
import { fieldHelp, t } from "./i18n.js";
import { escapeHtml } from "./utils.js";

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

  /** Where the value of alias `id` came from, in words: an edit typed over it wins; then the card the values stand on (`held`: a set, the
   *  maker's, a draft, the caravan's defaults, a saved build's own) where the card's value applies (`applied`, SetOnEngine.apply of the card:
   *  a value it skips is not the card's on this launch); then the caravan's defaults, which stand under the rest. `named` (card) → the card's
   *  name: only the builder names a card. */
  static source(id, { edits = {}, held = null, engine = "", applied = null, named = null } = {}) {
    if (Object.hasOwn(edits, id)) return { cls: "is-edit", text: t("launchEdited") };
    const caravan = { cls: "is-caravan", text: t("launchCaravanSource") };
    if (!held || held.source === "caravan") return caravan;
    if (held.source === "draft") return { cls: "is-edit", text: t("launchDraft") };
    // A saved build's own card is the whole of what the launch runs with (MachineBuild.settings): what it leaves to the engine is its word too.
    // The card of a build of another engine is no source of this one's values.
    if (held.source === "cell") return SetOnEngine.exact(held, engine) ? { cls: "is-set", text: named ? named(held) : "" } : caravan;
    if (!Object.hasOwn(held.values || {}, id) || (applied?.skipped || []).some((row) => row.id === id)) return caravan;
    return held.source === "maker" ? { cls: "is-maker", text: t("launchMakerSource") }
      : { cls: "is-set", text: t("launchSetSource", { name: named ? named(held) : "" }) };
  }

  /** The flags the command `command` of an alias writes (its words, a switch's on and off words), each once, as the controller reads a flag
   *  (AliasCommandText.flag): what the row names under the alias's name, and what the machine's engine is asked to know. */
  static flags(command) {
    const words = [...(command?.words || []), ...(command?.on || []), ...(command?.off || [])];
    return [...new Set(words.map((word) => AliasCommandText.flag(word)).filter(Boolean))];
  }

  /** One alias's row: its value on the launch (`value`, as a build keeps it — a switch true or false, any other value its word; undefined
   *  where the launch says none), its name and the flags of its command on the engine ID (`command`), and the control that changes it. The
   *  host's hooks come as attribute strings, so what a press means stays where it is handled: `row` on the wrapper, `control` on the input or
   *  the select, `toggle(word)` on a switch's segment, `remove` on the button that takes the value out. Under the control: why the value
   *  is not sent (`why`, in words: `AliasSettings.why`), in the tone of a warning — a word its template refuses stays in its field, the
   *  reason beside it (the review's Important F on 0558c3771) —; else the engine's own word where the value is left unset (`placeholder`), else
   *  the alias's comment — and for the holder of the conversation cache the words of its defaults and limits on each engine (#660): an
   *  empty value there is a default of its own, never the engine's silence. */
  static field(alias, { command = null, value, source = null, placeholder = "", row = "", control = "", toggle = null, remove = "", why = "" }) {
    if (AliasRoles.placed(value)) {
      command = { words: command?.places?.[value.place] || [] };
      value = value.value;
    }
    const label = String(alias?.name || alias?.id || "");
    const type = alias?.template?.type;
    const word = value === undefined || value === null ? "" : typeof value === "boolean" ? (value ? "1" : "0") : String(value);
    const choices = Array.isArray(command?.choices) ? command.choices : [];
    let body;
    if (type === "boolean") {
      body = LaunchFields.segments({ label, current: word, options: [{ value: "1", label: t("enabled") }, { value: "0", label: t("disabled") }],
                                     attrs: (one) => (toggle ? toggle(one) : control) });
    } else if (choices.length) {
      body = `<select class="am-input" ${control}><option value="">${escapeHtml(placeholder)}</option>`
        + `${choices.map((one) => `<option value="${escapeHtml(one)}"${one === word ? " selected" : ""}>${escapeHtml(one)}</option>`).join("")}</select>`;
    } else body = LaunchFields.input({ value: word, attrs: control, numeric: type === "number", placeholder });
    if (remove) body += `<button type="button" class="launch-field-remove" ${remove}>${Icon.svg("close")}</button>`;
    const comment = String(alias?.comment || "").trim();
    // The help of the conversation cache is written once, under the field the engines keep it in (i18n fieldHelp).
    const cache = alias?.role === AliasRoles.CACHE_RAM ? fieldHelp("CACHE_RAM") : "";
    return `<div ${row}${source?.text ? ` title="${escapeHtml(source.text)}"` : ""}>`
      + `${LaunchFields.field(label, AliasSettings.flags(command).join(" / "), body, why || cache || (word === "" ? placeholder : comment),
        why ? "launch-warning" : "", comment ? `${t("paramsComment")}: ${comment}` : "")}</div>`;
  }

  /** Why the value of a row of the Settings step (machine-build.js `fields`) is not sent, in words: the template's own reason for a word
   *  it refuses (AliasValueCheck), else the words of the reason's key; "" for a value that goes. */
  static why(row) {
    if (row?.refusal) return t(row.refusal.key, row.refusal);
    return row?.why ? t(row.why) : "";
  }

  /** The values of a card or an edit the launch does not send (SetOnEngine.apply's `skipped`: the engine ID takes no such value, or the
   *  launch's model takes none of it), each named by its alias in `catalog` (an AliasCatalog; null: by its ID) with why: such a value is not
   *  dropped and not hidden, and the set keeps it for where it applies. Data, not markup. */
  static skipped(applied, catalog) {
    return (applied?.skipped || []).map((row) => {
      const alias = catalog?.alias(row.id) || null;
      return { id: row.id, label: alias?.name || row.id, value: LaunchCards.value(row.value, alias), why: t(row.why) };
    });
  }

  /** A word typed into alias `alias`'s control, as the value the launch keeps: a number as its number, any other word as typed. An empty
   *  window is the window the model was trained for, 0, on an engine of llama.cpp's config (`llama`), which reads a window of 0 as the
   *  model's own (Runner::zero_window); another engine reads 0 as said, so its empty window is no value. A switch is pressed, not typed. */
  static value(alias, word, { llama = false } = {}) {
    const text = String(word ?? "");
    if (alias?.role === AliasRoles.CONTEXT && !text.trim()) return llama ? 0 : "";
    if (alias?.template?.type === "number") return text.trim() && Number.isFinite(Number(text)) ? Number(text) : text;
    return text;
  }
}
