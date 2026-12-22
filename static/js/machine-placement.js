const GIB = 2 ** 30;

/**
 * The plan on the rack: which cell, what would change in its config, and who would give way. One, as one cell is chosen; held here and
 * not on the page, as the choice is: the board draws the page anew with every change.
 */
export class MachinePlan {
  constructor() {
    this.clear();
  }

  clear() {
    // The cell the plan is for, by its cellId; "" is no plan.
    this.checking = this.unsupported = false;
    this.train = this.trainBase = this.forecast = null;
    this.cellId = "";
    this.destination = "";
    this.how = "";
    this.fields = null;
    this.asks = null;
    this.over = false;
    this.ridesGb = 0;
    this.speed = null;
    this.shares = null;
    this.evict = [];
    this.moved = false;
    this.dragging = false;
    this.drop = "";
    this.dropOk = true;
    // While a drag lasts: whether the cell in hand may lie on each lane, by its id ("0", "1", "ram") — MachineDrag.targetsOf.
    this.targets = null;
    // While a part of an assembly's model is carried (issue #504): what each lane says of it, by the lane's id — the cards, "ram", the shelves
    // ("shelf:cache") — {tone, words, title, star} (part-places.js PartCarry.says); null for an assembly in hand and between two drags.
    this.says = null;
    // The part a plan moves (part-places.js PartCarry.planned: {kind, target, where, to, goes, words}): the plan is the assembly's own, with the
    // fields the controller says the drop writes, and this says what it is in the Place node's line and in the part's row; null for a plan
    // that lays the assembly itself.
    this.part = null;
    this.busy = false;
    this.room = null;
  }

  get on() {
    return this.cellId !== "" && !!this.fields;
  }

  /** The plan for the cell `cellId`: `result` as a move gives it; `evict` the cells that give way, by their cellIds. */
  set(cellId, result, { evict = [], moved = false, target = "", part = null } = {}) {
    // Moving the whole card replaces its destination. Keep the last applied parts as input only.
    this.trainBase = this.cellId === String(cellId) ? this.train || this.trainBase : null;
    this.checking = this.unsupported = false;
    this.train = this.forecast = null;
    this.cellId = String(cellId);
    this.destination = String(target);
    this.part = part;
    this.how = result.how;
    this.fields = result.fields;
    this.asks = result.asks ?? null;
    this.over = !!result.over;
    this.ridesGb = Number(result.ridesGb) || 0;
    this.speed = result.speed ?? null;
    this.shares = result.shares ?? null;
    this.evict = (evict || []).map(String);
    this.moved = !!moved;
  }

  applyTrain(cellId, train) {
    const target = String(train.layout.primary ?? "ram");
    const evict = this.cellId === cellId && this.destination === target ? this.evict : [];
    this.set(cellId, { fields: {}, how: "" }, { target, evict });
    this.train = train;
    this.trainBase = null;
  }

  /** The launch laid here took `values` (by alias ID) while its lock and its place stayed (issue #703). A start saves the values of the parts
   *  applied, and the next forecast starts from them, so they take the values too; what the forecast said was worked out without them. */
  takes(values) {
    const taken = (train) => (train?.values ? { ...train, values: { ...train.values, ...values } } : train);
    this.train = taken(this.train);
    this.trainBase = taken(this.trainBase);
    this.forecast = null;
    this.checking = this.unsupported = false;
  }

  // The map and confirmation use the same physical devices as the wagons. A lower bound
  // (e.g. Basalt's dense weights) is not the total amount the process will reserve.
  trainPlace() {
    const train = this.forecast || this.train;
    if (!train) return null;
    const { layout, memory, ramShortGiB } = train;
    const lanes = layout.cards.map(index => memory.cards.find(lane => lane.card === index));
    const cards = layout.cards.map((index, i) => ({
      index: String(index), gb: Number.isFinite(lanes[i]?.totalBytes) ? lanes[i].totalBytes / GIB : null,
    }));
    const short = ramShortGiB > 0 || memory.cards.some(lane => lane.shortGiB > 0);
    const ramGb = Number.isFinite(memory.ramWeightsBytes) ? memory.ramWeightsBytes / GIB : null;
    const unknown = !Number.isFinite(ramShortGiB) || lanes.some(lane =>
      !Number.isFinite(lane?.totalBytes) || !Number.isFinite(lane.freeMiB) || !Number.isFinite(lane.shortGiB));
    const verdict = this.checking ? "unknown" : short ? "none" : unknown ? "unknown"
      : cards.length > 1 ? "cards" : cards.length ? "card" : "ram";
    return { cards, ramGb, verdict, needGb: null };
  }

  // A checked candidate already contains the map edits, including their alias projections.
  get launchFields() { return this.forecast || this.train ? {} : this.fields; }

  /** A start takes it: `room` is the machine as the operator was shown it, what the map keeps drawing it on until it is over. A stop
   *  reaches the topology before the cards' next reading does, and a plan redrawn in between promised 34.8 GB of RAM instead of 6.8. */
  begin(room = null) {
    this.busy = true;
    this.room = room;
  }

  /** The start did not get through: the plan is the operator's again. */
  end() {
    this.busy = false;
    this.room = null;
  }

  /** Those that were to give way have let go: a start that fails from here on leaves a plan for a cell that stands. */
  letGone() {
    this.evict = [];
    this.moved = false;
  }

  /** The launch the plan was laid for is a cell now, made by the start's save (MachinePlanStart): the plan is that cell's from here on, so a
   *  start that fails after it leaves the plan on the cell that stands, and a second Start starts it instead of making another. */
  becomes(cellId) {
    this.checking = this.unsupported = false;
    this.train = this.trainBase = this.forecast = null;
    this.cellId = String(cellId);
  }

  /** What is held now, to go back to when a drag is let go nowhere. */
  snapshot() {
    return { checking: this.checking, unsupported: this.unsupported, forecast: this.forecast, train: this.train, trainBase: this.trainBase, cellId: this.cellId, destination: this.destination, how: this.how, fields: this.fields, asks: this.asks, over: this.over, ridesGb: this.ridesGb, speed: this.speed, shares: this.shares, evict: this.evict, moved: this.moved, part: this.part };
  }

  restore(saved) {
    Object.assign(this, saved);
  }

  /** The cells that would have let go when it starts, by their cellIds. */
  leaving() {
    return this.on ? [...this.evict, ...(this.moved ? [this.cellId] : [])] : [];
  }

  /** The builder's facts of the planned cell, as the plan would have them. */
  facts(facts = {}) {
    return { ...facts, how: this.how || facts.how, fields: { ...facts.fields, ...Object.fromEntries(Object.entries(this.fields || {}).filter(([k]) => k in (facts.fields || {}))) },
             // On a different card the same percentage reserves a different amount, even when the move is refused.
             ...(this.asks && facts.share ? { bytes: this.asks.reduce((sum, ask) => sum + ask.mib, 0) * 2 ** 20 } : {}),
             ...(this.asks ? { asks: this.asks, over: this.over, ridesGb: this.ridesGb, speed: this.speed } : {}) };
  }

  /** What a start would change in the config it has, as "KEY=value": the words of the panel. */
  changes(config = {}) {
    return Object.entries(this.fields || {}).filter(([key, value]) => String(config[key] ?? "") !== String(value))
      .map(([key, value]) => `${key}=${String(value).replace(/\n/g, " ") || '""'}`);
  }

  /** What differs from another drawing, for whoever redraws only when it must. */
  key(withForecast = true) {
    const checked = withForecast && this.forecast;
    return this.on ? JSON.stringify([this.cellId, this.destination, this.how, this.fields, this.evict, this.moved,
      withForecast && this.busy, this.part?.kind || "", this.train, this.trainBase, checked?.config, checked?.values, checked?.engineId]) : "";
  }

  /** Whether the plan still means anything on this machine: a stopped cell to start, or a running one to move, and those that are to
   *  give way still there. While a start carries it out it is the start's. `launch` is the launch being built on the page (machine-build.js,
   *  MachineBuild.server): no cell of the machine yet, standing under the builder's key, planned as one. */
  validFor(node, phaseOf = (s) => String(s?.phase || ""), launch = null) {
    if (!this.on || this.busy) return this.on;
    const of = (cellId) => (node?.servers || []).find((s) => String(s.cellId) === String(cellId))
      || (launch && String(launch.cellId) === String(cellId) ? launch : undefined);
    const server = of(this.cellId);
    if (!server) return false;
    const holds = ["running", "warming", "broken"].includes(phaseOf(server));
    if (holds !== this.moved) return false;
    return this.evict.every((cellId) => of(cellId) && ["running", "warming", "broken"].includes(phaseOf(of(cellId))));
  }
}
