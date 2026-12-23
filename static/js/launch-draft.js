import { BuildAliasValues } from "./build-values.js";
import { LaunchPreferences } from "./launch-preferences.js";
import { SetOnEngine } from "./launch-sets.js";

// The draft of a new build's settings (issue #752): what a person changed over a set, and which set that was. The set itself is never changed. There is one
// draft for a model and an engine; the browser keeps it (launch-preferences.js), so it waits on its tile while another set stands, and over a reload.
//
// It holds all its values, not the changes alone: a launch of it is the same whatever became of the set. The set it grew from — its base — is kept beside
// them with the values it had then: by these a change is told from a value that was there, whatever anybody saved into the set since. A draft kept by an
// earlier version says no base, or only the id of a person's own set.
export class LaunchDraft {
  /** `builder`: the build window (machine-build.js MachineBuild): the set it holds, the edits over it, its engine ID and its preferences. */
  constructor(builder) { this.builder = builder; }

  /** The draft of the model and the engine: the one that stands, else the one the browser keeps; null for none. */
  get kept() {
    const b = this.builder;
    return b.held.params?.source === "draft" ? this.snapshot() : b.preferences.draft(b.model, b.runner);
  }

  /** It as a set the build window offers. */
  static card(draft) { return { ...draft, kind: "params", key: "draft", source: "draft", ok: true }; }

  /** What stands now, as a draft would keep it. */
  snapshot() {
    const b = this.builder, card = b.held.params;
    return { values: { ...card?.values, ...b.edits }, fields: { ...card?.fields }, omitted: [...(card?.omitted || [])], runner: card?.runner || b.runner,
             whole: card?.source === "cell" || card?.whole === true,
             baseId: card?.baseId || (card?.source === "owner" ? card.id : ""),
             base: card?.source === "draft" ? card.base : { key: b.picked.params, values: BuildAliasValues.stored(card?.values) } };
  }

  /** The set that stands made a draft of, with nothing changed yet. */
  make() {
    const b = this.builder;
    if (b.held.params?.source === "draft") return;
    b.held.params = LaunchDraft.card(this.snapshot());
    b.picked.params = "draft";
    b.edits = {};
  }

  remember() {
    const b = this.builder;
    if (b.held.params?.source === "draft") b.preferences.remember(b.model, b.runner, this.snapshot());
  }

  /** The set the draft grew from: `{ state, key, values, card }`. "set": it is there; "none": there was none; "gone": it is there no more; "unread": the
   *  saved sets are not read, and whether it is there nobody knows; "unsaid": the draft does not say. `card`: the set as it is now, null for no such set;
   *  `values`: the ones it had. */
  base(draft = this.kept) {
    const said = LaunchPreferences.object(draft?.base) && typeof draft.base.key === "string" ? draft.base : null;
    const key = said ? said.key : draft?.baseId ? `set:${draft.baseId}` : null;
    if (key === null) return { state: "unsaid", key: "", values: {}, card: null };
    if (!key) return { state: "none", key, values: {}, card: null };
    const card = this.builder.cards("params").find((one) => one.key === key) || null;
    const values = LaunchPreferences.object(said?.values) ? said.values : BuildAliasValues.stored(card?.values);
    return { state: card ? "set" : key.startsWith("set:") && !this.builder.setsKnown ? "unread" : "gone", key, values, card };
  }

  /** What a launch of `values` says of each setting, by alias ID, as the controller keeps a value: over what the caravan sets under them, unless they are
   *  a saved build's own (`exact`). A window of 0 is the model's own: no window set. */
  standing(values, exact) {
    const b = this.builder, window = b.windowOfModel();
    const said = BuildAliasValues.written(exact ? {} : BuildAliasValues.stored(b.caravanValues()), BuildAliasValues.stored(values));
    if (window && said[window.id] === "0") delete said[window.id];
    return said;
  }

  /** The settings the draft says otherwise than the set it grew from, by alias ID: `{ id: value before }`, the value undefined where there was none. */
  get before() {
    const { kept } = this;
    if (!kept) return new Map();
    const exact = SetOnEngine.exact(LaunchDraft.card(kept), this.builder.runner);
    const was = this.standing(this.base(kept).values, exact), now = this.standing(kept.values, exact);
    return new Map([...new Set([...Object.keys(was), ...Object.keys(now)])].filter((id) => !BuildAliasValues.same(was[id], now[id])).map((id) => [id, was[id]]));
  }

  changes() { return [...this.before.keys()]; }

  /** The value of setting `id` in the set the draft grew from; undefined for none. */
  was(id) { return this.before.get(id); }

  /** A person's value of setting `id`, "" to leave it to the engine. A value taken away of a setting the caravan sets nothing for is no word of the draft
   *  at all. Said as the set says it, it is no change any more, and a draft with none is over: its set stands again, where it can be taken. Where there
   *  is no such set to take, the draft stays: nothing else holds these values. */
  write(id, value) {
    const b = this.builder;
    this.make();
    const draft = b.held.params;
    if (SetOnEngine.empty(value) && (SetOnEngine.exact(draft, b.runner) || !Object.hasOwn(b.caravanValues(), id))) { delete draft.values[id]; delete b.edits[id]; }
    else b.edits[id] = value;
    const { state, card } = this.base(), back = card ? card.ok : state === "none" || state === "unsaid";
    if (!this.before.size && back && b.editable()) this.undo();
    else this.remember();
  }

  /** The draft let go. Where it stands, the set it grew from stands in its place, as that set is now; no set where there was none, or it cannot be taken. A
   *  locked launch keeps it. */
  undo() {
    const b = this.builder, stood = b.held.params?.source === "draft", { key } = this.base();
    if (!b.editable()) return false;
    b.preferences.forget(b.model, b.runner);
    if (!stood) return true;
    b.held.params = null;
    if (!key || !b.pick("params", key)) b.unpick("params");
    return true;
  }
}
