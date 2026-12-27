// A replacement below the missing row. It survives the monitor's redraw, but never follows a row to another target.
import { t } from "./i18n.js";
import { PoolQuestion } from "./pool-question.js";
import { escapeHtml } from "./utils.js";

export class PoolSwap {
  constructor(board) { this.board = board; }

  async open(poolId, rowId) {
    if (this.same(poolId, rowId)) return this.close();
    const pool = this.board.actions.stored(poolId), row = pool?.steps.find(r => r.id === rowId);
    if (!row?.output) return;
    const request = this.request = { poolId, rowId, revision: pool.revision };
    try {
      const answer = await this.board.call("/api/pools/replacements", { method: "POST", body: JSON.stringify(request) });
      if (request !== this.request) return;
      const model = answer.models?.[0];
      if (!model?.choices.length || model.output !== row.output) {
        this.request = null;
        return this.board.notify(t(answer.unknown ? "poolUnreadHint" : "poolNoReplacement"));
      }
      Object.assign(this, { model, all: model.pools.length > 1, selected: null });
      this.board.paintLive();
      const box = this.board.root.querySelector("[data-pb-swap]");
      box?.querySelector("select")?.focus({ preventScroll: true });
      box?.closest(".pool-rung")?.scrollIntoView({ block: "nearest", inline: "center" });
    } catch (error) {
      if (request === this.request) this.board.notify(error.status === 409 ? t("poolReplacementGone") : String(error));
    }
  }

  same(poolId, rowId) {
    return this.request?.poolId === poolId && this.request?.rowId === rowId;
  }

  shows(step) {
    return this.same(step.steps.pool.id, step.row.id) && step.gone && step.row.output === this.model?.output;
  }

  close() {
    const previous = this.request;
    this.request = this.model = null;
    this.board.paintLive();
    const row = previous && this.board.root.querySelector(`[data-pb-pool="${CSS.escape(previous.poolId)}"] [data-pb-row="${CSS.escape(previous.rowId)}"]`);
    row?.querySelector("[data-pb-swap-open]")?.focus();
  }

  change(field) {
    if (field.type === "checkbox") this.all = field.checked;
    else if (field.tagName === "SELECT") this.selected = Number(field.value);
  }

  async apply(box) {
    const target = this.model?.choices[box.querySelector("select").value]?.target;
    if (!target || !this.request) return;
    const body = { ...this.request, output: this.model.output, target, allPools: this.all };
    this.close();
    await this.board.actions.edits.send("/api/pools/replace", () => body, "poolReplacementGone");
  }

  html() {
    const count = this.model.pools.length - 1;
    return `<div class="pb-row-swap" data-pb-swap data-t="pb-swap">${PoolQuestion.select(this.model, false, this.selected)}<div>`
      + (count ? `<label><input type="checkbox" data-t="pb-swap-all"${this.all ? " checked" : ""}>${escapeHtml(t("poolOthers", { n: count }))}</label>` : "")
      + `<button type="button" data-pb-swap-apply data-t="pb-swap-apply">${escapeHtml(t("poolPut"))}</button></div></div>`;
  }
}
