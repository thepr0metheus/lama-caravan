// Who ran on the cards of one on-demand group for the last day, as a strip under their name (issue #737). A segment is one run of an assembly, from its start
// to its stop: of any assembly that ran on these cards, in the group or not. Hatching is a time nobody can speak of, and an empty place a time when nobody
// ran: run-day.js tells the two apart. The runs of an assembly that works now wear a colour, the others are grey.
//
// This is the picture and its words for one moment, made anew with every drawing of the drawer. What the mouse and the keys light on it lives between two
// drawings, in run-strips.js.
import { t } from "./i18n.js";
import { RunTime } from "./run-time.js";
import { HiddenWords } from "./hidden-words.js";
import { escapeHtml } from "./utils.js";

export class RunStrip {
  /**
   * @param day the machine's day (RunDay)
   * @param group `{id, cards, cells}`: whose cards the strip is of (OnDemandGroup). A run whose cards nobody knows is on them if its assembly is in the group.
   * @param buildOf an assembly's id → `{name, quant}` as its row says them, null where the page has no row of it
   * @param times the page's words of a moment and of a time (RunTime)
   */
  constructor(day, group, { buildOf = () => null, times = new RunTime() } = {}) {
    Object.assign(this, { day, id: String(group.id), cards: group.cards.length, times });
    const on = new Set(group.cards.map(Number)), mine = new Set(group.cells.map((cell) => String(cell.cellId)));
    const runs = day.runs.filter((run) => (run.cards ? run.cards.some((card) => on.has(card)) : mine.has(run.cellId)));
    this.runs = RunStrip.named(RunStrip.beside(runs), buildOf);
    this.gaps = day.gaps.flatMap((gap) => this.bare(gap));
    /** When the record began, where that is in this day: a run that was there before it covers its hatching, and still says nothing of the others. */
    this.since = day.gaps.find((gap) => gap.why === "before")?.to ?? null;
    this.live = new Set(this.runs.filter((run) => run.to === null && day.mute === null).map((run) => run.of));
    /** Everything the keys walk, by time. */
    this.marks = RunStrip.keyed([...this.runs, ...this.gaps].sort((a, b) => a.start - b.start || a.end - b.end));
  }

  /** Runs at one time share the strip's height, each at its own height from its start to its end: `row` is a run's place, `share.rows` how many places there
   *  are among the runs that hold together, one over the end of another. */
  static beside(runs) {
    let ends = [], share = { rows: 0 }, last = -Infinity;
    return runs.map((run) => {
      if (run.start >= last) [ends, share] = [[], { rows: 0 }];
      const free = ends.findIndex((end) => end <= run.start);
      const row = free < 0 ? ends.length : free;
      ends[row] = run.end;
      share.rows = Math.max(share.rows, ends.length);
      last = Math.max(last, run.end);
      return { ...run, row, share };
    });
  }

  /** Whose each run is (`of`: `{cellId, name}`, one for all the runs of one assembly under one name): as its row calls it, and as it was called then where it
   *  has no row now, or its row is of another model (`former`). Two of one name on a strip are told apart by their quants, and by their ids after that. */
  static named(runs, buildOf) {
    const all = new Map();
    for (const run of runs) {
      const row = buildOf(run.cellId), then = run.former || !row;
      const name = HiddenWords.said((then ? run.name : row.name) || run.cellId);
      const key = JSON.stringify([run.cellId, name]);
      if (!all.has(key)) all.set(key, { cellId: run.cellId, name, quant: then ? "" : row.quant, another: then && !!row });
      run.of = all.get(key);
    }
    for (const more of ["quant", "cellId"]) {
      const names = [...all.values()].map((one) => one.name);
      for (const one of all.values()) if (names.indexOf(one.name) !== names.lastIndexOf(one.name)) one.said = [one.name, one[more]].filter(Boolean).join(" · ");
      for (const one of all.values()) one.name = one.said ?? one.name;
    }
    return runs;
  }

  /** What each mark is found by in the next drawing: its assembly and its start, for a time with no data its beginning. */
  static keyed(marks) {
    const met = new Map();
    for (const mark of marks) {
      const key = mark.why ? `gap ${mark.from}` : `run ${mark.cellId} ${mark.from ?? mark.to}`;
      met.set(key, (met.get(key) || 0) + 1);
      mark.key = `${key} ${met.get(key)}`;
    }
    return marks;
  }

  /** What of a time with no data no run covers: a process that was there before a silence and after it ran through it. Covered is where the runs take the
   *  whole height. */
  bare(gap) {
    const near = this.runs.filter((run) => run.start < gap.end && run.end > gap.start);
    const turns = near.flatMap((run) => [run.start, run.end]).filter((at) => at > gap.start && at < gap.end);
    const at = [...new Set([gap.start, ...turns, gap.end])].sort((a, b) => a - b);
    const parts = [];
    for (let i = 1; i < at.length; i++) {
      const [start, end] = [at[i - 1], at[i]];
      const over = near.filter((run) => run.start <= start && run.end >= end);
      if (over.length && over.length >= over[0].share.rows) continue;
      if (parts.at(-1)?.end === start) parts.at(-1).end = end;
      else parts.push({ ...gap, start, end });
    }
    return parts;
  }

  /** The words under the strip while nothing is lit: how many runs began in this day. Of a day a part of which nobody can speak of that is said beside the
   *  number: «in 24 h» would not be true. */
  sum() {
    const { day, times, since } = this;
    if (day.state !== "read") return t(day.state === "failed" ? "runUnread" : "runReading");
    const n = this.runs.filter((run) => (run.from ?? run.to ?? 0) >= (since ?? day.from)).length;
    const blind = this.gaps.reduce((sum, gap) => sum + (gap.why === "before" ? 0 : gap.end - gap.start), 0);
    if (since === null && !blind) return n ? t("runDay", { n }) : t("runDayNone");
    const count = n ? t("runCount", { n }) : t("runNone");
    const runs = since === null ? count : t("runFrom", { runs: count, when: times.time(since) });
    return blind ? t("runBlind", { runs, time: RunTime.lasted(blind) }) : runs;
  }

  static MUTE = { machine: "runIsSilent", caravan: "runIsDown", unread: "runUnread" };
  static GAPS = {
    before: (strip, gap) => t("runBefore", { when: strip.times.time(gap.to) }),
    unread: () => t("runUnread"),
    machine: (strip, gap) => t("runWasSilent", { when: strip.times.stretch(gap.from, gap.to) }),
    caravan: (strip, gap) => t("runWasDown", { when: strip.times.stretch(gap.from, gap.to) }),
    mute: (strip, gap) => t(RunStrip.MUTE[strip.day.muteWho], { when: strip.times.began(gap.from) }),
  };

  /** What a mark is: «Имя · 08:10–18:08 · 9 ч 58 мин», or why nobody can speak of this time. */
  say(mark) {
    return mark.why ? RunStrip.GAPS[mark.why](this, mark) : [mark.of.name, this.when(mark)].filter(Boolean).join(" · ");
  }

  /** When a run was and how long. Of one that went on as its machine fell silent the last report is known, not how long it runs; of one whose beginning nobody
   *  heard, its end. */
  when({ from, to }) {
    const { times, day } = this;
    if (to !== null) return from === null ? times.time(to) : `${times.stretch(from, to)} · ${RunTime.lasted(to - from)}`;
    if (from === null) return "";
    return day.mute === null ? times.running(from) : t("runSeen", { when: times.began(from), last: times.time(day.mute) });
  }

  /** What `light` lights here, `{runs, gap, mark, words}`, or null for nothing. `{cell}`, a row's: every run of its assembly, how many they are and how long
   *  they took in this day. `{group, key}`, a mark's of this strip: the mark, and the other runs of its assembly with it. */
  lit(light) {
    if (light?.cell) {
      const runs = this.runs.filter((run) => run.cellId === light.cell && !run.of.another);
      return runs.length ? { runs: new Set(runs), words: this.sayAll(runs) } : null;
    }
    const mark = light?.group === this.id && this.marks.find(({ key }) => key === light.key);
    if (!mark) return null;
    return { mark, words: this.say(mark), ...(mark.why ? { gap: mark } : { runs: new Set(this.runs.filter((run) => run.of === mark.of)) }) };
  }

  sayAll(runs) {
    const time = runs.every((run) => run.from !== null) ? RunTime.lasted(runs.reduce((sum, run) => sum + run.end - Math.max(run.start, this.day.from), 0)) : "";
    return [runs[0].of.name, t("runCount", { n: runs.length }), time].filter(Boolean).join(" · ");
  }

  /** The mark at a place of the strip: `along` it from a day ago to now and `down` it, both from 0 to 1. Where nothing is, the nearest run: a run of a minute
   *  is thinner than the pointer. */
  at(along, down) {
    const at = this.day.from + along * RunTime.DAY;
    const holds = (mark) => at >= mark.start && at <= mark.end;
    const far = (run) => Math.max(run.start - at, at - run.end, 0);
    const runs = this.runs.filter(holds);
    return runs.find((run) => Math.floor(down * run.share.rows) === run.row) || runs[0] || this.gaps.find(holds)
      || this.runs.reduce((near, run) => (near && far(near) <= far(run) ? near : run), null);
  }

  /** The mark `by` steps from the one under `key`, and an end of the day for an endless step: no step goes past an end. Where that one is not here any more,
   *  the latest of all. */
  step(key, by) {
    const at = this.marks.findIndex((mark) => mark.key === key), last = this.marks.length - 1;
    return this.marks[Math.min(last, Math.max(0, at < 0 && Number.isFinite(by) ? last : at + by))] ?? null;
  }

  /** The segments, each at its share of the day. */
  parts(lit) {
    const share = (at) => (Math.min(1, Math.max(0, (at - this.day.from) / RunTime.DAY)) * 100);
    const place = ({ start, end }) => `--at:${share(start).toFixed(3)}%;--wide:${(share(end) - share(start)).toFixed(3)}%`;
    return this.gaps.map((gap) => `<s data-run-gap="${gap.why}"${lit?.gap === gap ? ' class="is-lit"' : ""} style="${place(gap)}"></s>`).join("")
      + this.runs.map((run) => {
        const look = lit?.runs ? (lit.runs.has(run) ? "is-lit" : "") : this.live.has(run.of) ? "is-live" : "";
        return `<i data-run-of="${escapeHtml(run.cellId)}"${look ? ` class="${look}"` : ""} style="${place(run)};--row:${run.row};--rows:${run.share.rows}"></i>`;
      }).join("");
  }

  /** What the strip is to a reader of the screen: a slider whose steps are the marks, each said in its words. */
  aria(lit) {
    const n = this.marks.length;
    return { "aria-label": t("runStrip", { n: this.cards }), "aria-valuemin": Math.min(1, n), "aria-valuemax": n,
             "aria-valuenow": lit?.mark ? this.marks.indexOf(lit.mark) + 1 : n, "aria-valuetext": lit?.words ?? this.sum() };
  }

  /** The words under the strip, `[whole, markup]`. A name has a place of its own there: where the words do not fit the line it gives way, never the hours
   *  after it (run-strip.css). Each fact is read in its own direction: the words of Arabic would take the figures beside them for their own. */
  line(lit) {
    const words = lit?.words ?? this.sum(), name = lit?.runs ? [...lit.runs][0].of.name : "";
    const facts = words.slice(name.length).split(" · ").map((fact) => fact && `<bdi>${escapeHtml(fact)}</bdi>`);
    return [words, (name && `<bdi>${escapeHtml(name)}</bdi>`) + `<span>${facts.join(" · ")}</span>`];
  }

  html(light = null) {
    const lit = this.lit(light), id = escapeHtml(this.id), [words, line] = this.line(lit);
    const aria = Object.entries(this.aria(lit)).map(([name, value]) => ` ${name}="${escapeHtml(String(value))}"`).join("");
    return `<div class="run-strip" data-run-strip="${id}"><div class="run-bar" role="slider" tabindex="0" data-t="run-strip" data-t-id="${id}"${aria}>${this.parts(lit)}</div>`
      + `<div class="run-line"><time>${escapeHtml(this.times.time(this.day.from))}</time><b title="${escapeHtml(words)}">${line}</b><span>${escapeHtml(t("ratNow"))}</span></div></div>`;
  }

  /** Writes what is new into the strip drawn as `el`: its place, its focus and what stands round it stay. */
  write(el, light = null) {
    const lit = this.lit(light), bar = el.querySelector(".run-bar"), parts = this.parts(lit), [words, line] = this.line(lit);
    if (bar.innerHTML !== parts) bar.innerHTML = parts;
    for (const [name, value] of Object.entries(this.aria(lit))) if (bar.getAttribute(name) !== String(value)) bar.setAttribute(name, String(value));
    const from = el.querySelector(".run-line time"), said = el.querySelector(".run-line b"), time = this.times.time(this.day.from);
    if (from.textContent !== time) from.textContent = time;
    if (said.title !== words) Object.assign(said, { title: words, innerHTML: line });
  }
}
