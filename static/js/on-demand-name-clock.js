/** One clock per page. Keep the last face by assembly so a redraw during a drag or a hover can keep the same words in sight. */
export class OnDemandNameClock {
  static NAME_MS = 6000;
  static CYCLE_MS = 9000;
  static pages = new WeakMap();

  static of(doc) {
    if (!this.pages.has(doc)) this.pages.set(doc, new OnDemandNameClock(doc));
    return this.pages.get(doc);
  }

  static phase(now) {
    return now % this.CYCLE_MS < this.NAME_MS ? "name" : "status";
  }

  constructor(doc) {
    this.doc = doc;
    this.phases = new Map();
    this.timer = null;
  }

  initial(id, now) {
    this.schedule(now);
    const phase = this.phases.get(id) ?? OnDemandNameClock.phase(now);
    this.phases.set(id, phase);
    return phase;
  }

  blocked() {
    return this.doc.documentElement?.classList?.contains("machine-dragging")
      || !!this.doc.querySelector('[data-t="on-demand-list-menu"] > .ui-menu-list:not([hidden]), .on-demand-list-panel');
  }

  static show(el, phase) {
    if (el.dataset.odListPhase === phase) return false;
    el.dataset.odListPhase = phase;
    return true;
  }

  cycle(el, phase, blocked) {
    const { odListWhy, odListPhase } = el.dataset;
    const held = blocked || el.closest(".ui-legend-row")?.matches(":hover, :focus-visible");
    const shown = held ? this.phases.get(odListWhy) ?? odListPhase : phase;
    this.phases.set(odListWhy, shown);
    return OnDemandNameClock.show(el, shown);
  }

  paint(el, mode, now) {
    if (mode !== "cycle") {
      this.phases.delete(el.dataset.odListWhy);
      return OnDemandNameClock.show(el, mode);
    }
    const phase = OnDemandNameClock.phase(now);
    const wrote = this.cycle(el, phase, this.blocked());
    this.schedule(now, el.dataset.odListPhase !== phase);
    return wrote;
  }

  /** Wake at the next change. While a face is held past it, check for release without waiting out the next phase. */
  schedule(now, held = false) {
    if (this.timer !== null || !this.doc.defaultView) return;
    const { NAME_MS, CYCLE_MS } = OnDemandNameClock;
    const elapsed = now % CYCLE_MS;
    const untilChange = (elapsed < NAME_MS ? NAME_MS : CYCLE_MS) - elapsed;
    this.timer = this.doc.defaultView.setTimeout(() => this.tick(), held ? Math.min(untilChange, 100) : untilChange);
  }

  tick(now = Date.now()) {
    this.timer = null;
    const names = this.doc.querySelectorAll('[data-od-list-mode="cycle"]');
    const shown = new Set();
    const phase = OnDemandNameClock.phase(now);
    const blocked = this.blocked();
    let held = false;
    for (const el of names) {
      this.cycle(el, phase, blocked);
      shown.add(el.dataset.odListWhy);
      held ||= el.dataset.odListPhase !== phase;
    }
    for (const id of this.phases.keys()) if (!shown.has(id)) this.phases.delete(id);
    if (names.length) this.schedule(now, held);
  }
}
