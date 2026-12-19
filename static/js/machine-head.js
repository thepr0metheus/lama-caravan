import { MachineSize } from "./machine-size.js";
import { CaravanIcon } from "./caravan-icons.js";
// The head of a machine's page: who the machine is, what it does now, and where its memory goes — the map the page leads with
// (variant В «Карта памяти» of the screens' redesign, the owner's choice of 2026-10-25; 1.3.630 drew variant А's head and band).
// A lane per card and one for the RAM, every cell that holds memory a block of its measured share, named inside while it is wide
// enough; under the lanes the cells on their way. The list of models and the machine's disk and activity open on the right edge (#491).
// A standing cell is laid by the cell window's own plan where its model is known (part 3, 1.3.635).
// A click on a block, a chip or a cell's row in the list chooses the
// cell: its row in the list says what it does and holds, compact, and opens the cell window, which says the rest and gives its Start or
// Stop (issue #50); a chosen stopped cell shows dashed on the lanes where it would go.
// Drawn from the parts (ui-parts.js). Every button carries the attributes the board's listeners already bind by (topology-render.js,
// remote-cells.js, card-fold.js), so an item of the "⋯", a Start or Stop of a cell's row or Add model does what its button did.
//
// What the head needs from the board's own module — a card's outside owners, how long a silent machine has been silent, what the
// board's builder said of each cell (its name, its window, its start and stop, its work, its size) — comes in as a parameter:
// topology-nodes.js draws the head, and the head importing it back would be a cycle.
//
// A cell is known here by its own name, `cellId`, and by nothing else: the page's choice, its blocks and rows, its plan are keyed by it.
// A cell holds a port only while it runs, so the page shows no port: a cell is named as the board's builder names it — its model, its
// label — and by its cellId where nothing names it (MachineMap.nameOf). The machine's cells stand in the order they were made.
import { DiskPlan } from "./disk-plan.js";
import { RackGauge } from "./rack-gauge.js";
import { lang as pageLang, t } from "./i18n.js";
import { CellCall } from "./cell-call.js";
import { LastStop } from "./last-stop.js";
import { LibraryLack } from "./library-lack.js";
import { ModelCacheLine } from "./model-cache.js";
import { SwitchState } from "./launch-switch-state.js";
import { CellMemory } from "./cell-memory.js";
import { CellSpeed } from "./cell-speed.js";
import { CellFit } from "./cell-fit.js";
import { PeakMark } from "./peak-mark.js";
import { FreeWords } from "./free-words.js";
import { ModelCopy, ModelLoad } from "./model-copy.js";
import { ModelRating } from "./model-rating.js";
import { ModelEngines } from "./model-engines.js";
import { EngineGroups } from "./engine-groups.js";
import { EngineMark } from "./engine-mark.js";
import { CellContext } from "./card-rows.js";
import { FoldPeek } from "./card-fold.js";
import { CellMove, CellRam, MACHINE_PLAN, MachineDrag, MachineRoom } from "./machine-plan.js";
import { CardFigures } from "./card-figures.js";
import { RackFace } from "./rack-face.js";
import { RackDisk } from "./rack-disk.js";
import { DecodeSpeed } from "./decode-speed.js";
import { CardRoom } from "./placement.js";
import { MachineModels, MACHINE_MODELS } from "./machine-models.js";
import { MACHINE_BUILD, MachineBuild } from "./machine-build.js";
import { MachineDrawer } from "./machine-drawer.js";
import { MachineHeat } from "./machine-heat.js";
import { OnDemandList } from "./on-demand-list.js";
import { LAUNCH_SAFETY_MOTION } from "./launch-safety.js";
import { LaunchWorkspace } from "./launch-workspace.js";
import { RackFlow } from "./rack-flow.js";
import { Band, Button, Frame, Lane, Menu, Meter, RackLegend } from "./ui-parts.js";
import { TitleWords } from "./title-words.js";
import { UiStrips } from "./ui-strips.js";
import { escapeHtml } from "./utils.js";

const GIB = 2 ** 30;

// Where a stopped cell would go lives in cell-fit.js (#677); the head still exports it, so a reader of this module is unchanged.
export { CellFit };

/**
 * How a machine's lanes share one scale: a gigabyte is as long on a card as in RAM, so the eye compares them, and the largest card's
 * bar takes the share of the row its size says, with what is left for the words beside the bars. A machine whose RAM dwarfs its cards
 * (or the other way round) would leave a bar too short to read or no room for the words: the cards' column stays within TRACK, and a
 * RAM that then would not fit the row on the same scale takes the whole row on a scale of its own (`shared` says which). Sizes nobody
 * reported take no part: a lane without one draws no bar.
 */
export class RackScale {
  static TRACK = { min: 38, max: 62 };
  /** Less room than this on a device, GB, is no room to offer a handle for. */
  static ROOM_GB = 0.5;

  /** @param cards the cards' sizes, in any one unit; @param ram the RAM's, in the same */
  constructor(cards = [], ram = null) {
    const sizes = (cards || []).map(Number).filter((n) => n > 0);
    this.largest = sizes.length ? Math.max(...sizes) : 0;
    this.ram = Number(ram) > 0 ? Number(ram) : 0;
    const whole = Math.max(this.largest, this.ram);
    const track = !this.largest ? 100 : Math.min(RackScale.TRACK.max, Math.max(RackScale.TRACK.min, (this.largest * 100) / whole));
    const onScale = this.largest && this.ram ? (this.ram * track) / this.largest : 100;
    this.track = RackScale.two(track);
    this.shared = onScale <= 100 + 1e-9;
    this.ramBar = this.shared ? RackScale.two(onScale) : 100;
  }

  static two(value) {
    return Math.round(value * 100) / 100;
  }

  /** The share of the row a card's bar takes, in percent. */
  cardBar(size) {
    return Number(size) > 0 && this.largest ? RackScale.two((Number(size) * this.track) / this.largest) : this.track;
  }
}

// The adjacent label names the device for assistive technologies.
export class LanePicture {
  static html(kind) {
    if (!["card", "ram", "disk"].includes(kind)) throw new TypeError(kind);
    return `<span class="machine-lane-pic" data-machine-lane-pic="${kind}" aria-hidden="true">${RackFace.icon(kind)}</span>`;
  }
}

// Keep the cache as the drop target of a shared filesystem. Equal byte counts are never an identity.
export class ShelfLanes {
  constructor(node) {
    this.line = ModelCacheLine.of(node, true);
  }

  static of(node) {
    return new ShelfLanes(node);
  }

  /** The machine's shelves as lanes, the model cache first; none for a machine whose scout keeps no cache. */
  lanes() {
    const line = this.line;
    if (!line.drawn) return [];
    const cache = line.off ? null : this.cache();
    const work = line.work ? this.work() : null;
    const a = line.facts.disk, b = line.work?.disk;
    const shared = line.shared ? DiskPlan.same(a, b) : a && b && (a.device && b.device ? a.device === b.device : a.mount && a.mount === b.mount);
    if (!cache || !work || !shared) return [cache, work].filter(Boolean);
    const blocks = [cache, work].flatMap(lane => lane.contents.map(block => ({
      ...block, title: lane.label + " · " + block.title, name: lane.label + " · " + block.name,
    })));
    return [this.lane("cache", { folder: [line.folder, line.work.dir].join(" · "), disk: line.disk || line.workDisk, spins: line.workSpins,
      blocks, held: work.held, shared:true, mount: a.mount || b.mount || a.device || b.device })];
  }

  /** A block of the shelf: its size in GB, its look, its words. */
  static block(bytes, kind, name, short, more = "") {
    const gb = bytes / GIB;
    const figure = `${MachineMap.gb(gb)} ${MachineSize.unit}`;
    return { value: gb, ...(kind ? { kind } : {}), name, short, figure, title: [`${name} · ${figure}`, more].filter(Boolean).join(" · ") };
  }

  /** What the disk holds past the shelf's own blocks, hatched, its hover saying whose it may be. */
  static rest(disk, own) {
    const rest = disk.totalBytes - disk.freeBytes - own;
    return rest > 0 ? [ShelfLanes.block(rest, "other", t("machineShelfOther"), t("machineShelfOtherShort"), t("machineShelfOtherTitle"))] : [];
  }

  /** The lane of one shelf: `which` "cache" or "work", its folder, its disk, whether that disk spins, its blocks. */
  lane(which, { folder, disk, spins, blocks, held, mount, shared = false }) {
    const kind = spins === null ? "" : spins ? "HDD" : "SSD";
    const total = disk ? disk.totalBytes / GIB : null;
    const room = disk ? LaneRoom.of(disk.freeBytes / GIB, 0) : LaneRoom.UNSAID;
    const own = blocks.reduce((sum, block) => sum + block.value * GIB, 0);
    return {
      device: "shelf", shared, deviceName: mount || folder, contents: blocks, held, freeBytes: disk?.freeBytes,
      // Which shelf it is: a part of a model carried onto the rack judges a shelf by it (part-places.js PartCarry, "shelf:<which>", issue #504).
      which,
      label: t(mount ? "hardwareDisk" : which === "cache" ? "machineShelfCache" : "machineShelfWork"),
      detail: mount ? folder : "",
      side: [mount, kind, disk ? RackGauge.size(disk.totalBytes) : "", mount ? "" : folder, held].filter(Boolean).join(" · "),
      free: room.words,
      freeTitle: room.title,
      total,
      blocks: disk ? [...blocks, ...ShelfLanes.rest(disk, own)] : [],
      foot: disk ? "" : t("machineShelfUnmeasured"),
      pic: LanePicture.html("disk"),
      attrs: `data-t="machine-map-shelf" data-t-id="${which}"`,
      metrics: [{}, {}, {}],
    };
  }

  /** The model cache: its copies as one block (their sum is what the scout says), and the files it did not download. */
  cache() {
    const line = this.line;
    const copies = line.copies;
    const names = copies ? copies.files.join(", ") : "";
    const held = line.heldBytes;
    const blocks = [
      ...(held > 0 ? [ShelfLanes.block(held, "copy", t("machineShelfCopies"), t("machineShelfCopiesShort"), names)] : []),
      ...(line.foreign ? [ShelfLanes.block(line.foreign.bytes, "other", t("machineShelfForeign"), t("machineShelfForeignShort"))] : []),
    ];
    return this.lane("cache", { folder: line.folder, disk: line.disk, spins: null, blocks, held: "" });
  }

  /** The SSD cache of the engines: each model's copy by its name, what the cells made from them; the copies' sum where no list is said. */
  work() {
    const line = this.line;
    const inventory = line.workInventory;
    const copies = inventory
      ? inventory.filter((row) => row.bytes > 0).map((row) => ShelfLanes.block(row.bytes, "copy", row.name, row.name.split("/").pop(),
        [row.inUse ? t("machineShelfInUse") : "", row.complete === false ? t("machineShelfPartial") : ""].filter(Boolean).join(" · ")))
      : line.workModelsBytes > 0 ? [ShelfLanes.block(line.workModelsBytes, "copy", t("machineShelfCopies"), t("machineShelfCopiesShort"))] : [];
    const made = line.workMadeBytes;
    const blocks = [...copies, ...(made > 0 ? [ShelfLanes.block(made, "other", t("machineShelfMade"), t("machineShelfMadeShort"))] : [])];
    const used = inventory ? inventory.filter((row) => row.inUse).length : 0;
    return this.lane("work", { folder: line.work.dir, disk: line.workDisk, spins: line.workSpins, blocks,
                               held: used ? t("machineShelfAssemblies", { n: used }) : "" });
  }
}

// Short legend words. The rack itself shows current and projected space separately (#698).
export class LaneRoom {
  /** The machine does not say the device's figures: the room says nothing — not «0 free». */
  static UNSAID = new LaneRoom("", "");

  constructor(words, title) {
    this.words = words;
    this.title = title;
  }

  /** `freeGb` free on the device now, `comingGb` what a start in hand will lay on it (MachineMap.claimsRoom). */
  static of(freeGb, comingGb) {
    if (comingGb > 0) {
      const gb = `≈${MachineMap.gb(Math.max(0, freeGb - comingGb))}`;
      return new LaneRoom(t("machineLaneLeft", { gb }), t("machineLaneLeftTitle", { gb }));
    }
    const gb = MachineMap.gb(Math.max(0, freeGb));
    return new LaneRoom(t("machineLaneFree", { gb }), t("machineLaneFreeTitle", { gb }));
  }
}

/** Scope readings and their marks on the RAM lane. The marks are an overlay so they cannot claim any of the machine's RAM. */
class RamLaneLimits {
  constructor(memory) {
    this.scope = CellMemory.scopeOf(memory);
  }

  words() {
    const scope = this.scope;
    if (!scope) return t("machineRamScopeUnknown");
    return [
      t("machineRamScopeCharge", { charge: CellMemory.gb(scope.charge) }),
      this.limitWords("MemoryHigh", scope.soft, "machineRamScopeSoft"),
      this.limitWords("MemoryMax", scope.hard, "machineRamScopeHard"),
      scope.ceiling === null ? "" : t("machineRamScopeShared"),
    ].filter(Boolean).join(" ");
  }

  limitWords(name, bytes, meaning) {
    if (bytes === null) return t("machineRamScopeLimitUnknown", { name });
    const delta = bytes - this.scope.charge;
    const gb = CellMemory.gb(Math.abs(delta));
    const room = delta < 0 ? t("machineRamScopeOver", { gb }) : t("machineRamScopeRoom", { gb });
    return t(meaning, { gb: CellMemory.gb(bytes), room });
  }

  marks(start, totalBytes) {
    const scope = this.scope;
    if (!scope) return "";
    const limits = [["soft", scope.soft], ["hard", scope.hard === scope.soft ? null : scope.hard]];
    return limits.map(([kind, bytes]) => {
      if (bytes === null) return "";
      const from = start + Math.min(scope.charge, bytes) / totalBytes * 100;
      const end = start + bytes / totalBytes * 100;
      if (from > 100) return "";
      const to = Math.min(100, end);
      const offScale = end > 100 ? " is-off-scale" : "";
      return `<span class="ui-lane-limit ui-lane-limit--${kind}${offScale}" style="--limit-from: ${RackScale.two(from)}%; --limit-to: ${RackScale.two(to)}%"></span>`;
    }).join("");
  }

  static html(total, blocks) {
    let start = 0;
    const totalBytes = total * GIB;
    // The same cut that positions the filled blocks also sets each scope's origin, including the system's share before it.
    return (Meter.cut(total, blocks) || []).map(({ part, width }) => {
      const marks = part.ramLimits?.marks(start, totalBytes) || "";
      start += width;
      return marks;
    }).join("");
  }
}

/**
 * The lanes laid out as a rack (the owner's choice К1, 2026-10-31: "which part of the cards is taken by which model, and by which
 * part of it"; thin rows Д1 and the list П3, 2026-11-02: 429 px of them, and names beside each lane read as a heap). A lane is one row, its
 * blocks in the colours of their cells. What lies on the rack is said once, in the list beside it (RackLegend): each holder, how much in
 * all. Placement stays on the lanes and in the hover. Each piece says its own words — which part of the cell it is, which layers, the price of RAM — in its hover and in the
 * hover of its row. A line sews one cell's pieces together across the lanes, passing a lane it has nothing on: drawn for what is planned,
 * chosen or under the pointer. Measured pieces say their measured figures; the chosen stopped cell's say what its way would lay there.
 */
export class MachineRack {
  /** Other processes get a note of their own from this size, GB; smaller, they are hatch and a hover. */
  static NOTE_OTHER_GB = 1;

  constructor(map) {
    this.map = map;
  }

  /** The owner of a block: the cellId of the cell it belongs to, measured or to come, or "" for other processes. */
  static ownerOf(block) {
    return String(block.cellId || block.ghostOf || "");
  }

  /** The lanes each cell has a piece on: cellId → [lane's position], in the lanes' order. */
  static spread(lanes) {
    const spread = new Map();
    lanes.forEach((lane, i) => {
      if (!lane.total) return;
      for (const cellId of new Set(lane.blocks.map(MachineRack.ownerOf).filter(Boolean))) {
        spread.set(cellId, [...(spread.get(cellId) || []), i]);
      }
    });
    return spread;
  }

  /** Where the bar's free part starts, in percent of it: a line leaves the bar there, and crosses nothing that lies on it. */
  static freeFrom(lane) {
    return RackScale.two((Meter.cut(lane.total, lane.blocks) || []).reduce((sum, { width }) => sum + width, 0));
  }

  /** What a piece says of itself after its figure: which part of the cell it is, or how much of the device it takes; its runner. */
  partWords(i, gb, where, runner) {
    const n = where.length;
    const share = n > 1 ? t("machineNotePart", { i: where.indexOf(i) + 1, n }) : this.deviceShare(gb, this.lanes[i]);
    return [share, runner].filter(Boolean);
  }

  deviceShare(gb, lane) {
    const whole = lane.ram ? Number(lane.total) : Number(lane.total) / 1024;
    if (!(whole > 0)) return "";
    return t(lane.ram ? "machineNoteRam" : "machineNoteCard", { pct: Math.round((gb * 100) / whole) });
  }

  /** How fast a cell generates now: only while it answers a request. A held figure is no speed of now. */
  static speedOf(server) {
    const speed = new CellSpeed(server, true);
    return speed.working && speed.speed > 0 ? String(Math.round(speed.speed)) : "";
  }

  /** The note of a cell's piece on the lane at `i`. */
  note(i, cellId, where, ghost) {
    const lane = this.lanes[i];
    const blocks = lane.blocks.filter((b) => MachineRack.ownerOf(b) === cellId);
    const server = this.map.serverOf(cellId);
    const facts = this.map.cells.get(cellId) || {};
    const coming = !!ghost && ghost.cellId === cellId;
    const value = blocks.reduce((sum, b) => sum + Number(b.value || 0), 0);
    const gb = lane.ram ? value : value / 1024;
    const figure = `${coming ? "≈" : ""}${MachineMap.gb(gb)} ${MachineSize.unit}`;
    const layers = coming ? this.layerWords(ghost.place, lane) : "";
    // A "free" build's pieces on several lanes say which weights each holds (free-words.js), not "part 1 of 2".
    const own = (where.length > 1 && FreeWords.of(facts.fit, lane.ram, server, coming)) || this.partWords(i, gb, where, layers ? "" : String(facts.runner || ""));
    // A piece of llama.cpp's in RAM is computed there: the rack says so, it is the price of laying it there.
    const cpu = coming && lane.ram && where.length > 1 && facts.fit?.family === "llama" ? t("machineNoteCpu") : "";
    // The weights in RAM of an engine that takes a share of its cards (vLLM's) are computed on the card: they come there for every pass. The
    // opposite price, and the rack says it as plainly.
    const rides = lane.ram && facts.fit?.family === "share" ? t("machineNoteRides") : "";
    const words = [figure, ...own, layers, cpu, rides].filter(Boolean).join(" · ");
    const name = this.map.fullNamed(cellId);
    // A cell on its way that holds memory already (issue #98: a start whose process runs; warming up, #174): its pieces are measured, not to
    // come, and its row stands with the cells on their way. The phase answers it — the same answer the band and the switch read.
    const loading = !coming && CellMemory.onItsWay(MachineMap.phase(server));
    return { cellId, name, gb, coming, words, title: `${name} · ${words}`, on: this.map.chosen === cellId,
             ...(blocks[0].ramLimits ? { ramLimits: blocks[0].ramLimits } : {}),
             doing: server ? this.doingOf(server) : "", ...(loading ? { loading: true } : {}),
             ...(coming ? { kind: "estimate" } : { series: blocks[0].series }) };
  }

  /** Which of the model's layers a piece to come holds, while the plan deals whole layers: llama.cpp keeps the first in RAM, and
   *  then the cards take them in order. Nothing when it cannot say: experts in RAM, or a tensor split, leave no range of layers. */
  layerWords(place, lane) {
    const dealt = place?.layers;
    if (!dealt) return "";
    const key = lane.ram ? "ram" : lane.cardIndex;
    const here = Number(dealt[key] || 0);
    if (!(here > 0)) return "";
    let from = Number(dealt.ram || 0);
    if (lane.ram) from = 0;
    else {
      for (const card of this.lanes.filter((l) => !l.ram)) {
        if (card === lane) break;
        from += Number(dealt[card.cardIndex] || 0);
      }
    }
    return t("machineNoteLayers", { from, to: from + here - 1 });
  }

  /** The notes of the lane at `i`: its cells' pieces in the order of its blocks, and other processes large enough to name. */
  notes(i, spread, ghost) {
    const lane = this.lanes[i];
    if (!lane.total) return [];
    const seen = new Set();
    const notes = [];
    for (const block of lane.blocks) {
      const cellId = MachineRack.ownerOf(block);
      if (!cellId) {
        const gb = lane.ram ? Number(block.value) : Number(block.value) / 1024;
        if (!lane.ram && gb >= MachineRack.NOTE_OTHER_GB) notes.push({ cellId: "", name: block.name, gb, words: block.figure, title: block.title, kind: "other" });
        continue;
      }
      if (seen.has(cellId)) continue;
      seen.add(cellId);
      notes.push(this.note(i, cellId, spread.get(cellId) || [i], ghost));
    }
    return notes;
  }

  /** The lines of the lane at `i`: one per cell with pieces on several lanes, in its own slot, from its first lane to its last. */
  links(i, spread, ghost) {
    const lines = [...spread.entries()].filter(([, where]) => where.length > 1)
      .sort(([a], [b]) => Number(!!ghost && ghost.cellId === b) - Number(!!ghost && ghost.cellId === a));
    return lines.flatMap(([cellId, where], slot) => {
      const first = where[0];
      const last = where[where.length - 1];
      if (i < first || i > last) return [];
      const here = where.includes(i);
      const coming = !!ghost && ghost.cellId === cellId;
      const block = this.lanes[where[0]].blocks.find((b) => MachineRack.ownerOf(b) === cellId);
      return [{ slot, up: i > first, down: i < last, here, from: here ? MachineRack.freeFrom(this.lanes[i]) : 0, owner: cellId, shown: this.map.chosen === cellId,
                ...(coming ? { kind: "estimate" } : { series: block.series }) }];
    });
  }

  /** The lanes as they stand on the rack: the cards, the RAM, and the shelves of the machine's disks after them (issue #504). Each lane says
   *  which device it is (`device`: "card", "ram", "shelf"), as the one that made it knows: until #504 the RAM was "the last lane" and a card's
   *  index was read off its position, and a shelf laid after the RAM would have been taken for the RAM and the RAM for a card. A shelf holds
   *  no cell's memory: it has no notes, no lines and no handles, no drop of a drag, and a bar of its own scale — a disk of 900 GB on the
   *  cards' scale would leave them a sliver. */
  laid(lanes, ghost = null) {
    this.lanes = lanes.map((lane) => ({ ...lane, ram: lane.device === "ram", shelf: lane.device === "shelf",
                                        cardIndex: lane.device === "card" ? String(lane.cardIndex ?? "") : "" }));
    const cards = this.lanes.filter((l) => l.device === "card");
    const scale = new RackScale(cards.map((l) => (l.total || 0) / 1024), this.lanes.find((l) => l.ram)?.total);
    const spread = MachineRack.spread(this.lanes);
    const slots = [...spread.values()].filter((where) => where.length > 1).length;
    // The drag in hand, whether it has laid a plan yet or not: the lane under the pointer says whether the cell would lie there, and every lane
    // says whether it may (MachineDrag.targetsOf) — lit or dim, from the moment the cell is taken. A part of a model in hand (issue #504) is
    // judged on the shelves too, and each lane says its word (`says`): the controller's verdict of that part there.
    const drag = this.map.drag;
    return this.lanes.map((lane, i) => {
      if (lane.shelf) {
        const shelf = `shelf:${lane.which}`;
        return { ...lane, ...MachineRack.inHand(lane, drag, shelf), rack: { bar: 100, slots }, notes: [], links: [], grips: [] };
      }
      const id = lane.ram ? "ram" : lane.cardIndex;
      const notes = this.notes(i, spread, ghost);
      const told = (block) => {
        const note = block.ghostOf ? notes.find((n) => n.cellId === block.ghostOf) : null;
        const owner = MachineRack.ownerOf(block);
        const cell = this.map.cells.get(owner);
        const compact = block.kind !== "estimate-cache" && RackFace.name(cell, "", lane.ram);
        return { ...block, owner, ...(compact ? { compact } : {}), ...(owner && this.map.inspected === owner ? { inspected:true } : {}),
                 title: note ? `${note.title} · ${block.here}` : block.title };
      };
      return {
        ...lane,
        ...MachineRack.inHand(lane, drag, id),
        rack: { bar: lane.ram ? scale.ramBar : scale.cardBar((lane.total || 0) / 1024), slots },
        blocks: lane.blocks.map(told),
        notes,
        links: this.links(i, spread, ghost),
        grips: this.grips(i, ghost),
      };
    });
  }

  /** What a lane wears and says while something is carried. `marks`, by attribute, "" for one it does not wear: the ring of the lane under the
   *  pointer, and whether it may take what is in hand. They are in `attrs` for a lane drawn anew, and the live patch writes them on a lane that
   *  stays (MachineHeadLive.fill). `say` is its word of a part of a model (`sayOf`). */
  static inHand(lane, drag, id) {
    const may = drag?.targets?.[String(id)];
    const marks = { "data-machine-drop": drag && drag.drop === id ? (drag.dropOk ? "ok" : "no") : "",
                    "data-machine-target": may === undefined ? "" : may ? "ok" : "no" };
    const worn = Object.entries(marks).map(([name, value]) => (value ? ` ${name}="${value}"` : "")).join("");
    return { attrs: `${lane.attrs}${worn}`, marks, say: MachineRack.sayOf(drag, id) };
  }

  /** What a lane says of a part of a model in hand (issue #504): {tone, words, title, star, drop, attrs}, or null while no part is carried.
   *  `drop` is the ring of the lane under the pointer, so the live patch sees the pointer move (MachineHeadLive.lanesOf, `Lane.sayKey`). */
  static sayOf(drag, id) {
    const said = drag?.says?.[String(id)];
    if (!said) return null;
    return { ...said, drop: drag.drop === id ? (drag.dropOk ? "ok" : "no") : "",
             attrs: `data-t="machine-map-say" data-t-id="${escapeHtml(String(id))}" data-t-state="${escapeHtml(said.tone)}"` };
  }

  /** Where a holder lies, as a word: the cards in runs, "GPU 1–4", and the RAM. */
  static whereWords(lanes) {
    const cards = lanes.filter((lane) => !lane.ram).map((lane) => Number(lane.cardIndex)).sort((a, b) => a - b);
    const runs = [];
    for (const card of cards) {
      const run = runs[runs.length - 1];
      if (run && run[1] === card - 1) run[1] = card;
      else runs.push([card, card]);
    }
    const said = runs.map(([from, to]) => (from === to ? `${from}` : `${from}–${to}`)).join(", ");
    return [said ? `GPU ${said}` : "", lanes.some((lane) => lane.ram) ? "RAM" : ""].filter(Boolean).join(" + ");
  }

  /** What the list says a cell is doing, in the column that is not its figure: that it is stopping, for one being stopped; that its
   *  own memory ceiling is what presses it, before any speed of it (#183); the speed when it
   *  has one; for a cell on its way, the words its line says; for a cell that holds memory and answers nothing right now, the absence named —
   *  that nobody measured what it holds, or its own piece of the RAM (issue #138: its figure is then only what was measured) — or its own
   *  state. An empty column would read as nothing to say, and there is something to say. What a cell on a card holds besides its weights
   *  (#175) is named by its size words, not here: the state of the assembly is what this column is for. */
  doingOf(server) {
    const phase = MachineMap.phase(server);
    if (phase === "stopping") return this.map.comingWords(server);
    // A cell the kernel is pressing against the memory ceiling of its own scope is said here before its speed is: the speed is
    // the symptom, the ceiling is the thing the operator can change (#183). What the figures mean stands in the row's hover (#204).
    const squeezed = CellMemory.squeezeWords(CellMemory.scopeOf(server?.memory));
    if (squeezed) return squeezed;
    const said = MachineRack.speedOf(server);
    if (said) return said;
    const group = MachineMap.groupOf(phase);
    if (group === "coming") return this.map.comingWords(server);
    if (group === "holds" && !MachineMap.measured(server)) return this.map.memoryWords(server);
    const ram = this.map.ownRam(server);
    return group === "holds" && ram.own && ram.gb === null ? t("machineMemRamUnmeasured") : this.map.benchVerdict(server).words;
  }

  /**
   * The rows of the list beside the lanes: only three groups, in this order (the owner, issue #22: «тут надо показывать только 3 группы:
   * запущенные, запускающиеся, остановленные сконфигурированные конфигурации текущей выбранной модели»):
   *  1. Running — what holds memory now: the machine's running cells, once each (its measured share summed over the lanes, the largest first,
   *     then in the order they were made), and after them the other processes the scout names, large enough to name. A cell that works is a row
   *     whether or not it has a piece on a lane: what it holds is what its fit says, and a cell the fit cannot lay is said to have no place yet,
   *     in words — an empty column is not the same as no place. A cell being stopped stays here until its machine frees its memory (issue
   *     #124): its figure is what it still holds, its place where it lay when it was asked to stop, its doing that it is stopping.
   *  2. Coming — the machine's cells on their way (copying, starting, loading, resolving), in the order they were made, as everywhere
   *     else on the page (MachineMap.coming) — and one whose process runs and is still reading its weights (warming, issue #174, the owner:
   *     «в "запущенных" уже та модель что слева видна как запускающаяся»): it holds memory, so its pieces lie on the lanes and its figure is
   *     the machine's own, but its start is not over, and the list is where the operator reads which model he can already talk to.
   *  3. Stopped ready configurations of the model picked in Models (issue #5), only while one is picked: its parked cells whose launch is whole,
   *     each named by its model, its quant and its engine (`configRow`); its Start is the cell window's (issue #50).
   * Every group has one form (issue #157, the owner: «у остановленных пиши их ниже своей группы, как в "Running" — ниже подписи идут те модели,
   * которые запущены. Аналогично для запускаемых»): its caption alone on its line (`group`), and under it its rows, each naming its own model as
   * it lies in storage — the stopped group's caption named the model once, and its rows said only «Q4_K_M · llama.cpp».
   * A group with nothing in it is not drawn: absence is named by nothing, not a fake empty row. When all three are empty the list says "Nothing
   * holds memory here" (RackLegend's `empty`), so the column is never blank.
   *
   * After the three, the machine's on-demand groups (issue #455, the owner's mockup of #453): a section each, its head naming its card as its lane
   * does, its assemblies in it — each once: an assembly a group names stands in its group's section, in the row it would have among the three
   * (`memberRow`), and in none of the three — and then the press that makes a group on each card no group holds (on-demand-list.js OnDemandList).
   * Where nothing holds memory and a group stands there, the list says so before the groups, as it does alone.
   *
   * What stood here once and is gone (issue #22): the launch being built (it is its rail under the rack), a cell with a plan in hand (the plan is
   * drawn on the lanes and in the chosen cell's open part), the picked model's failed and reserved cells, and the folded cells outside the library.
   * A stopped cell is reached by picking its model, when it stands in the third group. The lanes, the ghost and the drag are unchanged.
   *
   * This list is the only place a cell is picked, so a cell it does not name could never be picked from here. A cell's row opens (`more`,
   * MachinePick: the chosen cell's) with what the block of the model picked said of it and its buttons, over the page under it.
   * @param lanes the lanes as they stand on the rack
   */
  legend(lanes) {
    const map = this.map;
    // What the lanes hold, holder by holder: the cells' measured pieces and the other processes named, and apart from them the dashes of a cell to
    // come, which belong to that cell's own row.
    const holders = new Map();
    const dashes = new Map();
    for (const lane of lanes) {
      for (const note of lane.notes || []) {
        const into = note.kind === "estimate" ? dashes : holders;
        const key = note.cellId || `other:${note.name}`;
        const holder = into.get(key) || { note, gb: 0, pieces: [], places: [] };
        holder.gb += note.gb;
        holder.pieces.push({ lane, note });
        holder.places.push(lane);
        into.set(key, holder);
      }
    }
    for (const { server, series } of [...map.holders(), ...map.coming().map((s) => ({ server: s }))]) {
      const cellId = MachineMap.idOf(server);
      if (holders.has(cellId)) continue;
      const place = map.fit(server);
      const phase = MachineMap.phase(server);
      // On its way (the one list of it, CellMemory.onItsWay) decides the group a row stands in; coming is the narrower question of whether
      // the machine has anything of it to weigh yet — a warming cell is on its way and holds memory, so its figure is not an estimate.
      const way = CellMemory.onItsWay(phase);
      const coming = MachineMap.groupOf(phase) === "coming";
      // A stopping cell with no piece left holds nothing its machine says: no figure of its fit stands in for one.
      const stopping = !!server.stopping;
      holders.set(cellId, {
        note: { cellId, name: map.cellName(server), doing: this.doingOf(server), on: map.chosen === cellId, coming, fitSaid: map.fitSaid(server, place),
                ...(way ? { loading: true } : {}), ...(coming ? { kind: "estimate" } : { series: series || 1 }) },
        gb: stopping ? 0 : Number(place?.needGb) || 0, pieces: [], places: MachineRack.placesOf(place),
      });
    }
    // A stopping cell's place is where it lay when it was asked to stop (cell-stop.js `places`): the Place node reads it here (`whereOf`), and
    // it does not shrink lane by lane while its machine frees them. One nobody measured keeps the place its fit says.
    for (const [cellId, holder] of holders) {
      const places = map.serverOf(cellId)?.stopping?.places;
      if (places?.length) holder.places = places;
    }
    const made = ({ note }) => map.madeAt(note.cellId);
    // A cell before another holder, each by its figure then its made order: the order the owner chose for what holds memory (variant Б, 2026-11-08).
    const rank = ({ note }) => (note.cellId ? 0 : 1);
    const all = [...holders.values()];
    // The two flags are how a note says what its cell's phase is: `coming` — nothing of it weighed yet, `loading` — a process that holds
    // memory while its start is not over (issue #98, and warming with #174). A cell on its way goes to the second group whatever its figure.
    const onItsWay = ({ note }) => !!(note.coming || note.loading);
    // The assemblies of the machine's on-demand groups stand in their group's section, and in none of the three (issue #455): one row each.
    const grouped = map.groups ? map.groups.members() : new Set();
    const own = (cellId) => !grouped.has(String(cellId ?? ""));
    const mine = all.filter(({ note }) => own(note.cellId));
    const running = mine.filter((h) => !onItsWay(h)).sort((a, b) => rank(a) - rank(b) || b.gb - a.gb || made(a) - made(b)).map((h) => this.holderRow(h));
    const coming = mine.filter(onItsWay).sort((a, b) => made(a) - made(b)).map((h) => this.holderRow(h));
    const rows = [];
    if (running.length) rows.push(this.group("running", t("machineLegendRunning")), ...running);
    if (coming.length) rows.push(this.group("coming", t("machineLegendComing")), ...coming);
    if (map.picked) {
      // Stopped assemblies (issue #5, #67): the picked model's parked cells whose launch is whole and can start again. A cell with a plan in
      // hand stands here too — its plan is drawn on the lanes and in the cell window, not as a row of its own (issue #22).
      const ready = map.cellsMade().filter((s) => MachineMap.pickedReady(s, map.cells.get(MachineMap.idOf(s)), map.picked) && own(MachineMap.idOf(s)));
      if (ready.length) {
        rows.push(this.group("picked-configs", t("machineLegendStoppedReady", { n: String(ready.length) })));
        rows.push(...ready.map((server) => this.configRow(server, dashes)));
      }
    }
    if (!map.groups) return rows;
    const groups = map.groups.items({ rowOf: (cellId) => this.memberRow(cellId, holders, dashes), cardOf: (index) => map.cardLabel(index) });
    // Nothing holds memory, and the groups stand in the list: the words the list says alone are said before them, so a list that holds only a group
    // of stopped assemblies does not read as one that has nothing to say of the machine's memory.
    if (!all.length && groups.length) rows.push({ key: "note:empty", note: t("machineLegendEmpty") });
    return [...rows, ...groups];
  }

  /** The row of an assembly of an on-demand group, in its group's section (issue #455): while it holds memory or is on its way, the very row it would
   *  have among the running or the coming. The group puts the call's words in the name's line (on-demand-list.js). While the assembly stands,
   *  it has the row of a stopped assembly with no figure and the hook of a group's row, `on-demand-list-row`.
   *  null — the machine lists no such assembly. */
  memberRow(cellId, holders, dashes) {
    const holder = holders.get(String(cellId));
    if (holder) return this.holderRow(holder);
    const server = this.map.serverOf(cellId);
    if (!server) return null;
    const id = escapeHtml(MachineMap.idOf(server));
    return { ...this.standingRow(server, dashes), figure: "", t: "on-demand-list-row",
             pick: `data-machine-pick="${id}" data-t="on-demand-list-row" data-t-id="${id}"` };
  }

  /** What the row of the cell `cellId` wears for the drag into the machine's on-demand groups and out of them (issue #456): the grip, with
   *  its hover, where the list takes an assembly carried into its groups (on-demand-list.js OnDemandList.carriable); and the look of the row
   *  being carried. Nothing on a page with no group, or a viewer's. */
  carryMarks(cellId) {
    const groups = this.map.groups;
    if (!groups?.carriable) return {};
    return { grip: { title: t("onDemandDragTip") }, ...(groups.carried(cellId) ? { carried: true } : {}) };
  }

  /** A group's caption over its rows: its key (the live patch keeps the item by it), its words, and the mark a test reads it by — alone on its
   *  line, with no model's name in it: the rows under it name theirs (issue #157). One place for the shape and the `machine-map-group` hook of
   *  every caption. */
  group(key, words) {
    return { caption: { key, words, attrs: `data-t="machine-map-group" data-t-id="${key}"` } };
  }

  /** The cards a fit lays a cell on, and the RAM, as the lanes a holder lies on: what `whereWords` says. */
  static placesOf(place) {
    return [...(place?.cards || []).map((card) => ({ cardIndex: String(card.index), ram: false })), ...(Number(place?.ramGb) > 0 ? [{ ram: true }] : [])];
  }

  /** What a row of the list holds, with its unit, as it stands right after the row's name (issue #92, the owner: «GB рядом со своими
   *  числами»): "72.8 GB", "≈2.0 GB" for what is yet to come; "" for a holder nobody weighed — no 0 drawn for it. The hover says the same. */
  static figure(gb, coming = false) {
    return gb > 0 ? `${coming ? "≈" : ""}${MachineMap.gb(gb)} ${MachineSize.unit}` : "";
  }

  /** The row of a cell that works or is on its way, or of another holder. A cell's row shows its assembly in the launch block when pressed, and
   *  wears the mark of the engine it runs on (issue #156, `engineMark`); another holder runs on none of the caravan's. */
  holderRow({ note, gb, pieces, places }) {
    const map = this.map;
    const server = map.serverOf(note.cellId);
    const figure = MachineRack.figure(gb, note.coming);
    const first = [note.name, figure].filter(Boolean).join(" · ");
    // The row of «Running» is where a squeezed assembly is read, and its column is too narrow for more than the figures:
    // the row's hover gives the limits and, while they squeeze the cell, what that does to the build (#204).
    const limits = pieces.find(({ note: piece }) => piece.ramLimits)?.note.ramLimits
      ?? (server?.memory && !note.coming ? new RamLaneLimits(server.memory) : null);
    const squeezed = CellMemory.squeezeMeans(limits?.scope);
    const title = [first, ...(pieces.length ? pieces.map(({ lane, note: piece }) => `${lane.label}: ${piece.words}`)
                     : [note.fitSaid, note.doing]), squeezed, limits?.words()].filter(Boolean).join("\n");
    const tId = note.cellId || note.name;
    const where = MachineRack.whereWords(places) || (note.cellId ? t("machineLegendNoPlace") : "");
    const row = { name: note.name, figure, where, doing: note.doing || "", owner: note.cellId, title, on: !!note.on, t: note.cellId ? "machine-map-legend" : "machine-map-legend-other", tId,
                  ...(note.coming || note.loading ? { kind: "estimate" } : note.cellId ? { series: note.series } : { kind: "other" }) };
    if (!note.cellId) return { ...row, attrs: `data-t="machine-map-legend-other" data-t-id="${escapeHtml(tId)}"` };
    const call = map.callOf(note.cellId);
    // A model on its way in (issue #39, the owner: «на этой прям строке на тексте пусть заполнение идет цветом в зависимости от
    // "сколько загрузилось"»): the row fills with its colour as the copy lands, live; done, it reads as a normal row again.
    const copy = note.coming && MachineMap.phase(server) === "downloading" ? ModelCopy.now(server) : null;
    return { ...row, pick: `data-machine-pick="${escapeHtml(note.cellId)}" data-t="machine-map-legend" data-t-id="${escapeHtml(tId)}"`, ...(server ? this.opened(server) : {}),
             mark: map.engineMark(note.cellId), ...(copy && copy.pct != null ? { fill: copy.pct } : {}), ...this.carryMarks(note.cellId),
             call: { on: call.calling, words: call.words(), hint: call.batchHint },
             callAttrs: `data-legend-call="${escapeHtml(note.cellId)}" data-t="machine-map-call" data-t-id="${escapeHtml(tId)}"` };
  }

  /** What a cell that stands is doing, in the list's narrow column: stopped, failed, or waiting for its model; where it would go is its row's other words. */
  static stateOf(server) {
    const phase = MachineMap.phase(server);
    return t(phase === "error" ? "machinePickFailed" : phase === "reserved" ? "machinePickReserved" : "stopped");
  }

  /** The row of a cell that stands: how much it would take and where, by its dashes when they are drawn, else by its fit. The row names the
   *  model as it lies in storage — vendor/model · quant (issue #16, `fullNamed`) — the cellId staying the row's key and chip; a cell the library does
   *  not lay out keeps its shown name. A stopped assembly's row is this row with a name and key of its own (`configRow`), compact and opening
   *  nothing in the list (issue #69).
   *  `as` selects the wording of a launch being built ("launch", no cell yet, its row does not open — its rail is under the rack) or of a cell with a
   *  plan in hand ("planned"). The legend no longer draws either as a row of its own (issue #22): the launch is its rail, and a plan is drawn on the
   *  lanes and in the chosen cell's window; the wording is kept here for the row renderer. It wears the mark of the engine the cell was made
   *  with (issue #156, `engineMark`). */
  standingRow(server, dashes, as = "") {
    const map = this.map;
    const cellId = MachineMap.idOf(server);
    const id = escapeHtml(cellId);
    const dash = dashes.get(cellId);
    const place = map.fit(server);
    const gb = dash ? dash.gb : Number(place?.needGb) || 0;
    const figure = MachineRack.figure(gb, true);
    const where = MachineRack.whereWords(dash ? dash.places : MachineRack.placesOf(place)) || "—";
    const name = map.fullNamed(cellId);
    const doing = as === "planned" || (as === "launch" && map.plan?.cellId === cellId) ? t("machineLegendPlanned") : as === "launch" ? "" : MachineRack.stateOf(server);
    const title = [[map.fullNamed(cellId), figure].filter(Boolean).join(" · "), map.sizeWords(server), map.fitSaid(server, place)].filter(Boolean).join("\n");
    const row = { key: `cell:${cellId}`, name, figure, where, doing, owner: cellId, title, on: map.chosen === cellId, t: "machine-map-legend", tId: cellId,
                  pick: `data-machine-pick="${id}" data-t="machine-map-legend" data-t-id="${id}"`, mark: map.engineMark(cellId),
                  ...(as ? { kind: "estimate" } : { idle: true }), ...(as === "launch" ? {} : this.carryMarks(cellId)) };
    return as === "launch" ? row : { ...row, ...this.opened(server) };
  }

  /** The row of a stopped assembly (issue #5, #69): the picked model's parked launch, compact as a running row — one template and one height
   *  for every phase. A press on it opens the cell window at the bottom left (issue #50), which carries the identity hash and the let-go (×)
   *  beside ✎/Start (issue #68); the row itself opens nothing and keeps no ▴. It is picked and laid as any stopped cell (`standingRow`'s pick,
   *  figure, place and hover); only its name and its key are its own. It names its model as a running row does — as the model lies in storage,
   *  vendor/model · quant (`standingRow`'s name, `fullNamed`) — and its engine after it, which tells two assemblies of one model and one quant
   *  apart (issue #157: the group's caption named the model once, and the row said only «Q4_K_M · llama.cpp»). After its figure it says when it
   *  last stopped, short, and whole in the hover — that it never ran, or that nobody knows, where that is so (issue #158, `lastStopOf`). */
  configRow(server, dashes) {
    const cellId = MachineMap.idOf(server);
    const id = escapeHtml(cellId);
    const cell = this.map.cells.get(cellId) || {};
    const base = this.standingRow(server, dashes);
    const engine = String(cell.runner || "").trim();
    const words = [base.name, engine].filter(Boolean).join(" · ");
    // A copy saved twice, before a start ran the saved one (issue #110), says which cell it repeats, so the operator can let one of them go.
    const twin = this.map.twinOf(server);
    const name = twin ? `${words} · ${t("machineConfigSame", { cell: twin })}` : words;
    const stop = this.map.lastStopOf(server);
    const when = { words: stop.short(), title: stop.whole(),
                   attrs: `data-t="machine-map-stopped" data-t-id="${id}" data-t-state="${stop.state}"${stop.at === null ? "" : ` data-at="${stop.at}"`}` };
    return { ...base, key: `cfg:${cellId}`, name, when, t: "machine-map-config", tId: cellId,
             pick: `data-machine-pick="${id}" data-t="machine-map-config" data-t-id="${id}"`, itemAttrs: `data-machine-config-row="${id}"` };
  }

  /** A cell's row opened: its compact lines and actions (`rowMoreHtml`, issue #50), drawn always and shown while the cell is chosen. Where the
   *  page has the launch block (`workspace`: the board's builder told it engines), the row opens nothing — a press on it shows the assembly in
   *  the block instead, which says the rest (issue #104). */
  opened(server) {
    if (this.map.workspace) return {};
    const cellId = MachineMap.idOf(server);
    const id = escapeHtml(cellId);
    return { more: this.map.rowMoreHtml(server), moreAttrs: `data-machine-more="${id}" data-t="machine-map-more" data-t-id="${id}"`, open: this.map.chosen === cellId };
  }

  /** The handles of the lane at `i`: the chosen cell's share of it, for a cell whose share can be set by hand — filled where it has a
   *  piece, hollow where the device has room for one. Not while a drag is in hand: the plan under it is not settled. */
  grips(i, ghost) {
    const lane = this.lanes[i];
    const move = ghost && CellMove.of(this.map.factsOf(ghost.cellId));
    if (!ghost || !lane.total || this.map.plan?.dragging || !move.sizable || !move.canSet(lane.ram ? "ram" : lane.cardIndex)) return [];
    const unit = lane.ram ? 1 : 1024;
    const mine = lane.blocks.filter((b) => b.ghostOf === ghost.cellId);
    const holds = mine.reduce((sum, b) => sum + Number(b.value || 0), 0) / unit;
    const from = lane.blocks.filter((b) => b.ghostOf !== ghost.cellId).reduce((sum, b) => sum + Number(b.value || 0), 0) / unit;
    const whole = Number(lane.total) / unit;
    if (!(holds > 0) && whole - from < RackScale.ROOM_GB) return [];
    const id = lane.ram ? "ram" : lane.cardIndex;
    return [{ at: MachineRack.freeFrom(lane), on: holds > 0, title: t(holds > 0 ? "machineGripSet" : "machineGripAdd", { device: lane.label }),
              attrs: `data-machine-grip="${escapeHtml(id)}" data-machine-grip-from="${RackScale.two(from)}" data-machine-grip-whole="${RackScale.two(whole)}"`
                + ` data-machine-grip-holds="${RackScale.two(holds)}" data-t="machine-map-grip" data-t-id="${escapeHtml(id)}"` }];
  }
}

/**
 * Where a machine's memory goes: a lane per card and one for the RAM, each the cells that hold it — a block in a colour per cell,
 * the same on every lane, a button that chooses it — what other processes hold hatched, by name where the scout names them, and how
 * much is free. Measured figures only: a card's are the cells' processes on it (`gpuMem`, the controller's sum of the compute apps
 * by pid); a lane whose size the scout does not report draws no bar and says so. The RAM's cells are the ones that hold no card: a
 * cell on a card maps its model file, the scout's RSS counts those pages, and the machine's "used" (MemTotal − MemAvailable) does
 * not — drawn, they would fill the RAM the machine has free. A cell that holds memory and is on no lane — nobody measured it — is
 * named under the lanes, so none that runs is missing from the map, and so are the cells on their way. A chosen stopped cell is
 * drawn dashed where it would go (CellFit), and the list of models under the map holds every cell, each saying what it does now by
 * the rules here (benchSize, benchVerdict: "the bench" is what the code calls the cells of the machine, and those that stand).
 */
export class MachineMap {
  static SERIES = 6;
  static GIB = GIB;
  /** The phases of a cell on its way to holding memory: copying its model, starting, loading, finding its file — nothing of it measured yet,
   *  so the lanes may draw it as a plan and its figure is an estimate. A cell on its way out holds its memory until its machine frees it
   *  (`holds`). A warming cell is NOT here, though its start is not over (CellMemory.onItsWay): its process runs and its machine weighs what
   *  it holds, so it lies on the lanes as a holder and keeps its measured figure; only its row stands with the cells on their way (#174). */
  static COMING = ["downloading", "starting", "loading", "resolving"];

  /** Whether a cell holds memory, as the page reads it: its process holds it (CellMemory.HOLDING), or it is "stopping" — a phase of the
   *  page, not of any machine: the board's stop under way, held until its machine's readings free its memory (cell-stop.js, issue #124).
   *  The scout says such a cell runs until it drops it, while its figures leave the topology before its memory does; on the lanes it keeps
   *  its colour and its pieces, freeing, and its row stays where it stood. */
  static holds(phase) {
    return CellMemory.holds(phase) || String(phase || "") === "stopping";
  }

  static number(value) {
    return CardRoom.said(value);
  }

  static gb(value) {
    return MachineSize.tenth(value);
  }

  static phase(server) {
    return String(server?.phase || server?.status?.phase || "stopped");
  }

  /** Whether the machine waits for its first report since the controller started (issue #105): a record read from the controller's file, no
   *  figure of it said yet. Its band says so, and its lanes: none of their figures stands for one. */
  static waits(node) {
    return node?.role === "host" && !!node?.waiting;
  }

  /** A cell's own name, its cellId: what the page keys it by — its blocks, its row, its choice, its plan. The launch being built under the
   *  map, no cell yet, stands under the builder's key (machine-build.js MachineBuild.server). "" for a row that names none. */
  static idOf(server) {
    return String(server?.cellId ?? "");
  }

  /** A cell's short name — its identifier on the page: what the board's builder called it, its model or its label, or, where nothing names
   *  it, its cellId. The rule of the tag a drag carries; never a port, which a cell holds only while it runs. The model's DISPLAY label is its
   *  storage signature (`fullName`), not this, and so is what the questions of a start, a stop and a delete say (issue #102: they named one
   *  cell three ways; `shownName`, `planQuestion`). */
  static nameOf(facts, cellId) {
    return String(facts?.name || "").trim() || String(cellId ?? "");
  }

  /** The base of a cell's storage signature (issue #16): the repository its library folders name (vendor/model), else the model's folder,
   *  else the board's own name for the cell — an engine's model, a whisper size, a command — else its cellId. Absence is left out, never
   *  guessed: a cell the library does not lay out keeps its shown name. The quant is appended by `fullName`, not here. */
  static fullBase(facts, cellId) {
    return String(facts?.repo || "").trim() || String(facts?.listed || "").trim() || String(facts?.model || "").trim()
      || MachineMap.nameOf(facts, cellId);
  }

  /** A cell's model as it lies in storage (issue #16, the owner: «у нас же модели в хранилище лежат как "производитель/модель" — так и надо
   *  их везде тут подписывать, еще и квант пиши»): the storage base (`fullBase`) and, when the library's layout knows it, its quant after a
   *  " · ". One rule for every display label of the machine's page — the bars, the rows, the window, the rail head, the tooltips. A quant
   *  nobody knows is not written; a vendor nobody named is not invented. */
  static fullName(facts, cellId) {
    const base = MachineMap.fullBase(facts, cellId);
    const quant = String(facts?.quant || "").trim();
    return quant ? `${base} · ${quant}` : base;
  }

  /** Where a cell stands on the page: on the lanes while it holds memory, under them on its way, else only in the list ("bench"). One
   *  rule for the map and the board's builder (topology-nodes.js) — what it hands the head of each cell names this group. */
  static groupOf(phase) {
    if (MachineMap.holds(phase)) return "holds";
    return MachineMap.COMING.includes(String(phase || "")) ? "coming" : "bench";
  }

  /** Whether `server` is a stopped assembly of the model picked in the list of models (`picked`, the name the list gives it; "" while none
   *  is), by the name the list gives the model the cell runs (`listed` of `facts`, what the board's builder said of it). These are the only
   *  stopped cells the list beside the rack names, in its third group (MachineRack.legend, issue #5): one rule for the list and for the
   *  choice the page keeps of a cell that stands (MachinePick.unseen, issue #130). */
  static pickedReady(server, facts, picked) {
    const model = String(picked ?? "");
    return model !== "" && MachineMap.phase(server) === "stopped" && String(facts?.listed ?? "") === model;
  }

  /** A card's maker's words stand out of its name in a lane's label: "RTX 5090". */
  static cardName(name) {
    return String(name || "").replace(/^NVIDIA\s+(GeForce\s+)?/i, "").trim();
  }

  /** A card of the machine named as its lane names it, its number and its model: «GPU 1 · RTX 5090»; «GPU 1» where the machine names no model,
   *  or reports no such card. What an on-demand group in the list is named by (issue #455): the group and the lane of its card say one name. */
  cardLabel(index) {
    const gpu = (this.node.gpus || []).find((one) => String(one?.index) === String(index));
    const name = MachineMap.cardName(gpu?.name);
    return name ? `GPU ${index} · ${name}` : `GPU ${index}`;
  }

  /**
   * @param node the machine as the topology gives it, its cells (`servers`) in the order they were made, each by its cellId
   * @param owners (card) → [{name, engine, mib}]: what holds the card that is no cell (topology-nodes.js, gpuOutsideOwners)
   * @param cells cellId → {key, name, stop, stopTitle, launch, playTitle, window, group, failed, reason, crashed, reserved, jobs,
   *   runner, runnerId, fit, ctx, repo, model, rating}: what the board's builder said of each cell (MachinePick.know)
   * @param chosen the cellId chosen on the map, or ""
   * @param launch the launch being built under the map (machine-build.js, MachineBuild.server): no cell yet, standing under the builder's
   *   key, or null. The map lays it as it lays a cell that stands — its ghost, its places, its plan — and no list counts it: it is in no
   *   total, in nothing the machine runs; the list beside the rack names it first.
   * @param picked the model picked in the list of models, named as the list names it (its folder), or "": the list beside the rack names its
   *   stopped assemblies under its name (issue #5, issue #22)
   * @param calls cellId → CellCall: the cells that answer a request now (cell-call.js CellCalls, read by topology-nodes.js machineHeadOf)
   * @param engines the runner registry's rows, as the launch builder reads them (topology-nodes.js machineHeadOf): what the mark of a cell's
   *   engine in its row is drawn by (`engineMark`, issue #156); none, every mark is the neutral one
   * @param when {lang, now, timeZone}: the page's language and its moment, ms, that a stopped assembly's last stop is said by (`lastStopOf`,
   *   issue #158); the zone the browser's own when none is given
   * @param groups the machine's on-demand groups as the list beside the lanes draws them (on-demand-list.js OnDemandList, read by topology-nodes.js
   *   machineHeadOf, issue #455): a section of the list each, after its own, and the assemblies they name taken out of its own; none (a drawing
   *   that is no page's), the list as it was
   */
  constructor(node, { owners = () => [], cells = new Map(), chosen = "", plan = null, launch = null, picked = "", calls = new Map(),
                       engines = [], when = { lang: pageLang, now: Date.now() }, groups = null } = {}) {
    this.owners = owners;
    this.groups = groups;
    this.calls = calls instanceof Map ? calls : new Map();
    this.engines = Array.isArray(engines) ? engines : [];
    this.when = when || {};
    this.picked = String(picked || "");
    this.cells = cells instanceof Map ? cells : new Map();
    this.launch = MachineMap.idOf(launch) ? { ...launch, cellId: MachineMap.idOf(launch) } : null;
    // A drag in hand (machine-plan.js MachineDrag), whether it has laid a plan yet or not: the lanes say where the cell may go.
    this.drag = plan?.dragging ? plan : null;
    // A plan in hand (machine-plan.js): the map draws the machine as the plan would leave it, with its cell chosen.
    this.plan = plan?.on ? plan : null;
    this.node = this.plan ? MachineRoom.without(node || {}, this.plan.leaving(), (server) => this.keepsRam(server)) : node || {};
    this.chosen = this.plan ? this.plan.cellId : String(chosen ?? "");
    // The rack is the same map seen as lanes: one object for the two rules that read it (the laid lanes, and the list beside them).
    this.rack = new MachineRack(this);
  }

  /** Whether a cell's runner keeps a share of its weights in RAM (the registry's keepsRam, as the builder said it of the cell). */
  keepsRam(server) {
    return !!this.cells.get(MachineMap.idOf(server))?.fit?.keepsRam;
  }

  /** A cell's own piece of the machine's RAM, by the rule a start counts on (machine-plan.js CellRam.of): {own, gb}, gb null where nobody said it.
   *  The list's status column names the absence here, and only here: a card cell's hatched piece (laneRam, issue #175) is said in its size words,
   *  so a row never trades the state of its assembly for the same absence twice. */
  ownRam(server) {
    return CellRam.of(server, (s) => this.keepsRam(s));
  }

  /** What this cell lies on the RAM's lane with, by the one rule of it (machine-plan.js CellRam.lane): {piece, gb, service} — `service` says
   *  the piece is RAM the cell holds that is not its weights, and the lane draws it hatched (issue #175). */
  laneRam(server) {
    return CellRam.lane(server, (s) => this.keepsRam(s));
  }

  /** What the builder said of how a cell starts, as the plan would have it. */
  factsOf(cellId) {
    const facts = this.cells.get(String(cellId))?.fit;
    return this.plan?.cellId === String(cellId) ? this.plan.facts(facts) : facts;
  }

  /** What cell `cellId` answers now: its CellCall, CellCall.NONE for one that answers nothing or that nobody said. */
  callOf(cellId) {
    return this.calls.get(String(cellId ?? "")) || CellCall.NONE;
  }

  /** The mark of cell `cellId`'s engine in its row (issue #156): the runner the board's builder said it starts with (`runnerId`, the one its
   *  start sends) as the registry's rows draw it (EngineMark), with the marks a test reads it by — the cell, and whether the registry gave it
   *  an icon or it wears the neutral one. RackLegend's `mark`. */
  engineMark(cellId) {
    const id = String(cellId ?? "");
    const facts = this.cells.get(id) || {};
    const mark = EngineMark.of(this.engines, facts.runnerId, facts.runner, { label: EngineGroups.label, unnamed: t("engineMarkUnnamed") });
    return { glyph: mark.glyph, html: mark.html(), title: mark.title, neutral: !mark.known,
             attrs: `data-t="machine-map-engine" data-t-id="${escapeHtml(id)}" data-t-state="${mark.known ? "icon" : "neutral"}" data-engine="${escapeHtml(mark.id)}"` };
  }

  /** When a cell that stands last stopped, as the controller heard it (issue #158): its row's `lastStop` read by the one rule of it (LastStop), in
   *  the page's language and at its moment (`when`). One for its row in the list and for the path of the assembly chosen. */
  lastStopOf(server) {
    return new LastStop(server?.lastStop, this.when);
  }

  /** The machine's cell named `cellId`, or null. */
  serverOf(cellId) {
    const id = String(cellId ?? "");
    return (id && (this.node.servers || []).find((s) => MachineMap.idOf(s) === id)) || null;
  }

  // Which stage a cell's request is in (issue #45): the one rule of CellSpeed — prefill while the server reads the prompt, decode while it
  // writes the answer. The drops along the block are coloured by it, and since issue #182 the line under the row says it in words.
  static stageOf(server) {
    return CellSpeed.stageOf(server);
  }

  /** The cell `cellId` as the page names it (`nameOf`). */
  named(cellId) {
    return MachineMap.nameOf(this.cells.get(String(cellId ?? "")), cellId);
  }

  /** The cell `cellId`'s model as it lies in storage (`fullName`): the display label of the machine's page (issue #16). The board's builder
   *  computes it once into the cell's facts (topology-nodes.js, where the library layout is known); a fact that carries none — a launch being
   *  built, a snapshot's stand-in — is worked out here from its parts. */
  fullNamed(cellId) {
    return MachineMap.shownName(this.cells.get(String(cellId ?? "")), cellId);
  }

  /** The rule of `fullNamed` on what the builder said of a cell (`facts`): its storage signature as the builder computed it, else worked out
   *  of its parts. One place, for the map and for MachinePick, which names a cell between two drawings (issue #102). */
  static shownName(facts, cellId) {
    return String(facts?.fullName || "").trim() || MachineMap.fullName(facts, cellId);
  }

  /** Where a cell stands in the order its machine made its cells: what keeps rows of one rank and one figure in one order. The launch being
   *  built, and a row of no cell, after them all. */
  madeAt(cellId) {
    const servers = this.node.servers || [];
    const at = cellId ? servers.findIndex((s) => MachineMap.idOf(s) === String(cellId)) : -1;
    return at < 0 ? servers.length : at;
  }

  /** The machine's cells, in the order they were made: rows that name no cell are none of them. */
  cellsMade() {
    return (this.node.servers || []).filter((s) => s && MachineMap.idOf(s));
  }

  /** Every cell that holds memory now (`holds`), in the order they were made, each with its colour: the same cell, the same colour on every
   *  lane — a cell being stopped too, so it keeps its colour, and the others theirs, until its memory is free; its pieces are marked as being
   *  freed (`freeing`). */
  held() {
    return this.cellsMade().filter((s) => MachineMap.holds(MachineMap.phase(s)))
      .map((server, i) => ({ server, series: MachineMap.colour(i), ...(MachineMap.phase(server) === "stopping" ? { freeing: true } : {}) }));
  }

  /** The colour a cell's pieces on the lanes wear, or would wear: its rank among those that hold memory (`held`), cycled through the six
   *  colours. For a cell that holds none yet — one that stands, the launch being built — the rank it would take among them the moment its
   *  memory is there, a cell the machine does not list (a new one) coming after them all. The plan's piece is hatched in this colour
   *  (issue #185), so a lane says whose memory it is before the cell has any. */
  seriesFor(cellId) {
    const held = this.held();
    const at = held.findIndex(({ server }) => MachineMap.idOf(server) === String(cellId));
    if (at >= 0) return MachineMap.colour(at);
    const made = this.madeAt(cellId);
    return MachineMap.colour(held.filter(({ server }) => this.madeAt(MachineMap.idOf(server)) < made).length);
  }

  /** The colour of the `rank`-th cell that holds memory: one of six, cycling. */
  static colour(rank) {
    return (rank % MachineMap.SERIES) + 1;
  }

  /** The cells on the lanes: those that hold memory, less those a plan would have let go. */
  holders() {
    return this.held().filter(({ server }) => !server.leaving);
  }

  /** The cells on their way, in the order they were made. */
  coming() {
    return this.cellsMade().filter((s) => MachineMap.groupOf(MachineMap.phase(s)) === "coming");
  }

  /** The cells on their way whose process holds memory now (issue #98): a start whose process runs (CellMemory.UP) — the topology gives a
   *  loading cell its `gpuMem` from the first seconds of its start, and the lanes drew those 31 GB as other processes and its RAM as system,
   *  while its row said ≈0.3. Measured ones only — what nobody measured has no piece to draw — less those a plan would have let go, in the
   *  order they were made, each in a colour after the cells that hold memory, and marked: its pieces are drawn as its own, and as a start's
   *  (`loading`). A cell on its way out is among those that hold memory (`held`). */
  loading() {
    const from = this.held().length;
    return this.cellsMade().filter((s) => CellMemory.UP.includes(MachineMap.phase(s)) && MachineMap.measured(s) && !s.leaving)
      .map((server, i) => ({ server, series: MachineMap.colour(from + i), loading: true }));
  }

  /** The cells that stand — stopped, failed, a cell with no model — the largest first by what each would take now, the ones nobody weighed
   *  last; of one size, in the order they were made. */
  standing() {
    const size = new Map();
    const cells = this.cellsMade().filter((s) => MachineMap.groupOf(MachineMap.phase(s)) === "bench");
    for (const server of cells) size.set(server, this.fit(server).needGb);
    return cells.sort((a, b) => (size.get(b) ?? -1) - (size.get(a) ?? -1));
  }

  /** The cells the list under the map says a word on: every cell of the machine — the ones that work, then the ones on their way, then
   *  the ones that stand. The bench that stood there held the standing ones only, and a cell started from it left it (the owner,
   *  2026-10-26: "the running cells — why are they taken away from here? don't take them away, show them, and show that they load or run"). */
  bench() {
    return this.everyCell();
  }

  /** Whether a cell works or is on its way: what opens its model's row in the list by itself (MachineModelsChoice.opens). */
  works(server) {
    return MachineMap.groupOf(MachineMap.phase(server)) !== "bench";
  }

  /** A cell as its block, its row and its window name it: the model's storage signature (`fullNamed`), the display label of the machine's
   *  page (issue #16). The short identifier (`named`) stays for the drag handle and the questions a start asks. */
  cellName(server) {
    return this.fullNamed(MachineMap.idOf(server));
  }

  /** The launch being built, when it stands under `cellId`. */
  launchAt(cellId) {
    return this.launch && this.launch.cellId === String(cellId ?? "") ? this.launch : null;
  }

  /** Where the chosen cell would go, while it is one that stands: {cellId, place, words, series}; else null. `series` is the colour its
   *  pieces will wear on the lanes (`seriesFor`), which the plan's dashes are hatched in (issue #185). */
  ghost() {
    const server = this.plan ? this.serverOf(this.plan.cellId) || this.launchAt(this.plan.cellId)
      : this.standing().find((s) => MachineMap.idOf(s) === this.chosen) || this.launchAt(this.chosen);
    return server ? { cellId: MachineMap.idOf(server), place: this.fit(server), words: this.sizeWords(server),
                      series: this.seriesFor(MachineMap.idOf(server)) } : null;
  }

  /** Whether the dashes on the lanes take room from what the machine says: a plan in hand — laid by a drop, a handle or a start — is a
   *  start the operator is making, and its lane says what will be left after it. The dashes of a cell that only stands and is chosen are
   *  a look at where it would go (issue #50): nothing holds that memory and nothing is bringing it, so «свободно» stays the machine's own
   *  figure, and an assembly stopped a minute ago keeps no new one off an empty card (issue #163). */
  claimsRoom(ghost) {
    return !!this.plan && !!ghost && this.plan.cellId === ghost.cellId;
  }

  /** Where a cell would go now, by its runner's way (CellFit) and the plan laid for it. */
  fit(server) {
    const cellId = MachineMap.idOf(server);
    const room = this.plan?.cellId === cellId && this.plan.room ? this.plan.room : this.node;
    return CellFit.of(this.factsOf(cellId)).place(room);
  }

  /** The dashed blocks of one lane, each naming the cell it is a plan of (the rack's hover and its note find them by that). */
  ghostBlocks(ghost, part, scale) {
    return this.ghostParts(ghost, part, scale).map((b) => ({ ...b, ghostOf: ghost.cellId }));
  }

  /** The dashed blocks of the chosen cell on one lane: its weights and, paler, its cache and buffers where its way tells them apart, else one
   *  block of its part there; what it weighs and by what in their hover. `scale` turns GB into the lane's own unit (MiB on a card, GB in RAM).
   *  Each carries the cell's colour (`ghost.series`): the lane draws a plan hatched in it, not in the accent of an estimate (issue #185). */
  ghostParts(ghost, part, scale) {
    const cell = this.fullNamed(ghost.cellId);
    const name = t("machineGhost", { cell });
    const gb = (v) => `≈${MachineMap.gb(v)} ${MachineSize.unit}`;
    const split = Number.isFinite(part?.weightsGb) && Number.isFinite(part?.cacheGb);
    const here = split ? t("machineGhostSplit", { weights: MachineMap.gb(part.weightsGb), cache: MachineMap.gb(part.cacheGb) }) : gb(part.gb);
    const title = `${name} · ${here} · ${ghost.words}`;
    const short = (v) => `≈${MachineMap.gb(v)}`;
    const colour = { series: ghost.series };
    if (!split) return part.gb > 0 ? [{ value: part.gb * scale, kind: "estimate", ...colour, name, figure: gb(part.gb), short: short(part.gb), title, here: ghost.words }] : [];
    return [{ value: part.weightsGb * scale, kind: "estimate", ...colour, name, figure: gb(part.weightsGb), short: short(part.weightsGb), title, here },
            { value: part.cacheGb * scale, kind: "estimate-cache", ...colour, name: t("machineGhostCache", { cell }), figure: gb(part.cacheGb), short: short(part.cacheGb), title, here }]
      .filter((b) => b.value > 0);
  }

  /** The figures at the end of a device's row, as the monitor's tick fills them (charts.js drawNodeTelemetry): `keys` its keys by
   *  column, `words` what they read now. A press opens the machine's chart of that figure. */
  rowMetrics(device, columns) {
    const id = String(this.node.id ?? "");
    return columns.map(({ column, key, word, chart }) => (key === null ? {} : {
      word, cls: `is-${column}`,
      attrs: `data-t="machine-map-metric" data-t-id="${escapeHtml(`${device}:${column}`)}"${chart ? ` data-machine-chart="${escapeHtml(`node:${id}:${chart}`)}"` : ""}`,
      valAttrs: `data-node-metric-val="${escapeHtml(`${id}:${key}`)}"`, sparkAttrs: `data-node-metric-spark="${escapeHtml(`${id}:${key}`)}"`,
    }));
  }

  /** A cell's block: its share, its colour, its words, and the button that chooses it. `loading`: a piece of a cell on its way (`loading()`),
   *  drawn as its own and as a start's — it grows, and its hover says what the start is doing. `freeing`: a piece of a cell being stopped
   *  (`held`, issue #124), what its machine has not freed yet — drawn as its own and as going, its hover saying so. `kind`: how the piece is
   *  drawn rather than what it is — `"service"` is RAM that is not weights, hatched in the cell's colour (ui.css .ui-lane-blk--service, #175). */
  block(server, series, value, gb, title, { loading = false, freeing = false, kind = "" } = {}) {
    const cellId = MachineMap.idOf(server);
    const id = escapeHtml(cellId);
    const name = this.cellName(server);
    if (loading || freeing) title = [title, this.comingWords(server)].filter(Boolean).join(" · ");
    const assembly = this.groups?.groups?.find(group => group.member(cellId))?.name(cellId);
    return { value, series, ...(kind ? { kind } : {}), name, assembly, figure: `${MachineMap.gb(gb)} ${MachineSize.unit}`, short: MachineMap.gb(gb), on: this.chosen === cellId, cellId, ...(loading ? { loading: true } : {}),
             ...(freeing ? { freeing: true } : {}), calls: this.callOf(cellId).requests, stage: MachineMap.stageOf(server),
             title: t("machineBlockChoose", { cell: `${name} · ${MachineMap.gb(gb)} ${MachineSize.unit}${title ? ` · ${title}` : ""}` }),
             pick: `data-machine-pick="${id}" data-t="machine-map-block" data-t-id="${id}"` };
  }

  card(g, holders, ghost) {
    const index = String(g?.index ?? "?");
    const total = CardRoom.said(g?.memoryTotalMiB);
    const used = CardRoom.said(g?.memoryUsedMiB);
    const blocks = [];
    let cells = 0;
    for (const { server, series, loading, freeing } of holders) {
      const mib = CardRoom.said((server.gpuMem || {})[index]);
      if (!(mib > 0)) continue;
      cells += mib;
      blocks.push(this.block(server, series, mib, mib / 1024, "", { loading, freeing }));
    }
    const outside = (this.owners(g) || []).map((o) => {
      const gb = MachineMap.gb(Number(o.mib) / 1024);
      const name = String(o.name || t("machineMapOther"));
      return { value: Number(o.mib), kind: "other", name, short: name, figure: `${gb} ${MachineSize.unit}`, title: `${name} · ${gb} ${MachineSize.unit}` };
    });
    const named = outside.reduce((sum, o) => sum + o.value, 0);
    // The rest of what the card says it holds is no cell's and no process the scout could name: the driver, a display.
    const rest = used === null ? 0 : Math.max(0, used - cells - named);
    if (rest >= 64) {
      const gb = MachineMap.gb(rest / 1024);
      outside.push({ value: rest, kind: "other", name: t("machineMapOther"), short: t("machineMapOther"), figure: `${gb} ${MachineSize.unit}`, title: `${t("machineMapOther")} · ${gb} ${MachineSize.unit}` });
    }
    const here = ghost?.place.cards.find((c) => c.index === index);
    const dashed = here ? this.ghostBlocks(ghost, here, 1024) : [];
    const temp = CardRoom.said(g?.temperatureC);
    const name = MachineMap.cardName(g?.name);
    const waits = MachineMap.waits(this.node);
    const free = CardRoom.said(g?.memoryFreeMiB) ?? CardRoom.freeMiB(g);
    const room = free === null ? LaneRoom.UNSAID : LaneRoom.of(free / 1024, this.claimsRoom(ghost) ? Number(here?.gb) || 0 : 0);
    const group = this.groups?.cardGroup(index);
    return {
      device: "card",
      estimatedFree: free !== null && CardRoom.said(g?.memoryFreeMiB) === null, // its total less its use: drawn «≈» (#697)
      freeBytes: free === null ? null : free * 2 ** 20,
      needBytes: this.claimsRoom(ghost) && here?.gb != null ? here.gb * GIB : null,
      cardIndex: String(g?.index ?? ""),
      label: `GPU ${index}`, deviceName:name, temperature:temp === null ? "" : `${temp} °C`,
      detail: group?.caption,
      side: [name, total ? RackGauge.size(total * 2 ** 20) : "", temp === null ? "" : `${temp} °C`].filter(Boolean).join(" · "),
      labelSeries: group?.labelSeries ?? null,
      free: room.words,
      freeTitle: room.title,
      total: total || null,
      blocks: [...outside, ...blocks, ...dashed],
      foot: waits ? t("nodeComputeWaiting") : total ? "" : t("machineMapNoCard"),
      pic: LanePicture.html("card"),
      attrs: `data-t="machine-map-lane" data-t-id="gpu-${escapeHtml(index)}"${waits ? ' data-t-state="waiting"' : ""}`,
      metrics: this.rowMetrics(`gpu-${index}`, [
        { column: "load", key: `gpu:${index}`, chart: "gpu", word: RackFace.percent(CardRoom.said(g?.utilizationGpuPct)) },
        { column: "memory", key: `mem:${index}`, chart: "vram", word: CardFigures.memory(used, total, RackFace.percent) },
        { column: "power", key: `power:${index}`, chart: "power", word: RackFace.power(CardRoom.said(g?.powerDrawW)) },
      ]),
    };
  }

  ram(holders, ghost) {
    const cpu = this.node.cpu || {};
    const ram = cpu.ram || {};
    const total = CardRoom.said(ram.totalGb);
    const used = CardRoom.said(ram.usedGb);
    const blocks = [];
    const unsaid = [];
    let drawn = 0;
    for (const { server, series, loading, freeing } of holders) {
      // A cell lies on this lane with its own piece of the RAM, or hatched with the RAM its processes hold while its weights are on a card
      // (CellRam.lane): its RSS, where it is on no card or its runner keeps weights in RAM (issue #175 says whose that RSS is).
      const own = this.laneRam(server);
      if (!own.piece) continue;
      // Its RSS nobody said: a piece of its own whose size is not known — named under the lane, never a 0 or the system's (issue #138).
      if (own.gb === null) {
        unsaid.push(server);
        continue;
      }
      // A cell is never drawn past what the machine says it uses: the RSS of a model file mapped twice is in both cells.
      const gb = Math.min(own.gb, used === null ? own.gb : Math.max(0, used - drawn));
      if (!(gb > 0)) continue;
      drawn += gb;
      // A stopping cell's piece is what the machine still uses of it (cell-stop.js CellStop.ramLeft), not its processes' RSS.
      const ramLimits = new RamLaneLimits(server.memory);
      const words = [freeing ? "" : (own.service ? t("machineMapNotWeights", { rss: t("machineMapRss") }) : t("machineMapRss")), ramLimits.words()].filter(Boolean).join(" · ");
      blocks.push({ ...this.block(server, series, gb, own.gb, words, { loading, freeing, ...(own.service ? { kind: "service" } : {}) }), ramLimits });
    }
    // What the machine uses past the pieces drawn holds the pieces nobody measured too: the lane and the block's hover say whose.
    const untold = unsaid.length ? t("machineRamUnmeasured", { cells: unsaid.map((server) => this.cellName(server)).join(", ") }) : "";
    const rest = used === null ? 0 : Math.max(0, used - drawn);
    const system = rest > 0.05 ? [{ value: rest, kind: "other", name: t("machineMapSystem"), short: t("machineMapSystemShort"), figure: `${MachineMap.gb(rest)} ${MachineSize.unit}`,
                                    title: [`${t("machineMapSystem")} · ${MachineMap.gb(rest)} ${MachineSize.unit}`, untold].filter(Boolean).join(" · ") }] : [];
    const p = ghost?.place;
    const dashed = p && p.ramGb > 0 ? this.ghostBlocks(ghost, { gb: p.ramGb, weightsGb: p.ramWeightsGb, cacheGb: p.ramCacheGb }, 1) : [];
    // Laid on a card, a cell that keeps a share of its weights in RAM too, which nothing weighs before it runs, has no dashes here: the lane
    // says so (issue #100: the plan showed ≈31 GB on the card, and the cell held 31 + 41 with its RAM).
    const unweighed = p?.cards?.length && (this.ramUnweighed(ghost.cellId) || p.ramUnknown) ? t("machineGhostRamUnknown", { cell: this.fullNamed(ghost.cellId) }) : "";
    const load = CardRoom.said(cpu.loadPct);
    const waits = MachineMap.waits(this.node);
    const free = CardRoom.said(ram.availableGb) ?? (total && used !== null ? Math.max(0, total - used) : null);
    const room = free !== null
      ? LaneRoom.of(free, this.claimsRoom(ghost) ? Number(p?.ramGb) || 0 : 0) : LaneRoom.UNSAID;
    const parts = [...system, ...blocks, ...dashed];
    return {
      device: "ram",
      freeBytes: free === null ? null : free * GIB,
      needBytes: this.claimsRoom(ghost) && !p.ramUnknown && p.ramGb != null ? p.ramGb * GIB : null,
      label: t("partPlaceRam"),
      deviceName: load === null ? "" : `CPU ${RackFace.percent(load)}`,
      side: [total ? RackGauge.size(total * GIB) : "", load === null ? "" : `CPU ${RackFace.percent(load)}`].filter(Boolean).join(" · "),
      free: room.words,
      freeTitle: room.title,
      total: total || null,
      blocks: parts,
      overlay: RamLaneLimits.html(total, parts),
      foot: waits ? t("nodeComputeWaiting") : total ? [untold, unweighed].filter(Boolean).join(" · ") : t("machineMapNoRam"),
      pic: LanePicture.html("ram"),
      attrs: `data-t="machine-map-lane" data-t-id="ram"${waits ? ' data-t-state="waiting"' : ""}`,
      metrics: this.rowMetrics("ram", [
        { column: "load", key: "cpu", word: RackFace.percent(load) },
        { column: "memory", key: "ram", word: CardFigures.memory(used, total, RackFace.percent) },
        { column: "power", key: null },
      ]),
    };
  }

  lanes() {
    // The cells on their way that hold memory already lie on the lanes as their own pieces (issue #98), after the cells that hold it.
    const holders = [...this.holders(), ...this.loading()];
    const ghost = this.ghost();
    const shelves = ShelfLanes.of(this.node);
    const disks = RackDisk.lanes(shelves, this.cells.get(this.inspected), RackGauge.reserve);
    return this.rack.laid([...(this.node.gpus || []).map((g) => this.card(g, holders, ghost)), this.ram(holders, ghost),
                           ...disks], ghost);
  }

  /** What a cell on its way is doing, in the words its line and card say it. */
  comingWords(server) {
    const phase = MachineMap.phase(server);
    if (phase === "downloading") return ModelCopy.line(ModelCopy.now(server), server.downloadingFile || t("topologyRemoteDownloading"));
    if (phase === "stopping") return t("machineComingStopping");
    // A start whose process already reads its model says how far, how fast and how long (scout 2.43, ModelLoad).
    return ModelLoad.words(server, phase);
  }

  /** The lanes and the list in the Assemblies panel update separately (MachineHeadLive). */
  lanesHtml(lanes = this.lanes(), rows = this.rack.legend(lanes)) {
    return `<div class="machine-rack-lanes ui-lanes">${this.rackLanesHtml(lanes)}</div>`;
  }

  rackListHtml(rows = this.rack.legend(this.lanes())) {
    return `<div class="machine-rack-list">${this.legendHtml(rows)}</div>`;
  }

  /** What stands inside the rack's column of lanes: the heads of their figures and the lanes. */
  rackLanesHtml(lanes) {
    const heads = lanes.some(lane => lane.say) ? Lane.wholeHead(t("partSayHead")) : RackGauge.header();
    return heads + lanes.map(RackGauge.display).map(lane => new Lane(lane).html()).join("");
  }

  /** The list beside the lanes. Its figures carry their unit and stand right after their names (issue #92, MachineRack.figure): no head of a
   *  column over them, which stood far right of the names it belonged to. */
  legendHtml(rows) {
    return new RackLegend({ rows, empty: t("machineLegendEmpty"), attrs: "data-machine-legend" }).html();
  }

  /** The identity line of a cell's open row in the list beside the rack: its id, its name, its runner, its quant and its context. `lead` stands
   *  first (a configuration's identity tag). The model's storage base — vendor/model (issue #16) — names the cell; its quant stands in its own
   *  span beside the runner. A cell outside the library is named by its shown name (its base) and its work. The base is the builder's
   *  (`fullBase`), worked out where the library layout is known; a fact that carries none is worked out here from its parts. The quant's chip
   *  and card (issue #73) are the Quant node's of the launch block (launch-cell-stage.js), not this compact line's. */
  identityLineHtml(server, lead = "") {
    const cellId = MachineMap.idOf(server);
    const cell = this.cells.get(cellId) || {};
    const base = String(cell.fullBase || "").trim() || MachineMap.fullBase(cell, cellId);
    const named = cell.listed ? escapeHtml(base) : [escapeHtml(base), ...MachineModels.jobsOf(cell).map((job) => MachineModels.jobHtmlWord(job))].filter(Boolean).join(" · ");
    return `<div class="machine-model-line">${lead}${MachineMap.cellIdHtml(cellId)}${named ? `<strong class="machine-model-cell-name">${named}</strong>` : ""}`
      + `<span class="machine-model-runner">${escapeHtml(String(cell.runner || ""))}</span><span class="machine-model-quant">${escapeHtml(String(cell.quant || ""))}</span>`
      + `${new CellContext(cell.ctx).html({ cls: "machine-model-ctx", name: "machine-model-ctx", id: cellId })}</div>`;
  }

  /** The size and verdict line, shared by the Place node of the launch block and the row: what the cell holds or weighs (`data-machine-bench-size`, kept current by the live
   *  patch in every place it is drawn) and what it does now or where it would go (`data-machine-bench-fit`), and last the most its runs held (issue #712, peak-mark.js). `place`
   *  says whether the placement verdict of a standing cell is drawn: the Place node says it; a row does not (issue #50) — it keeps only a working cell's status, and a standing one's is its row's own column. */
  benchLineHtml(server, { place = true } = {}) {
    const cellId = MachineMap.idOf(server);
    const id = escapeHtml(cellId);
    const cell = this.cells.get(cellId) || {};
    const verdict = this.benchVerdict(server);
    const fit = place || MachineMap.groupOf(MachineMap.phase(server)) !== "bench"
      ? `<span class="machine-bench-fit machine-bench-fit--${verdict.tone}" data-machine-bench-fit="${id}" data-t-state="${escapeHtml(verdict.state)}"`
        + `${verdict.state === "failed" && cell.reason ? ` title="${escapeHtml(String(cell.reason))}"` : ""}>${verdict.state === "crashed" ? CaravanIcon.html("crash") + " " : ""}${escapeHtml(verdict.words)}</span>`
      : "";
    return `<div class="machine-model-line"><span class="machine-bench-size" data-machine-bench-size="${id}">${escapeHtml(this.benchSize(server))}</span>${fit}${PeakMark.rowOf(server.peak, cellId)}</div>`;
  }

  /** The compact lines of a cell's row in the list beside the rack (issue #50): the identity and the size, with a working cell's status.
   *  The settings, the note, the placement verdict and Start are the launch block's, which shows the assembly when its row is pressed (its
   *  `data-machine-pick`), so nothing is lost by not saying them twice. */
  rowLinesHtml(server, { lead = "" } = {}) {
    return this.identityLineHtml(server, lead) + this.benchLineHtml(server, { place: false });
  }

  /** A cell's own row opened in the list beside the rack, compact (issue #50): its lines, its Stop while it works or is on its way (the row's
   *  own action), and the plan's last line. Drawn where the page has no cell window to open (no builder, so no power switch either); where
   *  the window stands, the row opens it instead (`opened`). */
  rowMoreHtml(server) {
    return this.rowLinesHtml(server)
      + `<span class="machine-model-acts" data-machine-own>${this.stopHtml(server)}</span>${this.choiceHtml(server)}`;
  }

  /** Another cell of this machine that keeps the same assembly as `server` (issue #110): a copy saved before the page started the saved one
   *  instead of making another. The controller says it on the cell's row (`sameAs`, issue #122), by the rule its save refuses a second copy
   *  with: the page holds no rule of its own. Its id, the one number the page says a cell by; "" when the row names none. */
  twinOf(server) {
    return String(server?.sameAs ?? "").trim();
  }

  /** The cell's own id in its window, said for what it is (issue #101): «cell …», its hover saying it is the cell's own name. It is the one
   *  number the window says (the owner, issue #110: the record's number, which no edit changes; the hash of its settings stood beside it and
   *  is gone). A row that names no cell says nothing, not «cell » with no id. */
  static cellIdHtml(cellId) {
    const id = String(cellId ?? "");
    return id ? `<span class="machine-more-id" title="${escapeHtml(t("machineCellIdTip"))}">${escapeHtml(t("machineCellIdWord", { id }))}</span>` : "";
  }

  /** Whether anyone said what this cell holds: a card's reading or the scout's RSS. Nothing said is not a zero. */
  static measured(server) {
    const cards = Object.values(server?.gpuMem || {}).map((mib) => CardRoom.said(mib)).some((mib) => mib > 0);
    return cards || CardRoom.said(server?.ramBytes) > 0;
  }

  /** What a cell holds, in the lanes' own figures: its share of the cards and the RAM it lies the lane with (CellRam.lane) — issue #138: InferSSD's
   *  row said only its 31.1 GB on its card, while its 50.6 GB in RAM were its own; issue #175: the same 50.6 GB of a server whose weights are on a
   *  card are its own too, only hatched on the lane. A piece of the RAM nobody measured is said as such beside what was measured, not left out. */
  memoryWords(server) {
    // A stopping cell whose machine has freed all it held says so (cell-stop.js `freed`): measured before, nothing now — not "not measured".
    if (!MachineMap.measured(server)) return t(server?.stopping?.freed ? "machineMemFreed" : "machineMemUnmeasured");
    const cards = Object.values(server?.gpuMem || {}).map((mib) => CardRoom.said(mib)).filter((mib) => mib > 0)
      .reduce((sum, mib) => sum + mib, 0);
    const ram = this.laneRam(server);
    const held = [cards > 0 ? t("machineMemCards", { gb: MachineMap.gb(cards / 1024) }) : "",
                  ram.piece && ram.gb > 0 ? t("machineMemRam", { gb: MachineMap.gb(ram.gb) }) : ""].filter(Boolean).join(" + ");
    return [held, ram.piece && ram.gb === null ? t("machineMemRamUnmeasured") : ""].filter(Boolean).join(" · ");
  }

  /** What a stopped cell weighs, and by what: its files, its cache and its buffers (the plan), what its runner takes, or its
   *  files alone — and then it says the cache is not counted. A start that sizes itself to its card's free memory (a Strata Flash-Next
   *  pack) says so instead of a figure, and one that keeps a share of RAM too (the registry's keepsRam) says what is known of that share
   *  before it runs: the figure its start reserves, the rule it is taken by, or that nobody knows. */
  sizeWords(server) {
    const id = MachineMap.idOf(server);
    const fit = this.cells.get(id)?.fit;
    return MachineMap.sizeOf(fit?.share ? this.factsOf(id) : fit || {});
  }

  /** What a start weighs, in words, from what CellFit.facts says of it — a cell's row in the list and the launch builder's
   *  figures say it alike. */
  static sizeOf(fit = {}) {
    const bytes = CardRoom.said(fit.bytes);
    const words = { plan: "machineSizeExact", runner: "machineSizePlanned", files: "machineSizeFiles" };
    const size = fit.how === "free" ? CellMemory.freeWords(fit.everyCard, fit.fields?.[fit.deviceField]) : !(bytes > 0) ? t("machineSizeUnknown")
      : t(words[fit.source] || words.files, { gb: MachineMap.gb(bytes / GIB) });
    // A speculative draft's own cache is in no figure here, nor a draft the library has not (cell-plan.js CellDraft): said beside the
    // size, not left out of it in silence.
    const draft = fit.model?.draft;
    const sized = draft ? `${size} · ${t(draft.gb === null ? "machineSizeDraftUnknown" : "machineSizeDraftKv")}` : size;
    // The share of RAM of an engine that takes a share of its cards is counted, and the plan and the panel say it: only what nobody weighed
    // is "not counted".
    // What is known of its RAM before the start (`ramPlan`) is said: the figure its start reserves (#578), or the rule its launcher takes
    // it by (issue #144).
    const reservedMiB = Number(fit.ramPlan?.fixedMiB || 0);
    if (reservedMiB > 0) return `${sized} · ${CellMemory.reserveWords(reservedMiB)}`;
    if (fit.ramPlan) return `${sized} · ${t("machineRamTakesFree", { gb: MachineMap.gb(Number(fit.ramPlan.reserveMiB || 0) / 1024) })}`;
    return fit.keepsRam && !(Number(fit.ridesGb) > 0) ? `${sized} · ${t("machineSizeRam")}` : sized;
  }

  /** Where it would go, in a word, and the tone of that word. */
  static fitWords(place) {
    const card = t("machineFitCard", { index: place.cards[0]?.index ?? "" });
    const words = {
      cards: t("machineFitCards"), card, free: (place.cards || []).length > 1 ? t("machineFitCards") : card, spill: t("machineFitSpill", { gb: MachineMap.gb(place.ramGb || 0) }),
      rides: place.speed
        ? t("machineFitRidesSpeed", { gb: MachineMap.gb(place.ramGb || 0), now: DecodeSpeed.said(place.speed.now), slower: String(Math.round(place.speed.slower)) })
        : t("machineFitRides", { gb: MachineMap.gb(place.ramGb || 0) }),
      kvRam: t("machineFitKvRam"), ram: t("machineFitRam"), none: t("machineFitNone"), unknown: t("machineFitUnknown"),
      unsized: t("machineFitUnsized", { index: place.cards[0]?.index ?? "" }),
    };
    return words[place.verdict] ?? words.unknown;
  }

  static fitTone(verdict) {
    return ["cards", "card", "free"].includes(verdict) ? "good" : verdict === "none" ? "busy" : "idle";
  }

  /** What is wrong with a cell that holds its memory, in words, for its row: it crashed since it was last started by hand (the
   *  scout's watchdog brought it back). The board shows such a cell as a full card; the machine's page has only its window, so its
   *  row says it — gone from view, trouble would read as calm. (Until 2026-11-08 a cell the controller could not reach on its port
   *  said so too: a cell listens on its machine's loopback now, and the controller reaches it through the scout.) */
  trouble(server) {
    const facts = this.cells.get(MachineMap.idOf(server)) || {};
    const crashed = Number(facts.crashed) || 0;
    return crashed > 0 ? [t("machinePickCrashed", { count: String(crashed) })] : [];
  }

  /** A working cell's Stop, as the board's builder gave it, for its row opened in the list beside the rack where the page has no builder
   *  (`rowMoreHtml`); a standing cell's row keeps its let-go instead. The cell window draws no Start or Stop (issue #87): where the builder
   *  stands, a cell's power is its switch. */
  stopHtml(server) {
    if (MachineMap.groupOf(MachineMap.phase(server)) === "bench") return "";
    const facts = this.cells.get(MachineMap.idOf(server)) || {};
    const id = escapeHtml(MachineMap.idOf(server));
    return new Button({ kind: "halt", text: t("stop"), title: String(facts.stopTitle || ""), disabled: !facts.stop,
                      attrs: `${facts.stop ? `${facts.stop} ` : ""}data-t="machine-model-stop" data-t-id="${id}"` }).html();
  }

  /** Whether a cell keeps a share of its weights in RAM that nothing here weighs (the registry's keepsRam — Strata, Basalt — with no share
   *  set, as the field of the weights in RAM of an engine that takes a share of its cards sets one: vLLM's CPU_OFFLOAD_GB): its runner sizes it
   *  at its start. */
  ramUnweighed(cellId) {
    const fit = this.factsOf(cellId) || {};
    // A share known before the start (`ramPlan`: a reserved figure, or a rule) is weighed by it (CellFit.withRam): under a rule only a
    // machine that does not say its RAM leaves it unknown, which the place says itself (`ramUnknown`).
    return !!fit.keepsRam && !(Number(fit.ridesGb) > 0) && !fit.ramPlan;
  }

  /** That share, in words beside where a plan lays the cell (issue #100); "" for a cell whose RAM is weighed or that keeps none there. */
  ramNote(server) {
    return this.ramUnweighed(MachineMap.idOf(server)) ? t("machineNoteRamUnknown") : "";
  }

  /** The price when llama.cpp's part of a cell lies in RAM: the processor computes it. "" when there is none. */
  cpuNote(server, place = this.fit(server)) {
    const cpu = (place.cards || []).length > 0 && Number(place.ramGb) > 0 && this.factsOf(MachineMap.idOf(server))?.family === "llama";
    return cpu ? t("machineNoteCpu") : "";
  }

  /** Where a cell would go, in words, and that price. */
  fitSaid(server, place = this.fit(server)) {
    return [MachineMap.fitWords(place), this.cpuNote(server, place)].filter(Boolean).join(" · ");
  }

  /** Where a plan lays a cell, in a word per place. */
  planWhere(place) {
    const cards = (place.cards || []).map((c) => `GPU ${c.index}`);
    const measured = [...cards, ...(Number(place.ramGb) > 0 ? ["RAM"] : [])].join(" · ");
    if (measured) return measured;
    const target = this.plan?.on ? this.plan.destination : "";
    return target === "ram" ? "RAM" : /^\d+$/.test(target || "") ? `GPU ${target}` : "";
  }

  /** A plan in words, beside where it lays the cell: who gives way, what changes. Where it would go by the same words as ever only for a cell that
   *  works: the second line of a standing cell's row says that already, and a working one's says what it does now. */
  planWords(server) {
    const plan = this.plan;
    const changes = plan.changes(server.slotConfig || {});
    // A part moved (issue #504): the part and what the drop does, then the fields it writes — the assembly's place is not what changes.
    if (plan.part) {
      return [plan.part.words, changes.length ? t("machinePlanChanges", { fields: changes.join(" · ") }) : t("machinePlanSame")].join(" · ");
    }
    const standing = MachineMap.groupOf(MachineMap.phase(server)) === "bench";
    return [standing ? this.cpuNote(server) : this.fitSaid(server), this.ramNote(server),
            plan.evict.length ? t("machinePlanEvict", { cells: plan.evict.map((id) => this.named(id)).join(", ") }) : "",
            changes.length ? t("machinePlanChanges", { fields: changes.join(" · ") }) : t("machinePlanSame")].filter(Boolean).join(" · ");
  }

  /** What a start of cell `cellId` says before its question: the error its file's last load met with its engine on this machine (issue
   *  #155) — the verdict the board said of the cell, or of the launch being built (its facts' `lack`, LibraryLack.asked); "" for none. */
  warnedOf(cellId) {
    return LibraryLack.asked(this.cells.get(String(cellId))?.lack);
  }

  /** The question the plan's Start asks of `server` — a cell of the machine, or the launch being built (`launch`), which the start makes: the
   *  cell, and those that give way, named as the page shows them (`fullNamed`, issue #102: the stop, the delete and the start named one cell
   *  three ways), and where it goes, as the plan's last line says it — after what its file's last load met, where it failed (`warnedOf`). */
  planQuestion(server) {
    const plan = this.plan;
    const cellId = MachineMap.idOf(server);
    const evict = plan?.evict || [];
    const key = this.launchAt(cellId) ? (evict.length ? "machineBuildConfirmEvict" : "machineBuildConfirm")
      : evict.length ? "machinePlanConfirmEvict" : plan?.moved ? "machinePlanConfirmMove" : "machinePlanConfirm";
    const asked = t(key, { cell: this.fullNamed(cellId), where: this.planWhere(this.fit(server)), cells: evict.map((id) => this.fullNamed(id)).join(", ") });
    const warned = this.warnedOf(cellId);
    return warned ? `${warned} ${asked}` : asked;
  }

  /** The question the plan's Start asks of the launch being built (`server`) when the machine keeps its assembly already (issue #110): the
   *  kept cell `sameId` is started where the plan lays the launch, those that give way named, and no second copy is made. It says which by
   *  its record number — a model keeps several assemblies of one quant, and its name alone did not tell them apart — and why: the same
   *  engine, model file and settings (issue #122) — after what that file's last load met, where it failed (`warnedOf`). */
  sameQuestion(server, sameId) {
    const evict = this.plan?.evict || [];
    const asked = t(evict.length ? "machineBuildConfirmSameEvict" : "machineBuildConfirmSame",
                    { id: String(sameId), cell: this.fullNamed(sameId), where: this.planWhere(this.fit(server)), cells: evict.map((id) => this.fullNamed(id)).join(", ") });
    const warned = this.warnedOf(MachineMap.idOf(server));
    return warned ? `${warned} ${asked}` : asked;
  }

  /** What the plan's Start says of the launch being built when the cell that keeps its assembly works or is on its way already (issue
   *  #110): which, by its record number, and why; nothing starts. */
  sameRuns(sameId) {
    return t("machineBuildSameRuns", { id: String(sameId), cell: this.fullNamed(sameId) });
  }

  /** The last line of a cell's row, shown while it is chosen (the owner, 2026-11-02: "remove that strip, and give its data and its functions to the row
   *  below it, taking nothing from the row"): with a plan in hand, where the plan lays it, what that changes and the plan's Start and Cancel;
   *  a failed cell's whole reason, which is too long for its row's second line. The GPU/RAM pills that stood here are gone (issue #20, the
   *  owner, 2026-11-12): a cell is laid across cards by dragging it on the map. Every cell has one, written anew by the live
   *  patch when a plan changes: nothing here is bound at a drawing. A saved assembly starts and stops by its power switch in the launch block
   *  (issue #50, #87, #104), and the plan's Start is the only one this line carries; in the block the line stands in the Place node. */
  choiceHtml(server, { start: showStart = true } = {}) {
    const cellId = MachineMap.idOf(server);
    const id = escapeHtml(cellId);
    const hook = `data-machine-panel="${id}" data-machine-own data-t="machine-pick" data-t-id="${id}"`;
    const shown = this.chosen === cellId ? "" : " hidden";
    if (this.plan?.cellId !== cellId) {
      const facts = this.cells.get(cellId) || {};
      const reason = MachineMap.phase(server) === "error" ? String(facts.reason || "").trim() : "";
      const inner = reason ? `<span class="machine-pick-words">${escapeHtml(reason)}</span>` : "";
      return `<div class="machine-pick" ${hook}${shown}>${inner}</div>`;
    }
    const plan = this.plan;
    const place = this.fit(server);
    const none = place.verdict === "none";
    // A plan that moves a part of the model (issue #504) says where the part goes, not where the assembly lies: that stays as it is.
    const where = plan.part ? plan.part.where : this.planWhere(place);
    const tone = none ? "bad" : MachineMap.fitTone(place.verdict) === "good" ? "good" : "busy";
    const start = new Button({ kind: "main", text: t(plan.moved ? "machinePlanRestart" : "machinePlanStart"), disabled: none || plan.busy,
                               attrs: `data-machine-plan-start="${id}" data-t="machine-plan-start" data-t-id="${id}"` }).html();
    const cancel = new Button({ kind: "plain", text: t("machinePlanCancel"), disabled: plan.busy,
                                attrs: `data-machine-plan-cancel="${id}" data-t="machine-plan-cancel" data-t-id="${id}"` }).html();
    return `<div class="machine-pick machine-pick--${tone}" ${hook} data-t-state="planned"${shown}>`
      + `<span class="machine-pick-words">${where ? `<b>→ ${escapeHtml(where)}</b> ` : ""}${escapeHtml(this.planWords(server))}</span>`
      + `<span class="machine-pick-acts">${cancel}${showStart ? start : ""}</span></div>`;
  }

  /** Every cell the page shows, each once: on the lanes, on their way, standing. */
  everyCell() {
    return [...this.held().map(({ server }) => server), ...this.coming(), ...this.standing()];
  }

  /** Reserve the train slot before the first selection or controller response. */
  html() {
    return `<section class="machine-map" aria-label="${escapeHtml(t("machineMapTitle"))}" data-t="machine-map">`
      + `<div class="machine-map-lanes" data-machine-map>${this.lanesHtml()}</div>`
      + `<div data-machine-train>${RackFace.empty()}</div></section>`;
  }

  /** How to read the map — the dashes of a model's weights, the dots of its cache and buffers — and all the cards together: the middle of the
   *  page's head (MachineHead). Each word of the legend is an element of its own, so a head too short for them keeps only their marks
   *  (machine.css), and the marks then say the words in their hover. */
  keyHtml() {
    const weights = t("machineLegendWeights");
    const cache = t("machineLegendCache");
    return `<div class="machine-head-key"><span class="machine-map-key" title="${escapeHtml(`${weights} · ${cache}`)}"><i class="is-weights" aria-hidden="true"></i>`
      + `<span class="machine-map-word">${escapeHtml(weights)}</span><i class="is-cache" aria-hidden="true"></i><span class="machine-map-word">${escapeHtml(cache)}</span>`
      + `</span>${this.totalsHtml()}</div>`;
  }

  /** All the cards together, at the end of the legend in the page's head: what the board's Activity block says of them, as the monitor's tick
   *  fills it. */
  totalsHtml() {
    if (!(this.node.gpus || []).length) return "";
    const id = escapeHtml(String(this.node.id ?? ""));
    const part = (key) => `<button type="button" class="machine-map-total" data-machine-chart="node:${id}:${key}" data-t="machine-map-total" data-t-id="${key}"><span data-node-metric-val="${id}:${key}">—</span></button>`;
    return `<span class="machine-map-totals"><span>${escapeHtml(t("machineAllCards"))}</span>${part("gpu")}${part("vram")}${part("power")}</span>`;
  }

  /** What a cell's row in the list says on its second line, in what tone: a cell that works — that it runs, loads its weights or is
   *  broken; one being stopped — that it is stopping, until its machine frees its memory: no place a stopped cell would take is said while
   *  its own memory still fills it (issue #124); one on its way — what it does, the copy's figures included; one that stands — where it would
   *  go, or that it failed or has no model. The live patch asks the same. {tone, words, state}. */
  benchVerdict(server) {
    const phase = MachineMap.phase(server);
    const group = MachineMap.groupOf(phase);
    if (phase === "stopping") return { tone: "busy", words: this.comingWords(server), state: "stopping" };
    if (group === "holds") {
      const facts = this.cells.get(MachineMap.idOf(server)) || {};
      const trouble = this.trouble(server);
      if (phase === "warming") {
        // Loading its weights: how far, how fast and how long, while its scout measures the reading (2.43, ModelLoad).
        const load = ModelLoad.now(server);
        return { tone: "busy", words: [load ? ModelCopy.line(load, t("machinePickWarming")) : t("machinePickWarming"), ...trouble].join(" · "), state: "warming" };
      }
      if (phase === "broken") return { tone: "bad", words: [t("machinePickBroken"), ...trouble].join(" · "), state: "broken" };
      const words = [t("machinePickRunning"), ...trouble].join(" · ");
      return Number(facts.crashed) > 0 ? { tone: "busy", words, state: "crashed" } : { tone: "good", words, state: "running" };
    }
    if (group === "coming") return { tone: "busy", words: this.comingWords(server), state: phase };
    if (phase === "error") {
      // Issue #162: a cell the scout's watchdog brings back is not a dead end. Its row says which start is on its way, in the tone of a
      // cell on its way — the reason it died is still under it, in the line the row shows when it is chosen.
      const owed = SwitchState.retryOf(server);
      if (owed) return { tone: "busy", words: SwitchState.retryWords(owed), state: "retry" };
      return { tone: "bad", words: t("machinePickFailed"), state: "failed" };
    }
    if (phase === "reserved") return { tone: "idle", words: t("machinePickReserved"), state: "reserved" };
    const place = this.fit(server);
    return { tone: MachineMap.fitTone(place.verdict), words: this.fitSaid(server, place), state: place.verdict };
  }

  /** Where a cell lies on the lanes now, as its row in the list says it ("GPU 1 + RAM"); "" for one that holds none of them. The Place node of
   *  the launch block says it beside the row (machine-models.js `inspection`). */
  whereOf(cellId) {
    return this.rack.legend(this.lanes()).find((row) => row.owner === String(cellId))?.where || "";
  }

  /** The machine's RAM as a whole: its total and what is free of it, GB strings the Place node's volume line says beside the cell's own piece
   *  (issue #281). The same figures the RAM lane draws by (`ram`): total less used, read through CardRoom so a figure nobody said is null —
   *  named as not said, never a nought. {total, free}: either null when the machine has not told it. */
  ramRoom() {
    const ram = this.node?.cpu?.ram || {};
    const total = CardRoom.said(ram.totalGb);
    const used = CardRoom.said(ram.usedGb);
    return { total: total === null ? null : MachineMap.gb(total),
             free: total !== null && used !== null ? MachineMap.gb(Math.max(0, total - used)) : null };
  }

  /** What a cell's row in the list says on its second line, before that: what a working cell holds now, what another weighs; nothing for
   *  a cell with no model. The live patch asks the same. */
  benchSize(server) {
    const phase = MachineMap.phase(server);
    if (phase === "reserved") return "";
    return MachineMap.groupOf(phase) === "holds" ? this.memoryWords(server) : this.sizeWords(server);
  }
}

/**
 * What the machine does now, said in the line of its head beside its name: the tone (good — a cell runs; busy — one is on its way, or
 * being stopped until its memory is free; idle — none runs; bad — the machine is silent) and the words; a silent machine says how long it
 * has been silent.
 */
export class MachineBand {
  /** The phase of a cell whose start failed: what the count beside the band names (issue #95). */
  static FAILED = "error";

  /** `nameOf` (server) → the cell as the page names it (MachineMap.cellName); with none told, its cellId. `chosen`: the cellId chosen on the
   *  page, "" for none — the count of cells in error leads to the one after it. */
  constructor(node, { age = () => "", nameOf = (server) => MachineMap.idOf(server), chosen = "" } = {}) {
    this.node = node || {};
    this.age = age;
    this.nameOf = nameOf;
    this.chosen = String(chosen ?? "");
  }

  counts() {
    const cells = (this.node.servers || []).filter((s) => s && MachineMap.idOf(s) && MachineMap.phase(s) !== "reserved");
    const running = cells.filter((s) => MachineMap.phase(s) === "running").length;
    const starting = cells.filter((s) => CellMemory.onItsWay(MachineMap.phase(s)));
    // Being stopped, until its machine frees its memory (MachineMap.holds, issue #124): no machine is idle while a card still holds a cell's 31 GB.
    const stopping = cells.filter((s) => MachineMap.phase(s) === "stopping");
    const failed = cells.filter((s) => MachineMap.phase(s) === MachineBand.FAILED);
    return { cells: cells.length, running, coming: starting.length, starting, stopping, failed };
  }

  /** The cells a busy band speaks of, with the keys of its words: the ones on their way, else the ones being stopped — a start is what the
   *  operator waits for, and a stop beside it says itself in its row. null in any other tone. */
  moving() {
    if (this.tone() !== "busy") return null;
    const { starting, stopping } = this.counts();
    return starting.length ? { cells: starting, one: "machineBandStartingOne", many: "machineBandStarting", names: "machineBandStartingNames" }
      : { cells: stopping, one: "machineBandStoppingOne", many: "machineBandStopping", names: "machineBandStoppingNames" };
  }

  /** The cell in error a press on their count opens: the first in the order they were made, or the one after the chosen cell when that one is
   *  in error too — so press after press walks through them all, and comes back to the first. null while no cell is in error. */
  errorNext() {
    const ids = this.counts().failed.map(MachineMap.idOf);
    return ids.length ? ids[(ids.indexOf(this.chosen) + 1) % ids.length] : null;
  }

  /** What the count of cells in error says, as one word: how many, the one a press opens and their names. The live patch writes the count again
   *  only when this changed. "" while no cell is in error. */
  errorsKey() {
    const { failed } = this.counts();
    return failed.length ? [failed.length, this.errorNext(), ...failed.map((s) => this.nameOf(s))].join("|") : "";
  }

  /** The cells in error, beside the band's words (issue #95: "Cells running: 1 of 51" said nothing of the cells whose start failed): how many,
   *  their names in the hover, and a press opens the next one's window — it is a pick of the page as a row is, so the map, the list and the cell
   *  window follow it. Beside the band and not in it: the band is written whole when its tone changes, and the count is the cells in error in
   *  every tone — while a cell is on its way too (issue #97). While no cell is in error an empty anchor stands in its place, for the live patch
   *  to write the count into. */
  errorsHtml() {
    const key = this.errorsKey();
    if (!key) return '<span hidden data-machine-band-errors=""></span>';
    const { failed } = this.counts();
    const next = escapeHtml(this.errorNext());
    const names = failed.map((s) => this.nameOf(s)).join(", ");
    return `<button type="button" class="machine-band-errors" data-machine-band-errors="${escapeHtml(key)}" data-machine-pick="${next}"`
      + ` data-t="machine-band-errors" data-t-id="${next}" title="${escapeHtml(t("machineBandErrorsTitle", { names }))}">`
      + `${escapeHtml(t("machineBandErrors", { n: failed.length }))}</button>`;
  }

  /** A machine read from the controller's file, waiting for its first report since the start (issue #105): what its cells do
   *  now is not known yet, and it is no silent machine either. */
  waiting() {
    return MachineMap.waits(this.node);
  }

  tone() {
    if (this.waiting()) return "idle";
    if (this.node.role === "host" && !this.node.online) return "bad";
    const { running, coming, stopping } = this.counts();
    if (coming || stopping.length) return "busy";
    return running ? "good" : "idle";
  }

  title() {
    if (this.waiting()) return t("nodeScoutWaiting");
    const { cells, running } = this.counts();
    const tone = this.tone();
    if (tone === "bad") return t("nodeScoutSilent");
    const moving = this.moving();
    // One cell on its way is named: "Starting 1" sent the owner looking for which one (2026-10-26); one being stopped, the same way.
    if (moving?.cells.length === 1) return t(moving.one, { name: this.nameOf(moving.cells[0]), m: running, k: cells });
    if (moving) return t(moving.many, { n: moving.cells.length, m: running, k: cells });
    if (tone === "good") return t("machineBandRunning", { n: running, m: cells });
    return cells ? t("machineBandIdle") : t("machineBandEmpty");
  }

  /** How long a silent machine has said nothing (HTML: the age stays live); nothing else — the lanes say the use. */
  sub() {
    return this.tone() === "bad" ? `<span data-live-hostage>${escapeHtml(this.age(this.node))}</span>` : "";
  }

  /** The band's words (`title`) as markup: the name of the one cell on its way stands in an element of its own, which the head cuts with an
   *  ellipsis (machine.css .machine-band-name), so a long model name cannot wrap the head onto a second row. That was why the band hid while
   *  a cell was on its way (2026-11-10), and the head then said nothing at all from a Start until the cell ran (issue #97). Its text is the
   *  words whole: the live patch compares them by it. */
  titleHtml() {
    const { cells, running } = this.counts();
    const moving = this.moving();
    if (moving?.cells.length !== 1) return escapeHtml(this.title());
    const mark = "\u0000";
    return escapeHtml(t(moving.one, { name: mark, m: running, k: cells }))
      .replace(mark, `<span class="machine-band-name">${escapeHtml(this.nameOf(moving.cells[0]))}</span>`);
  }

  /** What the band's hover says: its words whole, in every tone. The head is one line (issue #117), and where it is short of room its parts give
   *  way (machine.css): the name of the one cell on its way is cut first, then the words themselves. While several cells are on their way (or
   *  being stopped), which ones they are comes after the words. */
  hover() {
    const moving = this.moving();
    if (!moving || moving.cells.length === 1) return this.title();
    return TitleWords.join([this.title(), t(moving.names, { names: moving.cells.map((s) => this.nameOf(s)).join(", ") })]);
  }

  /** The band, in every tone: while a cell is on its way it says so — which one, or how many, and how many run (issue #97: it was a hidden
   *  anchor then, and the head held no word of the start for the 24 s from Start to running). Copy and load progress stay each cell's own,
   *  in its row. */
  html() {
    const tone = this.tone();
    const hover = this.hover();
    return new Band({ tone, title: this.title(), titleHtml: this.titleHtml(), sub: this.sub(), inline: true,
                      attrs: `data-machine-band data-t="machine-band" data-t-state="${this.state()}"${hover ? ` title="${escapeHtml(hover)}"` : ""}` }).html();
  }

  /** The band's state as its mark says it (`data-t-state`): its tone, or "waiting" for a machine that has not reported since the controller
   *  started (issue #105), which is drawn in the idle tone. One word for the drawing and for the live patch, which draws the band whole when
   *  it changes — compared with the tone alone, a waiting machine's band was written whole on every tick. */
  state() {
    return this.waiting() ? "waiting" : this.tone();
  }
}

/**
 * What stands at the right of a machine's map (variant В, part 4 — 1.3.636): the disk its model copies go to and how busy the
 * machine has been, a line per chart, always in sight (the owner chose "Б" on 2026-10-25).
 * The old column of the machine's servers is gone: its strips are the engines here, its cells are on the map and in the list. The
 * engines block moved to /engines (the owner, 2026-11-17: «переносим в /engines»; machine-engines.js MachineEngines draws it
 * per machine), and the incidents followed it there (engines-incidents.js EnginesIncidents). The disk and activity open together (#491).
 * The board's builder draws each part from the machine's report (topology-nodes.js machineSideHtml).
 * This class frames the reports and names missing data.
 */
export class MachineSide {
  /** The parts' data-t names, spelled out: docs/testability.md publishes each one, and its guard (scripts/testability_names.py)
   *  finds a composed hook only as a literal. */
  static HOOKS = { disk: "machine-side-disk", activity: "machine-side-activity" };

  /**
   * @param warnings HTML: what the machine's next boot does to its driver (topology-nodes.js nodeDriverWarningsHtml), "" when nothing
   * @param disk HTML: the model cache's line (model-cache.js), "" when the scout does not report it
   * @param activity HTML: the machine's charts (charts.js nodeTelemetryRowsHtml), "" when nothing is measured
   * @param stats HTML: the controller machine's own server stats and their switch, "" on any other machine
   * @param machine the machine's name, said on the parts that are its own; "" when not known, and then none is made up
   */
  constructor({ warnings = "", disk = "", activity = "", stats = "", machine = "" } = {}) {
    Object.assign(this, { warnings: String(warnings || ""), disk: String(disk || ""),
                          activity: String(activity || ""), stats: String(stats || ""), machine: String(machine || "").trim() });
  }

  static none(key) {
    return `<p class="machine-side-none">${escapeHtml(t(key))}</p>`;
  }

  /** A part of the column: its title, whose it is, and what it holds. The owner, 2026-11-03: "label the blocks with their machine — with
   *  scouts on several machines it is not clear which one is meant": the machine's own parts carry its name. */
  static part(key, title, body, whose = "") {
    const said = whose ? `${title} · ${whose}` : title;
    const of = whose ? `<span class="machine-side-whose">${escapeHtml(whose)}</span>` : "";
    return `<section class="machine-side-part" aria-label="${escapeHtml(said)}" data-t="${MachineSide.HOOKS[key]}">`
      + `<div class="machine-side-title">${escapeHtml(title)}${of}</div>${body}</section>`;
  }

  html() {
    return `<aside class="machine-side" aria-label="${escapeHtml(t("machineSideLabel"))}" data-t="machine-side">${this.warnings}`
      + MachineSide.part("disk", t("machineDiskTitle"), this.disk || MachineSide.none("machineDiskUnknown"), this.machine)
      + MachineSide.part("activity", t("machineActivityTitle"), `${this.activity || MachineSide.none("machineActivityNone")}${this.stats}`, this.machine)
      + "</aside>";
  }
}

/**
 * The head of a machine's page, one row (the owner's choice Б, 2026-11-08; never a second one, issue #117 — its parts give way instead, machine.css):
 * the passport — its name, what it is, its address, its scout — then how to read the map with all the cards' totals (MachineMap.keyHtml), then what
 * it does now and the "⋯" of what is rare and what cannot be undone (reboot, the power schedule, power off, letting the scout go); under them the
 * map of its memory and the list of its models with their cells, and at their right the column of what the machine runs them with (MachineSide,
 * drawn by the board's builder: `side`).
 */
export class MachineHead {
  /** `choice` is the pick the list and the builder are drawn for. On the page it is MACHINE_MODELS, which holds the pick past every drawing; it is
   *  taken as a param for the same reason MachineModels takes it: a snapshot shows a pick without writing to the one the page holds. */
  constructor(node, { owners = () => [], age = () => "", reserving = false, oldScout = "", cells = new Map(), chosen = "",
                      side = "", plan = null, library = {}, choice = MACHINE_MODELS, build = MACHINE_BUILD, launch = null, runners = null,
                      calls = new Map(), groups = null } = {}) {
    this.node = node || {};
    this.side = String(side || "");
    this.library = library;
    this.choice = choice;
    this.build = build;
    // The engines the launch builder may offer, as the board's builder told them (topology-nodes.js machineHeadOf); none, no builder.
    this.runners = runners;
    // The list beside the rack names the picked model's stopped assemblies: the map is told which model that is (issue #5, issue #22). Each row
    // wears its engine's mark by the registry's rows the builder reads (issue #156).
    this.map = new MachineMap(this.node, { owners, cells, chosen, plan, launch, picked: choice?.picked || "", calls, engines: runners?.rows || [],
                                          groups });
    this.map.workspace = !!runners;
    this.map.inspected = build?.inspected || "";
    this.band = new MachineBand(this.node, { age, nameOf: (server) => this.map.cellName(server), chosen: this.map.chosen });
    this.reserving = !!reserving;
    this.oldScout = String(oldScout || "");
  }

  facts() {
    const n = this.node;
    const role = n.role === "host" ? t("nodeRoleHost") : String(n.role || "");
    // A scout is a release of the caravan: its commit says which. Its version stands still, and a scout that names no commit is an older one.
    const scout = String(n.scoutCommit || n.scoutVersion || "").trim();
    return [role, String(n.platform || ""), String(n.ip || ""), scout ? t("machineScoutVersion", { version: scout }) : ""]
      .filter(Boolean).join(" · ");
  }

  /** MachineHeat owns the board's thresholds, hysteresis and live patch. On the machine page only,
   *  the source moves to the accessible name and tooltip so changing sensors cannot move the totals (#694). */
  heatHtml() {
    return MachineHeat.of(this.node).html({ compact: true });
  }

  menu() {
    const id = escapeHtml(String(this.node.id || ""));
    const schedule = this.node.powerSchedule || {};
    const items = [
      { text: t("machineMenuReboot"), title: t("hostRebootTitle"), attrs: `data-reboot-host="${id}" data-t="node-reboot" data-t-id="${id}"` },
      { text: t("machineMenuSchedule"), attrs: `data-power-schedule-host="${id}" data-t="node-power-schedule" data-t-id="${id}"`,
        title: schedule.enabled ? t("hostPowerSchedArmedTitle", { at: schedule.at || "",
                                                                  daily: schedule.daily ? t("hostPowerSchedDaily") : t("hostPowerSchedOnce") })
          : t("hostPowerSchedTitle") },
      { text: t("machineMenuPowerOff"), title: t("hostPowerOffTitle"), danger: true,
        attrs: `data-poweroff-host="${id}" data-t="node-poweroff" data-t-id="${id}"` },
    ];
    if (this.node.role === "host") {
      items.push("-", { text: t("machineMenuScoutUpdate"), title: t("scoutUpdateTitle"),
                        attrs: `data-scout-update="${id}" data-t="node-scout-update" data-t-id="${id}"` },
                 { text: t("machineMenuRelease"), title: t("nodeDisconnectScoutTitle"), danger: true,
                        attrs: `data-scout-disconnect="${id}" data-t="node-disconnect" data-t-id="${id}"` });
    }
    return new Menu({ label: t("machineMenuLabel"), items, attrs: `data-t="machine-menu" data-t-id="${id}"` }).html();
  }

  html() {
    const tools = `${this.map.keyHtml()}<div class="machine-tools">${this.band.html()}${this.band.errorsHtml()}${this.menu()}</div>`;
    const models = this.models();
    const drawer = new MachineDrawer(models.listHtml(), this.side || new MachineSide().html(), this.map.rackListHtml(), this.band.counts());
    const grid = `<div class="machine-grid"><div class="machine-top">${this.map.html()}${models.buildHtml()}</div></div>`;
    return new Frame({ kind: "page", tag: "div", title: String(this.node.name || this.node.id || ""), facts: this.facts(),
                       // The passport's chips, in the board's order: the scout's, then the hottest sensor's (`heatHtml`).
                       addr: `${this.oldScout}${this.heatHtml()}`, tools, body: `${grid}${drawer.html()}`,
                       attrs: `data-machine-head data-t="machine-head" data-t-id="${escapeHtml(String(this.node.id || ""))}"` }).html();
  }

  models() {
    return new MachineModels({ map: this.map, reserving: this.reserving, ...this.library, choice: this.choice, build: this.build, runners: this.runners });
  }
}

/**
 * A cell chosen on the map of the machine's page: its row in the list beside the lanes opens over the page and says all of it (the owner's
 * choice Б, 2026-11-08), its blocks and row are ringed. Held here and not on the page, as the open cell's window is (card-fold.js): the board
 * draws the page anew with every change, and a choice that vanished with each drawing would be no choice. What the board's builder said of the
 * cells — their names, windows, starts and stops — is held with it (`know`), for the head drawn between two drawings of the board
 * (MachineHeadLive). Choosing the chosen cell again lets it go, and so does Escape: a row opened is the chosen cell's, one at a time. The launch
 * being built is chosen too, but its row does not open — it is its rail under the rack.
 */
export class MachinePick {
  constructor() {
    // The cell chosen, by its cellId (the launch being built, by the builder's key); "" is none.
    this.cellId = "";
    this.cells = new Map();
    this.bound = false;
  }

  /** What the board's builder said of the cells of the machine shown (topology-nodes.js, nodeServerCardHtml), by cellId. */
  know(cells) {
    this.cells = cells instanceof Map ? cells : new Map();
  }

  /** The cell `cellId` by its short name, by what the builder said of it (MachineMap.nameOf): the tag a drag carries. */
  nameOf(cellId) {
    return MachineMap.nameOf(this.cells.get(String(cellId ?? "")), cellId);
  }

  /** The cell `cellId` as the page shows it (MachineMap.shownName): what the failure of a plan's start names it by, as the question before
   *  it did (issue #102). */
  shownOf(cellId) {
    return MachineMap.shownName(this.cells.get(String(cellId ?? "")), cellId);
  }

  chosen(cellId) {
    return this.cellId !== "" && String(cellId ?? "") === this.cellId;
  }

  /** Whether the cell `cellId` of machine `node` (as the page reads it, machinePageView) stands — stopped, in error, reserved
   *  (MachineMap.groupOf) — and the page shows it nowhere but in its dashes on the lanes: the list beside the rack does not name it with `model` picked (MachineMap.pickedReady), and the
   *  launch block does not show it (`inspected`, machine-build.js MachineBuild.inspected). Such a cell goes (issue #130): picking another model
   *  empties the launch block (MachineBuild.follow), and c22007's «≈8.8» and «≈11.7 free» stood on GPU 0 through that model's Engine, Quant
   *  and Settings steps. A cell in error chosen from the band's count (issue #95) is shown in the launch block whatever model is picked, and
   *  stays while it is: a rule of the model alone let it go on the drawing its own press asked for, and the count opened nothing. A cell that
   *  works stands among the running, and one being stopped holds its memory there until its machine frees it (issue #124); the launch being
   *  built is no cell of the machine. A cell nothing is known of is let be: no rule says whose it is. */
  unseen(node, cellId, { model = "", inspected = "" } = {}) {
    const id = String(cellId ?? "");
    const server = id ? (node?.servers || []).find((s) => MachineMap.idOf(s) === id) : null;
    const facts = this.cells.get(id);
    return !!server && !!facts && MachineMap.groupOf(MachineMap.phase(server)) === "bench"
      && !MachineMap.pickedReady(server, facts, model) && String(inspected ?? "") !== id;
  }

  /** Lets go of the cell chosen, whichever it is. */
  letGo() {
    this.cellId = "";
  }

  /** The assembly the launch block showed, `cellId`, let go off the rack (issue #152): a row of the list of models pressed takes the page to
   *  the model it picks, and the cell chosen with that assembly goes as a second press on its row lets it go. Kept, it stood ringed among the
   *  running beside another model's draft, and the next press on its row showed it while it let it go. A plan laid for it and not carried
   *  out goes with it, on purpose: a plan belongs to its cell, and with the cell let go nothing on the page says it or cancels it; a plan
   *  whose start is under way stays, and that start goes on (as `machineHeadOf` keeps it, issue #130). Another cell chosen is let be. Says
   *  whether it was the cell chosen. */
  release(cellId) {
    const id = String(cellId ?? "");
    if (!this.chosen(id)) return false;
    this.letGo();
    if (MACHINE_PLAN.on && !MACHINE_PLAN.busy && MACHINE_PLAN.cellId === id) MACHINE_PLAN.clear();
    return true;
  }

  choose(cellId) {
    const id = String(cellId ?? "");
    this.cellId = id === this.cellId ? "" : id;
    return this.cellId;
  }

  /** Whether the row of `cellId` stands open: the chosen cell's, unless it is the launch being built, whose row opens nothing. */
  opens(cellId) {
    return this.chosen(cellId) && String(cellId) !== MachineBuild.KEY;
  }

  /** The choice shown without a drawing of the board: the blocks and rows say which one is chosen, its row stands open with its last line, the
   *  rest closed. A stopped assembly's row opens nothing in the list (issue #69) — a press shows it in the launch block (issue #104). */
  show(root) {
    for (const el of root?.querySelectorAll?.("[data-machine-pick]") || []) {
      const on = this.chosen(el.dataset.machinePick);
      el.classList?.toggle?.("is-on", on);
      if (el.hasAttribute?.("aria-pressed") !== false) el.setAttribute?.("aria-pressed", String(on));
      if (el.hasAttribute?.("aria-expanded")) el.setAttribute?.("aria-expanded", String(this.opens(el.dataset.machinePick)));
    }
    for (const more of root?.querySelectorAll?.("[data-machine-more]") || []) {
      const open = this.opens(more.dataset.machineMore);
      more.hidden = !open;
      more.parentElement?.classList?.toggle?.("is-open", open);
    }
    for (const p of root?.querySelectorAll?.("[data-machine-panel]") || []) p.hidden = !this.chosen(p.dataset.machinePanel);
    for (const line of root?.querySelectorAll?.("i[data-lane-owner]") || []) line.classList?.toggle?.("is-shown", this.chosen(line.dataset.laneOwner));
  }

  /** One holder lit on every lane and in the list, its line drawn, the rest stepped back; "" lets go. It lives on the page and goes
   *  with a drawing: the next move of the pointer lights it again. */
  light(root, owner) {
    const rack = root?.querySelector?.("[data-machine-head]");
    if (!rack || (rack.dataset.laneLit || "") === owner) return;
    rack.dataset.laneLit = owner;
    rack.classList?.toggle?.("is-lighting", !!owner);
    for (const el of rack.querySelectorAll?.("[data-lane-owner]") || []) el.classList?.toggle?.("is-lit", !!owner && el.dataset.laneOwner === owner);
  }

  /** A like or a dislike pressed (issue #180): the model's number moves — 2 presses of the like, then 1 of the dislike, is a mark of 1.
   *  Shown at once on every row of the model and kept by the controller (`save`); refused, it goes back to what it was and the reason is
   *  said (`notify`). The press is sent by its KIND and the controller counts it, so a page that drew its buttons from a map a minute old
   *  cannot lose another page's press, and the number the answer brings back is the one that stands. What the builder said of the cell
   *  follows it, so the next press turns it the right way. A model with no cell here says what stands on its own buttons: the list of models
   *  shows them all. `marked` hears of each mark shown. */
  async rate(el, { save = async () => {}, notify = () => {}, root = null, marked = () => {} } = {}) {
    const model = String(el?.dataset?.modelRateFor || "");
    const kind = String(el?.dataset?.modelRate || "");
    const cells = [...this.cells.values()].filter((facts) => facts.model === model);
    if (!model || !kind) return false;
    const buttons = () => [el, ...(root?.querySelectorAll?.("[data-model-rate-for]") || [])].filter((button) => button.dataset.modelRateFor === model);
    const shown = () => buttons().map((button) => button.closest?.(".model-mark-box")?.querySelector?.("[data-t='model-mark-count']")).filter(Boolean);
    const was = cells.length ? ModelRating.number(cells[0].rating)
      : ModelRating.number(Number(shown().find((count) => !count.hidden)?.dataset.tScore));
    const now = ModelRating.pressed(was, kind);
    const show = (presses) => {
      for (const facts of cells) facts.rating = presses;
      for (const button of buttons()) ModelRating.mark(button, presses);
      marked(model, presses);
    };
    show(now);
    try {
      const answer = await save(model, kind);
      // What the controller counted is what stands; an answer without a number says nothing and leaves the look the press showed.
      if (Number.isInteger(answer?.rating) && answer.rating !== now) show(answer.rating);
      return true;
    } catch (err) {
      show(was);
      notify(String(err?.message || err));
      return false;
    }
  }

  /** An engine pressed on a model's row (issue #23): it joins the model's set, or leaves it when it was already there. Shown at once on every
   *  button of the model and kept by the controller (`saveEngines`); refused, it goes back to what stood and the reason is said (`notify`).
   *  What stands is read off the model's buttons, for the marks are the model's, not a cell's. `engined` hears of each set shown, so the list
   *  the next drawing reads keeps it. A press picks nothing. */
  async engine(el, { saveEngines = async () => {}, notify = () => {}, root = null, engined = () => {} } = {}) {
    const model = String(el?.dataset?.modelEngineFor || "");
    const id = String(el?.dataset?.modelEngine || "");
    if (!model || !id) return false;
    // A model's toggles stand in a fold's box each (model-engines.js `buttonsHtml`), and a press writes the boxes, not the buttons: the fold is
    // what decides which of them the row shows, and only the box knows the rest (`markRow`, issue #187 — the pressed state alone left the row
    // showing the grey trio it was drawn with, and a list narrowed to one work is never drawn again).
    const boxes = () => [...(root?.querySelectorAll?.("[data-model-engines-for]") || [])].filter((box) => box.dataset.modelEnginesFor === model);
    const buttons = () => boxes().flatMap((box) => [...(box.querySelectorAll?.("[data-model-engine]") || [])]);
    const was = buttons().filter((button) => button.getAttribute?.("aria-pressed") === "true").map((button) => button.dataset.modelEngine);
    const now = ModelEngines.pressed(was, id);
    const show = (engines) => {
      for (const box of boxes()) ModelEngines.markRow(box, engines);
      engined(model, engines);
    };
    show(now);
    try {
      await saveEngines(model, now);
      return true;
    } catch (err) {
      show(was);
      notify(String(err?.message || err));
      return false;
    }
  }

  /** Whether a choice moves what the lanes draw: a cell that stands is drawn dashed where it would go, and only a drawing of the
   *  board puts that on the lanes or takes it off. */
  standing(cellId) {
    return this.cells.get(String(cellId ?? ""))?.group === "bench";
  }

  /** One listener on the document, bound once. `redraw` draws the board again: when the choice puts a stopped cell's dashes on the
   *  lanes or takes them off, and when the chosen cell's window is not in the page yet; the keyboard is given back to its block or
   *  row. Any other choice is shown in place. A like or a dislike (`save` keeps it, `notify` says a refusal) chooses nothing,
   *  and neither does an engine mark (`saveEngines` keeps the set, `engined` hears of it) or a cell's Window, Start or Stop (MachineDrag.taken):
   *  each only does what it does. Escape closes the row open (`escaped`). */
  bind(doc, { redraw = () => {}, save = async () => {}, notify = () => {}, marked = () => {}, openChart = () => {}, saveEngines = async () => {}, engined = () => {} } = {}) {
    if (this.bound || !doc?.addEventListener) return;
    this.bound = true;
    doc.addEventListener("keydown", (e) => this.escaped(e, doc, redraw));
    doc.addEventListener("click", (e) => {
      // Here and not at a drawing: the lanes are written anew between two drawings of the board (MachineHeadLive), and their figures with them.
      const chart = e.target?.closest?.("[data-machine-chart]");
      if (chart) {
        e.preventDefault?.();
        openChart(chart.dataset.machineChart);
        return;
      }
      const rate = e.target?.closest?.("[data-model-rate]");
      if (rate) {
        e.preventDefault?.();
        this.rate(rate, { save, notify, root: doc, marked });
        return;
      }
      const engine = e.target?.closest?.("[data-model-engine]");
      if (engine) {
        e.preventDefault?.();
        this.engine(engine, { saveEngines, notify, root: doc, engined });
        return;
      }
      const el = MachineDrag.taken(e.target);
      if (!el) return;
      e.preventDefault?.();
      this.pressed(doc, el.dataset.machinePick, redraw, el);
    });
    // A scroll does not bubble: the list's is heard on its way down.
    doc.addEventListener("scroll", (e) => MachinePick.follow(e.target), true);
    this.bindLight(doc);
  }

  /** The list beside the rack scrolled (`list`; anything else is let be): a row's open part lies outside it, over the page, where the list's
   *  scroll would leave it behind its row — it is moved up by as much (machine.css `--legend-scroll`). */
  static follow(list) {
    if (!list?.matches?.("[data-machine-legend]")) return;
    list.style?.setProperty?.("--legend-scroll", `${Number(list.scrollTop) || 0}px`);
  }

  /** A cell's block or row pressed (`cellId`; `el` what was pressed, given the keyboard back after a drawing): it is chosen and its row opens, or,
   *  chosen already, it is let go and its row closes. */
  pressed(doc, cellId, redraw, el = null) {
    const was = this.cellId;
    const now = this.choose(cellId);
    // A plan belongs to its cell: another choice, or letting this one go, drops it.
    if (MACHINE_PLAN.on && MACHINE_PLAN.cellId !== now) MACHINE_PLAN.clear();
    const facts = this.cells.get(now);
    const key = String(facts?.key || "").replace(/["\\]/g, "\\$&");
    const missing = facts?.window && key && !doc.querySelector?.(`.fold-slot[data-fold-key="${key}"]`);
    if (this.standing(was) || this.standing(now) || missing) {
      redraw();
      const back = String(el?.dataset?.machinePick || "").replace(/["\\]/g, "\\$&");
      if (el) doc.querySelector?.(`[data-t="${String(el.dataset.t || "").replace(/["\\]/g, "\\$&")}"][data-machine-pick="${back}"]`)?.focus?.();
    } else {
      this.show(doc);
    }
    this.bringRow(doc, now);
  }

  /** Escape on the page closes the row open: its cell is let go, as a second press lets it go. Not while a cell or a card is carried (the drag
   *  takes its own Escape), not from a field, a dialog, a menu or a cell's window (each closes first: FoldPeek.layerAbove), and not for the launch
   *  being built, whose row opens nothing. */
  escaped(e, doc, redraw) {
    if (e?.key !== "Escape" || e.defaultPrevented || !this.cellId || !this.opens(this.cellId)) return false;
    if (doc.documentElement?.classList?.contains?.("machine-dragging")) return false;
    if (e.target?.closest?.("input, textarea, select, [role='dialog'], .ui-menu")) return false;
    if (FoldPeek.layerAbove(doc) || doc.querySelector?.(".fold-slot.open > .cell-window")) return false;
    if (!doc.querySelector?.(`[data-machine-more="${this.cellId.replace(/["\\]/g, "\\$&")}"]`)) return false;
    e.preventDefault?.();
    this.pressed(doc, this.cellId, redraw);
    return true;
  }

  /** The pointer's listeners of the rack: not during a drag, whose pieces are a plan's. */
  bindLight(doc) {
    const light = (owner) => { if (!doc.documentElement?.classList?.contains?.("machine-dragging")) this.light(doc, owner); };
    doc.addEventListener("mouseover", (e) => light(String(e.target?.closest?.("[data-lane-owner]")?.dataset?.laneOwner || "")));
    doc.addEventListener("mouseout", (e) => { if (!e.relatedTarget) light(""); });
  }

  /** The chosen cell's row opened whole in sight, with its buttons: on a phone, or a window too low for the rack, it may fall under the edge of
   *  what shows it, and the page moves by that much and no more. Its row first, in the list, which scrolls inside its frame — a cell chosen on a
   *  lane may have its row out of the list's sight — and the open part with it. Letting a cell go, or the launch, brings nothing. */
  bringRow(doc, cellId) {
    if (!cellId) return;
    const id = String(cellId).replace(/["\\]/g, "\\$&");
    const list = doc.querySelector?.("[data-machine-legend]");
    if (list) {
      list.querySelector?.(`[data-machine-pick="${id}"]`)?.scrollIntoView?.({ block: "nearest" });
      MachinePick.follow(list);
    }
    doc.querySelector?.(`[data-machine-more="${id}"]`)?.scrollIntoView?.({ block: "nearest" });
  }
}

export const MACHINE_PICK = new MachinePick();

/**
 * The page's head kept current between two drawings of the board (topology-render.js, syncTopologyLive). The lanes' blocks are
 * buttons (variant В): the RAM's use moves a little with every reading, and lanes written again whole with every tick took the focus
 * and the hover off the block under the pointer, and a click could land between two writes. So while the lanes hold the same blocks
 * — the same cells, the same other holders, the same cells named under them — their figures move in place: widths, words, hovers,
 * which one is chosen, the chips' words; written whole only when the blocks change. The size of each cell's row and window, the verdict in the
 * window (a working cell's status in its row) and the band's words change in place too; the band is drawn whole only when its tone changes, and
 * the count of cells in error beside it only when what it says changes.
 */
export class MachineHeadLive {
  constructor() {
    this.lanes = new WeakMap();
  }

  /** What blocks the lanes are drawn with, in order — a cell by its cellId, another holder by its kind — and the rows of the list beside them,
   *  by the name the page shows and the cell it belongs to: read off the page, and worked out of the figures, by one rule each, so the two
   *  compare. */
  static shapeOf(map) {
    const lanes = [...(map?.querySelectorAll?.(".ui-lane") || [])].map((el) => {
      const bar = el.querySelector?.(".ui-lane-bar");
      return [bar ? [[...(bar.querySelectorAll?.(".ui-lane-blk") || [])]
        .map((b) => b.dataset?.machinePick || (b.classList?.contains?.("ui-lane-blk--estimate") ? "estimate" : "other")),
                     (el.querySelectorAll?.(".ui-lane-grip") || []).length] : null,
              el.querySelector?.("[data-lane-caption-key]")?.dataset?.laneCaptionKey ?? "",
              el.querySelector?.("[data-lane-say-key]")?.dataset?.laneSayKey ?? ""];
    });
    const rows = [...(map?.querySelectorAll?.(".ui-legend-row") || [])].filter((row) => row.dataset?.t).map((row) => [row.dataset.t, row.dataset.tId]);
    return JSON.stringify([lanes, rows]);
  }

  static shape(lanes, rows) {
    return JSON.stringify([MachineHeadLive.lanesOf(lanes), rows.filter((row) => row.t).map((row) => [row.t, row.tId])]);
  }

  /** The lanes' part of the shape: blocks by owner or kind, handles and caption, as the page reads them (`shapeOf`). */
  static lanesOf(lanes) {
    return lanes.map((lane) => {
      // A block no cell owns reads as the page reads it (`shapeOf`): an estimate, else "other" — a shelf's copy as well (#504).
      const blocks = Meter.cut(lane.total, lane.diskView?.blocks || lane.blocks)?.map(({ part }) => (part.cellId
        || (String(part.kind || "").startsWith("estimate") ? "estimate" : part.kind ? "other" : ""))) ?? null;
      // What a lane says of a part in hand (issue #504) is in the shape too: taking the part, moving over a lane, letting it go write the lanes.
      return [blocks && [blocks, (lane.grips || []).length], Lane.captionKey(lane), Lane.sayKey(lane)];
    });
  }

  /** The lanes' part of the shape as the page has them drawn. */
  static lanesShapeOf(box) {
    return JSON.stringify(JSON.parse(MachineHeadLive.shapeOf(box))[0]);
  }

  /** The list beside the lanes in the order of `rows`, its elements kept (the owner's choice Б, 2026-11-08: a row opens there, with the Stop and
   *  the let-go that the board binds at its drawing — remote-cells.js — and a list written whole between two drawings would leave them deaf):
   *  an item the rows no longer have goes, each one kept has its summary written anew and stands where the rows put it, its open part untouched but
   *  for its look. An item the drawing did not have — no drawing of the board between, which a cell's phase always brings — is drawn here; a list
   *  that had no row, or has none now, is written whole, having no buttons to keep. `html` draws the whole list. An item of a caller's own markup
   *  (RackLegend `html`: the head of an on-demand group, issue #455) is written again only when its sum changed: a field typed in it or its «⋯»
   *  open stays while the rows round it move. */
  static relist(list, rows, html) {
    if (!rows.length || !list.querySelector?.("[data-legend-key]")) {
      list.outerHTML = html;
      return;
    }
    const items = new Map([...(list.querySelectorAll?.("[data-legend-key]") || [])].map((el) => [el.dataset.legendKey, el]));
    const keys = rows.map((row) => RackLegend.keyOf(row));
    for (const [key, el] of items) if (!keys.includes(key)) el.remove?.();
    rows.forEach((row, i) => {
      let el = items.get(keys[i]);
      if (!el) {
        list.insertAdjacentHTML?.("beforeend", RackLegend.item(row));
        return;
      }
      const head = el.firstElementChild;
      const sum = row.html === undefined ? null : RackLegend.sum(row.html);
      if (head && (sum === null || el.dataset.legendSum !== sum)) {
        head.outerHTML = RackLegend.head(row);
        if (sum !== null) el.dataset.legendSum = sum;
      }
      const more = el.querySelector?.("[data-machine-more]");
      if (more) more.className = `ui-legend-more ${RackLegend.lookOf(row)}`;
      el.hidden = !!row.hidden;
      el.classList?.toggle?.("is-open", !!row.open);
      list.appendChild?.(el);
    });
  }

  /** The keys of the list's items, in order: as the page has them, and as the rows say them. */
  static keysOf(list) {
    return JSON.stringify([...(list?.querySelectorAll?.("[data-legend-key]") || [])].map((el) => el.dataset.legendKey));
  }

  static keys(rows) {
    return JSON.stringify(rows.map((row) => RackLegend.keyOf(row)));
  }

  static text(el, words) {
    if (el && el.textContent !== words) el.textContent = words;
  }

  static title(el, words) {
    if (el && el.title !== words) el.title = words;
  }

  /** Words the head's one line may cut (issue #117), with the hover that says them whole (Frame's page head): each written when it changed. */
  static cut(el, words) {
    MachineHeadLive.text(el, words);
    MachineHeadLive.title(el, words);
  }

  /** The lanes' figures written into the blocks already drawn: the widths and the words by the part's own rules (Meter.cut,
   *  Lane.inner), the hovers, the chosen one, the marks of what is carried; and the words of the rows beside them (`rows`). */
  static fill(root, lanes, rows) {
    const els = [...(root?.querySelectorAll?.(".ui-lane") || [])];
    lanes.map(RackGauge.display).forEach((lane, i) => {
      const el = els[i];
      if (!el) return;
      // Taking a cell and letting it go move no block and no word, so the lane stays: it is marked here, not by a drawing of it (issue #513).
      for (const [name, value] of Object.entries(lane.marks || {})) {
        if (value) el.setAttribute?.(name, value);
        else el.removeAttribute?.(name);
      }
      const facts = el.querySelector?.(".rack-facts");
      if (facts) {
        const words = lane.rack.facts;
        if (facts.innerHTML !== words) facts.innerHTML = words;
      }
      const room = el.querySelector?.(".ui-lane-free");
      MachineHeadLive.text(room, lane.free);
      MachineHeadLive.title(room, lane.freeTitle);
      const device = el.querySelector?.(".rack-device");
      if (device && lane.rack.side != null) {
        if (device.innerHTML !== lane.rack.side) device.innerHTML = lane.rack.side;
      } else MachineHeadLive.cut(el.querySelector?.(".ui-lane-side"), lane.side);
      el.classList?.toggle?.("rack-inspected", lane.blocks.some(part => part.inspected));
      const overlay = el.querySelector?.(".ui-lane-overlay");
      const overlayHtml = lane.overlay ?? "";
      if (overlay && overlay.innerHTML !== overlayHtml) overlay.innerHTML = overlayHtml;
      const blocks = [...(el.querySelectorAll?.(".ui-lane-blk") || [])];
      (Meter.cut(lane.total, lane.blocks) || []).forEach(({ part, width, share }, j) => {
        const b = blocks[j];
        if (!b) return;
        if (b.style) b.style.width = `${width}%`;
        if (part.tone) b.setAttribute?.("data-disk-tone", part.tone);
        const title = Lane.hover(part, share);
        if (b.title !== title) b.title = title;
        if (part.pick) {
          b.setAttribute?.("aria-label", title);
          b.setAttribute?.("aria-pressed", String(!!part.on));
          b.classList?.toggle?.("is-on", !!part.on);
          // A start's piece reads as its own once the cell runs (issue #98): the same cell, the same block, no longer a start's.
          b.classList?.toggle?.("is-loading", !!part.loading);
          // A running cell's piece reads as going the moment its stop is asked (issue #124): the same block, now being freed.
          b.classList?.toggle?.("is-freeing", !!part.freeing);
        }
        const calls = Lane.calls(part);
        if (calls) b.setAttribute?.("data-calls", calls);
        else b.removeAttribute?.("data-calls");
        const stage = part.stage || "";
        if (stage) b.setAttribute?.("data-stage", stage);
        else b.removeAttribute?.("data-stage");
        const inner = Lane.inner(part, width, lane.rack ? lane.rack.bar : null, share);
        if (b.innerHTML !== inner) b.innerHTML = inner;
      });
      // Where a sewn piece ends moved with its figures.
      const leads = [...(el.querySelectorAll?.(".ui-lane-lead") || [])];
      (lane.links || []).filter((l) => l.here).forEach((link, j) => leads[j]?.style?.setProperty?.("--lane-from", String(link.from)));
      // A handle moves with the piece it ends, and is written whole only when one comes or goes.
      const grips = [...(el.querySelectorAll?.(".ui-lane-grip") || [])];
      (lane.grips || []).forEach((grip, j) => {
        const g = grips[j];
        if (!g) return;
        g.style?.setProperty?.("--lane-grip", String(grip.at));
        for (const m of grip.attrs.matchAll(/data-machine-grip-(from|whole|holds)="([^"]*)"/g)) g.setAttribute?.(`data-machine-grip-${m[1]}`, m[2]);
        g.classList?.toggle?.("is-on", !!grip.on);
      });
    });
    // The list says the same figures: its words and hovers, the chosen one. A caption is no row of data, so it is not one of the rows this
    // writes — the two must read the same rows, or a figure lands in a caption.
    const drawn = [...(root?.querySelectorAll?.(".ui-legend-row") || [])].filter((row) => row.dataset?.t);
    rows.filter((row) => row.t).forEach((row, j) => {
      const el = drawn[j];
      if (!el) return;
      MachineHeadLive.text(el.querySelector?.(".ui-legend-figure"), row.figure);
      if (el.title !== row.title) el.title = row.title;
      // The copy's share fills the row in place (issue #39); done, the fill goes and the row reads normal.
      if (row.fill != null) {
        el.classList?.toggle?.("is-filling", true);
        el.style?.setProperty?.("--fill", `${Math.max(0, Math.min(100, Number(row.fill) || 0))}%`);
      } else {
        el.classList?.toggle?.("is-filling", false);
        el.style?.removeProperty?.("--fill");
      }
      if (row.pick) {
        el.setAttribute?.("aria-pressed", String(!!row.on));
        el.classList?.toggle?.("is-on", !!row.on);
        // The row a drag carries into an on-demand group or out of one stands faint where it was (issue #456), and reads normal again after.
        el.classList?.toggle?.("is-carried", !!row.carried);
      }
      // A cell that answers now: the ring comes up and its words go in the group's name slot or under a regular row.
      if (row.call) {
        const calling = !!row.call.on;
        el.classList?.toggle?.("is-calling", calling);
        if (calling) el.setAttribute?.("data-t-state", "calling");
        else el.removeAttribute?.("data-t-state");
        if (row.callInName) {
          const name = el.querySelector?.("[data-od-list-why]");
          if (name) OnDemandList.paint(name, row.callInName, row.call);
          return;
        }
        const line = el.parentElement?.querySelector?.(".ui-legend-call");
        if (line) {
          line.classList?.toggle?.("is-on", calling);
          line.setAttribute?.("aria-hidden", String(!calling));
          if (calling) {
            MachineHeadLive.text(line, row.call.words);
            // The hover spells out what the line writes short, and the sizes it spells belong to the reading stage alone: they come and go
            // between two polls, so the hover goes with them and never spells a size the line no longer shows.
            if (row.call.hint) line.setAttribute?.("title", row.call.hint);
            else line.removeAttribute?.("title");
          }
        }
      }
    });
  }

  /** The launch block kept current, a part at a time (MachineModels.patchBuild): the assembly being built and a saved one shown alike — the
   *  window that stood under the block for a cell is gone (issue #104, stage 2), its panels are the stage's nodes. Replacing cell actions also
   *  replaces their DOM listeners; only the newly written subtree is bound. */
  workspace(root, head, bindCellControls) {
    head.models().patchBuild(root, bindCellControls);
  }

  patch(root, head, bindCellControls = () => {}) {
    // The scout's release changes under an open page: Update the scout.
    MachineHeadLive.cut(root?.querySelector?.(".ui-win-facts"), head.facts());
    const dot = root?.querySelector?.(".machine-running");
    if (dot) {
      const status = MachineDrawer.status(head.band.counts());
      dot.hidden = !status;
      if (dot.getAttribute("aria-label") !== status) dot.setAttribute("aria-label", status);
    }
    this.workspace(root, head, bindCellControls);
    // A plan laid, moved or let go changes a row's last line whole: its words and its buttons are the plan's. The rows open in the list beside
    // the lanes, which is kept between two drawings, so the key of the plan is kept there.
    const legend = root?.querySelector?.("[data-machine-legend]");
    if (legend?.dataset) {
      const key = head.map.plan?.key() || "";
      if ((legend.dataset.machinePlanKey || "") !== key) {
        legend.dataset.machinePlanKey = key;
        // The launch being built has its last line in the Place node of the launch block (machine-build.js), and a plan laid for it changes
        // that line the same way. The line stands in the row and in the Place node: each copy is written — the assembly being built's without
        // the Start (its Power starts it), a saved assembly's with its Start or Restart, the way a working one is moved.
        for (const server of [...head.map.bench(), ...(head.map.launch ? [head.map.launch] : [])]) {
          const id = MachineMap.idOf(server);
          for (const line of root.querySelectorAll?.(`[data-machine-panel="${id.replace(/["\\]/g, "\\$&")}"]`) || []) {
            line.outerHTML = head.map.choiceHtml(server, { start: id !== MachineBuild.KEY || !line.closest?.('[data-t="machine-build"]') });
          }
        }
      }
    }
    const map = root?.querySelector?.("[data-machine-map]");
    if (map) {
      const lanes = head.map.lanes();
      const rows = head.map.rack.legend(lanes);
      const html = head.map.lanesHtml(lanes, rows);
      // The list stands outside the map now (issue #36): read it and the figures from the page when the page holds the
      // lanes; a scope that is only the map (a drawing of it alone) keeps the old read.
      const scope = root?.querySelector?.(".ui-lane") ? root : map;
      const list = scope.querySelector?.("[data-machine-legend]");
      // The list moves by itself too (issue #455): an on-demand group's assemblies come, go and change their order by the controller's turn while
      // the lanes stand as they were, so a list whose items are not the rows' is written again whether the lanes moved or not.
      const relisted = !!list && MachineHeadLive.keysOf(list) !== MachineHeadLive.keys(rows);
      if (this.lanes.get(map) !== html || relisted) {
        const box = map.querySelector?.(".machine-rack-lanes");
        if (box && list) {
          // The lanes have only buttons the document listens for: written whole when their blocks change. The list keeps its elements (`relist`).
          if (MachineHeadLive.lanesShapeOf(box) !== JSON.stringify(MachineHeadLive.lanesOf(lanes))) {
            MACHINE_BUILD.train?.remember(root);
            box.innerHTML = head.map.rackLanesHtml(lanes);
          }
          if (relisted) {
            const active = root.ownerDocument?.activeElement;
            const focus = active && list.contains?.(active) && MachineDrawer.focused(root, active);
            MachineHeadLive.relist(list, rows, head.map.legendHtml(rows));
            if (focus && !head.map.plan?.dragging) MachineDrawer.resume(root, focus);
          }
          MachineHeadLive.fill(scope, lanes, rows);
        } else if (MachineHeadLive.shapeOf(scope) === MachineHeadLive.shape(lanes, rows)) {
          MachineHeadLive.fill(scope, lanes, rows);
        } else {
          map.innerHTML = html;
        }
        this.lanes.set(map, html);
      }
      // The drops along the blocks of the cells that answer (rack-flow.js), by what the blocks say now; the monitor's tick draws them each second too.
      RackFlow.draw(map.querySelector?.(".machine-rack-lanes"));
      MACHINE_BUILD.mountTrain(root?.ownerDocument);
    }
    for (const server of head.map.bench()) {
      const id = MachineMap.idOf(server).replace(/["\\]/g, "\\$&");
      // One fact in every place it is drawn (issue #50): the size in the row and in the Place node, the verdict in the node and a working cell's status in its row — each copy is written, so they never tell two stories.
      const size = head.map.benchSize(server);
      for (const el of root?.querySelectorAll?.(`[data-machine-bench-size="${id}"]`) || []) MachineHeadLive.text(el, size);
      PeakMark.patch(root, server);
      const verdict = head.map.benchVerdict(server);
      for (const el of root?.querySelectorAll?.(`[data-machine-bench-fit="${id}"]`) || []) {
        if (["failed", "reserved"].includes(el.dataset?.tState)) continue;
        if (verdict.state === "crashed") CaravanIcon.paint(el, "crash", verdict.words);
        else MachineHeadLive.text(el, verdict.words);
        if (el.dataset && el.dataset.tState !== verdict.state) {
          el.dataset.tState = verdict.state;
          el.className = `machine-bench-fit machine-bench-fit--${verdict.tone}`;
        }
      }
    }
    // The cells in error beside the band (issue #95), written again whole when what they say changed: how many, the one a press opens, their names.
    const errors = root?.querySelector?.("[data-machine-band-errors]");
    if (errors && (errors.dataset?.machineBandErrors ?? "") !== head.band.errorsKey()) errors.outerHTML = head.band.errorsHtml();
    const band = root?.querySelector?.("[data-machine-band]");
    if (!band) return;
    if (band.dataset?.tState !== head.band.state()) {
      band.outerHTML = head.band.html();
      return;
    }
    // The words by their text, written as their markup: the name of the one cell on its way has an element of its own (MachineBand.titleHtml).
    const title = band.querySelector?.(".ui-band-title");
    if (title && title.textContent !== head.band.title()) title.innerHTML = head.band.titleHtml();
    const hover = head.band.hover();
    if ((band.getAttribute?.("title") ?? "") !== hover) {
      if (hover) band.setAttribute?.("title", hover);
      else band.removeAttribute?.("title");
    }
    const sub = band.querySelector?.(".ui-band-sub");
    const subWords = head.band.sub();
    if (sub && sub.innerHTML !== subWords) sub.innerHTML = subWords;
  }
}

export const MACHINE_HEAD_LIVE = new MachineHeadLive();

/**
 * Where the panes of a machine's page stand when the board draws it anew. The page scrolled as one before (the owner, 2026-11-01,
 * variant Р2): the window kept its place by itself. A pane is inside what is drawn, so every drawing would throw it back to the top
 * while the operator reads the rows at the bottom. So is the page's own body, which scrolls on a wide screen too low for the rack, the
 * launch builder and the panes (machine.css, MachineDrag.PAGE): every card put in the launch builder draws the page, and threw it back
 * to the top, away from the shelf the next card is taken from (seen live, 2026-11-07). `replace` is the drawing, with the
 * panes and the body where they were.
 */
export class MachinePanes {
  /** What scrolls by itself on the page: the list of models, the column, the page on a wide window, the list beside the rack, the stage
   *  of the launch block (a node's grid of cards, its texts) and the room of its path's nodes.
   *  Asked for when a pane is read, not while this class is built. `MachineDrag` belongs to machine-plan.js, and machine-head.js stands
   *  in the ring of imports that leads back into it: a read in a static field is a read of a binding the ring has entered but not
   *  finished, and the module that entered the ring first dies there. `machine-plan.js` and `cell-stop.js` died on this very line when
   *  booted first — the same trap that killed the board on 2026-11-20 (93d2bcae). The list says the same thing whenever it is asked:
   *  `MachineDrag.PAGE` is a constant of its class, so the late answer is the early one, and there is nothing to keep. */
  static get PANES() {
    return [MachineDrag.PANE, MachineDrawer.DISK, MachineDrag.PAGE, "[data-machine-legend]", ".launch-stage", "[data-build-nodes]"];
  }

  static read(root) {
    return MachinePanes.PANES.map((pane) => Number(root?.querySelector?.(pane)?.scrollTop) || 0);
  }

  static write(root, tops) {
    MachinePanes.PANES.forEach((pane, at) => {
      const el = root?.querySelector?.(pane);
      if (el && tops[at]) el.scrollTop = tops[at];
    });
  }

  /** What scrolls sideways by itself: the page's strips (ui-parts.js Strip), each by its name — the head of the list of models (issue #115),
   *  its filters and pills of work in one row. A pick draws the page, and threw the strip back to its start under the press. */
  static readStrips(root) {
    return new Map([...(root?.querySelectorAll?.(UiStrips.STRIP) || [])].map((strip) => [strip.dataset?.uiStrip, Number(strip.scrollLeft) || 0]));
  }

  static writeStrips(root, lefts) {
    for (const strip of root?.querySelectorAll?.(UiStrips.STRIP) || []) {
      const left = lefts.get(strip.dataset?.uiStrip);
      if (left) strip.scrollLeft = left;
    }
  }

  /** Where the caret stands in the list's search box, in a launch value being typed, or in a box of a model's text (issue #186), while it has
   *  the keyboard.
   *  The value input is carried by its id and caret (issue #33): every keystroke redraws the page, and the fresh
   *  input must take the keyboard back where the old one left it, or typing is one click per letter. */
  static typing(root) {
    const box = root?.ownerDocument?.activeElement;
    if (box?.matches?.('[data-build-nodes] [data-build-step="engine"]')) return { engine: true };
    if (box?.matches?.('[data-build-empty="params"]')) return { clearSet: true };
    const drawer = MachineDrawer.focused(root, box);
    if (box?.matches?.("[data-machine-models-find]")) return { drawer, find: { start: box.selectionStart, end: box.selectionEnd } };
    if (box?.matches?.("[data-launch-value]")) return { value: { id: box.dataset.launchValue, start: box.selectionStart, end: box.selectionEnd } };
    const text = LaunchWorkspace.typedIn(root?.ownerDocument);
    return text ? { text } : drawer ? { drawer } : null;
  }

  static resume(root, typing) {
    if (!typing) return;
    if (typing.engine) root.querySelector('[data-build-nodes] [data-build-step="engine"]')?.focus({ preventScroll: true });
    if (typing.clearSet) {
      const clear = root.querySelector('[data-build-empty="params"]');
      (clear || root.querySelector('[data-build-card="params"]'))?.focus({ preventScroll: true });
    }
    if (typing.drawer) MachineDrawer.resume(root, typing.drawer);
    if (typing.find) {
      const box = root?.querySelector?.("[data-machine-models-find]");
      box?.focus?.();
      box?.setSelectionRange?.(typing.find.start, typing.find.end);
    }
    if (typing.value) {
      // The settings panel's root stands in the room of the lane just thrown away, and the new room is empty until the builder carries the
      // root into it (issue #682): the field is looked for only after that, or no tree holds it and the keyboard stays on the body.
      MACHINE_BUILD.mounted(root?.ownerDocument);
      const box = [...(root?.querySelectorAll?.("[data-launch-value]") || [])].find((el) => el.dataset.launchValue === typing.value.id);
      box?.focus?.();
      box?.setSelectionRange?.(typing.value.start, typing.value.end);
    }
    if (typing.text) LaunchWorkspace.resume(root, typing.text);
  }

  static replace(root, html) {
    MACHINE_BUILD.train?.remember(root);
    const tops = MachinePanes.read(root);
    const lefts = MachinePanes.readStrips(root);
    const typing = MachinePanes.typing(root);
    const open = root.querySelector?.(MachineDrawer.OPEN);
    root.innerHTML = html;
    // The launch switches were written fresh with the page: carry each from the state it was in, so a cover/lever/ready
    // change made by the press that redrew runs its transition instead of jumping (issue #4).
    LAUNCH_SAFETY_MOTION.settle(root, root?.ownerDocument);
    MachinePanes.write(root, tops);
    MachinePanes.writeStrips(root, lefts);
    // The list beside the rack scrolled back to where it was: its open row's part goes with it now, not at the scroll's event a frame later.
    MachinePick.follow(root?.querySelector?.("[data-machine-legend]"));
    if (open?.dataset?.open && !typing?.drawer) {
      const tab = root.querySelector(`#${open.id}`);
      if (tab) MachineDrawer.show(tab, open.dataset.open);
    }
    MachinePanes.resume(root, typing);
  }
}
