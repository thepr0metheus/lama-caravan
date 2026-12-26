// A pool in the panel under Routing (issue #754): each of its rows with its mark, its name, its card and one phrase — what the pool's next request does
// here. Beside the rows stand a new row to pull onto a model, the pool's settings and the history of its switches.
//
// The row that takes the request is the controller's answer, and why the pool passes a row over is its word too (pool-step.js, docs/pools.md): a phrase
// says them and decides nothing. Where the scout and the controller differ for a moment, the mark says what the scout says, and the phrase, in words
// that do not argue with it, who takes the request.
import { t } from "./i18n.js";
import { QueueTime } from "./model-queue.js";
import { PoolParts } from "./pool-parts.js";
import { PoolCards } from "./pools.js";
import { escapeHtml } from "./utils.js";

/** What a row says of the pool's next request. */
export class RowPhrase {
  /** The controller's word on an account's row it passes over → why, in words. */
  static REFUSALS = {
    reserve: "pbWhyStop", quota: "pbWhyQuota", payment: "pbWhyPayment", auth_rejected: "pbWhyDenied", model_unavailable: "pbWhyUnlisted", format_unsupported: "pbWhyChatOnly", usage_unknown: "pbWhyNoLimits",
  };

  /** The looks of a machine's model no request goes to, whatever the controller's answer was a moment ago → why. */
  static SHUT = { dead: "pbMarkBad", bar: "pbWhyBar", goff: "pbMarkGroupOff", ending: "pbMarkGroupOff", off: "pbMarkOff" };

  /** Why the pool passes over a model that otherwise takes requests, by its look. */
  static PASSED = { bad: "pbMarkBad", again: "pbMarkBad", unsure: "pbMarkBad", lost: "pbRowSilent", idle: "pbMarkIdle" };

  /** The look of the row that takes the request → its phrase; what is not here takes it, and nothing more is known. */
  static NEXT = {
    live: ({ step }) => t({ busy: "pbSayBusyNext", probe: "pbSayProbeNext" }[step.reason] || "pbSayLiveNext"),
    up: ({ step }) => t(step.state.group ? "pbSayUpNext" : "pbSayUpAloneNext"),
    down: () => t("pbSayDownNext"),
    held: (one) => one.woken,
    ask: (one) => one.woken,
    bad: () => t("pbSayAgainNext"),
    again: () => t("pbSayAgainNext"),
    dead: () => t("pbSayAgainNext"),
    unsure: () => t("pbSayAgainNext"),
    idle: () => t("pbSayIdleNext"),
    lost: () => t("pbSaySilentNext"),
  };

  /** The state of a row that waits for its turn, before «: the request comes here if …». */
  static STATES = { live: "pbMarkLive", up: "pbWhyUp", held: "pbMarkHeld", ask: "pbMarkHeld", down: "pbMarkHeld", bad: "pbMarkBad", again: "pbMarkBad", unsure: "pbMarkBad", lost: "pbRowSilent" };

  /** @param levels what is left of the limits of an account's model when the pool goes on from it, in words; "" — no such level */
  constructor(step, levels = "") { Object.assign(this, { step, levels }); }

  static passed(why) { return t("pbSayPassed", { why }); }

  get words() {
    const { step } = this, { reading } = step;
    if (step.open) return RowPhrase.passed(t("poolNotConnected"));
    if (reading.silent) return t("pbSayMute");
    if (step.gone) return RowPhrase.passed(t(step.cloud ? "pbWhyAccountGone" : step.row.deletedAt ? "poolModelDeleted" : "poolOutputMissing"));
    if (step.row.enabled === false) return RowPhrase.passed(t("pbWhyDisabled"));
    return step.cloud ? this.account : this.model;
  }

  get account() {
    const { step, levels } = this, { account, reason, next } = step;
    if (account.credentialUnread) return RowPhrase.passed(t("pbWhyKeysUnread"));
    if (!account.hasCredential) return RowPhrase.passed(t(PoolCards.subscription(account) ? "pbWhyNoSignIn" : "pbWhyNoKey"));
    if (step.refused) return RowPhrase.passed(t(RowPhrase.REFUSALS[reason] || "pbWhyDeaf"));
    if (reason === "switch") return t(next ? "pbSayLowNext" : "pbSayLow");
    if (reason === "unread") return t("pbSayUnread");
    if (!next) return this.waits;
    return levels ? `${t("pbSayTakes")} · ${t("pbTurnLeft", { levels })}` : t("pbSayTakes");
  }

  /** A row nobody can say more of than that it takes the request after another one. */
  get waits() {
    const { first } = this.step.steps;
    return first ? t("pbSayTakesThen", { n: String(first) }) : t("pbSayTakesUnsure");
  }

  get model() {
    const { step } = this, { look } = step.state, { first } = step.steps;
    if (step.next) return RowPhrase.NEXT[look]?.(this) ?? t("pbSayTakes");
    if (RowPhrase.SHUT[look]) return RowPhrase.passed(t(RowPhrase.SHUT[look]));
    if (look === "bad") return this.failed;
    if (step.refused) return RowPhrase.passed(t(RowPhrase.PASSED[look] || "pbWhyDeaf"));
    if (look === "idle") return t("pbSayIdle");
    const said = look === "live" && step.reason === "busy" ? "pbWhyBusy" : RowPhrase.STATES[look];
    if (!said) return this.waits;
    return first ? t("pbSayThen", { state: t(said), n: String(first) }) : t("pbSayUnsure", { state: t(said) });
  }

  get woken() { return this.step.state.jammed ? t("pbSayJamNext") : t("pbSayHeldNext", { load: this.step.load }); }

  /** For how long yet its requests are refused, by the controller's clock. */
  get failed() {
    const { state, reading } = this.step, left = state.cell?.waits?.retryAt - reading.now;
    return left > 0 ? t("pbSayBadFor", { time: QueueTime.left(left) }) : t("pbSayBad");
  }
}

export class PoolPanel {
  /**
   * @param steps the pool's rows with the controller's answer who takes the next request (PoolSteps)
   * @param page what is the page's own: `levels(account, model)` the words of an account's switch levels, `side` the settings and the history
   */
  constructor(steps, page) { Object.assign(this, { steps, page }); }

  html() {
    const { steps: { pool, rows }, page } = this, id = escapeHtml(String(pool.id));
    return `<div class="pb-dock-pool" data-pb-pool="${id}" data-pool-id="${id}" data-t="pb-dock-pool"><ol class="pb-dock-steps" data-pb-scroll="dock">${rows.map((step, index) => this.rowHtml(step, index + 1)).join("")}</ol>`
      + `<div class="pb-dock-side" data-t="pb-dock-side" data-pb-scroll="dock-side">${rows.length ? PoolParts.newOutHtml("new-row", "pb-add-row", t("pbAddRow"), t("pbDragRow")) : ""}${page.side}</div></div>`;
  }

  rowHtml(step, number) {
    const more = step.cloud && !step.gone && number < this.steps.rows.length && PoolCards.subscription(step.account);
    const phrase = new RowPhrase(step, more ? this.page.levels(step.account.id, step.row.model) : "");
    return `<li class="pb-dock-step${step.next ? " next" : ""}" data-t="pb-dock-step" data-t-id="${escapeHtml(step.id)}" data-t-state="${escapeHtml(step.look)}"><span class="pb-rank">${number}</span>`
      + `${step.markHtml(true) || "<span></span>"}${step.open ? `<span class="pb-target open">${escapeHtml(t("poolNotConnected"))}</span>` : step.nameHtml()}`
      + `<span class="pb-dock-say" dir="auto" data-t="pb-dock-say">${escapeHtml(phrase.words)}</span></li>`;
  }
}
