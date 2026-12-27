// The emoji of the winners in the drawer of a machine's builds (#792): a build has one for every category of /benchmarks it is first in. Who is first the controller alone
// counts (GET /api/nominations/places). It is asked when the drawer is opened, and then once a minute at the most. Where no answer comes the emoji stay as they were and
// nothing is said of it: they tell of tests made some day, and not of what the machine does now.
import { BuildEmojiTip } from "./build-emoji-tip.js";
import { NominationMark } from "./nomination-mark.js";
import { NominationWords } from "./nomination-words.js";
import { PollPace } from "./poll-pace.js";
import { api, escapeHtml as esc } from "./utils.js";

export class BuildEmoji {
  static BEAT_MS = 60_000;
  /** How many stand in a row at the most: the others are a number there. */
  static MOST = 12;
  /** How far the first of them stands from the words of its row. */
  static AIR = 7;

  constructor({ pace = new PollPace(BuildEmoji.BEAT_MS), ask = () => api("/api/nominations/places", { signal: AbortSignal.timeout(4000) }) } = {}) {
    Object.assign(this, { pace, ask, open: () => false });   // a page that has no drawer binds nothing
    this.categories = new Map();   // the last answer: a category that has an emoji by its id, in the order of /benchmarks,
    this.builds = new Map();       // and by its cell the places of a build, the first ones first
    this.width = 0;                // of the list the rows were measured at
  }

  // These two lead back here through the ring of imports (i18n.js), so they are made on the first use and not as the page's one `BUILD_EMOJI` is (#456).
  get words() { return this._words ??= new NominationWords([]); }
  get tip() { return this._tip ??= new BuildEmojiTip(this); }

  /** `open` () → whether the drawer is open; `patch` () → the machine's page written in place, once an answer has come. */
  bind(doc, { open, patch }) {
    Object.assign(this, { open, patch });
    this.tip.bind(doc);
    doc.addEventListener("builds-open", (event) => this.drawn(event.target.querySelector(".machine-builds")));
    const Sizes = doc.defaultView?.ResizeObserver;
    this.sizes = Sizes && new Sizes(([one]) => this.resized(one.contentRect.width));
  }

  /** The drawer `panel` was opened, or its list was drawn: all that is to follow a drawing. */
  drawn(panel) {
    this.panel = panel;
    if (this.open()) {
      this.follow();
      this.watch(panel.querySelector("[data-machine-legend]"));
      this.fit();
    }
    this.tip.drawn();
  }

  follow() {
    const { askedAt } = this.pace;
    if (askedAt === null || this.pace.now() - askedAt >= BuildEmoji.BEAT_MS) void this.read();
  }

  async read() {
    try {
      const answer = await this.pace.poll(this.ask);
      if (answer === PollPace.SKIPPED) return;
      this.take(answer);
    } catch { return; }   // the next minute asks again
    this.patch();
  }

  take({ nominations, builds }) {
    this.categories = new Map(nominations.map((n) => [n.id, n]));
    this.builds = new Map(Object.entries(builds));
  }

  /** The places of the build of `cell`, each with its category `n`; none where it is the first in nothing: the drawer tells of winners alone. */
  of(cell) {
    const places = (this.builds.get(cell) ?? []).filter((one) => this.categories.has(one.nomination)).map((one) => ({ ...one, n: this.categories.get(one.nomination) }));
    return places[0]?.place === 1 ? places : [];
  }

  /** What stands in the row of that build. The row's own hint is silent over it: there the window with the places speaks (BuildEmojiTip). */
  html(cell) {
    const first = this.of(cell).filter((one) => one.place === 1), rest = Math.max(0, first.length - BuildEmoji.MOST);
    if (!first.length) return "";
    const marks = first.slice(0, BuildEmoji.MOST).map(({ n }) => NominationMark.emoji(n.emoji, { site: !n.own, id: n.id })).join("");
    return `<span class="build-emoji" data-t="build-emoji" data-t-id="${esc(cell)}" data-rest="${rest}" title="">${marks}<span class="build-emoji-more"${rest ? "" : " hidden"}>+${rest}</span></span>`;
  }

  /** The same for whoever hears the row: «1st place: Arithmetic, Code. 2nd place: Logic». */
  said(cell) {
    const names = new Map();
    for (const { place, n } of this.of(cell)) names.set(place, [...(names.get(place) ?? []), this.words.title(n)]);
    return [...names].map(([place, titles]) => `${NominationMark.words(place)}: ${titles.join(", ")}`).join(". ");
  }

  // ---- how many have room beside the words of the row

  watch(list) {
    if (!list || list === this.list) return;
    this.list = list;
    this.sizes?.disconnect();
    this.sizes?.observe(list);
  }

  /** The list is `width` wide now: every row is measured again. */
  resized(width) {
    if (!this.panel || width === this.width) return;
    this.width = width;
    BuildEmoji.anew(this.panel);
    this.fit();
    this.tip.drawn();
  }

  /** The rows in `el` are to be measured again: what stands beside their emoji is another width now. */
  static anew(el) { for (const own of el.querySelectorAll(".build-emoji[data-fit]")) delete own.dataset.fit; }

  /** Leaves in the rows that were not measured yet as many emoji as have room. Everything is put back first, then everything is read, and written after that: the page
   *  is laid out once for all the rows. */
  fit() {
    const rows = [...this.panel.querySelectorAll(".build-emoji:not([data-fit])")].filter((el) => !el.closest("[hidden]"));
    rows.forEach(BuildEmoji.whole);
    const counts = rows.map((el) => BuildEmoji.count(BuildEmoji.measure(el)));
    rows.forEach((el, i) => {
      BuildEmoji.leave(el, counts[i]);
      el.dataset.fit = "";
    });
  }

  /** All the emoji of `el` are shown to be measured, and beside them the number of the others for every count of them: a «+1» is narrower than a «+4». */
  static whole(el) {
    const others = el.children.length - 2 + Number(el.dataset.rest);   // where one emoji is left
    for (const one of el.children) one.hidden = false;
    el.lastElementChild.innerHTML = [...el.children].slice(1).map((_, i) => `<span>${others - i ? "+" + (others - i) : ""}</span>`).join("");
  }

  /** Shows the first `count` of them and the number of the others. */
  static leave(el, count) {
    const marks = [...el.children], more = marks.pop(), others = marks.length + Number(el.dataset.rest) - count;
    marks.forEach((mark, i) => { mark.hidden = i >= count; });
    more.textContent = "+" + others;
    more.hidden = !others;
  }

  /** The room of a row, what one, two, three of its emoji need, and what the number of the others needs beside them. The drawer grows while it is opened: everything is
   *  counted at its whole size. */
  static measure(el) {
    const box = el.getBoundingClientRect(), scale = el.offsetWidth ? (box.right - box.left) / el.offsetWidth : 1;
    const marks = [...el.children].map((one) => one.getBoundingClientRect()), number = marks.pop(), start = marks[0].left, gap = number.left - marks.at(-1).right;
    const wide = [...el.lastElementChild.children].map((one) => one.getBoundingClientRect()).map((one) => one.right - one.left);
    const beside = BuildEmoji.lines(el.closest(".build-pick")).filter((line) => line.bottom > box.top + 1 && line.top < box.bottom - 1).map((line) => line.right);
    return { need: marks.map((mark) => (mark.right - start) / scale), more: wide.map((one) => one && (one + gap) / scale),
             room: (box.right - Math.max(...beside, -Infinity)) / scale - BuildEmoji.AIR };
  }

  /** Where the words of the row `pick` stand: its name with its marks, its author and its time. Those of a build outside the groups are one text. */
  static lines(pick) {
    const words = [...pick.querySelectorAll(".build-first > *, .build-who, .build-when time")], meta = pick.querySelector(".build-meta");
    if (meta && !meta.children.length && meta.firstChild) {
      const range = pick.ownerDocument.createRange();
      range.selectNodeContents(meta);
      words.push(range);
    }
    return words.flatMap((one) => [...one.getClientRects()]);
  }

  static count({ need, more, room }) {
    for (let k = need.length; k > 1; k--) if (need[k - 1] + more[k - 1] <= room) return k;
    return 1;
  }
}

export const BUILD_EMOJI = new BuildEmoji();
