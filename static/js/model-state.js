// What a local model does now, decided in one place for the whole page of Routing (issue #754).
//
// Three voices are heard. The machine's scout says whether the model's process stands, starts, failed or is stopped (output-cells.js). The answer of
// the on-demand groups says what the scout cannot: a stopped model of a switched-on group is parked, and a request brings it up; one of a group that is
// off, or of none, stays down (on-demand.js). The monitor says who waits in the model's queue a few seconds before the groups' answer does.
//
// Until #754 the page asked the scout alone, and said «assembly off» of a model that starts by itself and of one that never does.
//
// What is not known is a look of its own, never a stopped model: a machine that is silent, a machine that says nothing of the model, and the groups of
// a machine nobody could read — then a model that stands is still known to stand.
import { CheckRun } from "./check-run.js";
import { t } from "./i18n.js";
import { OnDemand } from "./on-demand.js";

/** One local model: what it does (`look`, a row of ModelMark.WORDS) and what that was decided by. */
export class ModelState {
  /** Its process holds a card or is about to: these stand on a card one after another. */
  static STANDS = ["live", "down", "ending", "bar", "up"];
  /** Its engine answers: one of these has places for requests. */
  static LIVE = ["live", "down", "ending"];
  /** A member of a switched-on group that is off the cards and starts by itself. */
  static PARKED = ["held", "ask"];
  static FAILED = ["bad", "again", "dead", "unsure"];
  /** Nothing brings it up but a person. */
  static DOWN = ["off", "goff"];
  /** Of these nobody says that they stand or stopped. */
  static UNKNOWN = ["lost", "untold", "gone"];

  /**
   * @param out the router's output of the model; null — there is none any more
   * @param node its machine; null — the board has none of that id
   * @param word what the scout says of its process (OutputCells.state)
   * @param servers its assemblies as the machine reports them (`node.servers`)
   * @param group, cell the group that has it and its row there; null — it is no group's
   * @param holder what a switched-on group says of it, where it stands on that group's card and is none of its assemblies (`heldBy`)
   * @param unread why the groups of its machine are not known (ModelStates.groupsOf); "" — they are
   * @param heard the controller's moment the groups were read at, seconds
   * @param waits whether a request waits in its queue, as the monitor says
   */
  constructor({ out = null, node = null, word = "unknown", servers = [], group = null, cell = null, holder = null, unread = "", heard = Infinity, waits = false } = {}) {
    Object.assign(this, { out, node, word, servers, group, cell, holder, unread, heard, waits });
    this.look = this.decide();
  }

  decide() {
    if (!this.out) return "gone";
    if (!this.node || this.node.online === false || this.node.waiting) return "lost";
    return this.group ? this.inGroup() : this.alone();
  }

  /** An assembly of a group: the scout says whether it stands, the group what comes of a request. */
  inGroup() {
    const { group, cell, word } = this, reason = cell.waits?.reason, starts = word === "starting";
    if (group.on === false) return word === "running" || starts ? "ending" : "goff";
    // The groups may say it a moment before the board does (issue #761).
    if (reason === "silent") return "lost";
    // On its card runs a check of the nominations, which answers no request and leaves for one at once: to those it is a parked model (#778).
    if (CheckRun.apart(cell.check) && cell.mark !== "failed") return this.waits || group.queue(cell)?.waiting > 0 ? "ask" : "held";
    if (reason === "leaving" || this.leavesItsLane) return "down";
    if (word === "running" && cell.mark !== "failed") return this.standing;
    // It stays failed until it stands: the controller keeps the reason through the next try too.
    if (group.failed(cell) || this.fitsNoCard) return this.refusal;
    const fell = word === "failed";
    if (starts || reason === "starting" || (fell && this.raised)) return "up";
    // The scout names it by no word this page knows, and the group says that it takes requests. One that fell is the group's a moment longer.
    if (cell.mark === "open" && word !== "stopped") return fell ? "bad" : "live";
    if (this.waits || group.queue(cell)?.waiting > 0 || reason) return "ask";
    // Its machine does not raise a fallen one by itself where the group has no place for it; a request does (issue #755).
    return fell ? "again" : "held";
  }

  /** One of a group whose engine answers. Its requests reach it only while the group's mark is `open` (issue #772). Held, it has just come up, and the group's next
   *  look opens it; or it gives its card up — the card outside the group it was added from as well, which no lane of the group names. */
  get standing() {
    if (this.cell.mark === "open") return "live";
    return this.unheard || ["starting", "failed"].includes(this.cell.waits?.reason) ? "up" : "down";
  }

  /** Whether it began after the groups were read: a small model is up before their next reading, and they know nothing of its start yet. A run says its
   *  moment in whole seconds. */
  get unheard() { return this.servers.find((one) => String(one.cellId) === String(this.cell.cellId))?.startedAt + 1 > this.heard; }

  /** An assembly of no group: nobody starts it but a person, or its machine after a fall. */
  alone() {
    const { word } = this;
    if (this.holder && (word === "running" || word === "starting")) return "bar";
    if (word === "running") return "live";
    if (word === "starting" || (word === "failed" && this.raised)) return "up";
    // With the groups unread it may be one of theirs, and a request would raise it.
    if (word === "failed") return this.unread ? "unsure" : "dead";
    return word !== "stopped" ? "untold" : this.unread ? "idle" : "off";
  }

  /** The group's lane says «leaving» while the residents end their answers; the row of this one may say nothing yet. */
  get leavesItsLane() {
    const { group, cell } = this;
    return this.word === "running" && cell.mark !== "open" && group.lanes.some((lane) => lane.state === "leaving" && lane.holders.some((one) => one.cellId === cell.cellId));
  }

  /** Whether no card of the group takes it. Why — the machine's page has the words (`OnDemandTalk.unfit`). */
  get fitsNoCard() { return !!this.cell?.cardFit?.words || this.cell?.goes?.reason === "none"; }

  /** What comes of a request after a start that failed: refused for good, refused till `waits.retryAt`, or tried again. */
  get refusal() {
    const { group, cell } = this, until = cell.waits?.retryAt;
    if (this.fitsNoCard || until === null || cell.place?.why === "failed") return "dead";
    return cell.mark === "failed" && !(until <= group.now) ? "bad" : "again";
  }

  /** Whether its machine starts it again by itself after a fall: it said which start it owes, or has not looked at the fall yet (`justFell`: it looks every 2 s, and
   *  leaves down only what fell time after time, issue #772) — and may not have said the fall itself, while the row of the assembly still has the process that fell. */
  get raised() { return this.servers.some(({ crash, justFell, pid }) => crash?.retryTry || justFell || pid); }

  /** The assembly that fell, as its machine reports it; null — none says so. */
  get fallen() { return this.servers.find(({ phase }) => phase === "error") || null; }

  get stands() { return ModelState.STANDS.includes(this.look); }
  /** Whether its places can be counted: one on its way up has none yet, and an outsider on a group's card takes no requests. */
  get serves() { return ModelState.LIVE.includes(this.look); }

  /** Its machine is silent, and it stood when the machine was last heard: it keeps its place on the page. */
  get stood() { return this.look === "lost" && ["running", "starting"].includes(this.word); }
  get parked() { return ModelState.PARKED.includes(this.look); }
  get failed() { return ModelState.FAILED.includes(this.look); }

  /** A parked one whose card an assembly outside the group holds: the group brings nobody up there. */
  get jammed() {
    return this.parked && (this.cell.goes?.reason === "held" || this.cell.waits?.reason === "held");
  }
}

/** The states of every local model of one drawing of the page. */
export class ModelStates {
  /**
   * @param cells the machines and what their scouts say (OutputCells)
   * @param said the reading of the groups as the polling holds it (state.js `latestOnDemand`)
   * @param heard the controller's moment that reading was taken at, seconds
   * @param now the page's clock, seconds
   * @param waiting (output id's queue key) → whether a request waits there (ModelQueue)
   */
  constructor({ cells, said = null, heard = Infinity, now = null, waiting = () => false }) {
    Object.assign(this, { cells, said, heard, waiting });
    this.groups = OnDemand.of(said?.answer, now);
    this.machines = new Map();
    this.states = new Map();
  }

  /** The groups of machine `node` that read, and why nobody knows them all: `{groups, unread, why}`, `unread` `reading`, `silent` or `broken`, `why` in
   *  the words of the machine's page. An answer that came once is kept when a later reading fails, as that page keeps it. */
  groupsOf(node) {
    const id = String(node?.id || "");
    if (!this.machines.has(id)) this.machines.set(id, this.readGroups(id));
    return this.machines.get(id);
  }

  readGroups(id) {
    const { said } = this;
    if (!said) return { groups: [], unread: "reading", why: t("onDemandReading") };
    if (!said.answer) return { groups: [], unread: "silent", why: t("onDemandNoAnswer", { error: String(said.error || "") }) };
    // A record that does not read and names no machine may be any machine's.
    const broken = this.groups.groups.find((group) => group.unreadable && (!group.hostId || OnDemand.hostKey(group.hostId) === OnDemand.hostKey(id)));
    return { groups: this.groups.forHost(id).filter((group) => !group.unreadable), unread: broken ? "broken" : "",
      why: broken ? t("onDemandBroken", { why: broken.unreadable }) : "" };
  }

  /** The state of the model behind the router's output `out`; null — the output is gone. */
  of(out) {
    if (!out) return new ModelState();
    const id = String(out.id);
    if (!this.states.has(id)) this.states.set(id, this.read(out, id));
    return this.states.get(id);
  }

  read(out, id) {
    const { cells } = this, node = cells.nodeAt(out), { groups, unread } = this.groupsOf(node);
    const copies = (cells.modelOf(out)?.copies || []).map((copy) => String(copy.id));
    const rows = groups.flatMap((group) => group.cells.filter((cell) => !cell.gone && String(cell.output) === id).map((cell) => ({ group, cell })));
    // Of several assemblies of one model the one that takes requests speaks for it.
    const { group = null, cell = null } = rows.find((row) => row.cell.mark === "open") || rows[0] || {};
    const holder = groups.flatMap((one) => one.heldBy).find((one) => one.barred && copies.includes(String(one.cellId)));
    return new ModelState({ out, node, word: cells.state(out), servers: (node?.servers || []).filter((server) => copies.includes(String(server.cellId))),
      group, cell, holder: holder || null, unread, heard: this.heard, waits: this.waiting(`out:${id}`) });
  }
}
