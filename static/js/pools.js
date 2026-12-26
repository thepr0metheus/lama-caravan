// What is done to the pools (the operator, 2026-10-10). A pool is what an agent's cable goes to: an
// ordered chain of rows, each one account at a provider with ONE model — on a ChatGPT subscription
// with its own switch levels on the 5H and WEEKLY windows — or a model of a machine. The proxy takes
// the first row that fits and goes on to the next one for limits only: the row's own level, 429, 402,
// 401 (rust/crates/proxy/src/pool_steps/mod.rs). A 500 or a timeout is the backup node's work, not the
// pool's. Another model is another pool. Nothing picks a row by hand (the operator, 2026-10-11).
//
// Routing's board (pool-board.js) draws the pools, and asks here for an edit of one: the pool saved with
// other fields, the order a carry left behind, the pool's deletion. The words of the proxy's reasons are
// here too. Until 2026-10-12 the pools stood on the main board as cards of their own, which this class
// drew: it keeps their name, and the cards went with the lane they stood in (issue #772).
import { CloudRefWords } from "./cloud-ref-words.js";
import { appConfirm, appConfirmChoice } from "./dialogs.js";
import { t } from "./i18n.js";
import { PoolEdits } from "./pool-edits.js";
import { api, toast } from "./utils.js";

export class PoolCards {
  // What the proxy says about a step → the words of its status pill and their look. A reason it
  // does not know is "unavailable", never a guess.
  static REASONS = {
    ready: ["poolReady", "ready"],
    // Below its switch level a step gives way — still fit; at its stop it does not serve.
    switch: ["poolSwitchReached", "reserve"],
    reserve: ["poolStopReached", "stop"],
    quota: ["poolQuota", "reserve"],
    payment: ["poolPayment", "reserve"],
    upstream_refused: ["poolRefused", "reserve"],
    model_unavailable: ["poolModelGone", "reserve"],
    auth_rejected: ["poolAuthRejected", "login"],
    credential_missing: ["poolLoginNeeded", "login"],
    usage_unknown: ["poolUsageUnknown", "unknown"],
    format_unsupported: ["poolChatOnly", "off"],
    // The row said it reads text alone, and this request carries a picture: the pool sends the picture
    // to a row that promised it, and passes this one over (the picture rule, 2026-11-06).
    media_unsupported: ["poolMediaUnsupported", "off"],
    disabled: ["poolDisabled", "off"],
    // A row of a local model: while it is busy a request waits in its queue as long as the queue's settings let it (`queueYieldSec`,
    // 0 — not at all) and goes on to a later free row; one that is off or gone is passed by, and so is, for that request alone, one that
    // failed it before its first byte. What the model itself does Routing says by its mark, not by these words (pool-step.js, #754).
    busy: ["poolBusy", "ready"],
    unavailable: ["poolCellOff", "off-cell"],
    // A fresh-dead output's probe turn has come: one request re-checks it instead of being refused (issue #209).
    probe: ["poolProbe", "ready"],
    // Nobody could connect to the account's provider a moment ago: the row is asked when nothing else fits, and the proxy looks itself
    // whether the provider is back (issue #772).
    unreached: ["poolUnavailable", "unknown"],
    // The board knows the cell stands still (1.3.645): the proxy passes it by without asking it.
    stopped: ["poolCellOff", "off-cell"],
    output_missing: ["poolOutputMissing", "missing"],
    not_connected: ["poolNotConnected", "open"],
    tried: ["poolTried", "reserve"],
  };

  // The answer "disconnect them" among the pools a deletion offers: no pool has this id.
  static CUT = "__cut__";

  constructor({ call = api, notify = toast, confirm = appConfirm, choose = appConfirmChoice, apply = () => {}, read = () => {} } = {}) {
    this.call = call;
    this.notify = notify;
    this.confirm = confirm;
    this.choose = choose;
    this.apply = apply;           // the controller's answer → the board
    this.read = read;             // the newest the page was told → `set()`: an edit is made from it, whatever the last drawing showed
    this.pools = [];
  }

  /** `board` — the whole picture these are of. */
  set({ pools = [], board = null } = {}) {
    this.board = board;
    this.pools = pools;
  }

  // Made the first time it is asked for: this module is evaluated in the middle of the ring its imports make (issue #206).
  get edits() {
    return this._edits ??= new PoolEdits({ call: this.call, notify: this.notify, apply: (top) => this.apply(top), read: () => this.read(), stored: (id) => this.stored(id) });
  }

  static subscription(account) {
    return !!account && (account.subscription === true || account.accountType === "openai-subscription"
      || String(account.baseUrl || "").includes("chatgpt.com"));
  }

  // What is said of an account that holds no sign-in and no key. While the caravan has not read its keys' file nobody knows whether this one holds any
  // (`credentialUnread`, issue #769): "no key yet" would have the person enter again a key that is in the file.
  static unsigned(account) {
    if (account.credentialUnread) return t("cloudKeysUnread");
    return t(PoolCards.subscription(account) ? "poolLoginNeeded" : "cloudNoKeyYet");
  }

  // The pool as the server takes it back (POST /api/pools/save): only what the pool keeps, never
  // what the board reads beside it (the levels reached, the reading's time). The reader is not one of what a pool keeps: it
  // is the board's, and it goes to its own door (`boardBody` below).
  static payload(pool) {
    const out = {
      id: pool.id, name: pool.name, contextAuto: !!pool.contextAuto, contextLength: pool.contextLength ?? "",
      steps: (pool.steps || []).map((s) => ({ id: s.id, accountId: s.accountId, model: s.model,
        enabled: s.enabled !== false, switchAt: { ...(s.switchAt || {}) }, stopAt: { ...(s.stopAt || {}) } })),
    };
    return JSON.parse(JSON.stringify(out));
  }

  // The body the save door takes: the pool, under `pool` — `rust/crates/admin/src/routes/pools.rs` reads the body there and
  // nowhere else, so a body with the pool's id at the top level names no pool and the door answers that it does not know one
  // (`unknown pool: None`, what the board got until 2026-11-06 because a reader cable sent the field without the pool around
  // it). Said once, for every edit of a pool. The reader is not in it: the reader is the board's, and its body is said in
  // static/js/reader-block.js (`ReaderBlock.body`), for its own door. A body that copied the whole pool from a cable would
  // put an empty `steps` where the pool's rows stand.
  static body(pool) {
    return { pool: pool };
  }

  stored(poolId) { return this.pools.find((p) => p.id === poolId) || null; }

  // The pool saved with other fields: `change` names them, of the pool as it is when the save's turn comes — or nothing, where the change can be made no
  // more. The controller's answer; or PoolEdits.NOTHING: the pool says all that already, and is not sent; or null: it was not saved (pool-edits.js tells the
  // person why).
  save(poolId, change) {
    return this.edits.pool(poolId, "/api/pools/save", (pool) => {
      const fields = change(pool), next = { ...pool, ...fields };
      if (!fields) return null;
      return PoolCards.says(next) === PoolCards.says(pool) ? PoolEdits.NOTHING : PoolEdits.from(pool, PoolCards.body(PoolCards.payload(next)));
    });
  }

  // All that a pool tells its door, as text: a window is typed as text and kept as a number.
  static says(pool) {
    const said = PoolCards.payload(pool);
    return JSON.stringify({ ...said, contextLength: String(said.contextLength) });
  }

  // The order a carried step left behind (`ids`, carried from the order `from`), saved as the pool's order; the answer draws the
  // board, and is what this answers. The order the pool has by then, made in another window too, is kept as it is (`save`). Not
  // saved — null: the board then draws the order the controller keeps (pool-board.js, sortRows), not the carried one. Said without
  // `from`, the order was carried from the steps as they stand.
  sort(poolId, ids, from = null) {
    const seen = PoolEdits.seen(this.stored(poolId)?.steps || [], this.board);
    return this.save(poolId, (pool) => {
      const now = this.edits.rows(pool, seen);
      from ??= now;
      const order = PoolEdits.carried(now, ids, from);
      return order && { steps: order.map((one) => pool.steps[now.indexOf(one)]) };
    });
  }

  // The same of the pools themselves, whose order lies in the same file: `ids` — the order a carried card left them in.
  sortPools(ids, from = null) {
    return this.edits.send("/api/pools/order", () => {
      const was = this.pools.map((p) => p.id);
      from ??= was;
      const order = PoolEdits.carried(was, ids, from);
      return order === was ? PoolEdits.NOTHING : order && { ids: order, was };
    });
  }

  // "Delete pool": what leads to it in Routing is the controller's reading, not a list kept
  // here; when the controller cannot say, the pool stays. With nothing leading to it the question
  // is plain; with cables or rules it asks where they go — onto another pool, or disconnected.
  async remove(poolId) {
    const pool = this.stored(poolId);
    if (!pool) return null;
    let answer;
    try {
      answer = await this.call(`/api/pools/refs?id=${encodeURIComponent(poolId)}`);
    } catch (err) {
      this.notify(err.message);
      return null;
    }
    const held = answer?.held;
    if (!held) {
      this.notify(t("poolDeleteUnknown"));
      return null;
    }
    const name = pool.name || pool.id;
    // The clients of the entry that call it by name lose it with it (2026-10-11): the controller names
    // them — the same reading its entry routes by — and the window says so before it is too late.
    const clients = (answer.clients || []).map(String);
    const clientsLine = clients.length ? t("poolDeleteClients", { names: clients.join(", ") }) : "";
    const opts = { title: t("poolDelete"), danger: true, confirmLabel: t("poolDelete"), detail: CloudRefWords.detail(CloudRefWords.lines(answer.refs || {})) };
    const rules = held.rules || [];
    let resolution = null;
    if (!held.cables && !rules.length) {
      if (!(await this.confirm([t("poolDeleteText", { name }), clientsLine].filter(Boolean).join(" "), opts))) return null;
    } else {
      const others = this.pools.filter((p) => p.id !== poolId);
      const text = [t("poolDeleteHeld", { name, cables: String(held.cables), rules: String(rules.length) }),
        rules.includes("default") ? t("portCloseDefault") : "", clientsLine].filter(Boolean).join(" ");
      const choice = await this.choose(text, { ...opts, list: others.length > 3, choiceLabel: t("portCloseChoiceLabel"),
        choices: [...others.map((p) => ({ value: p.id, label: p.name || p.id })), { value: PoolCards.CUT, label: t("portCloseCut") }] });
      if (!choice) return null;
      resolution = choice === PoolCards.CUT ? { cut: true } : { moveTo: choice };
    }
    const res = await this.edits.send("/api/pools/delete", () => ({ id: poolId, ...(resolution ? { resolution } : {}) }));
    if (!res) return null;
    this.notify(res.onto ? t("poolDeletedMoved", { name, onto: this.stored(res.onto)?.name || res.onto, n: String(res.moved ?? 0) })
      : res.cut ? t("poolDeletedCut", { name, n: String(res.cut) }) : t("poolDeleted", { name }));
    return res;
  }
}
