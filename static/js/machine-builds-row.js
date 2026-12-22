// #733. One display signature and one search index for the builds drawer.
import { Dating } from "./i18n-data.js";
import { t } from "./i18n.js";
import { LibraryPath } from "./library-path.js";
import { RackLegend } from "./ui-parts.js";
import { escapeHtml } from "./utils.js";

export class MachineBuildsRow {
  static of(server, facts, row, member, stop, measured) {
    const id = row.tId;
    const repo = String(facts.repo || "").trim() || new LibraryPath(facts.libraryFile).hfRepo();
    const author = /^[^/\s]+\/[^/\s]+$/.test(repo) ? repo.split("/")[0] : "";
    const quant = String(facts.quant || "").trim();
    const full = String(facts.fullName || row.name || id);
    let name = [facts.model, facts.listed, facts.name, server.name, id].map(v => String(v || "").trim()).find(Boolean);
    if (author && name.startsWith(author + "/")) name = name.slice(author.length + 1);
    if (quant && name.endsWith(" · " + quant)) name = name.slice(0, -quant.length - 3);
    const dates = stop?.at && Dating.of(stop.lang);
    const date = dates ? dates.dayNum(stop.at, stop) === dates.dayFigures(stop.at, stop.timeZone)
      ? dates.day(stop.at, stop.timeZone) : dates.dayYear(stop.at, stop.timeZone) : "";
    const extra = date ? date + " · " + dates.time(stop.at, stop.timeZone) : !member && measured && row.phase === "running" ? row.where : "";
    row.search = [id, name, author, quant, full].join("\n").toLowerCase();
    row.build = { name: name || id, full, quant, author, date, extra, stop: stop?.whole() };
    return row;
  }

  static finish(rows) {
    const first = new Map();
    for (const row of rows) {
      if (!row.build) continue;
      const run = row.member?.cell.run;
      if (run && !row.waiting) this.process(row, run);
      const { name, quant, author, date } = row.build;
      const key = JSON.stringify([name, quant, row.phase, row.phase === "running" ? row.figure : date || author]);
      const twin = first.get(key);
      if (twin) {
        twin.build.number = twin.tId;
        row.build.number = row.tId;
      } else first.set(key, row);
    }
    for (const row of rows) {
      if (!row.build) continue;
      if (row.member) row.callInName = null;   // its words line is gone (#737): a call shows in the line every other row has
      row.itemAttrs = [row.itemAttrs, `data-build-id="${escapeHtml(row.tId)}" data-build-search="${escapeHtml(row.search)}"`].filter(Boolean).join(" ");
      row.html = this.html(row);
    }
    return rows;
  }

  // The group owns the process report. A switch mark, the target card and the last POST cannot establish readiness.
  static states = { stopped: "pathPhaseStopped", starting: "pathPhaseStarting", leaving: "onDemandListLeaving",
    running: "buildRunUnready", ready: "pathPhaseReady", failed: "pathPhaseError" };

  static runPhase(state) {
    if (!Object.hasOwn(this.states, state)) return "unknown";
    return state === "ready" ? "running" : state;
  }

  static process(row, run) {
    const state = this.runPhase(run.state);
    const card = state !== "unknown" && Number.isInteger(run.card) && run.card >= 0 ? "GPU " + run.card : "";
    const transition = row.member.cell.transition;
    const saved = transition === "pending" ? t("buildMovePending") : transition === "stopping" ? t("buildMoveStopping") : "";
    row.phase = state;
    row.status = [t(state === "unknown" ? "pathPhaseUnknown" : this.states[run.state]), card].filter(Boolean).join(" · ");
    // The row's own words of what it takes stay under the group's word of its process, and the limit under one that stands (#653). Of a process
    // nobody can name the row says no figure, and so no words of one.
    row.title = [saved, row.status, run.error, ...(state === "unknown" ? [] : row.usage), ["stopped", "failed"].includes(state) ? row.limit : ""]
      .filter(Boolean).join("\n");
    if (state !== "stopped") row.build.date = row.build.extra = row.build.stop = "";
    if (state === "unknown") row.figure = "";
    row.fill = null;
    row.processNote = [saved, run.error].filter(Boolean).join(" · ");
  }

  static html(row) {
    const { name, full, quant, author, extra, stop, number } = row.build;
    const state = row.status;
    // An assembly of an on-demand group says no state at the right and nothing under its name (#737): its state is the dot of its mark.
    const caption = row.phase === "running" || row.member ? "" : `<span class="ui-legend-when">${escapeHtml(state)}</span>`;
    const meta = [author, extra].filter(Boolean).join(" · ");
    const label = [full, full.includes(name) ? "" : name, full.includes(quant) ? "" : quant, row.tId, state,
      meta, row.figure, stop, row.call?.words, row.processNote].filter(Boolean).join(" · ");
    const title = [label, row.title].filter(Boolean).join("\n");
    const badge = quant ? `<bdi class="build-quant">${escapeHtml(quant)}</bdi>` : "";
    const copy = number ? `<bdi class="build-number">${escapeHtml(number)}</bdi>` : "";
    const detail = row.member ? "" : (row.nameHtml || "") + (row.processNote ? `<span class="build-process-note">${escapeHtml(row.processNote)}</span>` : "");
    const attrs = row.when?.attrs ? " " + row.when.attrs : "";
    const cls = "ui-legend-row build-pick " + RackLegend.lookOf(row) + (row.on ? " is-on" : "") + (row.carried ? " is-carried" : "");
    const fill = row.fill == null ? "" : ` style="--fill: ${Math.max(0, Math.min(100, Number(row.fill) || 0))}%"`;
    return `<div class="build-line" data-build-phase="${row.phase}">${RackLegend.grip(row)}`
      + `<button type="button" class="${cls}${fill ? " is-filling" : ""}" ${row.pick}${fill} data-lane-owner="${escapeHtml(row.owner)}"`
      + ` aria-label="${escapeHtml(label)}" title="${escapeHtml(title)}" aria-pressed="${!!row.on}">`
      + `<span class="build-icon">${RackLegend.mark(row)}<i></i></span>`
      + `<span class="build-text"><span class="build-first"><bdi class="build-name">${escapeHtml(name)}</bdi>${badge}${copy}</span>`
      + `<span class="build-meta"${attrs}>${escapeHtml(meta)}</span></span>`
      + `<span class="build-data"><span class="ui-legend-figure">${escapeHtml(row.figure)}</span>`
      + `${caption}</span></button>`
      + detail + (row.under || "") + (row.call && !row.callInName ? RackLegend.call(row) : "") + "</div>";
  }
}
