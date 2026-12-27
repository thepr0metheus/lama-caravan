// #733. One display signature and one search index for the builds drawer.
import { BUILD_EMOJI, BuildEmoji } from "./build-emoji.js";
import { CheckRun } from "./check-run.js";
import { Dating } from "./i18n-data.js";
import { t } from "./i18n.js";
import { LibraryPath } from "./library-path.js";
import { RackLegend } from "./ui-parts.js";
import { escapeHtml } from "./utils.js";

export class MachineBuildsRow {
  /** What a build is called: its model, without the author and the quant that stand beside it. The row in the drawer and the strip of its card say it
   *  alike (run-strip.js). */
  static nameOf(server, facts) {
    const id = String(server.cellId ?? "");
    const repo = String(facts.repo || "").trim() || new LibraryPath(facts.libraryFile).hfRepo();
    const author = /^[^/\s]+\/[^/\s]+$/.test(repo) ? repo.split("/")[0] : "";
    const quant = String(facts.quant || "").trim();
    let name = [facts.model, facts.listed, facts.name, server.name, id].map(v => String(v || "").trim()).find(Boolean) || "";
    if (author && name.startsWith(author + "/")) name = name.slice(author.length + 1);
    if (quant && name.endsWith(" · " + quant)) name = name.slice(0, -quant.length - 3);
    return { name: name || id, author, quant };
  }

  /** `stop` — the last stop of a build that stands (LastStop), null for any other. `time` — of a build of a group: when its process began (`began`, null
   *  while it has none or its machine is not heard), its last stop whatever it does now (`last`) and the page's words of the two (`times`, RunTime). */
  static of(server, facts, row, { member = false, stop = null, measured = false, time = null } = {}) {
    const id = row.tId;
    const { name, author, quant } = this.nameOf(server, facts);
    const full = String(facts.fullName || row.name || id);
    const dates = stop?.at && Dating.of(stop.lang);
    const date = dates ? dates.dayNum(stop.at, stop) === dates.dayFigures(stop.at, stop.timeZone)
      ? dates.day(stop.at, stop.timeZone) : dates.dayYear(stop.at, stop.timeZone) : "";
    const extra = date ? date + " · " + dates.time(stop.at, stop.timeZone) : !member && measured && row.phase === "running" ? row.where : "";
    row.search = [id, name, author, quant, full].join("\n").toLowerCase();
    row.build = { name, full, quant, author, date, extra, stop: stop?.whole(), time };
    return row;
  }

  /** What a build of a group says of its time beside its author (#737): one that works — since when and for how long, which grows by itself; one that
   *  stands — when it worked last. One that starts, stops, fell or is not heard says nothing: nobody knows it, or it is not over yet. */
  static clock(row) {
    const { build } = row, { began, last, times } = build.time;
    if (row.phase === "running" && began !== null) Object.assign(build, { extra: times.running(began), stop: times.runningWhole(began), grows: true });
    else if (row.phase !== "stopped") build.extra = build.stop = "";
    else if (last.from !== null) Object.assign(build, { extra: times.last(last.from, last.at), stop: times.lastWhole(last.from, last.at) });
  }

  static finish(rows) {
    const first = new Map();
    for (const row of rows) {
      if (!row.build) continue;
      const run = row.member?.cell.run;
      if (run && !row.waiting) this.process(row, run);
      if (row.build.time) this.clock(row);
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
      // The time of one that works grows every minute. It is written into the row that stands (#737): drawn anew, the row would leave the hand.
      if (row.build.grows) row.live = { still: this.html(row, { label: "", title: "", time: "" }), write: (el) => this.write(el, row) };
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
    const { transition, check } = row.member.cell;
    // Of a run a check of the nominations started the controller says no «ready»: it answers nobody else (#778).
    const word = state === "unknown" ? "pathPhaseUnknown" : state === "running" && CheckRun.apart(check) ? "pathPhaseRunning" : this.states[run.state];
    const checked = ["running", "starting"].includes(state) ? CheckRun.words(check) : "";
    const saved = transition === "pending" ? t("buildMovePending") : transition === "stopping" ? t("buildMoveStopping") : "";
    row.phase = state;
    row.status = [t(word), checked, card].filter(Boolean).join(" · ");
    // The row's own words of what it takes stay under the group's word of its process, and the limit under one that stands (#653). Of a process
    // nobody can name the row says no figure, and so no words of one.
    row.title = [saved, row.status, run.error, ...(state === "unknown" ? [] : row.usage), ["stopped", "failed"].includes(state) ? row.limit : ""]
      .filter(Boolean).join("\n");
    if (state !== "stopped") row.build.date = row.build.extra = row.build.stop = "";
    if (state === "unknown") row.figure = "";
    row.fill = null;
    row.processNote = [saved, run.error].filter(Boolean).join(" · ");
  }

  /** The words of a row that are in no element of its own: its accessible name and its hint. `time` — what stands after its author. The places it has
   *  on /benchmarks are in the name alone (#792): whoever sees the row has a window of their own over its emoji (build-emoji-tip.js). */
  static words(row) {
    const { name, full, quant, author, extra, stop } = row.build;
    const said = (places) => [full, full.includes(name) ? "" : name, full.includes(quant) ? "" : quant, row.tId, row.status,
      author, extra, row.figure, places, stop, row.call?.words, row.processNote].filter(Boolean).join(" · ");
    return { label: said(BUILD_EMOJI.said(row.tId)), title: [said(""), row.title].filter(Boolean).join("\n"), time: extra };
  }

  /** At the right of a row stands its size, and under it the emoji of the categories it is first in (#792). It says its state nowhere there (#737): the
   *  dot of its mark shows it, and its hint and its accessible name say it in words. */
  static html(row, { label, title, time } = this.words(row)) {
    const { name, quant, author, extra, number, grows } = row.build;
    const badge = quant ? `<bdi class="build-quant">${escapeHtml(quant)}</bdi>` : "";
    const copy = number ? `<bdi class="build-number">${escapeHtml(number)}</bdi>` : "";
    const detail = row.member ? "" : (row.nameHtml || "") + (row.processNote ? `<span class="build-process-note">${escapeHtml(row.processNote)}</span>` : "");
    const attrs = row.when?.attrs ? " " + row.when.attrs : "";
    const cls = "ui-legend-row build-pick " + RackLegend.lookOf(row) + (row.on ? " is-on" : "") + (row.carried ? " is-carried" : "");
    const fill = row.fill == null ? "" : ` style="--fill: ${Math.max(0, Math.min(100, Number(row.fill) || 0))}%"`;
    // The two that do not fit one line of a narrow drawer stand on two: the time goes whole under the author (machine.css).
    const meta = !row.member ? escapeHtml([author, extra].filter(Boolean).join(" · ")) : (author ? `<span class="build-who">${escapeHtml(author)}</span>` : "")
      + (extra ? `<span class="build-when${grows ? " is-running" : ""}"><time dir="auto">${escapeHtml(time)}</time></span>` : "");
    return `<div class="build-line" data-build-phase="${row.phase}">${RackLegend.grip(row)}`
      + `<button type="button" class="${cls}${fill ? " is-filling" : ""}" ${row.pick}${fill} data-lane-owner="${escapeHtml(row.owner)}"`
      + ` aria-label="${escapeHtml(label)}" title="${escapeHtml(title)}" aria-pressed="${!!row.on}">`
      + `<span class="build-icon">${RackLegend.mark(row)}<i></i></span>`
      + `<span class="build-text"><span class="build-first"><bdi class="build-name">${escapeHtml(name)}</bdi>${badge}${copy}</span>`
      + `<span class="build-meta"${attrs}>${meta}</span></span>`
      + `<span class="build-data"><span class="ui-legend-figure">${escapeHtml(row.figure)}</span></span>${BUILD_EMOJI.html(row.tId)}</button>`
      + detail + (row.under || "") + (row.call && !row.callInName ? RackLegend.call(row) : "") + "</div>";
  }

  /** Writes the time that grew into the row drawn as `el`, and the words that say it. */
  static write(el, row) {
    const { label, title, time } = this.words(row), pick = el.querySelector(".build-pick"), grown = el.querySelector(".build-when time");
    if (grown.textContent !== time) {
      grown.textContent = time;
      BuildEmoji.anew(el);
    }
    if (pick.getAttribute("aria-label") !== label) pick.setAttribute("aria-label", label);
    if (pick.title !== title) pick.title = title;
  }
}
