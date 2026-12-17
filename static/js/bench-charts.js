// The benchmarks page's two LiveBench-style charts: «Quality vs cost» (log cost axis, the value
// frontier dashed, a click paints the kill zone) and «Cost, ranked» (cheap first). The math is
// pure and pinned by value (scripts/test_js_benchmarks_page.py); the renderers draw SVG strings,
// so a test reads the markup without a browser. No new dependency: charts.js is the board's
// telemetry time-series and does not fit a scatter of models, so these stand here.
//
// Absence: a model without BOTH a score and a cost from the SAME source is not a point at (0, 0)
// — it is not drawn at all, and the footer says how many were left out (the owner: пусто, не ноль).
import { escapeHtml } from "./utils.js";

export class ScatterMath {
  /** The points a source's rows give for one benchmark: both numbers there, or no point. */
  static points(rows, key) {
    const out = [];
    for (const row of rows || []) {
      const value = row.values ? row.values[key] : undefined;
      if (!value || typeof value.value !== "number" || typeof value.cost !== "number" || value.cost <= 0) continue;
      out.push({ name: row.name, slug: row.slug, value: value.value, cost: value.cost, note: value.note || "" });
    }
    return out;
  }

  /** A cost's place on the log axis, 0..1; the axis spans the points' own costs. */
  static logPos(cost, min, max) {
    const lo = Math.log10(min);
    const hi = Math.log10(max);
    if (hi === lo) return 0.5;
    return (Math.log10(cost) - lo) / (hi - lo);
  }

  /** The powers of ten the axis labels, within [min, max]. */
  static ticks(min, max) {
    const out = [];
    for (let e = Math.ceil(Math.log10(min)); e <= Math.floor(Math.log10(max)); e += 1) out.push(10 ** e);
    return out;
  }

  /**
   * The value frontier: cheap-to-dear, keeping a point only when no cheaper point scores higher.
   * These are the models worth their cost; the dashed line connects them.
   */
  static frontier(points) {
    const sorted = [...points].sort((a, b) => a.cost - b.cost || b.value - a.value);
    const out = [];
    let best = -Infinity;
    for (const p of sorted) {
      if (p.value > best) {
        out.push(p);
        best = p.value;
      }
    }
    return out;
  }

  /**
   * The kill zone of a clicked model: everything MORE expensive and WORSE than it. A point on
   * either boundary is not killed — equal cost or equal quality is not «worse for more».
   */
  static inKillZone(point, clicked) {
    if (!clicked) return false;
    return point.cost > clicked.cost && point.value < clicked.value;
  }
}

export class CostBars {
  /** The bars' order: cheap first; a tie keeps the better score first. */
  static ranked(points) {
    return [...points].sort((a, b) => a.cost - b.cost || b.value - a.value);
  }
}

//: The scatter's drawing area inside its SVG.
const PAD = { left: 52, right: 16, top: 14, bottom: 34 };

export class BenchScatter {
  constructor({ points, width = 640, height = 360, unit = "%" }) {
    this.points = points;
    this.width = width;
    this.height = height;
    this.unit = unit;
  }

  /** The SVG. `clicked` is a slug (its kill zone is painted) or null. */
  html(clicked = null) {
    const pts = this.points;
    if (!pts.length) return "";
    const costs = pts.map((p) => p.cost);
    const values = pts.map((p) => p.value);
    const minCost = Math.min(...costs);
    const maxCost = Math.max(...costs);
    const maxVal = Math.max(...values) * 1.05 || 1;
    const w = this.width - PAD.left - PAD.right;
    const h = this.height - PAD.top - PAD.bottom;
    const x = (cost) => PAD.left + ScatterMath.logPos(cost, minCost, maxCost) * w;
    const y = (value) => PAD.top + (1 - value / maxVal) * h;
    const hit = pts.find((p) => p.slug === clicked) || null;
    const parts = [];
    // The kill zone: from the clicked model's cost to the dear end, from the floor to its quality.
    if (hit) {
      const x0 = x(hit.cost);
      const y0 = y(hit.value);
      parts.push(`<rect class="bench-kill" data-t="bench-kill-zone" x="${x0.toFixed(1)}" y="${y0.toFixed(1)}" width="${(PAD.left + w - x0).toFixed(1)}" height="${(PAD.top + h - y0).toFixed(1)}"/>`);
    }
    // The axes and the log ticks.
    parts.push(`<line class="bench-axis" x1="${PAD.left}" y1="${PAD.top + h}" x2="${PAD.left + w}" y2="${PAD.top + h}"/>`);
    parts.push(`<line class="bench-axis" x1="${PAD.left}" y1="${PAD.top}" x2="${PAD.left}" y2="${PAD.top + h}"/>`);
    for (const tick of ScatterMath.ticks(minCost, maxCost)) {
      const tx = x(tick);
      parts.push(`<line class="bench-grid" x1="${tx.toFixed(1)}" y1="${PAD.top}" x2="${tx.toFixed(1)}" y2="${PAD.top + h}"/>`);
      parts.push(`<text class="bench-tick" x="${tx.toFixed(1)}" y="${PAD.top + h + 16}" text-anchor="middle">$${tick >= 1 ? tick : tick.toFixed(2)}</text>`);
    }
    for (let v = 0; v <= maxVal; v += Math.ceil(maxVal / 4 / 10) * 10 || 10) {
      parts.push(`<text class="bench-tick" x="${PAD.left - 8}" y="${(y(v) + 4).toFixed(1)}" text-anchor="end">${v}</text>`);
    }
    // The value frontier, dashed.
    const front = ScatterMath.frontier(pts);
    if (front.length > 1) {
      const line = front.map((p) => `${x(p.cost).toFixed(1)},${y(p.value).toFixed(1)}`).join(" ");
      parts.push(`<polyline class="bench-frontier" data-t="bench-frontier" points="${line}"/>`);
    }
    // The models.
    for (const p of pts) {
      const killed = ScatterMath.inKillZone(p, hit);
      const cls = `bench-point${p.slug === clicked ? " is-clicked" : ""}${killed ? " is-killed" : ""}`;
      const title = `${p.name} — ${p.value}${this.unit === "Elo" ? "" : "%"} · $${p.cost.toFixed(2)}/task${p.note ? ` · ${p.note}` : ""}`;
      parts.push(`<circle class="${cls}" data-t="bench-scatter-point" data-t-id="${escapeHtml(p.slug)}" cx="${x(p.cost).toFixed(1)}" cy="${y(p.value).toFixed(1)}" r="5"><title>${escapeHtml(title)}</title></circle>`);
    }
    return `<svg class="bench-scatter-svg" data-t="bench-scatter-svg" viewBox="0 0 ${this.width} ${this.height}" role="img">${parts.join("")}</svg>`;
  }
}

export class BenchCostBars {
  constructor({ points, width = 640, unit = "%" }) {
    this.points = points;
    this.width = width;
    this.unit = unit;
  }

  /** The bars, cheap first; each row names its model, its cost and its score. */
  html() {
    const ranked = CostBars.ranked(this.points);
    if (!ranked.length) return "";
    const max = Math.max(...ranked.map((p) => p.cost));
    const rows = ranked.map((p) => {
      const pct = Math.max(1.5, (p.cost / max) * 100);
      const title = `${p.name} — $${p.cost.toFixed(2)}/task · ${p.value}${this.unit === "Elo" ? "" : "%"}${p.note ? ` · ${p.note}` : ""}`;
      return `<div class="bench-bar-row" data-t="bench-bar" data-t-id="${escapeHtml(p.slug)}" title="${escapeHtml(title)}">`
        + `<span class="bench-bar-name">${escapeHtml(p.name)}</span>`
        + `<span class="bench-bar-track"><i class="bench-bar-fill" style="width:${pct.toFixed(1)}%"></i></span>`
        + `<span class="bench-bar-cost">$${p.cost.toFixed(2)}</span>`
        + `<span class="bench-bar-value">${escapeHtml(String(p.value))}</span></div>`;
    });
    return `<div class="bench-bars" data-t="bench-bars">${rows.join("")}</div>`;
  }
}
