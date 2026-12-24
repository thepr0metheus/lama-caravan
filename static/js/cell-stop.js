// A stop asked of a cell, from the moment it is asked until its machine's readings say the cell's memory is free (issue #124).
//
// No machine says "stopping": the scout reports a cell it is stopping as running, and then as stopped once it dropped it, and in between
// the cell's own figures fall apart before its memory goes. On the live page (v2.1.14) a Basalt cell's 31 GB on GPU 1 left its figures
// ~2 s into the stop while the card still held them — drawn as other processes, and the Place node said «RAM»; its RSS stayed 41.9 GB
// while the machine's RAM said ~10 GB; and "stopped" came ~4 s before the card let go, so the page said stopped, ready to start and that
// the model would not fit while the card was full of its own memory. What a cell held when its stop was asked is kept here, with its
// machine as the board read it then; what a lane holds later past its other cells and past what was no cell's there then is what the
// stopping cell still holds, up to what it held. Nothing here touches a page: the board's stop hold (remote-cells.js CellStopHold) keeps
// one of these for each stop and lets go by `freed` or by `began` — the cell runs again, whoever started it (issue #652) —, and the
// machine's page reads the machine as `over` leaves it.
import { CellMemory } from "./cell-memory.js";
import { CellRam, MachinePlanStart } from "./machine-plan.js";
import { CardRoom } from "./placement.js";

const GIB = 2 ** 30;

export class CellStop {
  /** What a card holds of nobody's cell moves by this much, MiB, with no cell at all — a driver's context, a desktop's windows: less of a
   *  stopped cell inferred on a card is none, the card let it go. A figure the card measures for the cell is never rounded away. */
  static SLACK_MIB = 256;
  /** The same for the RAM, GB: the machine's own processes move it by more than a card's. */
  static SLACK_GB = 0.5;

  /**
   * @param cellId the cell stopped
   * @param then its machine as the board read it when the stop was asked: what was nobody's cell's on each lane is read off it
   * @param cards {index: MiB} the most its processes were measured to hold on each card since the stop was asked
   * @param left whether a reading since said that the cell let go: what runs in it later is another start's
   * @param told when the first report came that did not name the run asked to stop, null while every one did
   */
  constructor(cellId, then = null, cards = {}, { left = false, told = null } = {}) {
    this.cellId = String(cellId ?? "");
    this.then = then || null;
    this.cards = { ...cards };
    this.run = CellStop.runOf(CellStop.row(this.then, this.cellId));
    Object.assign(this, { left, told });
  }

  /** The row of cell `cellId` in a machine's reading, null where the reading names it no more. */
  static row(node, cellId) {
    const id = String(cellId ?? "");
    return (id && (node?.servers || []).find((s) => String(s?.cellId ?? "") === id)) || null;
  }

  /** Which run of its cell a row tells of: its process, by the pid and the moment it began, or a start that has no process yet, by the
   *  moment it was asked (`process` false). null for a row that names neither: nothing runs, or nobody names its process (issue #145). */
  static runOf(server) {
    const pid = Number(server?.pid || 0);
    return pid || CellMemory.onItsWay(server?.phase) ? { process: pid !== 0, name: `${pid}@${server.startedAt ?? ""}` } : null;
  }

  /** What a row's processes hold on each card, as the controller summed them (`gpuMem`): {index: MiB}, a card it says nothing of left out. */
  static cardsOf(server) {
    const out = {};
    for (const [index, mib] of Object.entries(server?.gpuMem || {})) {
      const said = CardRoom.said(mib);
      if (said > 0) out[index] = said;
    }
    return out;
  }

  /** What card `index` of a reading says it uses, MiB, or null when it says nothing. */
  static usedOn(node, index) {
    const card = (node?.gpus || []).find((g) => String(g?.index ?? "") === String(index));
    return CardRoom.said(card?.memoryUsedMiB);
  }

  /** What the cells of a reading hold on card `index`, MiB, all of them or all but `except`. */
  static cellsOn(node, index, except = "") {
    return (node?.servers || []).filter((s) => String(s?.cellId ?? "") !== String(except))
      .reduce((sum, s) => sum + (CardRoom.said(s?.gpuMem?.[index]) || 0), 0);
  }

  /** What no name is on, on card `g`, MiB: its use past what its cells hold measured (`cells`) and past the processes `owners` names — the
   *  map's "other processes" with no name (machine-head.js MachineMap.card). null for a card that says nothing of its use. */
  static unnamedOn(g, cells, owners = () => []) {
    const used = CardRoom.said(g?.memoryUsedMiB);
    if (used === null) return null;
    return Math.max(0, used - cells - (owners(g) || []).reduce((sum, o) => sum + (Number(o?.mib) || 0), 0));
  }

  /** Of the processes the scout lists on a card (`owners`, the map's own), those that name themselves; an engine's are named by the engine
   *  (admin domain/engine.rs GpuOwners). A process nvidia-smi cannot name has gone between two reads (scout machine/gpus.rs
   *  NO_PROCESS_NAME): in the seconds a card frees a stopped cell's memory, that is the cell's own process, which no cell's figure names any
   *  more (issue #142: «other processes · 25.0 GB» beside the stopping Basalt's 6.3). Its memory is what no name is on; one that was on the
   *  card before the stop stays nobody's cell's (`unnamedThen`). A process of another PID namespace that starts on the card during the stop
   *  is read the same way, up to what the stopped cell held, until its card frees it: the scout cannot tell the two apart. A named process
   *  is someone's — unless it is the stopping cell's own, unbound (`over`, issue #145). */
  static named(owners = () => []) {
    return (g) => (owners(g) || []).filter((o) => String(o?.name || "") !== "");
  }

  /** Whether a row names its process: its pid, or any of the pids under it — what the controller binds a card's memory to a cell by
   *  (topology/nodes.rs pids_of). A stopping cell whose report names none binds none of it: its process, while the card's list still names
   *  it, stands in `outside` under its program's name (issue #145). */
  static namesProcess(server) {
    return Number(server?.pid || 0) !== 0 || (Array.isArray(server?.pids) ? server.pids : []).some((pid) => Number(pid || 0) !== 0);
  }

  /** What no name was on, on card `index`, when the stop was asked, MiB: 0 where that reading says nothing of it. */
  unnamedThen(index, owners = () => []) {
    const card = (this.then?.gpus || []).find((g) => String(g?.index ?? "") === String(index));
    return CellStop.unnamedOn(card, CellStop.cellsOn(this.then, index), owners) || 0;
  }

  /** The names the card `index`'s outside carried when the stop was asked: a process that names itself one of these was somebody else's
   *  then and stays so; a name not among them, on a card whose stopping cell names no process, is that cell's own (`over`, issue #145). */
  namedThen(index, owners = () => []) {
    const card = (this.then?.gpus || []).find((g) => String(g?.index ?? "") === String(index));
    if (!card) return new Set();
    return new Set((owners(card) || []).map((o) => String(o?.name || "")).filter((name) => name !== ""));
  }

  /** A row's RSS as a piece of the RAM of its own, GB, by the one rule of it (machine-plan.js CellRam): a cell on a card maps its model file,
   *  so only a cell on no card, or one whose runner keeps its weights in RAM (`keepsRam`), has one. null for none, and for an RSS nobody
   *  said: a stop of a piece nobody measured has nothing to follow. */
  static ownRam(server, keepsRam = () => false) {
    const ram = CellRam.of(server, keepsRam);
    return ram.own && ram.gb > 0 ? ram.gb : null;
  }

  /** What the cells of a reading hold in RAM as pieces of their own, GB, all of them or all but `except`. */
  static ramPieces(node, keepsRam, except = "") {
    return (node?.servers || []).filter((s) => String(s?.cellId ?? "") !== String(except))
      .reduce((sum, s) => sum + (CellStop.ownRam(s, keepsRam) || 0), 0);
  }

  /** The record of a stop about to be asked, from the machine as the board reads it now. */
  static taken(node, cellId) {
    return new CellStop(cellId, node, CellStop.cardsOf(CellStop.row(node, cellId)));
  }

  /** The record after a later reading `now`: a card that measures the cell holding more than before raises what it held there. `gone`: the
   *  reading says the cell let go of its process. */
  moved(now, { gone = false } = {}) {
    const cards = { ...this.cards };
    for (const [index, mib] of Object.entries(CellStop.cardsOf(CellStop.row(now, this.cellId)))) cards[index] = Math.max(cards[index] || 0, mib);
    const told = this.names(now) ? null : this.told ?? now?.lastSeen ?? null;
    return new CellStop(this.cellId, this.then, cards, { left: this.left || gone, told });
  }

  /** Whether the reading `now` names the run asked to stop. */
  names(now) {
    const run = CellStop.runOf(CellStop.row(now, this.cellId));
    return run !== null && run.name === this.run?.name;
  }

  /** Whether the reading `now`, in which the cell is up or on its way, tells of another run than the one asked to stop: somebody started it
   *  again — an on-demand group does so by itself — and what the cell does is that run's (issue #652: the page said "stopping" for 120 s over
   *  a model that answered). The phase alone does not say it: a stop asked while the model loads leaves "loading" to the run it stops. Once
   *  the cell had let go, whatever runs is another run; before that, another process is, and a start made anew. A stop asked before its start
   *  had a process does not know that process: the first report that names one may be of that very start, made before the stop ended and come
   *  after it (issue #734), so the next report decides. */
  began(now) {
    if (this.names(now)) return false;
    if (this.left) return true;
    const run = CellStop.runOf(CellStop.row(now, this.cellId));
    return run !== null && (!run.process || !!this.run?.process || (now.lastSeen ?? null) !== this.told);
  }

  /** What it still holds on each card it held, by the reading `now`: {index: {mib, live}}. A card that still measures it says its figure
   *  (`live`). One that does not: what the card holds past its other cells and past what was nobody's cell's on it when the stop was asked,
   *  up to the most it held — 0 below SLACK_MIB; mib null where `now` or the reading then says nothing of the card's memory: not known. */
  cardsLeft(now) {
    const live = CellStop.cardsOf(CellStop.row(now, this.cellId));
    const out = {};
    for (const [index, held] of Object.entries(this.cards)) {
      if (live[index] > 0) {
        out[index] = { mib: live[index], live: true };
        continue;
      }
      const used = CellStop.usedOn(now, index);
      const usedThen = CellStop.usedOn(this.then, index);
      if (used === null || usedThen === null) {
        out[index] = { mib: null, live: false };
        continue;
      }
      const nobodys = Math.max(0, usedThen - CellStop.cellsOn(this.then, index));
      const left = Math.min(held, Math.max(0, used - CellStop.cellsOn(now, index, this.cellId) - nobodys));
      out[index] = { mib: left < CellStop.SLACK_MIB ? 0 : left, live: false };
    }
    return out;
  }

  /** What it still holds in RAM by the reading `now`, GB: its own piece when the stop was asked, as far as the machine still uses it — past
   *  the other cells' pieces and past what it used beyond all of them then — and no more than its RSS says; 0 below SLACK_GB, and 0 once its
   *  process is gone (`gone`): a process's RAM goes with it, where a card's memory outlives it by seconds. null for a cell with no piece of
   *  its own, or a RAM whose use one of the two readings does not say. */
  ramLeft(now, { gone = false, keepsRam = () => false } = {}) {
    const held = CellStop.ownRam(CellStop.row(this.then, this.cellId), keepsRam);
    if (held === null) return null;
    if (gone) return 0;
    const used = CardRoom.said(now?.cpu?.ram?.usedGb);
    const usedThen = CardRoom.said(this.then?.cpu?.ram?.usedGb);
    if (used === null || usedThen === null) return null;
    const nobodys = usedThen - CellStop.ramPieces(this.then, keepsRam);
    const rss = CardRoom.said(CellStop.row(now, this.cellId)?.ramBytes);
    const left = Math.min(held, rss === null ? held : rss / GIB, Math.max(0, used - CellStop.ramPieces(now, keepsRam, this.cellId) - nobodys));
    return left < CellStop.SLACK_GB ? 0 : left;
  }

  /** Whether the reading `now` says its memory is free: every card it held let it go — a card whose memory is not known, by its process
   *  being gone. Its RAM goes with its process, which the hold waits for anyway (MachinePlanStart.letGo). */
  freed(now, { gone = false } = {}) {
    return Object.values(this.cardsLeft(now)).every(({ mib }) => (mib === null ? gone : mib <= 0));
  }

  /** Whether anyone measured what it held when the stop was asked. Nothing measured is not nothing held: there is no piece to draw, and
   *  only its process being gone ends the stop. */
  measured(keepsRam = () => false) {
    return Object.keys(this.cards).length > 0 || CellStop.ownRam(CellStop.row(this.then, this.cellId), keepsRam) !== null;
  }

  /** The lanes it held, as the rack names places ({cardIndex} or {ram}): where the assembly lay when it was asked to stop. The Place node and
   *  its row keep saying it until the stop is done — the place does not shrink lane by lane as each lets go. */
  places(keepsRam = () => false) {
    const cards = Object.keys(this.cards).sort((a, b) => Number(a) - Number(b)).map((index) => ({ cardIndex: String(index), ram: false }));
    return CellStop.ownRam(CellStop.row(this.then, this.cellId), keepsRam) === null ? cards : [...cards, { ram: true }];
  }

  /**
   * The machine as the stops under way leave it now (`stops`: cellId → CellStop), as its page reads it: each stopped cell's row in the
   * page's phase "stopping", its figures what it still holds — `gpuMem` its pieces on the cards, `ramBytes` its own piece of the RAM (0 once
   * freed, null where it had none or a reading does not say: machine-plan.js CellRam reads it by `stopping.places`) — and
   * `stopping` = {places, measured, freed}: `freed` only of what was measured, for a stop nobody measured has freed nothing
   * anyone saw. A piece on a card is what the card still measures of it, and what no name is on there and was not before the stop, up to the
   * most it held: the card's use past the cells it measures and the processes that name themselves (`owners`, the map's own, `named`), less
   * what no name was on when the stop was asked, each piece given in the order the cells were made — so nothing is drawn twice, and a
   * desktop's memory is no stopped cell's. The card's figure of the cell is no whole of it while it stops: the scout reads the cards and
   * their processes in one look, every 5 s, and a process frees its memory before its card says so (issue #142: Basalt's process said 6.3 GB ~3 s
   * into its stop, its card still 31.2, and the rest was drawn as other processes). A card where a piece took what no name is on keeps only
   * the processes that name themselves (`outside`): what no name is on and no piece took is the rest the map draws as other processes.
   * A named process is the cell's own too when the cell's row names no process (`namesProcess`): a report samples the card's processes
   * before the cell's view (scout report.rs), and a stop that ends between the two leaves the row with no pid while the list still names the
   * process holding the cell's memory — the controller binds it to no cell and lists it outside under its program's name (issue #145:
   * «llama-server · 2.3 GB» for a second where the stopping assembly's block stood). Such a name — no engine's, and not one the card's
   * outside carried when the stop was asked (`namedThen`) — is taken like what no name is on, up to what the cell held, in the same order;
   * the card's `outside` keeps what no piece took. A row that still names its process keeps every named owner outside: the controller put
   * only other pids there. The other rows and the RAM are the reading's own.
   * @param phase (row) → the phase the reading says; @param keepsRam (row) → whether its runner keeps its weights in RAM
   */
  static over(node, stops, { phase = (s) => String(s?.phase || ""), keepsRam = () => false, owners = () => [] } = {}) {
    const stopOf = (s) => (stops instanceof Map ? stops.get(String(s?.cellId ?? "")) : undefined);
    const rows = node?.servers || [];
    if (!rows.some(stopOf)) return node;
    const named = CellStop.named(owners);
    const left = new Map(rows.filter(stopOf).map((s) => [s, stopOf(s).cardsLeft(node)]));
    const unnamed = new Map();
    for (const g of node.gpus || []) {
      const index = String(g?.index ?? "");
      const measured = rows.reduce((sum, s) => {
        const mine = left.get(s)?.[index];
        return sum + (left.has(s) ? (mine?.live ? mine.mib : 0) : CardRoom.said(s?.gpuMem?.[index]) || 0);
      }, 0);
      const free = CellStop.unnamedOn(g, measured, named);
      if (free !== null) unnamed.set(index, free);
    }
    const given = new Map();
    const givenNamed = new Map();
    const servers = rows.map((s) => {
      const stop = stopOf(s);
      if (!stop) return s;
      const gone = MachinePlanStart.letGo(phase(s));
      const gpuMem = {};
      for (const [index, { mib, live }] of Object.entries(left.get(s))) {
        if (!(mib > 0)) continue;
        const claim = live ? Math.max(0, (stop.cards[index] || 0) - mib) : mib;
        const room = Math.max(0, (unnamed.get(index) || 0) - stop.unnamedThen(index, named) - (given.get(index) || 0));
        let more = Math.min(claim, room);
        given.set(index, (given.get(index) || 0) + more);
        if (more < claim && !CellStop.namesProcess(s)) {
          const g = (node.gpus || []).find((x) => String(x?.index ?? "") === index);
          const thenNames = stop.namedThen(index, owners);
          const taken = givenNamed.get(index) || new Map();
          for (const o of g ? named(g) : []) {
            if (more >= claim) break;
            const name = String(o?.name || "");
            if (String(o?.engine || "") !== "" || thenNames.has(name)) continue;
            const have = Math.max(0, (Number(o.mib) || 0) - (taken.get(name) || 0));
            const take = Math.min(claim - more, have);
            if (take > 0) {
              taken.set(name, (taken.get(name) || 0) + take);
              more += take;
            }
          }
          givenNamed.set(index, taken);
        }
        const drawn = (live ? mib : 0) + more;
        if (drawn > 0) gpuMem[index] = drawn;
      }
      const ram = stop.ramLeft(node, { gone, keepsRam });
      const measured = stop.measured(keepsRam);
      return { ...s, phase: "stopping", gpuMem, ramBytes: ram === null ? null : ram * GIB,
               stopping: { places: stop.places(keepsRam), measured, freed: measured && stop.freed(node, { gone }) && !(ram > 0) } };
    });
    const took = (g) => {
      const index = String(g?.index ?? "");
      return (given.get(index) || 0) > 0 || [...(givenNamed.get(index) || new Map()).values()].some((mib) => mib > 0);
    };
    if (!(node.gpus || []).some(took)) return { ...node, servers };
    return { ...node, servers, gpus: node.gpus.map((g) => {
      if (!took(g)) return g;
      const taken = givenNamed.get(String(g?.index ?? "")) || new Map();
      const outside = named(g).map((o) => ({ ...o, mib: (Number(o.mib) || 0) - (taken.get(String(o?.name || "")) || 0) })).filter((o) => o.mib > 0);
      return { ...g, outside };
    }) };
  }
}
