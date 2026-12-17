// #699. Only the machine rack uses these captions and Caravan B outlines.
import { escapeHtml as esc } from "./utils.js";
import { CaravanIcon } from "./caravan-icons.js";
import { Counting } from "./i18n-data.js";
import { lang, t } from "./i18n.js";

export class RackFace {
  static glyphs = { card:"gpu", disk:"models", part:"quants", prev:"previous", next:"right", play:"start", plus:"add" };
  static trainPath = "M2 15h22l-2-7H12V3H3v12m1-8h5M1 3h13m3 5V4h4v4M2 18h24M4 17a3 3 0 1 0 6 0a3 3 0 1 0-6 0M14 17a3 3 0 1 0 6 0a3 3 0 1 0-6 0";

  static empty() {
    return `<div class="rack-invite">${RackFace.icon("train")}${esc(t("rackInvitation"))}`
      + `<button type="button" title="${esc(t("rackEmpty"))}" data-train-builds>${esc(t("cellsDividerLabel"))}</button></div>`;
  }

  static icon(key) {
    if (key !== "train") return CaravanIcon.html(RackFace.glyphs[key] || key, 0, "rack-icon");
    return `<svg aria-hidden="true" class="rack-icon" viewBox="0 0 28 22"><path d="${RackFace.trainPath}"/></svg>`;
  }

  static amount(bytes, withUnit = true) {
    if (!Number.isFinite(bytes)) return t("trainUnknown");
    const n = Counting.of(lang);
    const gb = bytes / 2 ** 30;
    if (gb && Math.abs(gb) < 1) {
      const mb = Math.abs(gb) * 1024;
      const value = (gb < 0 ? "-" : "") + (mb < 1 ? "<1" : n.figure(Math.round(mb)));
      return t("ramSizeMiB", { value });
    }
    return withUnit ? t("trainGib", { n: n.tenth(gb) }) : n.tenth(gb);
  }

  // The telemetry writer also serves the board. Only rack elements use the localized alternative.
  static writeMetric(el, text, title, rack) {
    const onRack = el.closest?.(".machine-rack-lanes");
    if (typeof text === "function") text = text(onRack ? RackFace.percent : null);
    else if (onRack && rack != null) text = rack;
    if (onRack && text === "—") title = t("noData");
    if (el.textContent !== text) el.textContent = text;
    if (el.title !== title) el.title = title;
  }

  static percent(pct) {
    if (!Number.isFinite(pct)) return "—";
    return (pct > 0 && pct < .1 ? "<" + Counting.of(lang).tenth(.1) : Counting.of(lang).tenth(pct)) + "%";
  }

  static power(value) {
    return Number.isFinite(value) ? t("rackWatts", { n: Counting.of(lang).tenth(value) }) : "—";
  }

  // Keep arbitrary names intact. Only abbreviate a structured library label with a known quant.
  static name(cell, fallback, ram = false) {
    if (!cell?.quant || !cell.model) return fallback;
    const engine = cell.runner;
    if (ram && engine) return `${engine} · ${t("partPlaceRam")}`;
    const [family, ...parts] = cell.model.split("-");
    const model = family && parts.some(word => word.toLowerCase() === cell.quant.toLowerCase()) ? family : cell.model;
    return [model, cell.quant, engine].filter(Boolean).join(" · ");
  }
}
