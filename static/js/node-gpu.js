import { MachineSize } from "./machine-size.js";
import { CaravanIcon } from "./caravan-icons.js";
import { t } from "./i18n.js";
import { escapeHtml } from "./utils.js";

// VRAM a card holds for something that is NOT a fleet cell, by who holds it:
// the backend's `outside` — an engine of the machine (Ollama, LM Studio: its
// processes, as the scout names them), else the process's own name, else ""
// (nvidia-smi could not name it). Below a small floor an owner is driver or
// context overhead, not a job, and the card still reads "idle"; above it,
// "idle" was a lie: the card is busy, just not with us. A card without the
// split (a backend before it) has one unnamed owner: the whole nonFleet.
const OUTSIDE_FLOOR_MIB = 64;

/**
 * The card of a GPU on a machine's page: its sparkline, who holds its memory outside the caravan, which cells stand on it and its row.
 */
export class NodeGpu {
  // Tiny inline SVG sparkline from history rows [t, mem, util, power].
  static nodeSparklineSvg(history, idx, color, max) {
    const pts = (history || []).map((r) => r[idx]).filter((v) => v !== null && v !== undefined);
    if (pts.length < 2) return "";
    const w = 120, h = 28;
    const hi = max || Math.max(...pts, 1);
    const step = w / (pts.length - 1);
    const d = pts.map((v, i) => `${(i * step).toFixed(1)},${(h - (v / hi) * h).toFixed(1)}`).join(" ");
    return `<svg class="node-spark" width="${w}" height="${h}" viewBox="0 0 ${w} ${h}" preserveAspectRatio="none">
    <polyline points="${d}" fill="none" stroke="${color}" stroke-width="1.5"/></svg>`;
  }

  static gpuOutsideOwners(g) {
    const rows = Array.isArray(g?.outside) ? g.outside
      : (Number(g?.nonFleetUsedMiB || 0) > 0 ? [{ name: "", engine: "", mib: Number(g.nonFleetUsedMiB) }] : []);
    return rows
      .filter((r) => Number(r?.mib || 0) >= OUTSIDE_FLOOR_MIB)
      .map((r) => ({ name: String(r.name || ""), engine: String(r.engine || ""), mib: Number(r.mib) }));
  }

  static _outsideLabel(o) {
    return `${o.name || t("topologyGpuOutside")} · ${(o.mib / 1024).toFixed(1)} ${MachineSize.pageUnit}`;
  }

  // The cells of machine `n` whose processes hold card `g`, as the controller bound them (each server's gpuIndexes), in the order
  // the machine lists its cells — the order they were made.
  static gpuCellsOn(n, g) {
    const index = Number(g?.index);
    return (n?.servers || []).filter((s) => (Array.isArray(s?.gpuIndexes) ? s.gpuIndexes : []).some((i) => Number(i) === index));
  }

  // Who holds the card, in words — and only what the card is the only place to say. The memory that is no cell's is named: an engine of
  // the machine («Ollama 5.9 GB»), else the process's name, else "outside" (2026-11-08: the cells' ports used to hide an outside job, and
  // a card with Ollama beside the fleet read "only ours"). The fleet's cells are NOT named (issue #188, the owner: «давай все же уберем с
  // этого места перепись запущенных моделей»): the glance carries the machine's figures — CPU, RAM, each card's memory, heat, history —
  // and a row of four model names wrapped to two lines and stretched the card, while what runs is listed where it is read: the machine's
  // own page («Запущенные», its Models list) and /engines.
  // Absence is said, not drawn: the fleet's cells hold the card and no outside owner is named — the line is empty, neither a list nor the
  // word "idle", which there would be a lie; the figures above it say the card is busy. A card nobody holds still says so.
  // The first render and the live update both write this, so they cannot say two things.
  static gpuWhoHtml(n, g) {
    const parts = NodeGpu.gpuOutsideOwners(g).map((o) => {
      const hint = o.engine ? t("topologyGpuOutsideEngineHint") : t("topologyGpuOutsideHint");
      return `<span class="node-gpu-outside${o.engine ? " engine" : ""}" title="${escapeHtml(hint)}">${CaravanIcon.html("active")} ${escapeHtml(NodeGpu._outsideLabel(o))}</span>`;
    });
    if (parts.length) return parts.join(" ");
    return NodeGpu.gpuCellsOn(n, g).length ? "" : `<span class="topology-muted">${escapeHtml(t("topologyGpuIdle"))}</span>`;
  }

  // The outside owners on the VRAM bar: hatched bands laid after the fleet's
  // share — the cells' own hover slices stack from zero in the order the machine
  // lists its cells (remote-cells.js), so the two never cover each other. Returns [html, key]: the key lets the live update
  // skip a rewrite the browser would otherwise re-serialize every tick.
  static gpuOutsideBar(g) {
    const total = Number(g?.memoryTotalMiB || 0);
    const owners = total > 0 ? NodeGpu.gpuOutsideOwners(g) : [];
    let at = Number(g?.fleetUsedMiB || 0);
    const html = owners.map((o) => {
      const left = Math.min(100, (at / total) * 100);
      const width = Math.max(0, Math.min(100 - left, (o.mib / total) * 100));
      at += o.mib;
      return `<i class="node-vram-outside${o.engine ? " engine" : ""}" style="left:${left.toFixed(1)}%;width:${width.toFixed(1)}%" title="${escapeHtml(NodeGpu._outsideLabel(o))}"></i>`;
    }).join("");
    return [html, `${total}|${Number(g?.fleetUsedMiB || 0)}|${owners.map((o) => `${o.name}:${o.engine}:${o.mib}`).join(",")}`];
  }

  // A card's name with its maker's words apart ("NVIDIA GeForce" | "RTX 5090"): the main board's glance
  // shows the model alone (topology-board.css), the machine's window the whole name.
  static gpuNameHtml(name) {
    const full = String(name || "GPU");
    const maker = (full.match(/^(NVIDIA(?:\s+GeForce)?|AMD(?:\s+Radeon)?|Intel(?:\s+Arc)?)\s+(?=\S)/i) || [""])[0];
    return maker ? `<span class="node-gpu-maker">${escapeHtml(maker)}</span>${escapeHtml(full.slice(maker.length))}` : escapeHtml(full);
  }

  static nodeGpuRowHtml(node, g) {
    const used = Number(g.memoryUsedMiB || 0), total = Number(g.memoryTotalMiB || 0);
    const pct = total > 0 ? Math.min(100, Math.round((used / total) * 100)) : 0;
    const usedGb = (used / 1024).toFixed(1), totalGb = (total / 1024).toFixed(1);
    const util = g.utilizationGpuPct ?? "?", temp = g.temperatureC ?? "?", power = g.powerDrawW ?? "?";
    const [outsideBar, outsideKey] = NodeGpu.gpuOutsideBar(g);
    return `
    <div class="node-gpu-row" data-gpu-row="${escapeHtml(`${node.id}:${g.index}`)}">
      <div class="node-gpu-head">
        <strong>GPU ${escapeHtml(String(g.index ?? "?"))}</strong>
        <span class="node-gpu-name">${NodeGpu.gpuNameHtml(g.name)}</span>
        <span class="node-gpu-util" data-live-gpuutil>${escapeHtml(String(util))}% · ${escapeHtml(String(temp))}°C · ${escapeHtml(String(power))}W</span>
      </div>
      <div class="node-vram-bar" data-live-gpuvrambar data-vram-total="${escapeHtml(String(total))}"
           title="${usedGb} / ${totalGb} ${MachineSize.pageUnit}"><span style="width:${pct}%"></span><b class="node-vram-outsides" data-live-gpuoutside data-key="${escapeHtml(outsideKey)}">${outsideBar}</b><i class="node-vram-slice" hidden></i></div>
      <div class="node-gpu-meta">
        <span data-live-gpuvram>VRAM ${usedGb} / ${totalGb} ${MachineSize.pageUnit}</span>
        <span data-live-gpuwho>${NodeGpu.gpuWhoHtml(node, g)}</span>
        <span data-live-gpuspark>${NodeGpu.nodeSparklineSvg(g.history, 1, "var(--accent,#6ea8fe)", total)}</span>
      </div>
    </div>`;
  }
}
