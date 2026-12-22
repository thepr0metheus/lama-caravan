import { OwnLine } from "./own-line.js";
import { t } from "./i18n.js";

// A move on the map has its own target, independent of the saved train's edits.
// Use the same config and alias projection as Start, without saving or starting.
export class PlacePreview {
  constructor(write, draw) {
    Object.assign(this, { write, draw, key: "", answer: null });
  }

  static of(builder, inspection) {
    const { plan } = builder;
    const { server, id } = inspection;
    if (!plan?.on || plan.cellId !== id) return null;
    const build = builder.keptBuild(server, id);
    return build && { fields: { ...plan.fields }, build, engineId: server.engineId, cellId: id };
  }

  get stale() { return !!this.answer && !!this.pending; }

  mount(target, hostId, report) {
    const key = target ? JSON.stringify([hostId, target.launch, target.fields, target.engineId, target.cellId,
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
    this.pending.controller.abort();
    this.pending = null;
  }

  async ask() {
    const { target, hostId, report } = this;
    const controller = new AbortController();
    const request = this.pending = { controller, report };
    request.timer = setTimeout(() => {
      controller.abort();
      this.finish(request, null);
    }, 15000);
    let answer;
    try {
      const { launch, fields, engineId, cellId } = target;
      const build = target.build || (await target.config(launch))?.build;
      if (this.pending !== request) return;
      if (build) {
        const { config, values } = build.laid(fields);
        answer = await this.write("/api/cell-ram-plan", { hostId, train: true, config,
          ...(values ? { values } : {}), ...(engineId ? { engineId } : {}), ...(cellId ? { cellId } : {}) }, controller.signal);
      }
    } catch {
      // Fall back to the map. The next poll can retry even if its measurements are unchanged.
      answer = null;
    }
    this.finish(request, answer);
  }

  finish(request, answer) {
    if (this.pending !== request) return;
    clearTimeout(request.timer);
    this.pending = null;
    this.answer = answer?.train?.layout && answer.train.memory ? answer : null;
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
    // A single-device drop after Apply must move the model with its companions.
    // Replaying map defaults over a placed pair would leave its old split in values.
    if (this.planned && plan.trainBase && !plan.shares && !plan.asks) {
      if (plan.destination === "ram") this.move = { kind: "model", place: "ram" };
      else if (/^\d+$/.test(plan.destination)) this.move = { kind: "model", cards: [Number(plan.destination)] };
    }
    this.evict = this.planned ? this.occupants() : [];
    this.suggested = builder.drawn.estimate?.place?.cards?.[0]?.index;
    this.key = JSON.stringify([launch, builder.round, this.planned && plan.key(false), this.evict]);
    this.lock = builder.assembly.current;
  }

  occupants() {
    const node = this.builder.trainNode();
    return this.builder.plan.evict.map(cellId => {
      const row = node?.servers?.find(s => String(s.cellId) === cellId);
      return { cellId, pid: row?.pid, phase: row?.phase || row?.status?.phase };
    });
  }

  /** The assemblies this start stops, as the controller is asked about them. Null: none. */
  get stops() { return this.evict.length ? this.evict.map(({ cellId, pid }) => ({ cellId, pid })) : null; }

  // Applying on another primary drops the stops. Price every gesture on that same basis.
  keepsStops(placement, answer) {
    const primary = placement.kind === "model" ? placement.cards?.[0] : answer?.train.layout.primary;
    return String(primary ?? "ram") === this.builder.plan.destination;
  }

  get validStops() {
    return this.evict.every(({ pid, phase }) => pid > 0 && ["running", "warming", "broken"].includes(phase));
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
    const { config, values, engineId } = source.laid(this.move ? {} : this.fields);
    return { hostId: this.launch.host, train: true, config, ...(values ? { values } : {}), engineId,
      ...(this.stops ? { evict: this.stops } : {}),
      ...(this.move ? { placement: this.move } : {}) };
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
    if (!train.config || !train.values || typeof train.values !== "object" || Array.isArray(train.values) || train.engineId !== initial.engineId
      || !Array.isArray(train.layout.cards) || !Array.isArray(train.memory.cards)
      || (train.layout.cards.length && train.layout.primary !== train.layout.cards[0])) throw new Error(t("trainUnconfirmed"));
    // The train protocol uses an empty alias map even for a field-based launch.
    // Preserve absence for the assembly match and save. Never discard an actual edit.
    if (!initial.values) {
      if (Object.keys(train.values).length) throw new Error(t("trainUnconfirmed"));
      train.values = null;
    }
  }

  // Both sides of the start question must still describe the forecast on screen.
  ready(editor, plan) {
    return !!(this.planned && this.active && !plan.dragging && !editor.pending && !editor.refreshing
      && !editor.stale && !editor.failure && !editor.dirty.size && !editor.hover && !editor.draft
      && this.validStops && !plan.checking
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

  measured(train, checking = false, unsupported = false) {
    if (!this.planned || !this.active) return;
    const { plan } = this.builder;
    // Keep the same input key while the reading is pending.
    const state = () => JSON.stringify([plan.key(), plan.trainPlace(), plan.checking, plan.unsupported]);
    const before = state();
    plan.checking = checking;
    plan.unsupported = unsupported;
    plan.forecast = train;
    if (!plan.dragging && before !== state()) this.builder.redraw();
  }

  apply(train) {
    if (!this.active) return;
    this.builder.plan.applyTrain(this.id, train);
    this.builder.redraw();
  }
}
