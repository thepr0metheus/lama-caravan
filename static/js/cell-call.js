// What a cell answers now, for the rack of its machine's page (Papyrus caravan-machine-page-call; the owner's pick of 2026-11-08 from the
// mockup: the board's drops run along the blocks of a cell that answers a request, and its dot in the list beside the rack gets the ring of a
// cable's dot, with the line «1 request · 1 waiting · 42 t/s» under it).
import { t } from "./i18n.js";
import { CellFields } from "./cell-plan.js";
import { CellSpeed } from "./cell-speed.js";
import { ModelQueue } from "./model-queue.js";

/**
 * A cell's call now: the requests its server computes, the ones that wait for a place in its model's queue, the stage its answer is in and how
 * fast it moves there, and the sizes it reads its prompts in.
 *
 * Whether it answers is CellSpeed's rule, the one its line and the list's "what it is doing" already go by: the count its server says, above 0. A
 * count not told is no call — the line cannot tell work from a held speed then, and neither can this. The waiting are the proxy's: requests in
 * the queue of the cell's model, which is the model's and not the cell's (the owner, 2026-10-26), so every copy of a model says the same
 * number; null while the monitor has not said, which is not 0.
 *
 * The stage and its figure are CellSpeed's (`stage`, `stageTps`): the line used to know only the writing rate, and so stood silent over a model
 * reading a long prompt — «в работе 1» with no figure, while its journal said «read pp=176062/176339 8t/s» (issue #182, the owner: «там надо
 * просто подписывать стадии и выводить скорости»). The sizes are the cell's own settings, and the line wears them while it reads, since that is
 * the stage they chop up; a size the settings do not say is left out, not drawn as 0 and not drawn as the engine's default.
 */
export class CellCall {
  /** @param requests how many requests the server computes now, a whole number from 0; @param waiting how many wait in its model's queue,
   *  or null — not told; @param stage the stage the answer is in — "prefill", "decode", "" while neither moves; @param tps how fast the
   *  cell moves in that stage, 0 while its server says no figure of it; @param unmeasured that its server keeps no metrics at all, which is
   *  why no figure can come; @param slots/@param batch/@param ubatch the sizes the cell was started with, null where it says none */
  constructor({ requests = 0, waiting = null, stage = "", tps = 0, unmeasured = false,
                slots = null, batch = null, ubatch = null } = {}) {
    this.requests = Number.isInteger(requests) && requests > 0 ? requests : 0;
    this.waiting = Number.isInteger(waiting) && waiting >= 0 ? waiting : null;
    this.stage = stage === "prefill" || stage === "decode" ? stage : "";
    this.tps = Number.isFinite(tps) && tps > 0 ? tps : 0;
    this.unmeasured = unmeasured === true;
    this.slots = CellCall.size(slots);
    this.batch = CellCall.size(batch);
    this.ubatch = CellCall.size(ubatch);
  }

  /** The call of cell `server`: its server's count, stage and rate by CellSpeed's rule, and `waiting` as its model's queue says it. Its sizes
   *  are its settings', a build on values' by the words of its values (CellFields.byRoles, #651 step 5) by `row`, its runner's registry row. */
  static of(server, waiting = null, row = null) {
    const now = new CellSpeed(server, true);
    if (!now.working) return CellCall.NONE;
    const started = CellFields.ofConfig((server || {}).slotConfig || {}, {}, row);
    return new CellCall({ requests: now.requests, waiting, stage: now.stage, tps: now.stageTps, unmeasured: now.unmeasured,
                          slots: started.text("PARALLEL"), batch: started.text("BATCH_SIZE"), ubatch: started.text("UBATCH_SIZE") });
  }

  /** A size as the cell's settings tell it: a whole number above 0, or null — not said, which is neither 0 nor the engine's default. */
  static size(value) {
    const number = Number(String(value ?? "").trim());
    return Number.isInteger(number) && number > 0 ? number : null;
  }

  /** Whether it answers a request now. */
  get calling() {
    return this.requests > 0;
  }

  /** The line under the row (the owner's pick B, 2026-11-08): how many requests, how many wait in its model's queue, what stage the answer is
   *  in and how fast it moves there, and — while it reads — the sizes it reads in. A waiting count the monitor has not said, or 0, says
   *  nothing; a rate that cannot be had is said as its reason, not as silence (#182). "" for a cell that answers none.
   *
   *  The rate is whole: the line is 430 px of mono and the exact figure with its decimal stands in the cell's window; the list's column, which
   *  says the same writing rate, rounds the same way (`MachineRack.speedOf`). */
  words() {
    if (!this.calling) return "";
    return [this.requests === 1 ? t("machineCallOne") : t("machineCallMany", { n: String(this.requests) }),
            this.waiting > 0 ? t("machineCallWaiting", { n: String(this.waiting) }) : "",
            this.speedWords, this.batchWords].filter((words) => words !== "").join(" · ");
  }

  /** The stage, signed, with the rate of that stage; where no rate is had, why it is not had — that the server keeps no metrics, or that no
   *  request has been measured yet. Both are the words the row of facts of its Power step says of the same absence (cell-speed.js `facts`). */
  get speedWords() {
    if (this.tps > 0) return t(this.stage === "prefill" ? "cwPromptSpeed" : "cwGenSpeed", { tps: String(Math.round(this.tps)) });
    return t(this.unmeasured ? "cwSpeedNoMetrics" : "cwSpeedNone");
  }

  /** The sizes the cell reads its prompts in, and only while it reads them — the stage they chop up (issue #182, the owner: «А в стадии
   *  чтения — может ещё выводить размеры установленных наших батчей»): "×4 2048/512". Each part the cell says; "" where it says none.
   *  Hovering the line spells the parts out (`batchHint`), since «×4 2048/512» is a notation, not a word. */
  get batchWords() {
    if (this.stage !== "prefill") return "";
    return [this.slots ? `×${this.slots}` : "", [this.batch, this.ubatch].filter((size) => size).join("/")].filter((part) => part !== "").join(" ");
  }

  /** The same sizes in words, for the hover: «Слотов 4 · Пакет / микропакет 2048 / 512». "" where there is nothing to spell out. */
  get batchHint() {
    const compact = this.batchWords;
    if (!compact) return "";
    const pair = [this.batch, this.ubatch].filter((size) => size).join(" / ");
    return [this.slots ? `${t("cwRowSlots")} ${this.slots}` : "", pair ? `${t("cwRowBatch")} ${pair}` : ""].filter((part) => part !== "").join(" · ");
  }

  static NONE = new CellCall();
}

/** The calls of a machine's cells now, by cellId: the cells that answer a request, each once. */
export class CellCalls {
  /**
   * @param servers the machine's cells as the topology gives them, each by its cellId
   * @param agents the monitor's rows of requests ({client: {active: [request]}}, the rows the cables' drops are read from), or null — the
   *   monitor has not said: the cells' calls then say no waiting count
   * @param pools the board's pools (topology.pools): which model a request on a pool's row is on (ModelQueue.keyOf)
   * @param outputOf (cellId) → the output of the model the cell is a copy of, or null (cell-output.js CellOutput.of)
   * @param rowOf (server) → the registry row of the cell's runner, or null: a build on values is sized by it (CellCall.of)
   * @param now epoch milliseconds
   */
  static of(servers, { agents = null, pools = [], outputOf = () => null, rowOf = () => null, now = Date.now() } = {}) {
    const queues = agents ? ModelQueue.of(agents, (item) => ModelQueue.keyOf(item, pools), () => null, now) : null;
    const calls = new Map();
    for (const server of servers || []) {
      const id = String(server?.cellId || "");
      if (!id || calls.has(id)) continue;
      const key = ModelQueue.outputKey(outputOf(id)?.id);
      const waiting = queues === null ? null : (key && queues.get(key)?.waiting.length) || 0;
      const call = CellCall.of(server, waiting, rowOf(server));
      if (call.calling) calls.set(id, call);
    }
    return calls;
  }
}
