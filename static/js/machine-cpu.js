import { MachineSize } from "./machine-size.js";
import { CaravanIcon } from "./caravan-icons.js";
// A machine's processor and its memory: the first row of its Compute panel, which its card on the machine's page and its glance on the
// main board draw, and which the live patch writes again on every reading (topology-render.js). Both go through this class, so the
// first drawing and the next tick cannot say two things.
//
// The row said "CPU 0.9%" in its head and drew the machine's RAM as the bar under it: 49.6 of 60.5 GB read as a processor at 82%, and
// the row's hover word told of the cells on the processor (issue #82, 2026-11-14). The RAM is a line of its own now, named where its bar
// is — "RAM", the bar, its figures — the processor keeps its own figure, its load, in the head, and the cells' hint is on the cells.
import { t } from "./i18n.js";
import { escapeHtml } from "./utils.js";

export class MachineCpu {
  constructor(node) {
    const cpu = node?.cpu || {};
    const ram = cpu.ram || {};
    this.load = cpu.loadPct;     // percent of the last minute's load average over the cores, as the scout says it; absent when unmeasured
    this.usedGb = ram.usedGb;    // the RAM in use and the RAM there is, in GB, as the scout says them; either may be absent
    this.totalGb = ram.totalGb;
  }

  static of(node) {
    return new MachineCpu(node);
  }

  static told(value) {
    return value !== null && value !== undefined && value !== "" && Number.isFinite(Number(value));
  }

  /** The processor's figure in the head: "7%", or nothing while the scout does not measure it. */
  loadWords() {
    return MachineCpu.told(this.load) ? `${this.load}%` : "";
  }

  /** The share of the RAM in use, 0..100, or null when it is not measured: an empty bar would say that nothing is in use. */
  ramShare() {
    const used = Number(this.usedGb), total = Number(this.totalGb);
    if (!MachineCpu.told(this.usedGb) || !MachineCpu.told(this.totalGb) || total <= 0) return null;
    return Math.min(100, Math.max(0, Math.round((used / total) * 100)));
  }

  /** The figures after the bar, "49.6/60.5 GB"; what is not told is a dash, and a line with nothing told is a dash. */
  ramFigures() {
    const used = MachineCpu.told(this.usedGb), total = MachineCpu.told(this.totalGb);
    if (!used && !total) return "—";
    return `${used ? this.usedGb : "—"}/${total ? this.totalGb : "—"} ${MachineSize.pageUnit}`;
  }

  /** The RAM line's hover word: what is in use of what there is, or that it is not told. */
  ramTitle() {
    if (this.ramShare() === null) return t("nodeRamUnmeasured");
    return t("nodeRamTitle", { unit: MachineSize.pageUnit, used: Number(this.usedGb).toFixed(1), total: Number(this.totalGb).toFixed(1) });
  }

  /** The row: the processor with its load, the cells that compute on it (by their names), when any do, and the RAM's own line. */
  rowHtml(cells = []) {
    const share = this.ramShare();
    const cellsHtml = cells.length
      ? `<div class="node-gpu-meta"><span class="node-gpu-ports" title="${escapeHtml(t("topologyCpuCellsHint"))}">${CaravanIcon.html("active")} ${cells.map((name) => escapeHtml(name)).join(", ")}</span></div>`
      : "";
    return `
        <div class="node-gpu-row node-cpu-row">
          <div class="node-gpu-head">
            <strong>CPU</strong>
            <span class="node-gpu-util" data-live-cpuload title="${escapeHtml(t("nodeCpuLoadTitle"))}">${escapeHtml(this.loadWords())}</span>
          </div>
          ${cellsHtml}
          <div class="node-ram-line" data-live-ramline title="${escapeHtml(this.ramTitle())}">
            <span class="node-ram-word">RAM</span>
            <div class="node-ram-bar" data-live-cpurambar><span${share === null ? " hidden" : ""} style="width:${share ?? 0}%"></span></div>
            <span class="node-ram-figures" data-live-cpuram>${escapeHtml(this.ramFigures())}</span>
          </div>
        </div>`;
  }

  /** The same row written again in place, under `root` (the machine's card or glance): the load, the RAM's figures, its bar and its word. */
  patch(root) {
    const write = (selector, text) => {
      const el = root?.querySelector(selector);
      if (el && el.textContent !== text) el.textContent = text;
    };
    write("[data-live-cpuload]", this.loadWords());
    write("[data-live-cpuram]", this.ramFigures());
    const line = root?.querySelector("[data-live-ramline]");
    const title = this.ramTitle();
    if (line && line.title !== title) line.title = title;
    const fill = root?.querySelector("[data-live-cpurambar] > span");
    if (fill) {
      const share = this.ramShare();
      fill.hidden = share === null;
      fill.style.width = `${share ?? 0}%`;
    }
  }
}
