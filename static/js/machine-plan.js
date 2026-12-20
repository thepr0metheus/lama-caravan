// What the operator lays out on a machine's rack before it happens (the owner's choice К1, 2026-10-31: "drag a model onto a video
// card or elsewhere to start it and say where; divide it between the cards by dragging"). A model dropped on a lane, or a handle moved,
// is a plan: the rack draws it dashed where it would lie, by the same rules the cell's window draws by (machine-head.js CellFit), and
// nothing on the machine changes until Start. The plan is the fields of the cell's config it would change; a start saves them and
// starts the cell, stopping first what has to give way.
//
// Decisions apart from effects: MachineRoom, RackShares and the moves are rules on values; MachinePlan is the state; MachineDrag reads
// the pointer; MachinePlanStart talks to the controller, with everything it needs handed in.
//
// A cell is known here by its own name, `cellId` (the topology's `servers[].cellId`), and by nothing else: it holds a port only while it
// runs, and the page shows none. The launch being built under the map (machine-build.js) is no cell yet and has no cellId: it is planned
// under the builder's own key (MachineBuild.KEY) until its Start makes the cell.
import { MachineDrawer } from "./machine-drawer.js";
import { t } from "./i18n.js";
import { LlamaMemory } from "./cell-plan.js";
import { AliasRoles } from "./alias-roles.js";
import { PlannedBuild } from "./build-values.js";
import { CardPin, CardRoom, ComputeFields, GpuSelection, LaunchThreads, PlacementPlan } from "./placement.js";

const GIB = 2 ** 30;

/**
 * A cell's own piece of the machine's RAM, by the one rule the RAM's lane (machine-head.js MachineMap.ram), a row's size, a stop's record
 * (cell-stop.js) and a plan's room go by: a cell on a card maps its model file, and its processes' RSS counts those pages, which the
 * machine's "used" (MemTotal − MemAvailable) does not — so only a cell on no card, or one whose runner keeps a share of its weights in RAM
 * (the registry's keepsRam: Strata, Basalt, vLLM's offload, InferSSD's expert cache), has one, and it is its RSS. The rule stood in three
 * places; an RSS nobody said is no zero and no part of the system's — the piece is there, its size is not known (issue #138: InferSSD's
 * 50.6 GB, which its window said, were drawn as the system's).
 */
export class CellRam {
  /** {own, gb}: whether `server` has a piece of the RAM of its own, and its size, GB — null where nobody said it. A stop under way says it
   *  itself (cell-stop.js CellStop.over): its piece is the RAM it held when it was asked to stop (`stopping.places`), what is left of it
   *  `ramBytes` (0 once freed) — its cards letting it go makes no RSS its own. `keepsRam` (row) → whether its runner keeps weights in RAM. */
  static of(server, keepsRam = () => false) {
    const bytes = CardRoom.said(server?.ramBytes);
    const gb = bytes === null ? null : bytes / GIB;
    if (server?.stopping) return (server.stopping.places || []).some((place) => place?.ram) ? { own: true, gb } : { own: false, gb: null };
    const onCard = Object.values(server?.gpuMem || {}).some((mib) => CardRoom.said(mib) > 0);
    return onCard && !keepsRam(server) ? { own: false, gb: null } : { own: true, gb };
  }

  /** Nothing of this cell lies on the RAM's lane, and there is nothing to say about it. */
  static NONE = { piece: false, gb: null, service: false };

  /** What the RAM's lane and the map draw as this cell's: `{piece, gb, service}` — whether it lies on the lane at all, its size (null where
   *  nobody said it: named under the lane, never a 0, never the system's), and whether it is drawn hatched, as RAM that is not weights.
   *  Where `of` gives a cell a piece of its own, that piece is what lies there, solid. Where it gives none — a cell lying on a card whose
   *  runner keeps no weights there — what its processes hold is none of them: its weights are on the card, and the RAM is its files, its cache,
   *  its buffers (issue #175, the owner: «есть инфа же что "сколько еще каких то файлов" модель какими то служебными что ли держит и в RAM
   *  хотя все веса на видеокарте… значит тогда вверху и на схеме — можно часть заштрихованной памяти на RAM помечать»). It was drawn as the
   *  system's, and the same cell's window said «RAM 2.9G держит сейчас».
   *  `of` keeps its answer for what a start counts on (MachineRoom.without, cell-stop.js): the RSS of a cell on a card counts pages the
   *  machine can take back without that cell stopping, so a plan does not promise itself that RAM yet — the lane says whose it is, the room
   *  a plan lays on stays what `of` says it is, and the difference is this sentence. */
  static lane(server, keepsRam = () => false) {
    const own = CellRam.of(server, keepsRam);
    if (own.own) return { piece: true, gb: own.gb, service: false };
    if (server?.stopping) return CellRam.NONE;  // a stop that held no RAM in its record (cell-stop.js): its cards letting go makes no RSS its own
    const bytes = CardRoom.said(server?.ramBytes);
    return { piece: true, gb: bytes === null ? null : bytes / GIB, service: true };
  }
}

/** The machine as a start would find it. */
export class MachineRoom {
  /** A copy of the machine with the cells `cellIds` gone: what they hold on its cards and in its RAM is free, and they are marked
   *  `leaving` for whoever draws it. Only a cell's own piece of the RAM goes back (CellRam): the rule the RAM's lane draws by. A piece whose
   *  size nobody said gives back none the plan could count on — the room it lays on is then the least there will be. */
  static without(node, cellIds = [], keepsRam = () => false) {
    const gone = new Set((cellIds || []).map(String));
    if (!gone.size) return node;
    const leaving = (node?.servers || []).filter((s) => gone.has(String(s.cellId)));
    const gpus = (node?.gpus || []).map((g) => {
      const mib = leaving.reduce((sum, s) => sum + (CardRoom.said(s.gpuMem?.[String(g.index)]) || 0), 0);
      if (!(mib > 0)) return g;
      const used = CardRoom.said(g.memoryUsedMiB);
      const free = CardRoom.said(g.memoryFreeMiB);
      return { ...g, ...(used === null ? {} : { memoryUsedMiB: Math.max(0, used - mib) }), ...(free === null ? {} : { memoryFreeMiB: free + mib }) };
    });
    const ram = node?.cpu?.ram;
    const used = CardRoom.said(ram?.usedGb);
    const back = leaving.reduce((sum, s) => {
      const ram = CellRam.of(s, keepsRam);
      return sum + (ram.own && ram.gb > 0 ? ram.gb : 0);
    }, 0);
    return { ...node, gpus,
      ...(ram && used !== null ? { cpu: { ...node.cpu, ram: { ...ram, usedGb: Math.max(0, used - back) } } } : {}),
      servers: (node?.servers || []).map((s) => (gone.has(String(s.cellId)) ? { ...s, leaving: true } : s)) };
  }

  /** What a start has to lay itself on: {cards: [{index, freeGb, ceilingGb}], all, ramFreeGb, cores}; a card nobody measured has no
   *  room to lay anything on, and a RAM nobody measured is null, not nothing. */
  static of(node) {
    const cards = (node?.gpus || []).map((g) => {
      const free = CardRoom.freeMiB(g);
      const freeGb = free === null ? 0 : free / 1024;
      return { index: Number(g.index), freeGb, ceilingGb: PlacementPlan.ceiling({ freeGb }) };
    }).sort((a, b) => a.index - b.index);
    const ram = node?.cpu?.ram || {};
    const total = CardRoom.said(ram.totalGb);
    const used = CardRoom.said(ram.usedGb);
    return { cards, all: cards.map((c) => c.index), ramFreeGb: total && used !== null ? Math.max(0, total - used) : null,
             cores: ComputeFields.cores(node?.cpu) };
  }

  /** Less room than this on a card, GB, is none: a crumb of a model on a nearly full card holds no layer and only names the card. */
  static LEAST_GB = 0.5;

  /** The room of each place by its id, the cards in their order and the RAM last. */
  static rooms(room) {
    return { ids: [...room.cards.map((c) => String(c.index)), "ram"],
             of: Object.fromEntries([...room.cards.map((c) => [String(c.index), c.ceilingGb >= MachineRoom.LEAST_GB ? c.ceilingGb : 0]), ["ram", room.ramFreeGb ?? 0]]) };
  }
}

/** How much of a model each place holds, GB, as the operator asks it: {"0": 22, "1": 28, ram: 14}. */
export class RackShares {
  /** Dropped on `first`: as much as it holds, the rest over the other cards in their order, what is left in RAM. */
  static dropped(needGb, first, rooms) {
    const shares = Object.fromEntries(rooms.ids.map((id) => [id, 0]));
    let left = Number(needGb) || 0;
    for (const id of [first, ...rooms.ids.filter((k) => k !== first)]) {
      const take = Math.min(left, rooms.of[id] || 0);
      shares[id] = take;
      left -= take;
    }
    return shares;
  }

  /** `id` asked to hold `want`; the rest of the model moves to keep the whole. More here comes first from RAM, then from the last card
   *  in use; less here goes first to the cards in use, then to RAM, and only then to a card not in use. Nothing goes past a place's
   *  room, and a place cannot be left holding less than what the others have no room for. */
  static set(shares, id, want, rooms) {
    const p = Object.fromEntries(rooms.ids.map((k) => [k, Number(shares?.[k]) || 0]));
    const whole = rooms.ids.reduce((sum, k) => sum + p[k], 0);
    const others = rooms.ids.filter((k) => k !== id);
    const elsewhere = others.reduce((sum, k) => sum + (rooms.of[k] || 0), 0);
    const next = Math.min(rooms.of[id] || 0, whole, Math.max(whole - elsewhere, 0, Number(want) || 0));
    let delta = next - p[id];
    p[id] = next;
    if (delta > 0) {
      for (const k of [...others.filter((o) => o === "ram"), ...others.filter((o) => o !== "ram").reverse()]) {
        const take = Math.min(delta, p[k]);
        p[k] -= take;
        delta -= take;
      }
    } else if (delta < 0) {
      let give = -delta;
      const cards = others.filter((o) => o !== "ram");
      for (const k of [...cards.filter((o) => p[o] > 0), ...others.filter((o) => o === "ram"), ...cards.filter((o) => !(p[o] > 0))]) {
        const put = Math.min(give, Math.max(0, (rooms.of[k] || 0) - p[k]));
        p[k] += put;
        give -= put;
      }
    }
    return p;
  }

  /** The cards that hold something, by index, ascending. */
  static cards(shares) {
    return Object.keys(shares || {}).filter((k) => k !== "ram" && shares[k] > 0).map(Number).sort((a, b) => a - b);
  }
}

/**
 * How a cell's config says where it lies, a kind per family of runners (the board's builder names it: facts.family).
 * `to(target, room)` lays it on a card (its index as text) or in "ram": {how, fields, shares?, asks?}, or {refused: a word's key, holes?: what
 * the word names} when it cannot lie there. `how` is the way CellFit then draws it by, `fields` what changes in its config.
 */
export class CellMove {
  /** Whether a share of a place can be set by a handle. */
  sizable = false;

  /** Whether the place `id` (a card's index, or "ram") has such a share. */
  canSet() {
    return true;
  }

  static of(facts = {}) {
    const Move = { llama: LlamaMove, pinned: PinnedMove, share: ShareMove }[facts?.family] || CellMove;
    return new Move(facts || {});
  }

  constructor(facts = {}) {
    this.facts = facts;
  }

  field(key) {
    return String(this.facts.fields?.[key] ?? "");
  }

  get needGb() {
    const bytes = CardRoom.said(this.facts.bytes);
    return bytes > 0 ? bytes / GIB : null;
  }

  /** A cell whose place is not the caravan's to set: an engine's. */
  to() {
    return { refused: "machineMoveFixed" };
  }
}

/** llama.cpp: DEVICE names its cards and --fit-target how much it may take of each; the rest stays in RAM, computed by the processor. */
class LlamaMove extends CellMove {
  sizable = true;

  get expertPlacement() {
    return { nCpuMoe: this.field("N_CPU_MOE"), cpuMoe: this.field("CPU_MOE") };
  }

  get manualExperts() {
    const { all, count } = LlamaMemory.expertOverride(this.expertPlacement);
    return all || count > 0;
  }

  get needGb() {
    const total = super.needGb;
    const model = this.facts.model;
    if (!this.manualExperts || total === null || !model) return total;
    const experts = LlamaMemory.expertMiB({
      blockCount: model.layers, expertCount: model.experts, partSizes: { [AliasRoles.EXPERT_LAYERS_IN_RAM]: model.expertsGb == null ? null : model.expertsGb * GIB },
    }, this.expertPlacement);
    return experts === null ? null : Math.max(0, total - experts / 1024);
  }

  to(target, room) {
    if (target === "ram") return { how: "ram", fields: { ...ComputeFields.cpu(room.cores), FIT_TARGET: "" }, shares: null };
    const card = room.cards.find((c) => String(c.index) === String(target));
    if (!card) return { refused: "machineMoveFixed" };
    const need = this.needGb;
    // Its size not known, or it fits this card: this card alone.
    if (!(need > card.ceilingGb)) return this.laid({ [String(card.index)]: need || card.ceilingGb }, room);
    return this.laid(RackShares.dropped(need, String(card.index), MachineRoom.rooms(room)), room);
  }

  /** The shares as fields. The limit of a card is its share and a layer more, so the cards together hold the whole model: llama.cpp
   *  deals whole layers, from the last card back, and a limit cut to the gigabyte would leave a layer in RAM nobody asked for. A share
   *  asked of the RAM has no such slack on the cards: that much stays there. */
  laid(shares, room) {
    const m = this.facts.model;
    const kvField = AliasRoles.LLAMA_FIELDS[AliasRoles.KV_OFFLOAD];
    const kvOn = this.field(kvField) !== "0";
    const per = m && m.layers > 0 ? (m.weightsGb + (kvOn ? m.kvGb : 0)) / m.layers : 0;
    const slack = Number(shares.ram) > 0 ? 0 : per;
    const picked = RackShares.cards(shares);
    if (!picked.length) return this.to("ram", room);
    const cards = picked.map((index) => room.cards.find((c) => c.index === index));
    const limits = cards.map((c) => Math.min(c.ceilingGb, Number(shares[String(c.index)]) + slack));
    const tensor = this.facts.mode === "tensor" && cards.length > 1;
    const plan = new PlacementPlan({ model: m || {}, cards: cards.map((c) => ({ index: c.index, freeGb: c.freeGb })), limits, mode: tensor ? "tensor" : "layer",
                                     kvOnCards: kvOn, ramFreeGb: room.ramFreeGb, cores: room.cores });
    const fields = m ? plan.fields() : { [kvField]: kvOn ? "1" : "0", N_CPU_MOE: "", CPU_MOE: "0", FIT: "1", SPLIT_MODE: cards.length > 1 ? "layer" : "",
                                         TENSOR_SPLIT: "", FIT_TARGET: plan.margins().join(",") };
    // The rack can change cards without replacing an explicit expert placement with engine auto-fit.
    if (this.manualExperts) {
      fields.N_CPU_MOE = this.field("N_CPU_MOE");
      fields.CPU_MOE = this.field("CPU_MOE");
      fields.FIT = "0";
      fields.FIT_TARGET = "";
      fields.SPLIT_MODE = cards.length > 1 ? "layer" : "";
      fields.TENSOR_SPLIT = cards.length > 1 ? limits.map(PlacementPlan.decimal).join(",") : "";
      fields[LaunchThreads.PLACE] = String(room.cores);
    }
    return { how: m ? "plan" : "spread", shares, fields: { ...ComputeFields.cards(picked, room.all), ...fields } };
  }

  /** The shares set by hand: `id` asked to hold `want`, from what is planned now. */
  share(shares, id, want, room) {
    return this.laid(RackShares.set(shares, id, want, MachineRoom.rooms(room)), room);
  }
}

/** A server that loads onto one card, or computes on the processor: its ENV says which. */
class PinnedMove extends CellMove {
  to(target) {
    const env = this.field("ENV");
    if (target === "ram") {
      return this.facts.cpuOk ? { how: "ram", fields: { ENV: CardPin.offCards(env) } } : { refused: "machineMoveNeedsCard" };
    }
    if (this.facts.gpuOk === false) return { refused: "machineMoveCpuOnly" };
    if (this.facts.deviceField) return { how: "free", fields: { [this.facts.deviceField]: GpuSelection.field([target]) } };
    return { how: this.facts.onCard || "card", fields: { ENV: CardPin.onCard(env, target) } };
  }
}

/** An engine that takes a share of each card it uses (its registry row's `vramPlan.share`: vLLM's, and any engine linked so, issue #417): its
 *  ENV pins its card and it asks a share of it. Its fields are the ones its row carries each meaning in (`facts.share.fields`, memory.js
 *  CardShare): the weights it leaves in RAM go in its own field of them, and an engine whose row has none has no handle and leaves nothing
 *  there. A start over several cards takes them in order: that is its window's to set. */
class ShareMove extends CellMove {
  constructor(facts) {
    super(facts);
    const share = facts?.share || {};
    this.engine = String(share.engine || "");
    this.fields = share.fields || {};
    // Its field of the weights in RAM, "" where its row carries none.
    this.offload = String(this.fields.offload || "");
    this.sizable = !facts?.parallel && !!facts?.asksFor && !!this.offload;
  }

  /** The card's share is its own field (vLLM's GPU_MEMORY_UTILIZATION), which is no handle's to set; what a handle sets is what stays in RAM. */
  canSet(id) {
    return id === "ram";
  }

  laid(fields) {
    const at = this.facts.asksFor?.(fields);
    return { how: "asks", fields, asks: at?.asks ?? [], over: !!at?.over, ridesGb: at?.ridesGb ?? 0, speed: at?.speed ?? null };
  }

  /** The fields a start with `gb` of its weights in RAM writes: the pin, and its field of them where its row carries one. */
  fieldsAt(env, gb) {
    return this.offload ? { ENV: env, [this.offload]: gb > 0 ? String(gb) : "" } : { ENV: env };
  }

  /** On a card. Weights its share does not hold stay in RAM and come to it for every pass: that is how they run at all, and the plan says
   *  so before anything starts. What the operator left there stays, however large the card. An engine with no field of them leaves none:
   *  its plan says the weights do not fit, as its start would. */
  to(target) {
    if (target === "ram") return { refused: "machineMoveNeedsCard" };
    if (this.facts.parallel) return { refused: "machineMoveParallel", holes: { engine: this.engine, field: String(this.fields.cards || "") } };
    const env = CardPin.write(this.field("ENV"), target);
    if (!this.offload) return this.laid(this.fieldsAt(env, 0));
    const own = Number(this.field(this.offload)) || 0;
    const need = this.facts.asksFor?.(this.fieldsAt(env, 0))?.offloadNeededGb ?? 0;
    return this.laid(this.fieldsAt(env, Math.max(own, need)));
  }

  /** The handle on the RAM: in half gigabytes, no more than the room there or the weights there are. */
  share(_shares, _id, want, room) {
    const env = this.field("ENV");
    const free = Number.isFinite(room?.ramFreeGb) ? room.ramFreeGb : Infinity;
    const top = Math.floor(Math.min(free, this.facts.asksFor?.(this.fieldsAt(env, 0))?.weightsGb || Infinity) * 2) / 2;
    const gb = Math.min(Math.round(Math.max(0, Number(want) || 0) * 2) / 2, top);
    return this.laid(this.fieldsAt(env, gb));
  }
}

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
    this.cellId = String(cellId);
  }

  /** What is held now, to go back to when a drag is let go nowhere. */
  snapshot() {
    return { cellId: this.cellId, destination: this.destination, how: this.how, fields: this.fields, asks: this.asks, over: this.over, ridesGb: this.ridesGb, speed: this.speed, shares: this.shares, evict: this.evict, moved: this.moved, part: this.part };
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
  key() {
    return this.on ? JSON.stringify([this.cellId, this.destination, this.how, this.fields, this.evict, this.moved, this.busy, this.part?.kind || ""]) : "";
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

export const MACHINE_PLAN = new MachinePlan();

/**
 * How a pointer held near a pane's edge leans: toward the top below 0, toward the bottom above 0, 0 in the middle. On a window too low
 * for the rack to stay (machine.css), a cell's row far down the list is dragged up to a rack scrolled out of sight, so the pane has to
 * come along.
 */
export class PaneLean {
  /** How near an edge the pane starts to move, px. */
  static ZONE = 56;
  /** How far it moves in a frame with the pointer at the very edge, px. */
  static SPEED = 18;

  static at(y, top, bottom, zone = PaneLean.ZONE) {
    // Above the pane the pointer is on the rack, and the pane has no reason to move.
    if (!(bottom - top > 2 * zone) || y < top) return 0;
    if (y < top + zone) return -Math.min(1, (top + zone - y) / zone);
    if (y > bottom - zone) return Math.min(1, (y - bottom + zone) / zone);
    return 0;
  }
}

/**
 * The same document pointer carries cells, card shares and parts across rack redraws.
 * #456 sends whole cells to groups. #504 uses the controller's lane verdict and the plan's Start.
 * #659 previews a whole candidate for the inspected cell instead. Drop leaves it ready for confirmation.
 */
export class MachineDrag {
  /** No places beside the lanes: a drag of the lanes alone, as it was before issue #456. */
  static NO_ASIDE = Object.freeze({ carries: () => false, take: () => {}, place: () => null, hover: () => false, drop: () => false, end: () => {} });

  /** How far a press moves before it is a drag, px. */
  static SLOP = 5;
  /** How much an arrow key moves a handle, GB. */
  static STEP_GB = 0.5;
  /** How long after a drag a click still belongs to it, ms. */
  static CLICK_MS = 50;
  static MOVABLE = "[data-machine-pick]";
  /** What a press takes a part of an assembly's model by: the grip of its row in the Place node (launch-cell-stage.js). */
  static PART = "[data-machine-part]";
  /** What is a button of its own where a press could fall on a movable thing: a cell's Window, Start and Stop, a model's mark. */
  static OWN = ["[data-machine-own]", "[data-model-rate]"];
  /** Where a working cell dropped stops: the list of models, away from the rack — the list beside the lanes, where its row is, would take a press
   *  that trembled for a stop. It was the block of the model picked until the owner's choice Б of 2026-11-08 took the block away. */
  static BLOCK = '[data-t="machine-models"]';
  /** The drawer panel the list scrolls in. */
  static PANE = ".machine-main";
  /** The page's own body on a wide screen, which scrolls when the window is too low for the rack, the launch builder and the panes
   *  (machine.css); narrower, the page scrolls as one, and the document is what moves. */
  static PAGE = ".machine-page > .ui-win--page > .ui-win-body";

  /** What a press takes: the block, chip or cell's row it fell on — one rule for the click that chooses and the press that drags. A press on
   *  a button of its own there takes nothing, and only does what that button does. */
  static taken(target) {
    if (MachineDrag.OWN.some((own) => target?.closest?.(own))) return null;
    return target?.closest?.(MachineDrag.MOVABLE) || null;
  }

  constructor(plan = MACHINE_PLAN) {
    this.plan = plan;
    this.press = null;
    this.drag = null;
    this.grip = null;
    this.swallow = false;
    this.bound = false;
    this.tag = null;
    this.aside = MachineDrag.NO_ASIDE;
  }

  /** A drag or a handle in hand: the board does not draw the page anew under it. */
  get busy() {
    return !!(this.drag || this.grip);
  }

  /**
   * @param cells () → the builder's word on each cell, by cellId (MachinePick.cells)
   * @param node () → the machine of the page, or null on any other page
   * @param place (facts, node) → where those facts lay the cell (CellFit)
   * @param chosenId () → the cellId of the cell chosen now
   * @param choose (cellId, node) → that cell chosen; `node`, when given, is the node of the launch block that shows what was done — "place"
   *   for a plan laid, whose line, Start or Restart and Cancel stand in the Place node (issue #104)
   * @param patch () → the map drawn again
   * @param bring (cellId) → the cell's row in sight: its plan and its buttons are there
   * @param stop (cellId) → the cell's own Stop pressed, with its question
   * @param name (cellId) → the cell as the page names it (MachinePick.nameOf), for the tag under the pointer
   * @param notify (words) → said to the operator
   * @param nextFrame (fn) → fn called at the next frame; what it returns says one is waiting
   * @param aside the places beside the lanes (on-demand-drop.js OnDemandDrop): `carries(cellId)` — whether a cell the lanes would not take is
   *   carried all the same; `take(cellId, facts)` — a carry began; `place(el)` — the place the element under the pointer is, or null;
   *   `hover(place)` — the pointer is over it, or over none of them (null), and whether that place refuses the cell; `drop(place)` — the cell let
   *   go there, read before `end`; `end()` — the drag is over, dropped or not. None — `NO_ASIDE`.
   * @param parts (cellId, kind) → the part `kind` of assembly `cellId` in hand (part-places.js PartCarry), or null where the page shows none
   */
  bind(doc, { cells = () => new Map(), node = () => null, place = () => ({ verdict: "unknown", cards: [], ramGb: 0 }), chosenId = () => "", choose = () => {},
              patch = () => {}, bring = () => {}, stop = () => {}, name = (cellId) => String(cellId), notify = () => {},
              nextFrame = (fn) => globalThis.requestAnimationFrame?.(fn) || 0, aside = MachineDrag.NO_ASIDE, parts = () => null } = {}) {
    if (this.bound || !doc?.addEventListener) return;
    this.bound = true;
    Object.assign(this, { doc, cells, node, place, chosenId, choose, patch, bring, stop, name, notify, nextFrame, aside: aside || MachineDrag.NO_ASIDE, parts });
    doc.addEventListener("pointerdown", (e) => this.down(e), true);
    doc.addEventListener("pointermove", (e) => this.moved(e));
    doc.addEventListener("pointerup", (e) => this.up(e));
    doc.addEventListener("pointercancel", () => this.cancel());
    doc.addEventListener("keydown", (e) => this.key(e));
    // The click that ends a drag is not a choice.
    doc.addEventListener("click", (e) => {
      if (!this.swallow) return;
      this.swallow = false;
      e.stopPropagation?.();
      e.preventDefault?.();
    }, true);
    // The Place node's own move press (issue #281): a button of its own (`data-machine-own`), so `taken` never starts a drag on it. It lays
    // the move by the drag's own mechanism (`layTo`); a shut press is `disabled` and never reaches here.
    doc.addEventListener("click", (e) => {
      const btn = e.target?.closest?.("[data-place-move]");
      if (!btn || btn.disabled) return;
      e.preventDefault?.();
      this.layTo(String(btn.dataset.placeMove), String(btn.dataset.placeTarget || "ram"));
    });
    // The caravan's advice in a part's row (issue #504, the mock-up's 4Б: «Положить так»): a button of its own that lays the part where the
    // controller advises it, by the same `layTo` and the same verdict the drag's lanes say — no pointer needed.
    doc.addEventListener("click", (e) => {
      const btn = e.target?.closest?.("[data-part-lay]");
      if (!btn || btn.disabled) return;
      e.preventDefault?.();
      this.layTo(String(btn.dataset.partLay), String(btn.dataset.partPlace || ""), String(btn.dataset.partKind || ""));
    });
  }

  /** Where the cell `cellId` would lie on `target`, as it is or with `occupant` (a cellId) gone: a model that fits leaves what lies there
   *  alone; one that does not, dropped on a block, takes that block's place. {result, verdict, evict}. */
  attempt(cellId, moved, target, occupant) {
    const node = this.node();
    const facts = this.factsOf(cellId)?.fit || {};
    const own = occupant === cellId ? "" : occupant;
    const lay = (evict) => {
      const { after, room } = this.roomOf(node, [...evict, ...(moved ? [cellId] : [])]);
      const result = CellMove.of(facts).to(target, room);
      if (result.refused) return { result, verdict: "none", evict };
      const probe = new MachinePlan();
      probe.set(cellId, result, { evict, moved });
      return { result, verdict: this.place(probe.facts(facts), after).verdict, evict };
    };
    const found = lay([]);
    if (found.result.refused || !own || MachineDrag.fits(found.verdict) || !this.factsOf(own)?.stop) return found;
    const instead = lay([own]);
    return MachineDrag.lies(instead) ? instead : found;
  }

  /** Whether the cell lies where `found` (`attempt`) lays it: the move is not refused and it fits somewhere. One rule for the ring of the lane
   *  under the pointer and for every lane lit or dim while a drag lasts. */
  static lies(found) {
    return !found.result.refused && found.verdict !== "none";
  }

  /** A press that lays a move without a drag (issue #281, the Place node's «Move to RAM»): the same `attempt` and `plan.set` the drag's `over`
   *  uses, so a button and a drag lay one plan by one rule. The cell is chosen onto its Place node and brought into sight; a refused move is
   *  said and lays nothing. `moved` is the drag's own reading — a holding cell moves its weights, a stopped one does not. With `kind`, the
   *  press lays a part of the assembly's model (issue #504, the advice's «Положить так») on `target` ("disk", "ram", a card's number): the same
   *  verdict and plan the part's drop lays (`overPart`). */
  layTo(cellId, target, kind = "") {
    const node = this.node();
    const facts = this.factsOf(cellId);
    if (!node || !facts || this.plan.busy) return false;
    const moved = facts.group !== "bench";
    if (kind) {
      const part = this.parts(cellId, kind);
      const said = part ? part.at(target) : null;
      if (!said?.may) { this.notify(said ? said.words : t("pathCellMoveRefused")); return false; }
      this.plan.set(cellId, part.lay(target), { evict: [], moved, target, part: part.planned(target) });
      this.choose(cellId, "place");
      this.bring(cellId);
      this.patch();
      return true;
    }
    const found = this.attempt(cellId, moved, target, "");
    if (found.result.refused) { this.notify(t("pathCellMoveRefused")); return false; }
    this.plan.set(cellId, found.result, { evict: found.evict, moved, target });
    this.choose(cellId, "place");
    this.bring(cellId);
    this.patch();
    return true;
  }

  /** Whether the cell in hand may lie on each lane of the machine as it is now, by the lane's id: the rule the lane under the pointer is
   *  judged by (`lies`), asked of every lane at once when the cell is taken, so the rack says where it may go before the pointer gets there —
   *  lit where it may, dim where it may not (the owner's choice for the launch builder, 2026-11-06; the cells of the list are carried the
   *  same way). null on no machine. */
  targetsOf(cellId, moved, lanes = true) {
    const node = this.node();
    if (!node) return null;
    const ids = [...MachineRoom.of(node).cards.map((c) => String(c.index)), "ram"];
    // A cell carried only to the places beside the lanes (`aside`) lies on none of them: every lane steps back.
    return Object.fromEntries(ids.map((id) => [id, lanes && MachineDrag.lies(this.attempt(cellId, moved, id, ""))]));
  }

  factsOf(cellId) {
    return this.cells().get(String(cellId));
  }

  /** The machine as this start would find it, and the moves' view of it. */
  roomOf(node, leaving) {
    const keeps = (server) => !!this.factsOf(server.cellId)?.fit?.keepsRam;
    const after = MachineRoom.without(node, leaving, keeps);
    return { after, room: MachineRoom.of(after) };
  }

  down(e) {
    this.swallow = false;
    if (e.button || !this.node()) return;
    const grip = e.target?.closest?.("[data-machine-grip]");
    if (grip) {
      e.preventDefault?.();
      e.stopPropagation?.();
      this.grip = { id: grip.dataset.machineGrip, from: Number(grip.dataset.machineGripFrom) || 0, whole: Number(grip.dataset.machineGripWhole) || 0 };
      return;
    }
    const part = this.partTaken(e);
    if (part) {
      this.press = part;
      part.part.hold?.(this);
      return;
    }
    const el = MachineDrag.taken(e.target);
    if (!el) return;
    const cellId = String(el.dataset.machinePick);
    const facts = this.factsOf(cellId);
    if (!facts) return;
    const standing = facts.group === "bench";
    // The lanes take a stopped cell that can start and a working one that can stop; the places beside them may take one the lanes would not.
    const lanes = standing ? !!facts.launch : facts.group === "holds" && !!facts.stop;
    if (!lanes && !this.aside.carries(cellId)) return;
    this.press = { cellId, x: e.clientX, y: e.clientY, moved: !standing, lanes };
  }

  /** What a press on a part's grip takes (`PART`): the part in hand where some lane takes it, else nothing — a part every lane refuses, or one
   *  the controller says nothing of, moves with its assembly and its row has no grip to press. A press on a button of its own takes nothing. */
  partTaken(e) {
    if (MachineDrag.OWN.some((own) => e.target?.closest?.(own))) return null;
    const el = e.target?.closest?.(MachineDrag.PART);
    if (!el) return null;
    const cellId = String(el.dataset?.machinePart || "");
    const part = this.parts(cellId, String(el.dataset?.machinePartKind || ""));
    const facts = this.factsOf(cellId);
    if (!part?.movable || !facts) return null;
    return { cellId, x: e.clientX, y: e.clientY, moved: facts.group !== "bench", lanes: false, part };
  }

  moved(e) {
    if (this.grip) {
      if (!e.buttons) return this.cancel();
      this.gripAt(e.clientX);
      return undefined;
    }
    if (this.press && !this.drag) {
      if (!e.buttons) { this.press = null; return undefined; }
      if (Math.abs(e.clientX - this.press.x) + Math.abs(e.clientY - this.press.y) < MachineDrag.SLOP) return undefined;
      this.begin(e);
    }
    if (this.drag) {
      if (!e.buttons) return this.cancel();
      e.preventDefault?.();
      this.follow(e.clientX, e.clientY);
      this.over(e.clientX, e.clientY);
      this.lean(e.clientX, e.clientY);
    }
    return undefined;
  }

  /** The pointer of a drag where it is now, and the pane on its way if it leans on an edge. One frame waits at a time. */
  lean(x, y) {
    const drag = this.drag;
    drag.pointer = { x, y };
    if (!drag.frame) drag.frame = this.nextFrame(() => this.leanStep(drag));
  }

  /** One frame of the pane moving: what lies under a pointer that stands still changes with it. At the pane's end it stops until the
   *  pointer moves again, and the drag's end ends it. The list's pane moves where the pointer leans on its edge; elsewhere the page does,
   *  where the pointer leans on the edge of what shows it: on a phone, or a window too low for the rack and the launch builder both, the
   *  rack is out of sight above the launch carried up to it (the owner, 2026-11-07: «вверх на видеокарты… пальцем или мышью»). */
  leanStep(drag) {
    drag.frame = 0;
    if (this.drag !== drag) return;
    const pane = this.paneOf();
    // Keep the map still under the fixed drawer, including when its list has reached the end.
    const overList = pane?.legend && drag.pointer.y >= pane.top;
    for (const scroller of overList ? [pane] : [pane, this.pageOf()]) {
      const step = scroller ? Math.round(PaneLean.at(drag.pointer.y, scroller.top, scroller.bottom, scroller.zone) * PaneLean.SPEED) : 0;
      if (!step) continue;
      const was = scroller.el.scrollTop;
      scroller.el.scrollTop = was + step;
      if (scroller.el.scrollTop === was) continue;
      this.over(drag.pointer.x, drag.pointer.y);
      drag.frame = this.nextFrame(() => this.leanStep(drag));
      return;
    }
  }

  /** The list's pane and where it shows, or null when the drawer is closed. */
  paneOf() {
    const legend = this.doc.querySelector?.(`${MachineDrawer.BUILDS} [data-machine-legend]`);
    if (legend) {
      const { top, bottom, left, right } = legend.getBoundingClientRect();
      const x = this.drag.pointer.x;
      // Even in landscape, leave the middle half for dropping without scrolling.
      const zone = Math.min(PaneLean.ZONE, (bottom - top) / 4);
      return left <= x && x <= right ? { el: legend, top, bottom, legend: true, zone } : null;
    }
    const el = this.doc.querySelector?.(MachineDrag.PANE);
    if (!el || this.doc.defaultView?.getComputedStyle?.(el)?.visibility === "hidden") return null;
    const box = el?.getBoundingClientRect?.();
    return box ? { el, top: box.top, bottom: box.bottom } : null;
  }

  /** What scrolls the page and where it shows: the page's body while it has more than it shows, else the document in the window; null
   *  where neither is known. */
  pageOf() {
    const body = this.doc.querySelector?.(MachineDrag.PAGE);
    const box = body && Number(body.scrollHeight) > Number(body.clientHeight) + 1 ? body.getBoundingClientRect?.() : null;
    if (box) return { el: body, top: box.top, bottom: box.bottom };
    const root = this.doc.scrollingElement;
    const height = Number(this.doc.defaultView?.innerHeight) || 0;
    return root && height ? { el: root, top: 0, bottom: height } : null;
  }

  begin() {
    const { cellId, moved, lanes, part = null } = this.press;
    this.drag = { cellId, moved, lanes, part, saved: this.plan.snapshot(), key: null, result: null, beside: null };
    this.press = null;
    this.plan.dragging = true;
    // A part in hand: each lane, the shelves too, says its word from the moment it is taken; the places beside the lanes take no part.
    this.plan.targets = part ? part.targets(this.node()) : this.targetsOf(cellId, moved, lanes);
    this.plan.says = part ? part.says(this.node()) : null;
    if (!part) this.aside.take(cellId, this.factsOf(cellId) || {});
    this.doc.documentElement?.classList?.add?.("machine-dragging");
    // Leave room below the lanes for the group targets, even with the phone's wrapped header.
    const map = !part && this.doc.querySelector?.(".machine-map");
    if (map?.getBoundingClientRect?.().bottom > this.doc.defaultView?.innerHeight * 0.6) map.scrollIntoView({ block: "start" });
    this.tag = this.doc.createElement?.("div") || null;
    if (this.tag) {
      this.tag.className = "machine-drag-tag";
      this.tag.textContent = String(part ? part.tag : this.name(cellId));
      this.doc.body?.appendChild?.(this.tag);
    }
  }

  follow(x, y) {
    if (this.tag?.style) this.tag.style.transform = `translate(${Math.round(x + 14)}px, ${Math.round(y - 12)}px)`;
  }

  /** What is under the pointer: {target, occupant} — the occupant the cellId of the block there — or {block: true} for the list of models
   *  (`BLOCK`), or {beside} — a place beside the lanes (`aside`) —, or nothing. */
  under(x, y) {
    let el = this.doc.elementFromPoint?.(x, y);
    if (!this.drag?.part && MachineDrawer.carry(this.doc, el)) el = this.doc.elementFromPoint?.(x, y);
    // A part in hand lies on a shelf of the machine's disks too: the shelf is a lane of the disk then, by its word ("shelf:cache").
    const shelf = this.drag?.part ? el?.closest?.('[data-t="machine-map-shelf"]') : null;
    if (shelf) return { target: `shelf:${String(shelf.dataset.tId || "")}`, occupant: "" };
    const lane = el?.closest?.('[data-t="machine-map-lane"]');
    if (lane) {
      const id = String(lane.dataset.tId || "");
      const block = el.closest?.('[data-t="machine-map-block"]');
      return { target: id === "ram" ? "ram" : id.replace(/^gpu-/, ""), occupant: block ? String(block.dataset.machinePick || "") : "" };
    }
    const beside = this.aside.place(el);
    if (beside) return { beside };
    return el?.closest?.(MachineDrag.BLOCK) ? { block: true } : {};
  }

  /** What the drag says over `what`: a plan laid there, a refusal, a place beside the lanes, or nothing. A cell carried only to the places
   *  beside the lanes lays no plan on a lane. */
  over(x, y) {
    const what = this.under(x, y);
    const key = JSON.stringify(what);
    if (key === this.drag.key) return;
    this.drag.key = key;
    const { cellId, moved, saved, lanes, part } = this.drag;
    const node = this.node();
    this.plan.drop = "";
    this.plan.dropOk = true;
    this.drag.result = null;
    if (part?.over) {
      part.over(what.target, this);
    } else if (what.target !== undefined && node && part) {
      this.overPart(what.target);
    } else if (what.target !== undefined && node && lanes) {
      const found = this.attempt(cellId, moved, what.target, what.occupant);
      this.plan.drop = what.target;
      this.plan.dropOk = MachineDrag.lies(found);
      this.drag.result = found.result;
      if (found.result.refused) this.plan.restore(saved);
      else this.plan.set(cellId, found.result, { evict: found.evict, moved, target: what.target });
    } else {
      this.plan.restore(saved);
    }
    this.drag.block = !!what.block;
    this.drag.beside = what.beside || null;
    // The tag under the pointer says a place that refuses the cell, as the ring of a lane does (machine.css `.machine-drag-tag.is-refused`);
    // a part in hand, a lane that refuses it.
    const refused = !!this.aside.hover(this.drag.beside) || !!this.drag.result?.said;
    this.tag?.classList?.toggle?.("is-refused", refused);
    this.patch();
  }

  /** The part in hand over the lane `target`: the controller's verdict decides — a lane it allows lays the assembly's plan with the fields the
   *  drop writes, one it refuses lays nothing and its words are what a drop there says. */
  overPart(target) {
    const { cellId, moved, saved, part } = this.drag;
    const said = part.at(target);
    this.plan.drop = target;
    this.plan.dropOk = said.may;
    this.drag.result = said.may ? { part: true } : { said: said.words };
    if (said.may) this.plan.set(cellId, part.lay(target), { evict: [], moved, target, part: part.planned(target) });
    else this.plan.restore(saved);
  }

  static fits(verdict) {
    return ["cards", "card", "free", "unsized", "ram", "rides"].includes(verdict);
  }

  up() {
    if (this.grip) {
      this.grip = null;
      this.plan.dragging = false;
      this.patch();
      return;
    }
    this.press = null;
    if (!this.drag) return;
    const { cellId, moved, result, block, saved, lanes, beside } = this.drag;
    // A place beside the lanes is told of the drop before `finish` lets the carry go; what it sends comes after.
    if (this.drag.part?.drop) this.drag.part.drop();
    else if (beside) this.aside.drop(beside);
    this.finish();
    // The click that ends a drag comes at once, if it comes at all: a press and a release on different elements may give none, and
    // the next real click must not be taken for it.
    this.swallow = true;
    let stopping = false;
    const laid = !!result && !result.refused && !result.said;
    if (laid) {
      this.choose(cellId, "place");
    } else {
      this.plan.restore(saved);
      if (result?.refused) this.notify(t(result.refused, result.holes));
      // A part dropped on a lane that refuses it: that lane's own words.
      else if (result?.said) this.notify(result.said);
      // Only a cell the lanes take stops on the list of models: one carried for the places beside them alone (on its way up, or down) was never
      // a drag of this kind.
      else stopping = block && moved && lanes;
    }
    // A drag can begin without a click: expose this cell's confirmed Stop before pressing it.
    if (stopping) this.choose(cellId);
    // The cell's own Stop is pressed by a click too: pressed with the guard still up, the guard took it for the drag's last click
    // and a running cell dragged down stayed as it was (1.3.695, seen first on the real page).
    setTimeout(() => {
      this.swallow = false;
      if (stopping) this.stop(cellId);
    }, MachineDrag.CLICK_MS);
    this.patch();
    if (laid) this.bring(cellId);
  }

  cancel() {
    this.press = null;
    if (this.grip) {
      this.grip = null;
      this.patch();
      return undefined;
    }
    if (!this.drag) return undefined;
    const { saved } = this.drag;
    this.drag.part?.abort?.();
    this.finish();
    this.plan.restore(saved);
    this.patch();
    return undefined;
  }

  finish() {
    this.drag = null;
    this.plan.dragging = false;
    this.plan.drop = "";
    this.plan.dropOk = true;
    this.plan.targets = null;
    this.plan.says = null;
    this.aside.end();
    this.doc.documentElement?.classList?.remove?.("machine-dragging");
    this.tag?.remove?.();
    this.tag = null;
  }

  /** The share a handle is asked for at this place on its bar. */
  gripAt(x) {
    const el = this.doc.querySelector?.(`[data-machine-grip="${String(this.grip.id).replace(/["\\]/g, "\\$&")}"]`);
    const bar = el?.closest?.(".ui-lane-line")?.querySelector?.(".ui-lane-bar")?.getBoundingClientRect?.();
    if (!bar || !(bar.width > 0)) return;
    this.setShare(this.grip.id, ((x - bar.left) / bar.width) * this.grip.whole - this.grip.from);
  }

  /** The chosen cell with a share of `id` set: a plan made from where it would lie now, when it has none yet. */
  setShare(id, want) {
    const cellId = String(this.chosenId());
    const facts = this.factsOf(cellId)?.fit;
    if (!facts) return;
    const mine = this.plan.cellId === cellId;
    const move = CellMove.of(mine ? this.plan.facts(facts) : facts);
    if (!move.sizable) return;
    const node = this.node();
    const leaving = mine ? this.plan.leaving() : [];
    const { after, room } = this.roomOf(node, leaving);
    const shares = mine && this.plan.shares ? this.plan.shares : MachineDrag.sharesOf(this.place(facts, after), room);
    this.plan.set(cellId, move.share(shares, id, want, room), { evict: mine ? this.plan.evict : [], moved: mine && this.plan.moved, target: mine ? this.plan.destination : "" });
    this.patch();
  }

  /** The shares of where a cell would lie now. */
  static sharesOf(place, room) {
    const shares = Object.fromEntries([...room.cards.map((c) => [String(c.index), 0]), ["ram", Number(place?.ramGb) || 0]]);
    for (const c of place?.cards || []) shares[String(c.index)] = Number(c.gb) || 0;
    return shares;
  }

  /** Arrows on a focused handle, Escape out of a drag. */
  key(e) {
    if (e.key === "Escape" && this.drag) {
      this.cancel();
      return;
    }
    const grip = e.target?.closest?.("[data-machine-grip]");
    if (!grip) return;
    const step = { ArrowRight: 1, ArrowUp: 1, ArrowLeft: -1, ArrowDown: -1 }[e.key];
    if (!step) return;
    e.preventDefault?.();
    const id = grip.dataset.machineGrip;
    const cellId = String(this.chosenId());
    const now = this.plan.cellId === cellId && this.plan.shares ? Number(this.plan.shares[id]) || 0 : Number(grip.dataset.machineGripHolds) || 0;
    this.setShare(id, now + step * MachineDrag.STEP_GB);
    this.doc.querySelector?.(`[data-machine-grip="${String(id).replace(/["\\]/g, "\\$&")}"]`)?.focus?.();
  }
}

export const MACHINE_DRAG = new MachineDrag();

/**
 * A plan carried out: those that give way stopped and waited for, the config saved, the cell started; each step's failure said, and
 * the plan kept so nothing is lost. Everything it touches is handed in, so a test drives it without a controller.
 */
export class MachinePlanStart {
  /** How long a cell is waited for to let go of its memory, ms. */
  static WAIT_MS = 120_000;
  static TICK_MS = 1500;
  /** How long a start is waited for to show on the topology, ms. The scout's next pulse says it; a start it never says is the board's
   *  usual business then, and the plan goes all the same. */
  static SEEN_MS = 15_000;

  /**
   * @param save ({cellId, config, cacheModels, setProvenance?} | {hostId, config, cacheModels, setProvenance?}) → the controller keeps the config
   *   (POST /api/topology/server-cell/save-config): for the cell named, or, with no cellId, for a new cell it makes on that machine —
   *   its answer then names the new cell (`cellId`); `setProvenance`, when the launch was taken from a saved set, is kept beside the config (issue #205)
   * @param act (cellId, action) → true when a cell was asked to start or stop; false when it was refused, the reason already said
   * @param phase (cellId) → the phase of a cell now, as the topology says, the topology read anew
   * @param name (cellId) → the cell as the page names it, for the words of a failure
   * @param pause (ms) → a wait
   */
  constructor({ save, act, phase, name = (cellId) => String(cellId), pause = (ms) => new Promise((resolve) => { setTimeout(resolve, ms); }),
                now = () => Date.now() } = {}) {
    Object.assign(this, { save, act, phase, name, pause, now });
  }

  /** Whether a phase is a cell that stands and was asked for nothing. */
  static stands(phase) {
    return ["stopped", "reserved", ""].includes(String(phase || ""));
  }

  /** Whether a phase has let go of the memory. */
  static letGo(phase) {
    return MachinePlanStart.stands(phase) || String(phase) === "error";
  }

  async waitFor(cellId) {
    const until = this.now() + MachinePlanStart.WAIT_MS;
    for (;;) {
      if (MachinePlanStart.letGo(await this.phase(cellId))) return;
      if (this.now() >= until) throw new Error(t("machinePlanStuck", { cell: String(this.name(cellId)) }));
      await this.pause(MachinePlanStart.TICK_MS);
    }
  }

  /** Until the topology says the start, or the time is up. Drawn before that, the cell stands there with its old settings and a live
   *  Start button: 1.6 s on the stand with its pulse of 5 s (the settings told a plan of 11.0 + 17.4 GB as 12.2 + 16.3). */
  async waitSeen(cellId) {
    const until = this.now() + MachinePlanStart.SEEN_MS;
    while (MachinePlanStart.stands(await this.phase(cellId)) && this.now() < until) await this.pause(MachinePlanStart.TICK_MS);
  }

  /** The config saved, and the cell it was saved for: the plan's own (`cellId`), or — for the launch built under the map, which is no cell
   *  yet — the one the save made on `makeOn`, its machine, as the answer names it. A save that names no new cell is said, never started by a
   *  guess. */
  async saved(cellId, makeOn, body) {
    const answer = await this.save(makeOn ? { hostId: makeOn, ...body } : { cellId, ...body });
    if (!makeOn) return cellId;
    const made = String(answer?.cellId ?? "").trim();
    if (!made) throw new Error(t("machinePlanNoCell"));
    return made;
  }

  /** @param plan the plan, for the cell it names (MachinePlan.cellId); @param makeOn "" for a cell that is kept, or the machine the launch
   *  built under the map is made on — the plan then names the builder's key, and the save makes the cell; @param reuse "", or the cell the
   *  machine keeps of that launch's assembly (issue #110): the save writes the plan's place into that cell, which is started, and none is
   *  made; @param build what the save keeps of the planned build (build-values.js PlannedBuild): a build read off the board keeps its
   *  values, the plan's roles placed in them; @param config the config as stored, for a start handed no `build`: the launch built under
   *  the map, which keeps no values yet (PlannedBuild.onFields); @param cacheModels its own setting; @param setProvenance the mark of the
   *  set the launch was taken from (issue #205), {id, name} — the save keeps it beside the config, stamped with its own moment; null when
   *  the launch is from no saved set, and then the save keeps the mark the cell already has
   *  @param made (key, cellId) → heard as soon as the save made the launch's cell, or wrote into the one the machine keeps of it, `key` the
   *  one the plan was laid under: the plan is that cell's from then on (MachinePlan.becomes), whatever the start does next
   *  @returns whether the cell was asked to start; false when an action was refused. */
  async run({ plan, makeOn = "", reuse = "", build = null, config, cacheModels, setProvenance = null, made = () => {} }) {
    const key = plan.cellId;
    const leaving = plan.leaving();
    // What the save keeps, laid before anything stops: a build the plan cannot be laid over is refused in words, and nobody is stopped
    // for it (#651 step 5, the coordinator's letter of 2026-12-13).
    const laid = (build || PlannedBuild.onFields(config)).laid({ ...plan.fields });
    for (const id of leaving) {
      if (!await this.act(id, "stop")) return false;
    }
    for (const id of leaving) await this.waitFor(id);
    plan.letGone();
    // The mark rides beside the config, never in it: a field of the config is a setting the engine runs (issue #205). Values go with a
    // build that keeps them, as they are, and with no other: a save of its config alone made a build on values over again from its fields.
    // A launch built under the map names the engine ID it was built on (issue #720); a kept build names none and stays on its own.
    const body = { config: laid.config, ...(laid.values ? { values: laid.values } : {}), ...(laid.engineId ? { engineId: laid.engineId } : {}),
                   cacheModels: !!cacheModels, ...(setProvenance ? { setProvenance } : {}) };
    const id = await this.saved(reuse || key, reuse ? "" : makeOn, body);
    if (makeOn || reuse) {
      plan.becomes(id);
      made(key, id);
    }
    if (!await this.act(id, "start")) return false;
    await this.waitSeen(id);
    return true;
  }

  /** The plan's two buttons. `target` says what a start needs of the planned cell: {build | config, cacheModels, setProvenance, question,
   *  room}, where `build` is the cell as the save keeps it (`run`), and
   *  `makeOn`, the machine, for the launch being built, which the save makes — at once or as a promise (the launch's config is assembled from its data,
   *  launch-config.js `LaunchConfig.of`, issue #198) — or `reuse`, the cell the machine keeps of the launch's assembly, which is started instead (issue
   *  #110); `redraw` draws the map again; `made` (key, cellId) hears the launch become a cell (`run`). Refused or failed, the plan stays and
   *  the reason is said. */
  bind(doc, { plan = MACHINE_PLAN, target = () => null, confirm = async () => true, notify = () => {}, redraw = () => {}, made = () => {} } = {}) {
    if (this.bound || !doc?.addEventListener) return;
    this.bound = true;
    doc.addEventListener("click", async (e) => {
      if (e.target?.closest?.("[data-machine-plan-cancel]")) {
        e.preventDefault?.();
        plan.clear();
        redraw();
        return;
      }
      if (!e.target?.closest?.("[data-machine-plan-start]") || !plan.on || plan.busy || this.asking) return;
      e.preventDefault?.();
      // What the start needs may take a while (a form filled), and a second press in between is no second start.
      const asked = plan.cellId;
      const askedPlan = plan.key();
      this.asking = true;
      let what = null;
      try {
        what = await target(plan);
        if (!what || !(await confirm(what.question))) return;
        if (what.verify && !await what.verify()) return;
      } finally {
        this.asking = false;
      }
      // The plan may have gone while the operator was asked (a drawing found its cell gone): nothing is started for it.
      if (!plan.on || plan.cellId !== asked || plan.key() !== askedPlan) return;
      plan.begin(what.room);
      redraw();
      try {
        if (await this.run({ plan, makeOn: String(what.makeOn || ""), reuse: String(what.reuse || ""), build: what.build || null,
                             config: what.config, cacheModels: what.cacheModels, setProvenance: what.setProvenance || null, made })) plan.clear();
        else plan.end();
      } catch (err) {
        plan.end();
        notify(String(err?.message || err));
      }
      redraw();
    });
  }
}
