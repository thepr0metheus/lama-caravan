// What a row of a pool leads to and what the row says of it (issue #754): the model, the mark of what it does, the card it stands on, the one word at
// the right, and whether the next request of the pool goes to this row. The pools' cards (pool-rows.js) and the panel below read it here; a model
// called straight, in «Напрямую», is the same model with no row.
//
// Which row takes the next request is the controller's answer (`poolsRuntime.next`, docs/pools.md): the proxy's own rule, asked over what is known now.
// The page works none of it out: where the answer is «not known», no row is marked.
//
// A row speaks only where the mark and the triangle leave something unsaid. A live model that waits for its turn, a parked one that is not the next,
// one that does not start (issue #737) say nothing.
import { CaravanIcon } from "./caravan-icons.js";
import { Dating } from "./i18n-data.js";
import { lang, t } from "./i18n.js";
import { PathLine } from "./launch-path-line.js";
import { ModelMark } from "./model-mark.js";
import { OnDemandWaits } from "./on-demand.js";
import { PoolParts } from "./pool-parts.js";
import { PoolCards } from "./pools.js";
import { escapeHtml } from "./utils.js";

/** The model behind a rope: an account's, a machine's, one that is gone — or no model at all, where no rope leaves the row. */
export class PoolTarget {
  /** @param target `{output}` of a machine's model, `{accountId, model}` of an account's; neither — no rope */
  constructor(target, reading) {
    Object.assign(this, { target, reading, key: PoolParts.key(target) });
    this.open = !this.key;
    this.cloud = this.key.startsWith("acc:");
    this.account = this.cloud ? reading.account(target.accountId) : null;
    this.found = this.open || this.cloud || target.deletedAt ? null : reading.output(target.output);
    this.gone = !this.open && !this.account && !this.found;
    this.state = this.found ? reading.state(this.found.out) : null;
  }

  get name() {
    if (this.cloud) return String(this.target.model);
    return this.found ? this.reading.cells.name(this.found.out) : this.target.outputName || "—";
  }

  /** `beside` — words beside the mark say the same: a screen reader is told it once. A cloud says that the model is an account's, as the account's
   *  name beside it does. */
  markHtml(beside = false) {
    if (this.open) return "";
    if (this.gone) return ModelMark.html("gone", { beside: true });
    if (this.cloud) return `<span class="pb-cloud" aria-hidden="true">${CaravanIcon.html("cloud", 13)}</span>`;
    return ModelMark.html(this.state.look, { beside, grouped: !!this.state.group });
  }

  /** Its name, one line that moves under the hand (launch-path-line.js), and where it stands. */
  nameHtml(name = this.name, look = "pb-row-name") { return `<span class="pb-target"><b class="${look}">${PathLine.html(name)}</b>${this.placeHtml()}</span>`; }

  /** Where it stands: its card, and its machine where the page has several or the model has no card; an account's name; that there is none any more. */
  placeHtml() {
    if (this.open) return "";
    const said = (words) => `<span title="${escapeHtml(words)}">${escapeHtml(words)}</span>`;
    if (this.gone && !this.cloud && this.target.deletedAt) {
      const at = this.target.deletedAt, dating = Dating.of(lang);
      const date = new Date(at * 1000).getFullYear() === new Date().getFullYear() ? dating.day(at) : dating.dayYear(at);
      return `<small class="pb-place gone" title="${escapeHtml(dating.date(at))}">${escapeHtml(t("poolDeletedAt", { date }))}</small>`;
    }
    if (this.gone) return `<small class="pb-place gone">${escapeHtml(t(this.cloud ? "poolAccountGone" : "poolOutputMissing"))}</small>`;
    if (this.cloud) return `<small class="pb-place">${said(String(this.account.name || this.account.id))}</small>`;
    const { out, group } = this.found, { cards } = this.reading.room(out), machine = !cards.length || this.reading.machines.length > 1;
    return `<small class="pb-place">${machine ? said(PoolParts.where(out, group)) : ""}${cards.length ? PoolParts.gpuHtml(cards) : ""}</small>`;
  }

  /** Whether it reads quieter: a machine's model that does not answer from a card, nor is on its way there. */
  get dim() { return !!this.state && !["live", "down", "ending", "up"].includes(this.state.look); }
}

/** A row of a pool. */
export class PoolStep extends PoolTarget {
  /** The words of a machine's model that is neither live nor parked: they name what its mark says. A failed one has none (issue #737). */
  static LOOKS = {
    up: ["pbSizeStarts", "warn"], down: ["pbMarkDown", "go"], ending: ["pbMarkEnding", "go"], bar: ["pbMarkBar", "warn"], goff: ["pbMarkGroupOff", "warn"],
    off: ["poolCellOff", "warn"], idle: ["pbMarkIdle", "mute"], lost: ["pbRowSilent", "warn"], untold: ["pbMarkLost", "mute"],
  };

  /** The looks of the proxy's words on an account's row (PoolCards.REASONS) that a person can do something about. */
  static AMISS = ["reserve", "stop", "login", "off-cell", "missing"];

  /** The controller's words on a row a request may go to (docs/pools.md): every other one is why the pool passes the row over. */
  static FIT = ["ready", "busy", "switch", "probe", "unread", "unreached", "failing"];

  /** @param steps the pool's rows together (PoolSteps), with the controller's answer */
  constructor(row, steps) {
    super(row, steps.reading);
    Object.assign(this, { row, steps, id: `${steps.pool.id}/${row.id}`, reason: String(steps.answer.reasons?.[row.id] || "") });
    this.next = !this.gone && steps.answer.answer === "row" && steps.answer.stepId === row.id;
  }

  /** What is told of the row by one word, for the page's tests and its styles. */
  get look() {
    if (this.open) return "open";
    if (this.gone) return "gone";
    if (this.row.enabled === false) return "disabled";
    if (this.cloud) return this.account.hasCredential ? this.reason || "ready" : "login";
    return this.state.look;
  }

  /** Whether the controller says that the pool passes it over now. */
  get refused() { return !!this.reason && !PoolStep.FIT.includes(this.reason); }

  /** Whether a request of this pool is answered here now. */
  get answers() { return this.reading.flow.active.has(`row:${this.id}`); }

  /** The word at the right: `{text, tone}`, `state` — it names what the mark shows; null — nothing to say. The tone: `go` — it works, `warn` — somebody
   *  has to look at it, `wait` — a request of this pool waits here, `mute` — a fact. */
  get word() {
    if (this.open) return null;
    const { reading, key, steps, row } = this, waits = reading.queues.get(key)?.rowWait(steps.pool.id, row.id);
    if (waits) return { text: waits, tone: "wait" };
    if (this.gone) return null;
    if (row.enabled === false) return { text: t("poolDisabled"), tone: "mute" };
    return this.cloud ? this.accountWord : this.modelWord;
  }

  get accountWord() {
    const { account, reason } = this;
    if (!account.hasCredential) return { text: PoolCards.unsigned(account), tone: "warn" };
    // The controller's own word: nobody has read the account's limits yet (docs/pools.md).
    if (reason === "unread") return { text: t("poolUsageUnknown"), tone: "mute" };
    if (!reason || reason === "ready") return this.answers ? PoolStep.answering : null;
    const [key, look] = PoolCards.REASONS[reason] || ["poolUnavailable", "unknown"];
    return { text: t(key), tone: PoolStep.AMISS.includes(look) ? "warn" : "mute" };
  }

  get modelWord() {
    const { look, jammed } = this.state, said = PoolStep.LOOKS[look];
    if (said) return { text: t(said[0]), tone: said[1], state: true };
    if (look === "live") return this.liveWord;
    if (!this.next || !this.state.parked) return null;
    return jammed ? { text: t("pbRowHeld"), tone: "warn" } : { text: this.load, tone: "mute" };
  }

  /** Of a live model the proxy may know what its machine does not: it has just refused a connection, or it is busy and the pool does not wait. Unsaid, the
   *  green mark would argue with the triangle at a row below. */
  get liveWord() {
    const { reason, steps: { rows, next } } = this;
    if (reason === "unavailable") return { text: t("poolUnavailable"), tone: "mute" };
    if (reason === "probe") return { text: t("poolProbe"), tone: "mute" };
    if (this.answers) return PoolStep.answering;
    return reason === "busy" && rows.indexOf(this) < rows.indexOf(next) ? { text: t("poolBusy"), tone: "mute" } : null;
  }

  static get answering() { return { text: t("pbRowAnswers"), tone: "go" }; }

  /** How long the model loads, by its last start; one that was not started since its settings changed was not measured as it is now. */
  get load() {
    const { took } = this.reading.room(this.found.out);
    return took && !took.stale ? t("onDemandSwapLoadPart", { expect: OnDemandWaits.approx(took.seconds) }) : t("onDemandSwapLoadPartNoTime");
  }
}

/** The rows of a pool, with the controller's answer who takes its next request. */
export class PoolSteps {
  constructor(pool, reading) {
    Object.assign(this, { pool, reading, answer: reading.next(pool) });
    this.rows = (pool.steps || []).map((row) => new PoolStep(row, this));
  }

  /** The row the next request goes to; undefined — nobody, or it is not known. */
  get next() { return this.rows.find((row) => row.next); }

  /** The number of the row that is asked before those that wait for their turn: the next one, or the one whose limits nobody has read; 0 — not known. */
  get first() { return this.rows.findIndex((row) => row.row.id === this.answer.stepId) + 1; }

  /** The proxy knows nobody answers, even in a pool without rows. */
  get nobody() { return this.answer.answer === "nobody"; }
}
