const GIB = 2 ** 30;

/**
 * The plan on the rack: which cell, what would change in its config, and who would give way. One, as one cell is chosen; held here and
 * not on the page, as the choice is: the board draws the page anew with every change.
 */
export class MachinePlan {
  /** The phases of a build whose process holds memory: a plan of it is a move, and a start of another may stop it. */
  static HOLDS = ["running", "warming", "broken"];

  constructor() {
    this.clear();
  }

  clear() {
    // The cell the plan is for, by its cellId; "" is no plan.
    this.checking = this.unsupported = false;
    this.train = this.trainBase = this.forecast = null;
    // The controller's word on the start of exactly what is laid here (POST /api/cell-ram-plan `start`): {starts, card, ram, refusal}; null while
    // nobody said it. It closes and opens the start, and the figures of the lanes do not.
    this.start = null;
    // Set where «Положить сюда» laid the plan (place-choice.js): `from`, what the build was before the choice — null as its record or its launch
    // is, else the parts applied to it on the train. The next choice and the next drop start from it, or something of the first would stay. `record`:
    // the saved build it was laid over (`recordOf`), null of a new one.
    this.chosen = null;
    this.cellId = "";
    this.destination = "";
    this.how = "";
    this.fields = null;
    this.asks = null;
    this.over = false;
    this.ridesGb = 0;
    this.speed = null;
    this.shares = null;
    // The shares were set by a handle of a lane, one by one: they are what is asked, and not the place they add up to.
    this.hand = false;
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

  /** What another place is weighed and laid over: the parts applied to the build, null for a build as it is saved or picked. */
  get from() { return this.chosen ? this.chosen.from : this.train || this.trainBase; }

  /** The plan for the cell `cellId`: `result` as a move gives it; `evict` the cells that give way, by their cellIds. */
  set(cellId, result, { evict = [], moved = false, target = "", part = null, hand = false } = {}) {
    // Moving the whole card replaces its destination. Keep the last applied parts as input only.
    this.trainBase = this.cellId === String(cellId) ? this.from : null;
    this.checking = this.unsupported = false;
    this.train = this.forecast = this.start = this.chosen = null;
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
    this.hand = !!hand;
    this.evict = (evict || []).map(String);
    this.moved = !!moved;
  }

  /** The controller's own candidate laid: a build with its parts applied on the train, or moved whole by «Положить сюда» (`chosen`, with the word
   *  on its `start`; `moved`: the build runs, and the start stops it first). */
  applyTrain(cellId, train, { moved = false, start = null, chosen = null } = {}) {
    const target = String(train.layout.primary ?? "ram");
    const evict = this.cellId === cellId && this.destination === target ? this.evict : [];
    this.set(cellId, { fields: {}, how: "" }, { target, evict, moved });
    Object.assign(this, { train, start, chosen, trainBase: null });
  }

  /** The launch laid here took `values` (by alias ID) while its lock and its place stayed (issue #703). A start saves the values of the parts
   *  applied, and the next forecast starts from them, so they take the values too; what the forecast said was worked out without them. */
  takes(values) {
    const taken = (train) => (train?.values ? { ...train, values: { ...train.values, ...values } } : train);
    this.train = taken(this.train);
    this.trainBase = taken(this.trainBase);
    if (this.chosen) this.chosen = { ...this.chosen, from: taken(this.chosen.from) };
    this.forecast = this.start = null;
    this.checking = this.unsupported = false;
  }

  /** What is saved of a build, to tell whether somebody saved it anew. */
  static recordOf(server) { return JSON.stringify([server?.slotConfig, server?.slotValues, server?.engineId]); }

  /** The plan is the whole build as it was saved then, and it has been saved anew since: a start would write the old one back. */
  outdated(server) { return !!this.chosen?.record && this.chosen.record !== MachinePlan.recordOf(server); }

  // The map and confirmation use the same physical devices as the wagons. A lower bound
  // (e.g. Basalt's dense weights) is not the total amount the process will reserve.
  // What a card is short of goes to the RAM where the engine puts it there itself (`yields`) and its start is allowed. An engine with a line of its
  // own has a layout and no memory.
  trainPlace() {
    const train = this.forecast || this.train;
    if (!train) return null;
    const { layout, memory = null, ramShortGiB } = train;
    const lanes = layout.cards.map(index => memory?.cards.find(lane => lane.card === index));
    const spilled = lanes.map(lane => (this.start?.starts && layout.yields ? Math.max(0, lane?.shortGiB || 0) : 0)), over = spilled.reduce((sum, gib) => sum + gib, 0);
    const cards = layout.cards.map((index, i) => ({
      index: String(index), gb: Number.isFinite(lanes[i]?.totalBytes) ? lanes[i].totalBytes / GIB - spilled[i] : null,
    }));
    const short = ramShortGiB > 0 || !!memory?.cards.some(lane => lane.shortGiB > 0);
    const ramGb = Number.isFinite(memory?.ramWeightsBytes) ? memory.ramWeightsBytes / GIB + over : null;
    const unknown = !Number.isFinite(ramShortGiB) || lanes.some(lane =>
      !Number.isFinite(lane?.totalBytes) || !Number.isFinite(lane.freeMiB) || !Number.isFinite(lane.shortGiB));
    const refused = this.start ? !this.start.starts : short;
    // Layers dealt out by hand may be more than the card has free: the start is allowed, and nobody promises that they fit.
    const verdict = this.checking ? "unknown" : refused ? "none" : unknown || (short && !over) ? "unknown"
      : over > 0 ? "spill" : cards.length > 1 ? "cards" : cards.length ? "card" : "ram";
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
    this.train = this.trainBase = this.forecast = this.start = this.chosen = null;
    this.cellId = String(cellId);
  }

  /** What is held now, to go back to when a drag is let go nowhere. */
  snapshot() {
    return { checking: this.checking, unsupported: this.unsupported, forecast: this.forecast, train: this.train, trainBase: this.trainBase, start: this.start, chosen: this.chosen, cellId: this.cellId, destination: this.destination, how: this.how, fields: this.fields, asks: this.asks, over: this.over, ridesGb: this.ridesGb, speed: this.speed, shares: this.shares, hand: this.hand, evict: this.evict, moved: this.moved, part: this.part };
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
    const holds = MachinePlan.HOLDS.includes(phaseOf(server));
    if (holds !== this.moved) return false;
    return this.evict.every((cellId) => of(cellId) && MachinePlan.HOLDS.includes(phaseOf(of(cellId))));
  }
}
