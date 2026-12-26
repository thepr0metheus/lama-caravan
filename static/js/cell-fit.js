// Where a stopped cell would go if it started now, by the way its runner lays it: CellFit, its six ways (RamFit, SpreadFit, PlanFit,
// CardFit, FreeFit, AsksFit) and FITS, the table that names them. One module: the ways extend CellFit, and CellFit.of takes its way from
// the table, so in two files they would import each other. Cut out of machine-head.js (#677), which still exports CellFit: no reader changed.
// It reads the machine it is given (`place(node)`) and draws nothing: the lanes, the blocks and the words are machine-head.js's.
//
// It does not import machine-head.js: the head imports this module, and an import back would make the two read each other (the case of #456).
// What it imports the head imported before. placement.js already stands in the page's ring of imports (through i18n.js), so this module
// stands there too, and at load it uses nothing from the ring but AliasRoles, a module with no imports (`FIELDS`): the rest is read
// when a method runs. scripts/test_js_machine_head.py reads these imports and fails if one names machine-head.js.
import { CellFields, CellModel } from "./cell-plan.js";
import { CardPin, CardRoom, FreeRamStart, FreeVramStart, PlacementPlan } from "./placement.js";
import { AliasRoles } from "./alias-roles.js";

const GIB = 2 ** 30;

/**
 * Where a stopped cell would go if it started now — parts 2 and 3 of variant В (the owner, 2026-10-25: "by size first, then the
 * exact one: the true size, and in colour where the model is and where the cache"). A llama.cpp cell whose model the library
 * knows is weighed whole — its files and its speculative draft's, its KV cache and its buffers under its fields (cell-plan.js
 * CellModel) — and laid by the cell window's own plan (placement.js PlacementPlan.from), which tells its weights from its cache on
 * every card and in RAM.
 * Any other cell is weighed by what its runner takes — the figure measured for it, the share of its cards an engine's row says it
 * takes (vLLM's) — or, failing that, by its files, and the page says which wherever the figure shows. Where it lays it is its runner's, by the rules the
 * cell form follows — a way per kind, each a class of its own:
 *  - "plan": llama.cpp with its model's header — PlacementPlan, fitted, held or tensor, against the cards' free room now;
 *  - "spread": llama.cpp with only its files' size — over the cards its DEVICE names. Left to fit itself, in proportion to the
 *    room each card has past the margin its --fit-target leaves (PlacementPlan.limitsFrom) while the files fit there, else
 *    those cards full and the rest in RAM, as llama.cpp fits a model larger than its cards; with its split set by hand, on the
 *    cards or not at all;
 *  - "ram": it computes on the CPU — all of it in RAM;
 *  - "card": a runner that loads onto one card — the card its ENV pins, else card 0 (CardPin), whole or not at all; one that
 *    picks its device itself (the registry's autoDevice) goes to RAM when that card has no room;
 *  - "free": a Strata Flash-Next pack — what its card has free less its reserve, while the card has its floor (FreeVramStart). A Qwen4
 *    build of Strata goes the "card" way, by the figure of its start (topology-nodes.js LaidRow, #574), with the RAM its start reserves
 *    laid beside it (#578);
 *  - "asks": an engine whose registry row says a share of each card (`vramPlan.share`: vLLM, and any engine linked so, issue #417) —
 *    the share of each card it takes (CardShare, memory.js: the board's builder works them out), its weights cut evenly over them and
 *    the rest of the share its cache. A build of any engine the controller weighs by what its runs held (`ran`, #772) goes this way too: the
 *    most they held on each card, on the cards they were on.
 * A cell whose size or card nobody knows has no place ("unknown"), and one the machine cannot hold now says "none" — never a
 * guess that it fits.
 */
export class CellFit {
  /** The saved pin, never a default card. */
  static pinOf(server) {
    return CardPin.pin(String(server?.slotConfig?.ENV ?? ""));
  }

  /** The fields of a cell's config the ways read, as the form holds them (CellFields: a box as "1" or "0"). They are where a model lies, the
   *  `place` group of the controller's rule of one assembly (contract/assembly.json, held equal by scripts/test_js_assembly.py) — vLLM's
   *  CPU_OFFLOAD_GB among them. An engine that takes a share of its cards adds the field its row carries the weights left in RAM in
   *  (CardShare.fieldsOf), under that field's own name. */
  static FIELDS = ["ENV", "DEVICE", "FIT_TARGET", "TENSOR_SPLIT", "FIT", "N_GPU_LAYERS", "N_CPU_MOE", "CPU_MOE",
                   AliasRoles.LLAMA_FIELDS[AliasRoles.KV_OFFLOAD], "CPU_OFFLOAD_GB", "STRATA_DEVICES"];

  /** The way of the cell's runner, as the board's builder named it. */
  static of(facts = {}) {
    const Way = FITS[facts?.how] || CellFit;
    return new Way(facts || {});
  }

  /**
   * What the board's builder knows of a stopped cell's start, as the page reads it (topology-nodes.js, nodeServerCardHtml):
   * the way its runner lays it, what it weighs and by what, and the fields of its config that way reads.
   * @param how the runner's way (FITS); a llama.cpp cell's "spread" becomes "plan" when its model's header is known
   * @param bytes what the cell weighs by its files or its runner's figure, when nothing better is known
   * @param planned whether `bytes` is its runner's own figure
   * @param measured whether `bytes` is what the cell holds now: said as its runner's figure, unless a model's header says more
   * @param config the cell's stored config; `defaults` the controller's, behind an empty field (the form's reading). A build on values is
   *   read by the words of its values the controller laid on it (CellFields.byRoles, #651 step 5), never by the fields its move left
   * @param row the runner's registry row
   * @param mode the split mode of a llama.cpp cell, "layer" or "tensor"
   * @param cardShare the start of an engine that takes a share of each card (memory.js CardShare), null for any other
   * @param ran what the runs of a standing build held on the cards, where its engine has no rule of its own (PeakMark.ran); null for any other
   * @param models the library's rows by path (form.js modelsByPath), for a llama.cpp cell's model and projector
   */
  static facts({ how = "", bytes = null, planned = false, measured = false, config = {}, defaults = {}, row = {}, mode = "layer", cardShare = null,
                 models = null, family = "", caps = null, onCard = "card", asksFor = null, pickCard = false, ran = null } = {}) {
    const plan = row?.vramPlan || {};
    const fields = CellFields.ofConfig(config, defaults, row);
    const rowOf = (key) => models?.get?.(fields.value(key)) || null;
    // The draft is the cell's own field, as the start sends it: no controller default stands behind it (cell-plan.js CellDraft).
    const model = models && !ran && ["spread", "ram"].includes(how)
      ? CellModel.of({ row: rowOf("MODEL_FILE"), mmprojRow: rowOf("MMPROJ_FILE"), draftRow: models.get?.(fields.text("SPEC_DRAFT_MODEL_FILE")) || null,
                       fields }) : null;
    // A missing batch estimate gives no total to convert to bytes or to place. Keep the original source of the size.
    const known = !!model && model.totalGb !== null && model.weightsGb > 0 && model.layers > 0;
    const offload = String(cardShare?.fields?.offload || "");
    return {
      how: ran ? "asks" : how === "spread" && known ? "plan" : how,
      bytes: ran ? ran.mib * 2 ** 20 : cardShare ? cardShare.totalGb * GIB : known ? model.totalGb * GIB : bytes,
      // An engine that takes a share of its cards says it keeps weights in RAM (the registry's keepsRam) only for the cell that leaves them there.
      source: ran ? "ran" : cardShare || planned ? "runner" : known ? "plan" : measured ? "runner" : "files", keepsRam: !!row?.keepsRam && (!cardShare || cardShare.ridesGb > 0),
      fields: Object.fromEntries([...new Set([...CellFit.FIELDS, offload].filter(Boolean))].map((key) => [key, fields.text(key)])), mode,
      model: known ? model : null,
      split: known ? { weightsGb: model.filesGb, cacheGb: model.kvGb + model.batchGb } : null,
      // The package keeps a RAM budget of experts (the role `experts-in-ram-gib`: Basalt's), so the experts the budget and the RAM do not hold
      // are read from its file: said by the package's own role, not by the engine's name (#661).
      fileSide: AliasRoles.field(row, AliasRoles.EXPERTS_IN_RAM_GIB) !== "",
      floorMiB: Number(plan.floorMiB || 0), reserve: plan.reserveField ? fields.text(plan.reserveField) : plan.reserveMiB != null ? String(plan.reserveMiB) : "", everyCard: !!plan.everyCard,
      deviceField: plan.deviceField,
      asks: ran ? ran.asks : cardShare ? CellFit.asksOf(cardShare) : [],
      // What that figure is (issue #147): the share of each card it takes, util of the card whatever the model weighs, and what the model
      // itself weighs (0: not known) — a 1.1 GB model read «needs ≈21.6 GB» as if it were the model's need. And whose it is (issue #417):
      // the engine that takes it and the field its row carries each meaning in, which a move writes and a refusal names.
      share: cardShare ? { util: cardShare.util, weightsGb: cardShare.weightsGb, engine: cardShare.engine, fields: cardShare.fields } : null,
      over: !!cardShare?.weightsOver || !!cardShare?.kvOver, ridesGb: cardShare?.ridesGb || 0, orRam: !!row?.autoDevice, oneCard: !!row?.oneCard,
      // How fast such a start can answer as laid out (DecodeSpeed): the words of weights left in RAM say what the trips cost.
      speed: cardShare?.speed ?? null,
      // Where the rack may lay it (machine-plan.js CellMove): its family of runners, what it can compute on, how it lies on a card.
      family, cpuOk: !!caps?.cpu, gpuOk: caps ? !!caps.gpu : true, onCard, parallel: Number(cardShare?.tp) > 1, asksFor,
      // A launch not made yet, laid by default where it fits best while its ENV pins no card (`defaultCard`), and the file it runs: a cell of
      // the same file pinned on this machine says where it ran.
      pickCard: !!pickCard, file: String(config?.MODEL_FILE ?? ""),
      // What is known of its RAM before the start: the rule its launcher takes it by (the registry's ramPlan: InferSSD's free RAM less what
      // it leaves the host, issue #144), or the figure its start reserves there (`fixedMiB`: a Qwen4 build's, LaidRow, #578).
      ramPlan: row?.ramPlan?.takesFree || row?.ramPlan?.fixedMiB ? row.ramPlan : null,
    };
  }

  /** The card a launch not pinned yet lies on by default (issue #100: a Basalt launch, locked, lay on GPU 0 — «≈23.3 GB · 97% of the card»,
   *  0.6 GB left — where the same cell had run on GPU 1 with 31 GB): the card a cell of the same file on this machine is pinned to, while it
   *  fits there; else the card it fits on with the most room left, the lower first of two alike; "" when it fits none, when its ENV pins a card
   *  already, or for the facts of a cell that is kept (`pickCard`), which starts where its pin says — card 0 with none — and is drawn there.
   *  A launch's Start pins the card it is laid on (machine-plan.js PinnedMove): it cannot start without a plan. `left` (the card's index as
   *  text) → what it would leave free there, GB, or null where it does not fit. */
  static defaultCard(node, facts, left) {
    if (!facts?.pickCard || CardPin.pin(String(facts.fields?.ENV ?? ""))) return "";
    const room = new Map((node?.gpus || []).map((g) => [String(g.index), left(String(g.index))]));
    const fits = [...room.keys()].filter((index) => Number.isFinite(room.get(index)));
    const file = String(facts.file || "");
    const ran = file ? (node?.servers || []).filter((s) => String(s?.slotConfig?.MODEL_FILE ?? "") === file)
      .map((s) => CellFit.pinOf(s)).find((index) => fits.includes(index)) : "";
    return ran || fits.sort((a, b) => room.get(b) - room.get(a) || Number(a) - Number(b))[0] || "";
  }

  /** What a start that takes a share of its cards (CardShare) asks of each card it takes, its weights cut evenly over them, less those that
   *  stay in RAM. */
  static asksOf(share) {
    const weightsPerCard = share.weightsGb > 0 && share.tp > 0 ? share.weightsOnCardGb : null;
    return share.cards.map((g, i) => ({ index: String(g.index), mib: share.perCardGb[i] * 1024,
                                        weightsMib: weightsPerCard === null ? null : Math.min(weightsPerCard, share.perCardGb[i]) * 1024 }));
  }

  constructor(facts = {}) {
    this.facts = facts;
    // A size of nothing is no size: a file nobody measured, a vLLM start that takes no card.
    const bytes = CardRoom.said(facts.bytes);
    this.bytes = bytes > 0 ? bytes : null;
  }

  /** A field of the cell's config, as the builder kept it. */
  field(key) {
    return String(this.facts.fields?.[key] ?? "");
  }

  /** What it weighs, GB, or null. */
  get needGb() {
    return this.bytes === null ? null : this.bytes / GIB;
  }

  nowhere(verdict, needGb = this.needGb) {
    return { verdict, cards: [], ramGb: 0, needGb };
  }

  /** The estimate stays short. Only a past run, never an engine requirement, can leave the start open (#712). */
  shortOfRoom() {
    const place = this.nowhere("none");
    return this.facts.source === "ran" && !this.facts.share && !this.facts.ramPlan ? { ...place, peakShort: true } : place;
  }

  /** What the machine's RAM has free, GB, or null when it does not say. */
  static ramFree(node) {
    const ram = node?.cpu?.ram || {};
    const total = CardRoom.said(ram.totalGb);
    const used = CardRoom.said(ram.usedGb);
    return total && used !== null ? Math.max(0, total - used) : null;
  }

  /** All of it in RAM, while the RAM has the room — its weights and its cache apart where the builder knew them. */
  inRam(node) {
    const need = this.needGb;
    const free = CellFit.ramFree(node);
    if (!(need > 0) || free === null) return this.nowhere("unknown");
    if (need > free) return this.shortOfRoom();
    const split = this.facts.split;
    return { verdict: "ram", cards: [], ramGb: need, needGb: need, ...(split ? { ramWeightsGb: split.weightsGb, ramCacheGb: split.cacheGb } : {}) };
  }

  /** A place with the RAM known of its start (`facts.ramPlan`). A figure the start reserves (#578) is laid as it is (`ramGb`): whether the
   *  machine has it free is its scout's to say at the start, not this page's. A share its runner's launcher takes from the machine's free RAM
   *  at its start (placement.js FreeRamStart; issue #144: «≈31.0 GB · fits on GPU 1» of an assembly that took 50 GB of RAM) is laid as the rule
   *  says (`ramGb`, `ramRule`); "none" when that leaves its launcher no more than its floor (`ramShort`, what was free and what it needs); a
   *  machine that does not say its RAM leaves the share not known (`ramUnknown`), never 0. A start with neither: the place as laid. */
  withRam(place, node) {
    const reservedGb = Number(this.facts.ramPlan?.fixedMiB || 0) / 1024;
    if (reservedGb > 0) return { ...place, ramGb: reservedGb, needGb: place.needGb + reservedGb };
    const start = FreeRamStart.of(this.facts.ramPlan, CellFit.ramFree(node));
    if (!start) return place;
    if (!start.known) return { ...place, ramUnknown: true };
    if (!start.fits) return { ...this.nowhere("none", place.needGb), ramShort: { freeGb: start.freeGb, needGb: start.needGb } };
    return { ...place, ramGb: start.takesGb, needGb: place.needGb + start.takesGb, ramRule: { reserveGb: start.reserveGb } };
  }

  /** {verdict, cards: [{index, gb, weightsGb?, cacheGb?}], ramGb, ramWeightsGb?, ramCacheGb?, needGb}: verdict one of cards,
   *  card, free, spill, kvRam, ram, none, unsized (the card is known, what it takes there is not: gb 0, needGb null),
   *  unknown; the weights and the cache told apart where the way knows them. The base
   *  knows no way: a runner that lays its memory where nobody here can say (an engine's cell, a command's). */
  place() {
    return this.nowhere("unknown");
  }
}

class RamFit extends CellFit {
  place(node) {
    return this.inRam(node);
  }
}

class SpreadFit extends CellFit {
  place(node) {
    const need = this.needGb;
    if (!(need > 0)) return this.nowhere("unknown");
    const gpus = node?.gpus || [];
    // No card on the machine: llama.cpp computes on the CPU.
    if (!gpus.length) return this.inRam(node);
    const f = this.facts;
    const held = PlacementPlan.heldBy({ fit: this.field("FIT"), nGpuLayers: this.field("N_GPU_LAYERS"), tensorSplit: this.field("TENSOR_SPLIT"),
                                        nCpuMoe: this.field("N_CPU_MOE"), cpuMoe: this.field("CPU_MOE") });
    // A layer count set by hand, or experts sent to the CPU by hand: what stays on the cards is the model's layers' to say, and
    // the size of the files does not say it (the plan does, from the model's header).
    if (held === "moe" || (held === "layers" && PlacementPlan.fixedFrom(this.field("N_GPU_LAYERS"), Infinity) !== Infinity)) {
      return this.nowhere("unknown");
    }
    const named = PlacementPlan.devices(this.field("DEVICE"), gpus.map((g) => Number(g.index)));
    const cards = gpus.filter((g) => named.includes(Number(g.index))).map((g) => ({ index: Number(g.index), free: CardRoom.freeMiB(g) }))
      .sort((a, b) => a.index - b.index);
    if (!cards.length || cards.some((c) => c.free === null)) return this.nowhere("unknown");
    const tensor = f.mode === "tensor";
    const limits = PlacementPlan.limitsFrom({ mode: tensor ? "tensor" : "layer", fitTarget: this.field("FIT_TARGET"),
                                              tensorSplit: this.field("TENSOR_SPLIT"), cards: cards.map((c) => ({ index: c.index, freeGb: c.free / 1024 })) });
    const room = limits.reduce((sum, gb) => sum + gb, 0);
    const laid = (share) => cards.map((c, i) => ({ index: String(c.index), gb: share(limits[i]) })).filter((c) => c.gb > 0);
    if (need <= room) {
      const parts = laid((gb) => (need * gb) / room);
      return { verdict: parts.length > 1 ? "cards" : "card", cards: parts, ramGb: 0, needGb: need };
    }
    // Only a cell left to fit itself sends what its cards cannot hold to RAM; a split set by hand loads as written, or fails.
    if (tensor || held !== null) return this.nowhere("none");
    const free = CellFit.ramFree(node);
    if (free === null) return this.nowhere("unknown");
    const spill = need - room;
    return spill <= free ? { verdict: "spill", cards: laid((gb) => gb), ramGb: spill, needGb: need } : this.nowhere("none");
  }
}

/** llama.cpp with its model's header: the cell window's own plan, against the free room of the cards its DEVICE names now. */
class PlanFit extends SpreadFit {
  static VERDICTS = { fits: null, spill: "spill", kvRam: "kvRam", over: "none", ramShort: "none" };

  place(node) {
    const gpus = node?.gpus || [];
    // No card on the machine: llama.cpp computes on the CPU, its weights and its cache in RAM.
    if (!gpus.length) return this.inRam(node);
    const named = PlacementPlan.devices(this.field("DEVICE"), gpus.map((g) => Number(g.index)));
    const cards = gpus.filter((g) => named.includes(Number(g.index))).map((g) => ({ index: Number(g.index), free: CardRoom.freeMiB(g) }));
    if (!cards.length || cards.some((c) => c.free === null)) return this.nowhere("unknown");
    const placed = PlacementPlan.from({
      facts: { model: this.facts.model, mode: this.facts.mode, ramFreeGb: CellFit.ramFree(node), cores: 1,
               cards: cards.map((c) => ({ index: c.index, freeGb: c.free / 1024 })) },
      get: (key) => this.field(key),
    }).placed();
    if (!(placed.verdict in PlanFit.VERDICTS)) return this.nowhere("unknown");
    // A speculative draft is weights too: with the model's, so that weights and cache make up what a card holds.
    const parts = placed.cards.filter((c) => c.totalGb > 0)
      .map((c) => ({ index: String(c.index), gb: c.totalGb, weightsGb: c.weightsGb + c.draftGb, cacheGb: c.kvGb + c.buffersGb }));
    const ram = placed.ram;
    const needGb = parts.reduce((sum, c) => sum + c.gb, 0) + ram.totalGb;
    const verdict = PlanFit.VERDICTS[placed.verdict] ?? (parts.length > 1 ? "cards" : "card");
    // A plan that does not fit — a card given more than its room, or more in RAM than the machine has free — draws nothing.
    if (verdict === "none") return this.nowhere("none", needGb);
    // Whole layers dealt out can be named; experts in RAM, or a tensor split where every card holds a part of every layer, cannot.
    const dealt = this.facts.mode === "tensor" || ram.expertLayers > 0 ? null
      : Object.fromEntries([["ram", ram.layers], ...placed.cards.map((c) => [String(c.index), c.layers])]);
    return { verdict, cards: parts, ramGb: ram.totalGb, ramWeightsGb: ram.weightsGb + ram.draftGb, ramCacheGb: ram.kvGb, needGb,
             ...(dealt ? { layers: dealt } : {}) };
  }
}

class CardFit extends CellFit {
  place(node) {
    const need = this.needGb;
    const gpus = node?.gpus || [];
    // A launch not pinned yet goes where it fits with the most room (CellFit.defaultCard); a cell that is kept, where its pin says.
    const room = (index) => {
      const free = CardRoom.freeMiB(gpus.find((g) => String(g.index) === index));
      return need > 0 && free !== null && need * 1024 <= free ? (free - need * 1024) / 1024 : null;
    };
    const index = CellFit.defaultCard(node, this.facts, room) || CardPin.card(this.field("ENV"));
    const card = index === "" ? null : gpus.find((g) => String(g.index) === index);
    // A runner that picks its device itself computes on the CPU of a machine with no card.
    if (!card) return this.facts.orRam && !gpus.length ? this.inRam(node) : this.nowhere("unknown");
    // A server that runs on one card (the registry's oneCard) has its card before its size: the pin, else card 0, where the
    // start lands (CUDA_DEVICE_ORDER=PCI_BUS_ID). What it takes there is not known, and nothing is laid there as if it were —
    // the card is named and the lane says so (the owner, 2026-10-27: a whisper cell and a seamless one read "place not known"
    // on a machine whose 3090 they start on). Any other runner walks this way too — a command, a server that picks its device
    // — and its card is a guess until it has a size: "unknown".
    if (!(need > 0)) return this.facts.oneCard ? { verdict: "unsized", cards: [{ index, gb: 0 }], ramGb: 0, needGb: null } : this.nowhere("unknown");
    const free = CardRoom.freeMiB(card);
    if (free === null) return this.nowhere("unknown");
    if (need * 1024 <= free) return this.withRam({ verdict: "card", cards: [{ index, gb: need }], ramGb: 0, needGb: need }, node);
    return this.facts.orRam ? this.inRam(node) : this.shortOfRoom();
  }
}

class FreeFit extends CellFit {
  place(node) {
    const f = this.facts;
    const at = (env) => FreeVramStart.of({ floorMiB: f.floorMiB, everyCard: f.everyCard },
      { env, reserve: f.reserve, gpus: node?.gpus || [], devices: this.field(f.deviceField) });
    // A launch not pinned yet takes the card with the most free memory — its cache's budget there (Basalt: the card's memory is a cache
    // budget, not its pack's size) — or where a cell of its file ran (CellFit.defaultCard); a cell that is kept, where its pin says.
    const best = !f.everyCard && CellFit.defaultCard(node, f, (index) => {
      const there = at(CardPin.write(this.field("ENV"), index));
      return there?.known && there.fits ? there.addGb : null;
    });
    const start = at(best ? CardPin.write(this.field("ENV"), best) : this.field("ENV"));
    if (!start || !start.known) return this.nowhere("unknown", null);
    if (!start.fits) return this.nowhere("none", start.needMiB / 1024);
    return { verdict: "free", cards: start.places, ramGb: 0, needGb: start.addGb };
  }
}

class AsksFit extends CellFit {
  place(node) {
    const asks = this.facts.asks || [];
    if (!asks.length) return this.nowhere("unknown");
    const gpus = node?.gpus || [];
    const free = asks.map((a) => CardRoom.freeMiB(gpus.find((g) => String(g.index) === String(a.index))));
    if (free.some((mib) => mib === null)) return this.nowhere("unknown");
    // Its weights not fitting the share it asks (CardShare.weightsOver) fail its start as surely as a card short of it.
    if (this.facts.over) return this.shared(this.nowhere("none"), "over");
    if (asks.some((a, i) => free[i] < a.mib)) return this.shared(this.shortOfRoom(), "room");
    // Weights left in RAM (its field of them, vLLM's CPU_OFFLOAD_GB) need the room there: a machine that says how much it has refuses them
    // as a card would.
    const rides = Number(this.facts.ridesGb) || 0;
    const ram = node?.cpu?.ram;
    if (rides > 0 && Number.isFinite(ram?.usedGb) && rides > Number(ram.totalGb) - ram.usedGb) return this.shared(this.nowhere("none"), "ram");
    const cards = asks.map((a) => ({ index: String(a.index), gb: a.mib / 1024,
                                      ...(a.weightsMib === null || a.weightsMib === undefined ? {}
                                        : { weightsGb: a.weightsMib / 1024, cacheGb: (a.mib - a.weightsMib) / 1024 }) }));
    const speed = rides > 0 && this.facts.speed ? { speed: this.facts.speed } : {};
    return this.shared({ verdict: rides > 0 ? "rides" : cards.length > 1 ? "cards" : "card", cards, ramGb: rides, needGb: this.needGb, ...speed });
  }

  /** The place with what its figure is (issue #147): the share the engine takes of each card it takes — a part of the card whatever the model
   *  weighs, not what the model needs — what the model itself weighs (null: not known), and, where it does not fit, why: the cards are short
   *  of that share (`room`), the model with its cache does not fit that share (`over`), the RAM has no room for the weights it leaves there
   *  (`ram`). The words are the estimate's (launch-path-state.js PlaceEstimate). */
  shared(place, short = "") {
    const share = this.facts.share;
    if (!share) return place;
    const weights = Number(share.weightsGb);
    return { ...place, share: { pct: Math.round(Number(share.util) * 100), weightsGb: weights > 0 ? weights : null, short, field: share.fields?.share } };
  }
}

/** The ways, by the name the board's builder gives them. */
const FITS = { ram: RamFit, spread: SpreadFit, plan: PlanFit, card: CardFit, free: FreeFit, asks: AsksFit };
