// A move on the map has its own target, independent of the saved train's edits.
// Use the same config and alias projection as Start, without saving or starting.
export class PlacePreview {
  constructor(write, draw) {
    Object.assign(this, { write, draw, key: "", answer: null });
  }

  static of(builder, inspection, config) {
    const plan = builder.plan;
    if (!plan?.on || plan.cellId !== (inspection?.id || builder.constructor.KEY)) return null;
    const fields = { ...plan.fields };
    if (inspection) {
      const { server, id } = inspection;
      const build = builder.keptBuild(server, id);
      return build && { fields, build, engineId: server.engineId, cellId: id };
    }
    const launch = builder.assembly.fixed && builder.launch();
    return launch && { launch, fields, engineId: builder.launchAliases()?.number, config };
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
