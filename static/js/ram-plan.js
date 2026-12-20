// What a cell keeps in the machine's memory, said on the cell form's RAM scale (the owner, 2026-10-18, looking at the form of a Strata
// cell: "I do not see the planned amount of RAM on the scale on the right" — the VRAM scale said "≈ 31.4 GB", the RAM scale only what
// was in use). The figure is not the form's to work out: it is the runner's own promise (the runner's `ram_reservation`), the one a start
// sends the scout, and the scout refuses a start by it (caravan-scout, MemoryLedger). The form asks the controller for it, so the rule
// has one copy; this file is the asking and the arithmetic the scale needs.
//
// The same answer carries the ceiling the machine will hold that promise to (`rules::ScopeCeiling`, issue #183 step 3, with #181): the
// scope a running assembly gets, sized for what it promised. The promise and its ceiling come together because a promise alone hid the
// failure: a cell of 42.4 GiB under a 42.3 GiB ceiling answered twenty times slower for an evening, its form having never said a ceiling.
//
// And the promise is only the weights. What the cell goes on to hold beside them — the cache of the window it asks for, the engine's
// buffers, a draft — is the need the answer carries (`ram.need`, `rules::MemoryNeed`, issue #189), and the ceiling is sized by that sum.
// The form says both figures: what the scout refuses a start by, and what the machine will be holding while the cell works.
//
// And the answer says whether that whole need stands under the machine's bound — `needVsBound`, the rules' own fact
// (`rules::ScopeBound::weigh`, issue #203 step A3a). This page shows the word the answer gave and never counts the fit itself: the
// page reading numbers into a verdict was the second arithmetic this whole line of work exists to remove.
import { AliasRoles } from "./alias-roles.js";
import { MachineSize } from "./machine-size.js";
import { api, formatSizeGb } from "./utils.js";
import { Counting } from "./i18n-data.js";
import { lang, t } from "./i18n.js";

export class RamPlan {
  constructor(reserveMiB, headroomMiB, who = "", ceiling = null, need = null, fit = null) {
    this.reserveMiB = reserveMiB;
    this.headroomMiB = headroomMiB;
    this.who = who;
    this.ceiling = ceiling;
    this.need = need;
    this.fit = fit;
    this.unheld = [];   // the roles it was weighed with as an empty field, no alias holding them (`unheldOf`)
  }

  /** The plan an answer of /api/cell-ram-plan holds; null when the runner keeps nothing it can name in memory, or the answer says nothing
   *  usable — no plan is drawn, never a plan of zero. */
  static from(answer) {
    const need = RamPlan.needOf(answer) ?? (answer?.cacheUnlimited ? { total: null } : null);
    const reserve = Number(answer?.ram?.reserveMiB);
    const mib = Number.isFinite(reserve) && reserve > 0 ? reserve : null;
    if (answer?.cacheUnlimited) need.unlimited = true;
    if (mib === null && !(need?.cache > 0 || need?.unlimited)) return null;
    const plan = new RamPlan(mib, Math.max(0, Number(answer?.headroomMiB) || 0), String(answer?.ram?.who || ""),
      RamPlan.ceilingOf(answer), need, RamPlan.fitOf(answer));
    plan.unheld = RamPlan.unheldOf(answer);
    return plan;
  }

  /** The roles the controller weighed as an empty field because no alias holds them (`rolesUnheld`, #650): said by name beside the parts,
   *  never drawn as a nought. None where the answer names none — a build on fields, whose engine keeps every role it is weighed by. */
  static unheldOf(answer) {
    const said = answer?.rolesUnheld;
    return Array.isArray(said) ? said.filter((role) => typeof role === "string" && role) : [];
  }

  /** How much of the machine's memory its assembly will be allowed to hold, as the controller sized it for this need; null where the
   *  answer says no ceiling — no machine named, or a machine that never reported its memory. A share of a machine nobody heard from
   *  would be drawn as a figure of it. */
  static ceilingOf(answer) {
    const said = answer?.ceiling;
    // A figure the controller said, or nothing: `true` and "54275" are not sizes (the same reading the board's memory badges weigh by — CellMemory.bytes).
    const size = (value) => (typeof value === "number" && Number.isFinite(value) ? value : 0);
    const high = size(said?.highMiB), total = size(said?.totalMiB);
    // Whose figure the soft ceiling is: true where the cell's own MEMORY_CEILING_GB wrote it, false where the controller sized it
    // (issue #192). An answer of a controller too old to name an author says none, and none is the rule's: the field that could
    // name another figure did not exist when that ceiling was drawn, so the arithmetic is what it says rather than a guess.
    const named = said?.highSaid === "operator";
    // A ceiling someone named stands on their figure alone and needs no machine to be a share of; the rule's own figure is the
    // other bargain — a share of a machine that never reported its memory would be a guess drawn as a number (issue #192).
    if (high <= 0 || (total <= 0 && !named)) return null;
    // The hard ceiling the answer carries with it (`maxMiB`) is where the group stops growing at all; the soft one is what squeezes a
    // working cell, and it is the soft one the scale says (issue #183). `measured` and `needMiB` say what it was sized from: a sum of
    // weighed parts leaves a smaller room above itself than a promise does, and the tip has to say which of the two the operator sees.
    return { high, total, named, raised: !!said?.raised, measured: !!said?.measured, need: size(said?.needMiB) };
  }

  /** What this start will hold of the machine's memory, part by part, as the controller weighed it (`ram.need`, issue #189); null where
   *  the answer carries no need — a controller too old to send one. A part it could not weigh stays null, and is said as not known: a
   *  nought would be a figure for what nobody measured, which is the mistake the ceiling of #189 was made of. */
  static needOf(answer) {
    const said = answer?.need;
    if (!said || typeof said !== "object") return null;
    const part = (name) => (typeof said[name] === "number" && Number.isFinite(said[name]) ? said[name] : null);
    return { weights: part("weightsMiB"), kv: part("kvMiB"), buffers: part("buffersMiB"), draft: part("draftMiB"),
      ...(Object.hasOwn(said, "cacheMiB") ? { cache: part("cacheMiB") } : {}), total: part("totalMiB") };
  }

  /** Whether the weighed need stands under the machine's bound, as `rules::ScopeBound::weigh` weighed it and the controller named it
   *  (`needVsBound`, issue #203 step A3a). Four words the field can say; any other value — and a controller too old to send the field —
   *  is the fact not being told, and this page does not tell it: working the fit out from the figures itself would be a second
   *  arithmetic, the one the rules exist to be the only copy of. The figures travel only with `above` (and `fits`); an answer that says
   *  `above` without them has said an unusable fact, and nothing is drawn from it. */
  static fitOf(answer) {
    const said = answer?.needVsBound;
    if (!said || typeof said !== "object") return null;
    if (!["fits", "above", "machineUnsaid", "needUnweighed"].includes(said.said)) return null;
    const size = (value) => (Number.isFinite(value) && value >= 0 ? value : null);
    return { said: said.said, need: size(said.needMiB), room: size(said.roomMiB), bound: size(said.boundMiB) };
  }

  get addGb() { return this.reserveMiB / 1024; }
  get headroomGb() { return this.headroomMiB / 1024; }

  /** The scout's rule (MemoryLedger.short): the promise may be no more than what the kernel says is available, less the room the scout
   *  leaves the system. Beyond it the scout refuses the start, whatever the estimate's grace. The need is not this bargain: the scout
   *  refuses a start by the promise, and sizes the scope above the running cell by the need. */
  fits(freeGb) { return this.addGb <= freeGb - this.headroomGb; }

  /** The MiB a part is said in, or the word for not knowing it. `none` is for a draft of nought, which is a known nothing, not an absence. */
  static said(mib, none = null) {
    if (mib === null || mib === undefined) return t("ramPartUnknown");
    if (mib === 0 && none !== null) return none;
    return formatSizeGb(mib / 1024);
  }

  /** The budget is independent of window KV. Older answers did not carry it. */
  conversation() {
    const mib = this.need?.cache;
    if (mib == null && !this.need?.unlimited) return "";
    const size = this.need.unlimited ? t("ramCacheUnlimited") : mib === 0 ? t("ramCacheOff") : RamPlan.size(mib);
    return t("ramConversation", { size });
  }

  /** A zero machine bound is a real size. Only a missing reading has no figure. */
  static size(mib) {
    return mib >= 1024 ? t("ramSizeGiB", { value: Counting.of(lang).tenth(mib / 1024) }) : t("ramSizeMiB", { value: mib });
  }

  partsWords(key) {
    const n = this.need;
    const parts = t(key, { weights: RamPlan.said(n.weights), cache: RamPlan.said(n.kv),
      buffers: RamPlan.said(n.buffers), draft: RamPlan.said(n.draft, t("ramPartNoDraft")) });
    return [parts, this.conversation(), AliasRoles.unheldWords(this.unheld, t)].filter(Boolean).join(" ");
  }

  /** Use the controller's total. A known budget remains visible even without a sum. */
  holdsWords() {
    const n = this.need;
    if (!n) return null;
    const whole = n.total !== null && n.total > this.reserveMiB;
    const text = [whole ? t("ramHoldsWhole", { gb: formatSizeGb(n.total / 1024), promise: formatSizeGb(this.reserveMiB / 1024) }) : "",
      this.conversation()].filter(Boolean).join(" · ");
    return text ? { text, title: this.partsWords("ramHoldsParts") } : null;
  }

  /** The options of the RAM pool of the cell window (form.js renderAsideVramBar) for the plan `planned` (null: none, or the cell runs already).
   *  `promised`: that plan where it promises a weight on the pool (a GPU runner that keeps its weights in memory), else null — then the pool
   *  says only what the cell holds and the ceiling, where the plan names a cache. What a cell will really hold while it works is its weights,
   *  the cache of its window and the engine's buffers with them (issue #189: the form said 26.9 GB, the assembly went on to hold 42.4, and the
   *  kernel took the pages back); what the machine will let the assembly hold once it runs is the ceiling its own scope gets for that need
   *  (issue #183 step 3). */
  static poolOptions(planned, promised) {
    if (!promised) return planned?.conversation() ? { holds: planned.holdsWords(), ceiling: planned.ceilingWords() } : {};
    return { exact: true, headroomGb: promised.headroomGb,
      plan: t("ramKeepsResident", { gb: MachineSize.pageGb(promised.addGb), room: MachineSize.pageGb(promised.headroomGb) }),
      holds: promised.holdsWords(), ceiling: promised.ceilingWords() };
  }

  /** The ceiling said under the RAM pool, with how it was made in its tip; null where there is no ceiling to say (`ceilingOf`). */
  ceilingWords() {
    const c = this.ceiling;
    if (!c) return null;
    const gb = (mib) => formatSizeGb(mib / 1024);
    // Sized by a sum of weighed parts, or by the promise with the larger room a promise has to be given: two different bargains, and the
    // tip says which one this machine will hold the cell to (issue #189).
    // Whose number this is comes before how it was weighed: an operator's own figure says itself, and neither the machine's share
    // nor the room above a promise has any part in it (issue #192 — a machine ran a year on a 46 GiB ceiling written by hand while
    // the form kept answering with its own near miss beside it).
    // `whose` names the branch the sentence came from, so a caller that draws it can say whose the figure is without reading the sentence back
    // (#479): `named` is the operator's own, `need` the machine's sum of weighed parts, `promise` the promise with a room above it, `share` the
    // machine's plain share. With only a cache budget there is no weight reservation. The scout limits
    // that process by memory available at launch (#316), which this estimate cannot predict.
    const atStart = !c.named && !c.measured && this.reserveMiB === null;
    const [whose, sized] = c.named ? ["named", t("ramCeilingNamed", { gb: gb(c.high) })]
      : atStart ? ["free", t("ramCeilingFree")]
      : c.raised
        ? (c.measured
          ? ["need", t("ramCeilingNeed", { gb: gb(c.high), need: gb(c.need) })]
          : ["promise", t("ramCeilingRaised", { gb: gb(c.high), promise: gb(c.need || this.reserveMiB) })])
        : ["share", t("ramCeilingShare", { gb: gb(c.high), total: gb(c.total) })];
    const n = this.need;
    // issue #207: a ceiling over a need nobody weighed says so in words wherever it is read — on the form's RAM pool and in the
    // Settings step of the build path alike. The absence of a weighing is a state of its own, never drawn as a nought.
    // #203 A3: whether the weighed need stands under the machine's bound is the rules' fact, named by the answer's `needVsBound`
    // field (`rules::ScopeBound::weigh`) — the page draws that word and never works the fit out of the figures itself, or there
    // would be a second arithmetic where the rules are meant to be the only copy. `above` says it stands over the bound; the two
    // absences name what was not said; `fits` adds nothing the two figures already here do not. No `above` without its figures:
    // an answer that names the state and hides its sizes has said a fact that cannot be shown, and nothing is drawn from it.
    const f = this.fit;
    const fitWords = f?.said === "above"
      ? (f.need > 0 && f.room !== null && f.bound !== null
          ? t("ramNeedAboveBound", { need: RamPlan.size(f.need), room: RamPlan.size(f.room), bound: RamPlan.size(f.bound) }) : "")
      : f?.said === "machineUnsaid" ? t("ramNeedUnsaidMachine")
        : f?.said === "needUnweighed" ? t("ramNeedUnweighed") : "";
    const title = [sized,
      // The unweighed need is said where the ceiling is sized by it; a figure someone wrote is not sized by anything, and the
      // words above already say so (issue #192).
      ...(atStart || c.named || c.measured ? [] : [t("ramCeilingUnweighed")]),
      ...(fitWords ? [fitWords] : []),
      ...(n ? [this.partsWords("ramCeilingParts")] : [])].join(" ");
    return { text: atStart ? sized : t("ramCeiling", { gb: gb(c.high) }), title, sized, whose };
  }
}

/** What a start reserves on the card it pins, as the controller says it (`vram` of the same answer, #555): the figure its scout refuses a
 *  start by, whose it is and out of what. The cell form's VRAM scale draws it for a Qwen4 build, whose figure is the controller's alone. */
export class CardReserve {
  constructor(device, reserveMiB, who, why) {
    this.device = device;
    this.reserveMiB = reserveMiB;
    this.who = who;
    this.why = why;
  }

  /** The reserve an answer holds on one of the machine's cards `gpus`; null where it holds none to draw — no answer, a `vram` of null, no
   *  figure, or a card the form does not hold. Never a reserve of nought. */
  static from(answer, gpus) {
    const said = answer?.vram;
    const mib = said?.reserveMiB;
    if (typeof mib !== "number" || !(mib > 0) || !(gpus || []).some((one) => Number(one.index) === said.device)) return null;
    return new CardReserve(said.device, mib, String(said.who || ""), String(said.why || ""));
  }

  get addGb() { return this.reserveMiB / 1024; }

  /** The controller's words, as it says them. */
  get words() { return `${this.who}: ${this.why}`; }
}

// The asking, one per form (its prefix). A form changes often and the answer is a few hundred bytes from a rule that costs nothing,
// but a request per keystroke is still noise: it waits a moment (`delay`) after the last change, and an answer that arrives for a
// config the form no longer holds is dropped. The plan of the config the form holds is kept, so a redraw does not ask again.
export class RamPlanAsk {
  static forms = new Map();

  /** The asking of the form with this prefix. */
  static of(pfx) {
    if (!RamPlanAsk.forms.has(pfx)) RamPlanAsk.forms.set(pfx, new RamPlanAsk());
    return RamPlanAsk.forms.get(pfx);
  }

  constructor({ call = api, delay = 160, timers = globalThis } = {}) {
    this.call = call;
    this.delay = delay;
    this.timers = timers;
    this.key = "";        // the config and the machine the form holds, as text: what the plan below is of
    this.plan = null;     // its plan once known; null while asked, and for a runner that promises nothing
    // What the last question answered: "", "asking", "plan", "none" (the answer came and holds no plan), "failed". The RAM scale of the
    // form reads none of this — where there is no plan it draws no line; the Settings step of the build path (issue #207) has to say
    // each absence in words, and a promise and a question are two different things to promise nothing about.
    this.said = "";
    // The answer itself, as it came: the parts it names are read off it by the machine page's Place node (part-places.js PartPlanAsk, issue
    // #504), and the card its start reserves by the cell form's VRAM scale (`CardReserve`, #565); null until the config held is answered.
    this.answer = null;
    this.refused = false;  // whether the question that did not come through was refused (403): then asking it again changes nothing
    this.timer = 0;
  }

  /** The plan of `config` on machine `hostId` ("" where the form names none) if it is known now; otherwise null, and the controller is
   *  asked and `again()` is called when it has answered — the form draws once with no plan and once with the answer, whatever it said
   *  (issue #207: whoever waits on a figure says in words that it did not come). A config and a machine that are the ones already held
   *  (a redraw) are neither asked again nor forgotten: the same config on another machine is another question, since what its cards hold
   *  and what its memory allows are the machine's answers. A refusal or a network error leaves no plan and is not retried until the
   *  config changes: a plan that is not there is not drawn, and it is not the form's to guess one. `cellId`: the cell the form edits, ""
   *  for one not made yet — its running copy is no neighbour of its own plan, whatever setting the form changed (issue #376). `build`: what
   *  the build says beside its fields — `{ values, engineId }`, a part of each or none (`RamPlanAsk.buildOf`): the controller weighs a build
   *  on values by them, and a question that leaves them out asks of another build (issue #712: its peak was "stale" in its own window). */
  planFor(config, again = () => {}, hostId = "", cellId = "", build = {}) {
    const key = RamPlanAsk.keyOf(config, hostId, cellId, build);
    if (key === this.key) return this.plan;
    this.key = key;
    this.plan = null;
    this.answer = null;
    this.said = "asking";   // another config is asked of now: what was true of the one before it is not an answer about this one
    this.timers.clearTimeout(this.timer);
    this.timer = this.timers.setTimeout(() => this.ask(key, { config, hostId, cellId, ...RamPlanAsk.buildOf(build) }, again), this.delay);
    return null;
  }

  /** The question as text: the one key `planFor` compares and `holds` answers by, so no caller writes the key a second way. */
  static keyOf(config, hostId = "", cellId = "", build = {}) {
    return JSON.stringify([hostId, cellId, config ?? {}, RamPlanAsk.buildOf(build)]);
  }

  /** What a build says of itself beside its fields, as the question carries it: its `values` (alias ID → value) where it keeps any, its
   *  `engineId` where it says one — the two the machine page's question carries (machine-train.js `request`). None said is none sent: a
   *  build on fields asks as it always did. */
  static buildOf(build) {
    return { ...(build?.values ? { values: build.values } : {}), ...(build?.engineId ? { engineId: build.engineId } : {}) };
  }

  /** Whether this asking already holds the question — asked, on its way or answered — and so would not ask it again (#479: the list of the
   *  on-demand groups asks once per assembly and must know it without asking). */
  holds(config, hostId = "", cellId = "", build = {}) {
    return this.key === RamPlanAsk.keyOf(config, hostId, cellId, build);
  }

  /** Lets the next `planFor` of the question held ask it again: for one that did not come through (#574, on-demand-list.js reserve). */
  forget() {
    this.key = "";
    this.said = "";
  }

  /** What the asking says of the ceiling, every state by its own word and none of them a figure of nought (`state` names which): the question
   *  not answered yet (`asking`), a ceiling (`ceiling`, with `words` of `RamPlan.ceilingWords`), a promise with no ceiling because the machine
   *  never reported its memory (`memory`), an answer that holds no plan (`none`), a question that did not come through (`failed`). One
   *  mapping for the Settings step of the build path and for the list of the on-demand groups: each says the absence in these words. */
  ceilingLine() {
    if (this.said === "plan") {
      const words = this.plan.ceilingWords();
      const holds = this.plan.conversation() ? this.plan.holdsWords() : null;
      const text = [words?.text || t("launchCeilingMemoryUnsaid"), holds?.text].filter(Boolean).join(" · ");
      return { state: words ? "ceiling" : "memory", text, title: words?.title || holds?.title || "", words };
    }
    if (this.said === "failed") return { state: "failed", text: t("launchCeilingFailed"), title: "", words: null };
    if (this.said === "none") return { state: "none", text: t("launchCeilingNoNeed"), title: "", words: null };
    return RamPlanAsk.askingLine();
  }

  /** The line of a question not answered yet — also of one not sent yet, whose asking still holds the answer to another config. */
  static askingLine() {
    return { state: "asking", text: t("launchCeilingAsking"), title: "", words: null };
  }

  async ask(key, question, again) {
    let answer = null;
    try {
      answer = await this.call("/api/cell-ram-plan", { method: "POST", body: JSON.stringify(question) });
    } catch (err) {
      if (key !== this.key) return;   // the form moved on while this was on its way
      this.said = "failed";
      this.refused = err?.status === 403;
      again();                        // the question itself came to an end: whoever waits on a figure says in words that it will not come
      return;
    }
    if (key !== this.key) return;     // the form moved on while this was on its way
    this.answer = answer;
    this.plan = RamPlan.from(answer);
    this.said = this.plan ? "plan" : "none";
    again();                          // an answer that holds no plan is still the answer: the scale draws no line either way, the node says which absence stands (issue #207)
  }
}
