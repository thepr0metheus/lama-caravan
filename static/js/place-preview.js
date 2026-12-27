import { OwnLine } from "./own-line.js";
import { t } from "./i18n.js";
import { MachinePlan } from "./machine-placement.js";

// A move on the map has its own target, independent of the saved train's edits.
// Use the same config and alias projection as Start, without saving or starting.
// The answer weighs the placement for the train under the map, and says of its start what the machine would (`start`, #753): the plan keeps that word.
export class PlacePreview {
  constructor(write, draw) {
    Object.assign(this, { write, draw, key: "", answer: null });
  }

  static of(builder, inspection) {
    const { plan } = builder;
    const { server, id } = inspection;
    if (!plan?.on || plan.cellId !== id) return null;
    const kept = builder.keptBuild(server, id);
    const build = kept && plan.train && !kept.refusal ? kept.placed(plan.train) : kept;
    return build && { fields: { ...plan.fields }, build, engineId: plan.train?.engineId || server.engineId, cellId: id, evict: PlacePreview.stops(builder), said: PlacePreview.word(builder) };
  }

  /** The runs a plan stops before its start, each by its cell and its process as the machine last named it: `[{cellId, pid, phase}]`. */
  static occupants({ plan, trainNode }) {
    const rows = trainNode()?.servers || [];
    return plan.evict.map((cellId) => {
      const row = rows.find((one) => String(one.cellId) === cellId);
      return { cellId, pid: row?.pid, phase: row?.phase || row?.status?.phase };
    });
  }

  /** The same as the controller is asked about them. Null: none. */
  static stops(builder) {
    const rows = PlacePreview.occupants(builder);
    return rows.length ? rows.map(({ cellId, pid }) => ({ cellId, pid })) : null;
  }

  /** Who hears the word on the start of what is laid now: the plan keeps it while it is the same plan, and the page is drawn again when the word is
   *  another one, for its presses go by it. An answer that says none (an older controller, a refusal, no answer) changes nothing: the start asks
   *  once more before anything is stopped, and stops nothing without a word (place-plan.js `heldBack`). */
  static word(builder) {
    const { plan } = builder, key = plan.key(false);
    return (start) => {
      if (!start || !plan.on || plan.busy || plan.key(false) !== key || JSON.stringify(start) === JSON.stringify(plan.start)) return;
      plan.start = start;
      if (!plan.dragging) builder.redraw();
    };
  }

  get stale() { return !!this.answer && !!this.pending; }

  /** A question cut short by news of the board: what was asked is not so any more, as the controller itself says it of occupants that changed. */
  static CUT = { error: "the question changed meanwhile", key: "trainReload" };

  /** The controller asked once more about the start of the plan, right before anything is stopped for it: `start` its word, null where it says none, and then `error` why. */
  async startSaid() {
    if (!this.target) return { start: null, error: PlacePreview.CUT };
    this.stop();
    const { answer, error } = await this.ask();
    return { start: answer?.start ?? null, error };
  }

  mount(target, hostId, report) {
    const key = target ? JSON.stringify([hostId, target.launch, target.fields, target.engineId, target.cellId, target.evict,
      target.build?.config, target.build?.values, target.build?.refusal]) : "";
    if (key !== this.key) {
      this.stop();
      this.key = key;
      this.answer = null;
    } else if (report === this.report && this.answer) return;
    Object.assign(this, { target, hostId, report });
    // Keep one request in flight. When it settles, weigh only the newest report for this placement.
    if (target && !this.pending) this.ask();
  }

  stop() {
    if (!this.pending) return;
    clearTimeout(this.pending.timer);
    this.pending.cut = true;
    this.pending.controller.abort();
    this.pending = null;
  }

  /** @returns {answer, error}: what the controller said, null where nothing came, and what came of the question then */
  async ask() {
    const { target, hostId, report } = this;
    const controller = new AbortController();
    const request = this.pending = { controller, report, target };
    request.timer = setTimeout(() => {
      controller.abort();
      this.finish(request, null);
    }, 15000);
    let answer = null, error = null;
    try {
      const { launch, fields, engineId, cellId, evict } = target;
      const build = target.build || (await target.config(launch))?.build;
      if (this.pending === request && build) {
        const { config, values } = build.laid(fields);
        answer = await this.write("/api/cell-ram-plan", { hostId, train: true, config,
          ...(values ? { values } : {}), ...(engineId ? { engineId } : {}), ...(cellId ? { cellId } : {}), ...(evict ? { evict } : {}) }, controller.signal);
      }
    } catch (reason) {
      // Fall back to the map. The next poll can retry even if its measurements are unchanged.
      error = reason;
    }
    this.finish(request, answer);
    return { answer, error: request.cut ? PlacePreview.CUT : error };
  }

  finish(request, answer) {
    if (this.pending !== request) return;
    clearTimeout(request.timer);
    this.pending = null;
    this.answer = answer?.train?.layout && answer.train.memory ? answer : null;
    request.target.said?.(answer?.start);
    if (request.report !== this.report) this.ask();
    this.draw();
  }
}

// A lock owns the input. Polling may update available memory, never the proposed device.
export class DraftTrain {
  constructor(builder, launch) {
    this.builder = builder;
    this.launch = launch;
    this.id = builder.constructor.KEY;
    this.title = launch.name;
    const plan = builder.plan;
    this.planned = plan?.on && plan.cellId === this.id;
    this.fields = this.planned ? { ...plan.fields } : {};
    this.base = this.planned ? plan.train || plan.trainBase : null;
    // A drop names a place, and the controller lays the model there with its companions, whatever of it goes to the RAM. The page's own fields of a drop
    // spread a model larger than one card over several, which the controller refuses: a big new model could not be placed at once (#753). Over
    // parts applied before, they would leave the old split in the values. Shares a handle sets are asked as they stand.
    if (this.planned && !plan.train && !plan.hand && !plan.part && plan.destination) this.move = DraftTrain.placement(plan.destination);
    this.evict = this.planned ? PlacePreview.occupants(builder) : [];
    this.suggested = builder.drawn.estimate?.place?.cards?.[0]?.index;
    this.key = JSON.stringify([launch, builder.round, this.planned && plan.key(false), this.evict]);
    this.lock = builder.assembly.current;
  }

  /** A place of a plan as the controller is asked to lay a model there: a card by its number, "ram". */
  static placement(destination) {
    return destination === "ram" ? { kind: "model", place: "ram" } : { kind: "model", cards: [Number(destination)] };
  }

  /** The assemblies this start stops, as the controller is asked about them. Null: none. */
  get stops() { return this.evict.length ? this.evict.map(({ cellId, pid }) => ({ cellId, pid })) : null; }

  // Applying on another primary drops the stops. Price every gesture on that same basis.
  keepsStops(placement, answer) {
    const primary = placement.kind === "model" ? placement.cards?.[0] : answer?.train.layout.primary;
    return String(primary ?? "ram") === this.builder.plan.destination;
  }

  get validStops() {
    return this.evict.every(({ pid, phase }) => pid > 0 && MachinePlan.HOLDS.includes(phase));
  }

  get active() {
    const b = this.builder;
    const launch = b.admin() && b.trainLaunch();
    return launch && b.assembly.current === this.lock && b.trainNode()?.id === launch.host
      && new DraftTrain(b, launch).key === this.key && !b.plan?.busy;
  }

  async body(configure) {
    const build = (await configure(this.launch))?.build;
    if (!this.validStops) throw new Error(t("trainReload"));
    if (!build) return null;
    this.ownLine = build.row?.ownLine === true && OwnLine.of(build.aliases?.row)?.starts;
    const source = this.base ? build.placed(this.base) : build;
    // An engine that starts by its own line has no parts, and its train says so of the build itself, not of a move (`unsupported`).
    const move = this.ownLine ? null : this.move;
    const { config, values, engineId } = source.laid(move ? {} : this.fields);
    return { hostId: this.launch.host, train: true, config, ...(values ? { values } : {}), engineId,
      ...(this.stops ? { evict: this.stops } : {}),
      ...(move ? { placement: move } : {}) };
  }

  async open(editor) {
    const stamp = ++editor.serial;
    editor.pending = true;
    if (this.planned && this.builder.plan.forecast) this.measured(null, true);
    editor.failure = "";
    editor.draw();
    try {
      const body = await this.body(editor.config);
      if (stamp !== editor.serial || !this.active) return;
      if (!body?.engineId) throw new Error(t("trainNeedsId"));
      editor.address = { hostId: body.hostId, train: true };
      editor.initial = body;
      return editor.preview();
    } catch (error) {
      if (stamp === editor.serial) editor.reject(error);
    }
  }

  // Only a reviewed line standing in for an absent registry runner can lack
  // the parts calculator. Older controllers returned this one 400 instead.
  unsupported(editor, body, reply) {
    if (!this.ownLine || this.base || editor.current || editor.draft || body.placement || body.config.trainLayout) return false;
    if (reply?.status === 400 && reply.data?.error === "plan missing parts") return true;
    return reply?.trainUnsupported === body.engineId && reply.needVsBound?.said === "needUnweighed";
  }

  validate(train, initial) {
    if (!Array.isArray(train.memory.cards)) throw new Error(t("trainUnconfirmed"));
    DraftTrain.candidate(train, initial);
  }

  /** The controller's candidate for the build asked about (`asked`) as the page may lay it: whole, and of the same engine ID. What else is no
   *  candidate, and a refusal in its place (`answer`) is thrown as it was said. */
  static candidate(train, asked, answer = null) {
    if (!train && answer?.error) throw answer;
    if (!train?.config || !train.values || typeof train.values !== "object" || Array.isArray(train.values) || train.engineId !== asked.engineId
      || !Array.isArray(train.layout?.cards) || (train.layout.cards.length && train.layout.primary !== train.layout.cards[0])) throw new Error(t("trainUnconfirmed"));
    if (asked.values) return train;
    // The train protocol uses an empty alias map even for a field-based launch.
    // Preserve absence for the assembly match and save. Never discard an actual edit.
    if (Object.keys(train.values).length) throw new Error(t("trainUnconfirmed"));
    train.values = null;
    return train;
  }

  /** A new build as a start would keep it, over the parts applied to it on the train (`from`, null for none): its config, its values where its engine
   *  ID starts from them, its engine ID. */
  static async launchOf(builder, launch, from = null) {
    const filled = await builder.train.config(launch);
    const build = from ? filled?.build?.placed(from) : filled?.build;
    const { config, values, engineId } = build ? build.laid({}) : { config: filled?.config, engineId: launch.engineId };
    return { config, ...(values ? { values } : {}), engineId };
  }

  // Both sides of the start question must still describe the forecast on screen.
  ready(editor, plan) {
    return !!(this.planned && this.active && !plan.dragging && !editor.pending && !editor.refreshing
      && !editor.stale && !editor.failure && !editor.dirty.size && !editor.hover && !editor.draft
      && this.validStops && !plan.checking && plan.start?.starts !== false
      && (editor.unsupported ? plan.unsupported && !plan.train && !plan.trainBase && !plan.forecast
        : editor.current && editor.report === editor.latest && plan.forecast === editor.current.train && plan.trainPlace().verdict !== "none"));
  }

  // A confirmation may outlive the process or its footprint. Ask once more before
  // the first stop, even when the page has not polled the new report yet.
  async verifyStops(editor, plan) {
    if (!editor.ready(plan)) return false;
    if (!plan.evict.length) return true;
    const key = plan.key();
    if (editor.unsupported) await editor.preview();
    else {
      editor.report = null;
      await editor.refresh();
    }
    return editor.local === this && plan.key() === key && editor.ready(plan);
  }

  /** What the controller said of the launch as it is laid (`answer`, null while nobody knows): its forecast, and its word on the start. */
  measured(answer, checking = false, unsupported = false) {
    if (!this.planned || !this.active) return;
    const { plan } = this.builder;
    // Keep the same input key while the reading is pending.
    const state = () => JSON.stringify([plan.key(), plan.trainPlace(), plan.checking, plan.unsupported]);
    const before = state();
    plan.checking = checking;
    plan.unsupported = unsupported;
    plan.forecast = answer?.train ?? null;
    plan.start = answer?.start ?? null;
    if (!plan.dragging && before !== state()) this.builder.redraw();
  }

  apply(train) {
    if (!this.active) return;
    this.builder.plan.applyTrain(this.id, train);
    this.builder.redraw();
  }
}
