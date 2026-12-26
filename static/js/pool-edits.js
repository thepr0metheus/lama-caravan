// An edit of a pool, made from what the page shows and saved in its turn (issue #762).
//
// The pools have more hands than this page's: another window, another person, an agent, the report of a machine that renamed a model.
// The board says the version of each pool (`revision`), an edit says the one it was made from, and the controller refuses an edit made
// from another (409, `stale`) with the board as it is now. The page makes the edit once more on that board, so what the other hand did
// stays too, and tells the person. Where it can be made no more — the pool or the row is gone, the row leads elsewhere, the rows stand
// in another order — or is refused again, the page says that it was not saved and draws what there is. Until then a window left open
// wrote its whole pool over what had come since, without a word.
//
// One edit is on its way at a time and the next is made from the answer to it: two sent at once, the page would refuse its own second.
// So a page left with an edit in that line would lose it, and has the browser ask the person before (`askBeforeLeaving`).
import { t } from "./i18n.js";
import { OutputCells } from "./output-cells.js";
import { ServerOrder } from "./server-order.js";
import { setTopology, topology } from "./state.js";
import { isStaleCopy } from "./utils.js";

export class PoolEdits {
  /** What an edit says of a pool that is already as it would make it, another hand's work too: nothing to send, nothing to tell. It is answered with this very
   *  word and not with null, for what was meant stands: a row carried stays where it was let go. */
  static NOTHING = Symbol("nothing to change");
  /** The fields of a row that say where it leads. */
  static WHERE = ["accountId", "model", "output"];
  /** After how many ms without an answer a request may not have reached the controller: an answer takes 30 to 400. */
  static LATE = 1000;

  /** `read` brings the page's pools up to the newest it was told, `stored` is one of them by its id, or null. */
  constructor({ call, notify, apply, read, stored, now = () => Date.now() }) {
    Object.assign(this, { call, notify, apply, read, stored, now });
    this.last = Promise.resolve();   // the edit before this one, answered or failed
    this.unanswered = 0;             // how many edits are made and not answered yet: one is on its way, the others wait for their turn
    this.sentAt = null;              // when the request of the one on its way went; null — none has
    this.own = new Map();            // a row as the person saw it → the row as this page itself has cabled it from there
  }

  /** The controller's answer to `path`; or NOTHING, or null: it was not saved. `make` says the body when the edit's turn comes — or NOTHING, or null: it can be
   *  made no more. */
  send(path, make, conflict) {
    this.unanswered += 1;
    const turn = this.last.then(() => this.made(path, make, conflict)).finally(() => { this.unanswered -= 1; this.sentAt = null; });
    this.last = turn.catch(() => {});
    return turn;
  }

  /** Has the browser ask the person before the page is left while an edit would be lost with it: one waits for its turn, here or in one of the page's `hands`
   *  (StepCarry), or the one on its way is late. A fresh one alone is with the controller already. */
  askBeforeLeaving(win, hands) {
    win?.addEventListener?.("beforeunload", (event) => {
      const inHand = hands.map((hand) => hand.leave());   // every hand, and before the count: what it held back it sends now
      const late = this.sentAt !== null && this.now() - this.sentAt > PoolEdits.LATE;
      if (inHand.includes(true) || this.unanswered > 1 || late) event.preventDefault();
    });
  }

  /** An edit of one pool: `change` says the body from the pool as it is then. */
  pool(poolId, path, change) {
    return this.send(path, () => {
      const pool = this.stored(poolId);
      return pool && change(pool);
    });
  }

  /** An edit of the row the person saw as `row`: made while the row leads where it led then, or where this page itself has put it since. */
  async row(poolId, row, path, body) {
    const answer = await this.pool(poolId, path, (pool) => (this.stands(pool, row) ? PoolEdits.from(pool, body) : null));
    if (answer) this.own.set(PoolEdits.key(poolId, row), { id: row.id, ...body.target });
    return answer;
  }

  static key(poolId, row) { return JSON.stringify([poolId, row.id, ...PoolEdits.WHERE.map((name) => row[name])]); }

  stands(pool, row) {
    return [row, this.own.get(PoolEdits.key(pool.id, row))].some((seen) => seen && PoolEdits.still(pool, seen));
  }

  /** The rows `steps` as a person sees them on the board `board`, each with the assemblies behind the model it leads to: they are what stays of a model its
   *  machine gives another name. */
  static seen(steps, board) { return steps.map((row) => ({ ...row, cells: PoolEdits.cells(row.output, board) })); }

  static outputs(board) { return (board?.routers || []).flatMap((router) => router.outputs || []); }

  static cells(output, board) {
    const out = PoolEdits.outputs(board).find(({ id }) => id === output);
    return (new OutputCells(board).modelOf(out)?.copies || []).map(({ id }) => String(id));
  }

  /** What the rows of `pool` are to a person who saw them as `seen`: each its number, and a row that is another one by now, itself. The number of a row taken away
   *  goes to the next one added, so a row that leads elsewhere is not the one carried — unless its machine has renamed the model it led to, and the row followed. */
  rows(pool, seen) {
    return pool.steps.map((row) => {
      const was = seen.find(({ id }) => id === row.id);
      return !was || this.stands(pool, was) || PoolEdits.renamed(was, row) ? row.id : row;
    });
  }

  /** Whether the row seen as `was` leads by now to the same model under another name, by the controller's own rule (machine_rows.rs): the board has the former
   *  name no more, and every assembly of it serves the new one. A model deleted, whose row another hand gave to another model, is no renamed one (issue #772). */
  static renamed(was, now) {
    const serves = PoolEdits.cells(now.output, topology);
    return !!was.cells?.length && was.cells.every((id) => serves.includes(id)) && !PoolEdits.outputs(topology).some(({ id }) => id === was.output);
  }

  /** Whether the pool has `row` still, leading where it led: put onto another model since, it is another hand's work, and not what the person meant. */
  static still(pool, row) {
    const now = pool.steps.find((one) => one.id === row.id);
    return !!now && PoolEdits.WHERE.every((name) => now[name] === row[name]);
  }

  /** `body` with the version of the pool it was made from. */
  static from(pool, body) {
    return { ...body, revision: pool.revision };
  }

  /** The rows `now` (`rows`) in the order a person left them in: `ids`, carried from the order `from`. A row that came since keeps its place, one that is gone does
   *  not come back. Null — the others stand in another order than the person saw, or the carried row is gone: its new place means nothing there. */
  static carried(now, ids, from) {
    const here = (order) => order.filter((id) => now.includes(id)), { merged, same } = ServerOrder;
    const next = merged(now, here(ids)), moved = !same(here(ids), here(from));
    if (same(next, now) && (moved || same(ids, from))) return now;
    return moved && same(here(from), now.filter((id) => from.includes(id))) ? next : null;
  }

  async made(path, make, conflict) {
    for (const again of [false, true]) {
      this.read();
      const body = make();
      if (body === PoolEdits.NOTHING) {
        if (again) this.apply();
        return body;
      }
      if (!body) break;
      try {
        this.sentAt = this.now();
        const answer = await this.call(path, { method: "POST", body: JSON.stringify(body) });
        if (again) this.notify(t("staleCopyRetried"));
        this.apply(answer?.topology);
        return answer;
      } catch (error) {
        if (!isStaleCopy(error)) return this.left(again, error.status === 409 && conflict ? t(conflict) : error.message);
        setTopology(error.data.topology);   // drawn with the answer to the second try: a name just typed would blink as the old one
      }
    }
    return this.left(true, t("staleCopyNotSaved"));
  }

  /** Nothing was saved: `why` is told, and the board drawn anew where the page has learnt of another one. */
  left(another, why) {
    this.notify(why);
    if (another) this.apply();
    return null;
  }
}
