import { CardRoom } from "./placement.js";
import { RackFace } from "./rack-face.js";
import { ui } from "./state.js";
import { escapeHtml } from "./utils.js";

// The processor's load on the machine's own page (issue #653): one series, the scout's samples of it a second apart (`cpuPct` of the monitor's
// `hosts`), which the little chart of the RAM's lane draws; and one number, that series' last point. The number stands in the lane's column, in the
// word beside the lane's name, in that word's hover and in the lane's opened details. A machine's report writes them (machine-head.js, rack-gauge.js),
// and the monitor's tick once a second (charts.js `drawNodeTelemetry`): both read it here, so whichever came last they agree. The report's own
// `cpu.loadPct` is another measurement, the load average of the last minute: the Compute panel of the main board says that (machine-cpu.js).
export class CpuLoad {
  constructor(node, rows = ui.latestSystemMonitor?.hosts?.[String(node?.id)]) {
    const ramGb = CardRoom.said(node?.cpu?.ram?.totalGb);
    this.id = String(node?.id ?? "");
    this.ram = ramGb ? RackFace.amount(ramGb * 2 ** 30) : "";
    /** Percent, oldest first; a sample that read no load is not among them. */
    this.samples = (rows || []).map((row) => CardRoom.said(row.cpuPct)).filter((pct) => pct !== null);
  }

  /** Where the chart ends, percent; null where no sample said a load. */
  get now() { return this.samples.at(-1) ?? null; }

  /** In the column: the number, a dash for none. */
  get figure() { return RackFace.percent(this.now); }

  /** Beside the lane's name. */
  get words() { return `CPU ${this.figure}`; }

  /** In that word's hover and in the details: how much RAM the machine has, and the load. */
  get side() { return [this.ram, this.words].filter(Boolean).join(" · "); }

  /** What the lane takes of it (RackGauge.side, RackGauge.facts), with the marks the tick finds its words by. */
  get lane() {
    const id = escapeHtml(this.id);
    return { deviceName: this.words, side: this.side, nameAttrs: ` data-cpu-name="${id}"`, noteAttrs: ` data-cpu-note="${id}"` };
  }

  /** The tick over the page as it stands: the word and its hover, the line of the details and of their opened copy. The column is written with the
   *  other figures of the row (charts.js). */
  write(doc = document) {
    const each = (mark, put) => doc.querySelectorAll(`[${mark}="${CSS.escape(this.id)}"]`).forEach(put);
    each("data-cpu-name", (el) => {
      if (el.textContent !== this.words) el.textContent = this.words;
      if (el.title !== this.side) el.title = this.side;
    });
    each("data-cpu-note", (el) => { if (el.textContent !== this.side) el.textContent = this.side; });
  }
}
