import { AliasRoles } from "./alias-roles.js";
import { AliasSettings } from "./alias-settings.js";
import { BuildAliasValues } from "./build-values.js";
import { t } from "./i18n.js";
import { DefaultCard } from "./launch-cards.js";
import { LaunchLine } from "./launch-line.js";
import { LaunchSetEditor } from "./launch-set-editor.js";
import { LaunchSettingsStep } from "./launch-settings-step.js";
import { SetOnEngine } from "./launch-sets.js";
import { MakerText } from "./maker-text.js";
import { SettingsBar } from "./settings-bar.js";
import { SETTINGS_HANDS } from "./settings-hands.js";
import { SettingsPaint } from "./settings-paint.js";
import { SettingNumber } from "./settings-scale.js";
import { SettingsView } from "./settings-view.js";
import { UI_MENUS } from "./ui-menus.js";
import { toast } from "./utils.js";

// The settings of a new build under a person's hands (issue #752): what a word typed and each press of the step does — to the launch (machine-build.js), to
// a set (launch-set-editor.js), to how the table stands open — and the step drawn over itself. What it shows is launch-settings-step.js's.
export class LaunchSettingsPanel {
  static ROOM = "[data-launch-settings]";
  static FOOT = "[data-launch-foot]";

  /** The presses of the step, each by the attribute that names it, as `dataset` has it. */
  static PRESSES = {
    launchRetry: (panel) => panel.retry(),
    launchSet: (panel, { launchSet, launchWord }) => panel.say(launchSet, launchWord),
    launchStar: (panel, { launchStar }) => panel.star(launchStar),
    launchTrust: (panel, { launchTrust }) => panel.builder.edit(launchTrust, true),
    launchUndo: (panel) => panel.undo(),
    launchSave: (panel) => panel.save(panel.builder.held.params),
    launchNew: (panel) => panel.editor.open({ runner: panel.builder.runner }),
    // The menu goes first, with the keyboard on its button: the window that an act opens gives it back there.
    setAct: (panel, { setAct, setOf }) => { UI_MENUS.closeAll(true); return panel.act(setAct, setOf); },
    // An engine's block, in the «⋯» of its tile on the step before (build-id-grid.js).
    launchWarning: (panel, _, press) => panel.blockEngine(press),
  };

  constructor(builder) {
    this.builder = builder;
    this.deps = {};
    this.blocking = new Set();
    this.views = new Map();
  }

  /** What the controller says of the launch: made on first use, for its module stands in a ring of modules that leads back here. */
  get line() { return this._line ??= new LaunchLine(() => this.deps); }

  /** How the person has the table open: one a model and an engine ID, as long as the page lives. */
  get view() {
    const { model, picked } = this.builder, key = JSON.stringify([model, picked.engine]);
    if (!this.views.has(key)) this.views.set(key, new SettingsView());
    return this.views.get(key);
  }

  bind(doc, deps) {
    Object.assign(this.deps, deps);
    this.doc = doc;
    this.editor = new LaunchSetEditor({ doc, catalog: () => DefaultCard.catalog(), write: deps.write, admin: deps.admin, reload: (id) => this.reload(id) });
    SETTINGS_HANDS.join({ tableOf: (el) => (el?.closest?.(LaunchSettingsPanel.ROOM) ? { view: this.view, draw: () => this.paint() } : null) });
    SETTINGS_HANDS.bind(doc);
    doc.addEventListener("input", (event) => this.input(event.target));
  }

  // ── drawing ─────────────────────────────────────────────────────────────────────────────────────────

  /** The step with the bar's place under it, for the stage (launch-stage.js). */
  html() {
    const step = new LaunchSettingsStep(this);
    return step.html() + SettingsBar.placeHtml("data-launch-foot", step.footHtml());
  }

  /** The command and the memory ceiling asked for, where the launch is another one than was asked about; the answer is drawn when it comes. */
  follow() { return this.line.follow(this.builder.launch(), () => this.paint()); }

  /** The step written over itself where it stands on the page: a press that changes only how it is open, a star, an answer of the controller. A change of the
   *  launch is drawn with all that says it (machine-build.js `changed`). */
  paint() {
    const room = this.doc?.querySelector?.(LaunchSettingsPanel.ROOM);
    if (!room) return;
    this.follow();
    const step = new LaunchSettingsStep(this);
    SettingsPaint.write(this.doc, room, step.html());
    SettingsBar.paint(this.doc, this.doc.querySelector(LaunchSettingsPanel.FOOT), step.footHtml());
    SETTINGS_HANDS.drawn(room);
  }

  /** The page drew the step: what only the page can do of it, and the command asked for. */
  mounted(doc) {
    const room = doc?.querySelector?.(LaunchSettingsPanel.ROOM);
    if (!room) return;
    SettingsPaint.drawn(doc, room);
    SETTINGS_HANDS.drawn(room);
    this.follow();
  }

  // ── a value ─────────────────────────────────────────────────────────────────────────────────────────

  /** A word typed into a field, or put into it by the hand beside it (settings-hands.js). */
  input(box) { if (box?.matches?.("[data-launch-value]")) this.say(box.dataset.launchValue, box.value.trim()); }

  /** Setting `id` said as `word`, typed or pressed among its words: a change of the launch at once. A placed value keeps its place. */
  say(id, word) {
    const { builder } = this, alias = builder.launchAliases()?.catalog.alias(id), was = builder.application().values[id];
    if (!alias) return;
    const value = alias.template?.type === "number" ? SettingNumber.bare(word) : word;
    builder.edit(id, AliasRoles.placed(was) ? BuildAliasValues.edit(was, value) : AliasSettings.value(alias, value, { llama: !!builder.row(builder.runner)?.llamaConfig }));
  }

  /** The change let go: the set it was made over stands again. */
  undo() {
    const { builder } = this;
    if (builder.draft.undo()) builder.changed(builder.patch);
  }

  async star(id) {
    try { await this.builder.favorites().toggle(id); } catch (error) { toast(error.message); }
    this.paint();
  }

  // ── the sets ────────────────────────────────────────────────────────────────────────────────────────

  /** What the «⋯» of the tile of set `key` offers (settings-set-tiles.js SetTile.ACTS), done. */
  act(act, key) {
    const { builder, editor } = this, { model } = builder, card = builder.cards("params").find((one) => one.key === key);
    const fill = () => editor.open({ set: card.id ? card : null, values: card.values, maker: card.source === "maker", model });
    return card && {
      edit: fill, fill, save: () => this.save(card), discard: () => this.undo(),
      text: () => new MakerText(this.doc).open(card.text),
      restore: () => editor.restore(card, builder.makerNow[card.model]),
      remove: () => editor.remove(card),
      rename: () => editor.rename({ name: builder.preferences.name(model, key), apply: (name) => { builder.preferences.rename(model, key, name); builder.patch(); } }),
    }[act]();
  }

  /** «Save as set»: the window of a set to save, with the values of set `card` — of the picked one as the launch has them, none for no set —, offering to save
   *  them over the person's own set they grew from. A value of nothing is no value of a set. The draft saved so is let go, unless it was changed meanwhile. */
  save(card) {
    const { builder, editor } = this, { model, runner, preferences, sets } = builder, draft = () => JSON.stringify(preferences.draft(model, runner)), was = draft();
    const base = sets.find((set) => set.source === "owner" && set.id === (card?.baseId || (card?.source === "owner" ? card.id : "")));
    const said = card && card.key !== builder.picked.params ? card.values : builder.application().values;
    return editor.open({ values: Object.fromEntries(Object.entries(said).filter(([, value]) => !SetOnEngine.empty(value))), runner, base, name: base?.name || "", omitted: card?.omitted || [],
      saved: () => { if (card?.source === "draft" && draft() === was) preferences.forget(model, runner); } });
  }

  /** The sets read anew after one was written; `id`: the one to take. The one that stood and is there no more goes. */
  async reload(id = "") {
    const { builder } = this;
    builder.read = "";
    await builder.readOnce(true);
    const set = id && builder.sets.find((one) => one.id === id), held = builder.held.params?.id;
    if (set) builder.pick("params", set.source === "maker" ? "maker" : `set:${id}`);
    else if (held && !builder.sets.some((one) => one.id === held)) builder.unpick("params");
    builder.changed();
  }

  /** Read once more what could not be read; the launch stays as it is. */
  retry() {
    const { builder } = this;
    builder.read = "";
    const read = builder.readOnce(true);
    builder.redraw();
    return read;
  }

  // ── the presses ─────────────────────────────────────────────────────────────────────────────────────

  /** Whether a press was one of the step's; then it is done. */
  clicked({ target }) {
    const [name, press] = Object.entries(LaunchSettingsPanel.PRESSES).find(([one]) => target?.closest?.(LaunchSettingsPanel.at(one))) || [];
    if (!press) return false;
    const el = target.closest(LaunchSettingsPanel.at(name));
    press(this, el.dataset, el);
    return true;
  }

  /** The selector of attribute `name`: `launchSet` is `[data-launch-set]`. */
  static at(name) { return `[data-${name.replace(/[A-Z]/g, (letter) => `-${letter.toLowerCase()}`)}]`; }

  /** Whether the owner's block of engine `runner` for the model shown is being written now. */
  blocks(runner) { return this.blocking.has(JSON.stringify([this.builder.model, runner])); }

  /** The owner's block of an engine for the model shown (`input`: the item of an engine's «⋯», build-id-grid.js), set or taken off at the
   *  controller. The items of the engine are shut while the word is on its way, and the page is drawn again whichever way it went. */
  async blockEngine(input) {
    if (!this.deps.admin() || input.disabled || this.builder.starting() || this.builder.warnings === null) return;
    const b = this.builder, model = b.model, runner = input.dataset.launchWarning;
    const key = JSON.stringify([model, runner]), blocked = !b.warnings[model]?.[runner];
    if (this.blocking.has(key)) return;
    this.blocking.add(key);
    b.redraw();
    try {
      await this.deps.write("/api/model-runner-warning", { model, runner, unwanted: blocked });
      b.engineBlock(model, runner, blocked);
      await this.reload();
    } catch (error) {
      toast(error.message);
    } finally { this.blocking.delete(key); b.redraw(); }
  }
}
