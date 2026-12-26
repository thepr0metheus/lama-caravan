import { AliasLineWords, BuildAliasValues } from "./build-values.js";
import { t } from "./i18n.js";
import { LaunchCards } from "./launch-cards.js";
import { QuantFile } from "./quant-file.js";
import { SettingRow } from "./settings-model.js";

// What a new build starts with, setting by setting, and whose each value is (issue #752): the person's change, the set taken, or the caravan. The values are
// laid one over another as the start lays them (launch-config.js LaunchValues), so what the step counts and shows is what the start sends. One reading a
// drawing: the table, the facts over it, the bar under it and the start's own refusal take it from here.
export class LaunchRows {
  /** `builder`: the build window (machine-build.js MachineBuild); `line(id)`: the words of a setting in the launch command, null where nobody has said them;
   *  `editable`: whether the settings may be changed now. */
  constructor(builder, { line = () => null, editable = false } = {}) {
    const { params: card } = builder.held, draft = card?.source === "draft", taken = draft ? builder.draft.base() : { card, values: card?.values };
    const { exact, skipped, values } = builder.application();
    Object.assign(this, { builder, line, editable, skipped, aliases: builder.launchAliases() });
    // A sibling GGUF can give the model a window without giving this file a context argument.
    const file = builder.picked.quant;
    this.window = !file || new QuantFile(file).format === "gguf" ? builder.trainedWindow() : 0;
    // The settings changed over the set the draft grew from, each with the value before.
    this.before = draft ? builder.draft.before : new Map();
    this.own = BuildAliasValues.stored(values);
    this.inSet = taken.card?.source === "caravan" ? {} : BuildAliasValues.stored(taken.values);
    // Under a saved build's own values stands nothing: it starts with them alone (SetOnEngine.exact).
    this.under = exact ? {} : BuildAliasValues.stored(builder.caravanValues());
  }

  /** A SettingRow for each alias with a command on the engine ID, in the order of /params. None while the aliases are not read. */
  get rows() { return this._rows ??= (this.aliases?.aliases || []).map((alias) => this.row(alias)); }

  row(alias) {
    const { aliases, own, under, before, builder } = this, { id } = alias, changed = before.has(id);
    // An engine ID that starts from its fields takes no value of an alias, and nothing comes to one by itself.
    if (!aliases.fromCommands) return new SettingRow({ alias, command: aliases.command(alias), state: "unheld" });
    const untaken = !builder.takes(alias), barred = untaken && !changed ? "launchNotForModel" : "";
    const auto = AliasLineWords.auto(alias, { window: this.window, llama: !!builder.row(builder.runner)?.llamaConfig });
    const said = Object.hasOwn(own, id) && !untaken ? own[id] : under[id], value = said === "" || (auto?.zero && said === "0") ? undefined : said;
    const refused = value === undefined ? null : aliases.refusal(alias, value);
    // A value of the set that does not go is no value of the row (`lost`); one the person typed stays in its field, with why.
    const refusal = !changed ? null : untaken && Object.hasOwn(own, id) ? { key: "launchNotForModel", word: LaunchRows.word(own[id]) } : refused && { ...refused, word: LaunchRows.word(value) };
    const goes = refused || refusal ? undefined : value, stands = goes !== undefined || !!auto;
    const from = changed ? "edit" : goes !== undefined && Object.hasOwn(this.inSet, id) && !untaken ? "set" : stands && !refused ? "caravan" : "";
    return new SettingRow({ alias, command: aliases.command(alias), value: goes, refusal, auto: auto && { ...auto, note: "bvFromWindow" }, base: before.get(id), changed, from,
      line: this.line(id), editable: this.editable && !barred, barred, state: refusal ? "refused" : changed ? "changed" : from || "empty" });
  }

  static word(value) { return typeof value === "boolean" ? (value ? "1" : "0") : BuildAliasValues.word(value); }

  /** How many values the launch starts with, by whose they are. The window of the model counts among the caravan's; a value taken away, or not taken, is none. */
  get counts() {
    const count = (from) => this.rows.filter((row) => row.from === from && (row.value !== undefined || row.byItself)).length;
    return { edit: count("edit"), set: count("set"), caravan: count("caravan") };
  }

  /** The rows the person changed. */
  get changed() { return this.rows.filter((row) => row.changed); }

  /** The values of the set that do not go into the launch, and of the person's those the engine ID has no row for: `{ name, value, why }`. The set keeps
   *  them, for where they do. */
  get lost() {
    const { aliases, before, skipped } = this;
    return skipped.filter((one) => !(before.has(one.id) && this.rows.some((row) => row.id === one.id && row.changed))).map(({ id, value, why }) => {
      const alias = aliases?.catalog.alias(id) || { id, name: id }, refusal = why === "launchNoValue" ? aliases.refusal(alias, BuildAliasValues.stored({ value }).value) : null;
      const row = new SettingRow({ alias, refusal }), said = LaunchCards.trainedWindow(value, alias) ? t("launchTrainedWindow") : row.words(value);
      return { name: alias.name, value: said, why: row.why || t(why) };
    });
  }

  /** The first value a start would go without, though the person typed it: it is put right before anything starts. Null for none. A value the model of the
   *  launch has no use for stops nothing: it is not sent, and its row says so. */
  get wrong() { return this.rows.find((row) => row.refusal && row.refusal.key !== "launchNotForModel") || null; }
}
