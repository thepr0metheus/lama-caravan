// What one drawing of Routing reads, each thing once and one way for everybody who draws (issue #754): the machines and what their scouts say of the
// models, what each model does (model-state.js) and how much of a card it holds (model-room.js), the models' queues and the requests that run, who takes
// a pool's next request (pool-step.js), which pools name a model, who is blocked for it, and the measure of the bars. The page makes
// a new one for every drawing and for every beat of the monitor, and hands it to the tiles, to the pools' rows and to the panel below: two parts of the
// page that show one model read one word of it.
import { ModelQueue } from "./model-queue.js";
import { ModelRoom } from "./model-room.js";
import { ModelStates } from "./model-state.js";
import { OutputCells } from "./output-cells.js";
import { CardRoom } from "./placement.js";
import { PoolSteps } from "./pool-step.js";
import { RackScale } from "./rack-scale.js";
import { UnreadLists } from "./unread-lists.js";

export class PoolReading {
  /**
   * @param top the board's topology
   * @param router the router whose outputs the page draws
   * @param machines the machines of the Models column, each with its outputs (routers.js localOutputGroups)
   * @param said the reading of the on-demand groups as the polling holds it (state.js `latestOnDemand`)
   * @param heard the controller's moment that reading was taken at, seconds
   * @param now the controller's moment, seconds; once it does not answer, the one it fell silent at (PoolBoard.controllerNow)
   * @param queues a model's key → the queue of its requests as the monitor lists them (ModelQueue.of)
   * @param slots a model's key → how many it serves at once, by the proxy's count; null — nobody said
   * @param uses a model's key → the names of the pools whose rows name it
   * @param closed a refusal's key → the names of the clients whose refusal it is
   * @param flow the cables a request runs through now (PoolFlow.of)
   */
  constructor({ top, router, machines = [], said = null, heard = Infinity, now = null, queues = new Map(), slots = () => null, uses = new Map(), closed = new Map(), flow = { active: new Set() } }) {
    Object.assign(this, { top, machines, now, queues, slots, uses, closed, flow });
    this.cells = new OutputCells(top, router);
    this.states = new ModelStates({ cells: this.cells, said, heard, now, waiting: (key) => queues.get(key)?.waiting.length > 0 });
    this.rooms = new Map();
    this.pools = new Map();
  }

  static account(top, id) { return (top?.cloudAccounts || []).find((account) => account.id === id) || null; }

  /** The local output `id` and the machine it stands on, `{out, group}`; null — no machine has it. */
  static output(machines, id) {
    for (const group of machines) {
      const out = group.outs.find((one) => String(one.id) === String(id));
      if (out) return { out, group };
    }
    return null;
  }

  account(id) { return PoolReading.account(this.top, id); }
  output(id) { return PoolReading.output(this.machines, id); }

  /** Who takes the next request of `pool`, in the controller's words (docs/pools.md): `{answer: row | nobody | unknown, stepId, reasons, why}`. A pool it
   *  says nothing of is one the proxy has not counted yet. */
  next(pool) { return this.top?.poolsRuntime?.next?.[pool.id] || { answer: "unknown", why: "not_counted" }; }

  /** The rows of `pool` with that answer. */
  steps(pool) {
    if (!this.pools.has(pool)) this.pools.set(pool, new PoolSteps(pool, this));
    return this.pools.get(pool);
  }

  /** The queue of a model, whole: its requests and the messages of its machine's page; one with nobody in it, where there are none. */
  queue(key) {
    const queue = this.queues.get(key) || new ModelQueue(key, this.now * 1000);
    queue.page = this.states.groups.fromPage(key);
    queue.slots ??= this.slots(key);
    return queue;
  }

  /** Whether the controller hears nothing of the proxy: then it is silent of every pool alike. */
  get silent() { return (this.top?.pools || []).some((pool) => this.next(pool).why === "proxy_silent"); }

  /** Whether nobody has read the pools since the caravan started: no model is then said to be in none of them. */
  get poolsUnknown() { return new UnreadLists(this.top).isUnknown("pools"); }

  /** What the model behind the router's output `out` does; `out` null — there is none any more. */
  state(out) { return this.states.of(out); }

  /** How much of its machine's cards it holds, or takes when it starts. */
  room(out) {
    const state = this.state(out);
    if (!this.rooms.has(state)) this.rooms.set(state, new ModelRoom(state));
    return this.rooms.get(state);
  }

  /** The bars of the page's cards share one measure, the biggest card on it (issue #701). */
  get scale() {
    const cards = this.machines.flatMap((machine) => this.cells.nodeAt(machine.outs[0])?.gpus || []);
    return this.measure ??= new RackScale(cards.map((gpu) => ({ device: "card", total: CardRoom.said(gpu?.memoryTotalMiB) })));
  }
}
