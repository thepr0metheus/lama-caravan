import { AliasCommandText } from "./alias-command-text.js";
import { AliasRoles } from "./alias-roles.js";
import { BuildAliasValues } from "./build-values.js";
import { HiddenWords } from "./hidden-words.js";
import { fieldHelp, t } from "./i18n.js";
import { SettingNumber } from "./settings-scale.js";

// One setting of a launch as the table of the «Settings» step says it (issue #752), for a saved assembly and for a new one alike. The two hosts read
// their own records (cell-settings.js, launch-rows.js) and bring what is said here; the row, its field and its explanation are drawn of this and of
// nothing else, so one setting looks and answers the same on both.
export class SettingRow {
  /** Where a value came from, for the one word its explanation begins with. A saved assembly's own values are from nowhere else: "". */
  static SOURCES = { set: "bvFromSet", caravan: "bvFromCaravan" };

  /** `alias`, `command`: the alias and its command on the engine ID. `value`: as the build keeps it — a switch true or false, a word, a placed record —,
   *  undefined for none. `refusal`: why the template does not take it, with the word (`BuildAliasValues.values`). `auto`: `{ word, note, zero }`, the number the
   *  launch takes where nothing is set, the key of the words that name its source, and whether the value 0 says the same. `base`: the value before the person's change, read only where
   *  `changed`. `advice`: the model's, undefined for none. `met`: what somebody else saved meanwhile, "" for no value, undefined for nothing. `from`: "edit", "set", "caravan" or "".
   *  `line`: its words in the launch command, null where nobody has said them. `editable`: whether a control stands in the row or the value in words.
   *  `barred`: the key of the words that say why nobody can set it here, "" where it can be set. */
  constructor({ alias, command = null, value, refusal = null, auto = null, base, changed = false, advice, met, from = "", line = null, editable = false, barred = "", state = "" }) {
    // A value hidden from its reader is not theirs to edit: what a control would write is the word that stands for it (issue #772).
    const own = editable && ![value, refusal?.word].some((word) => HiddenWords.among(word));
    Object.assign(this, { alias, command, value, refusal, auto, base, changed, advice, met, from, line, editable: own, barred, state });
  }

  get id() { return this.alias.id; }

  get type() { return this.alias.template?.type || ""; }

  /** The word in the box: the value, a switch's «1» or «0», the word nobody takes; "" for no value. */
  get word() {
    if (this.value === undefined) return String(this.refusal?.word ?? "");
    return typeof this.value === "boolean" ? (this.value ? "1" : "0") : BuildAliasValues.word(this.value);
  }

  get set() { return this.word !== ""; }

  /** Whether the launch takes a number here that nobody set: no value, or the 0 that says the same. */
  get byItself() { return !!this.auto && (!this.set || (!!this.auto.zero && this.word === "0")); }

  /** The word the slider and «+» start from. */
  get stands() { return this.byItself ? String(this.auto.word) : this.word; }

  /** Whether the value is the model's advice: the same number is the same advice, «1» as well as «1.0». */
  get taken() {
    if (this.advice === undefined || !this.set) return false;
    const said = BuildAliasValues.word(this.value);
    return String(this.advice) === said || (this.type === "number" && Number(this.advice) === Number(said));
  }

  /** Whether the model advises what the row does not say yet. */
  get advised() { return this.advice !== undefined && !this.taken; }

  /** Whether the row stands among the set ones: it has a value or a change, the model advises it, or the launch takes a number of its own. */
  get said() { return this.set || this.changed || this.advice !== undefined || !!this.auto; }

  /** A switch that is off, and nobody touched it: it stands with the others of its kind at the end of the list. */
  get off() { return this.value === false && !this.changed; }

  /** A value of this setting in words. */
  words(value) {
    if (typeof value === "boolean") return t(value ? "bvOn" : "bvOff");
    const word = BuildAliasValues.word(value);
    return this.type === "number" ? SettingNumber.spaced(word) : word;
  }

  /** What the row says where it has no control: the value, or the number that comes by itself. */
  get shown() {
    if (this.set) return this.words(this.value === undefined ? this.word : this.value);
    return this.auto ? SettingNumber.spaced(this.auto.word) : "";
  }

  /** The value before the person's change, in words. */
  get was() {
    const { auto, base } = this;
    if (auto && (base === undefined || (auto.zero && base === "0"))) return SettingNumber.spaced(auto.word);
    return base === undefined ? t("bvUnset") : this.words(base);
  }

  /** Why the value is not taken, in words; "" for one that is. */
  get why() {
    if (!this.refusal) return "";
    const { min, max } = this.refusal;
    return t(this.refusal.key, { ...this.refusal, min: SettingNumber.spaced(min), max: SettingNumber.spaced(max) });
  }

  get comment() { return String(this.alias.comment || "").trim(); }

  /** What an empty field of this setting stands for, where that is a value of the engine's own and not its silence: the defaults and limits of the
   *  conversation cache on each engine (issue #660), written once, with the engine's field (i18n.js). "" for any other setting. */
  get help() { return this.alias.role === AliasRoles.CACHE_RAM ? fieldHelp("CACHE_RAM") : ""; }

  /** The first sentence of its alias's comment: the row has one line for it, the rest is in the tip. The dot after one letter ends none: «e.g.», «т. е.». */
  get brief() { return /^(?:(?:\S*[^\s.!?…]|(?:\S*[^\s\p{L}])?\p{L}\.)[^\S\n]+)*\S+/u.exec(this.comment || this.help)?.[0] ?? ""; }

  /** The name with all there is to say of the setting. */
  get tip() { return [[this.alias.name, this.comment].filter(Boolean).join(". "), this.help].filter(Boolean).join("\n"); }

  /** The words its command has for the value, as the alias says them: those of the switch as it stands, of the place the value names, else all. */
  get spelled() {
    const { command, value } = this;
    return (AliasRoles.placed(value) ? command?.places?.[value.place] : typeof value === "boolean" ? command?.[value ? "on" : "off"] : command?.words) || [];
  }

  /** They as a line, for the time nobody has built the launch command: a number's place is left open, for the number in the command may be another one — a
   *  card is counted among those the launch sees. "" for a command that writes nothing. */
  get pattern() { return AliasCommandText.join(this.spelled); }
}
