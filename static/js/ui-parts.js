import { CaravanIcon } from "./caravan-icons.js";
// The caravan's parts (static/css/ui.css), step 0 of the screens' redesign: the button, the switch, the segmented choice,
// the filter pill, the badge, the status band, the row, the meter, the lane of a memory map, the tabs, the strip, the address, the "⋯"
// menu and the window frame (a window's, or a page's own head). Every screen
// draws them through these classes, so a part looks, reads and behaves the same wherever it stands — its markup and its
// accessibility live in one place. A part decides nothing about what it shows: the caller hands it its words, already
// translated, and the attributes its handlers bind by; the part decides only how it is drawn. A kind it does not know is
// refused, not guessed: the kinds are the code's, never the data's, and a guessed look would hide the mistake.
import { escapeHtml } from "./utils.js";
import { CardFigures } from "./card-figures.js";

/** What every part shares: an attribute written only when it has a value, and the refusal of an unknown kind. */
class Part {
  static attr(name, value) {
    return value === "" || value === null || value === undefined ? "" : ` ${name}="${escapeHtml(value)}"`;
  }

  static kind(kinds, kind, part) {
    if (!kinds.includes(kind)) throw new Error(`${part}: no kind "${kind}" (${kinds.join(", ")})`);
    return kind;
  }

  /** The caller's own attributes (its data-* for binding, its data-t for tests), as it wrote them. */
  static extra(attrs) {
    const a = String(attrs || "").trim();
    return a ? ` ${a}` : "";
  }
}

/** The icons the parts draw: one stroke set, so the same action wears the same mark on every screen. */
export class Icon {
  static PATHS = CaravanIcon.PATHS;
  static svg(name, size = 16) {
    const glyph = name === "plus" ? "add" : name === "save" ? "backup" : name;
    Part.kind(Object.keys(CaravanIcon.PATHS), glyph, "Icon");
    return CaravanIcon.html(glyph, size);
  }
}

/**
 * A button. Kinds: plain; main — one to an area; quiet — a word with no frame; danger — in a "⋯" menu, asking first; halt —
 * the main button that stops (main and danger at once); icon — an icon alone, which then needs a label. The words say what
 * happens; an icon helps them, except on "⋯" and "✕". `submit`: the button that sends its form (a comment's, issue #227) —
 * Enter in the form's line sends it too; every other button does nothing to a form it stands in.
 */
export class Button extends Part {
  static KINDS = ["plain", "main", "quiet", "danger", "halt", "icon"];
  static CLASSES = {
    plain: "ui-btn", main: "ui-btn ui-btn--main", quiet: "ui-btn ui-btn--quiet", danger: "ui-btn ui-btn--danger",
    halt: "ui-btn ui-btn--main ui-btn--danger", icon: "ui-btn ui-btn--icon",
  };

  constructor({ kind = "plain", text = "", icon = "", label = "", title = "", attrs = "", disabled = false, submit = false } = {}) {
    super();
    this.kind = Part.kind(Button.KINDS, kind, "Button");
    this.text = String(text ?? "");
    this.icon = icon ? Icon.svg(icon, kind === "icon" ? 16 : 14) : "";
    this.label = String(label || "");
    if (kind === "icon" && !this.label) throw new Error("Button: an icon alone needs a label");
    if (kind !== "icon" && !this.text) throw new Error("Button: needs its words");
    this.title = String(title || "");
    this.attrs = attrs;
    this.disabled = !!disabled;
    this.submit = !!submit;
  }

  html() {
    return `<button type="${this.submit ? "submit" : "button"}" class="${Button.CLASSES[this.kind]}"${Part.attr("aria-label", this.label)}`
      + `${Part.attr("title", this.title)}${Part.extra(this.attrs)}${this.disabled ? " disabled" : ""}>`
      + `${this.icon}${this.kind === "icon" ? "" : escapeHtml(this.text)}</button>`;
  }
}

/** The on/off of a cell or an engine: it says its state (role="switch"); busy while the change is on its way. */
export class Switch extends Part {
  constructor({ on = false, busy = false, label = "", title = "", attrs = "", disabled = false } = {}) {
    super();
    if (!label) throw new Error("Switch: needs a label");
    Object.assign(this, { on: !!on, busy: !!busy, label: String(label), title: String(title || ""), attrs, disabled: !!disabled });
  }

  html() {
    return `<button type="button" class="ui-switch${this.busy ? " is-busy" : ""}" role="switch" aria-checked="${this.on}"`
      + `${Part.attr("aria-label", this.label)}${Part.attr("title", this.title)}${Part.extra(this.attrs)}`
      + `${this.disabled ? " disabled" : ""}></button>`;
  }
}

/** One of a few, side by side: each option says whether it is the chosen one (aria-pressed). */
export class Seg extends Part {
  constructor({ label = "", options = [] } = {}) {
    super();
    if (!label) throw new Error("Seg: needs a label");
    this.label = String(label);
    this.options = Array.isArray(options) ? options : [];
  }

  html() {
    const opts = this.options.map((o) => `<button type="button" class="ui-seg-opt" aria-pressed="${!!o.on}"${Part.extra(o.attrs)}>`
      + `${escapeHtml(o.text ?? "")}${Seg.count(o.count)}</button>`).join("");
    return `<div class="ui-seg" role="group"${Part.attr("aria-label", this.label)}>${opts}</div>`;
  }

  static count(n) {
    return n === "" || n === null || n === undefined ? "" : ` <span class="ui-count">${escapeHtml(n)}</span>`;
  }
}

/** A filter that is on or off. */
export class Pill extends Part {
  constructor({ text = "", count = "", on = false, attrs = "", icon = "", iconOnly = false } = {}) {
    super();
    if (!text) throw new Error("Pill: needs its words");
    Object.assign(this, { text: String(text), count, on: !!on, attrs, icon, iconOnly });
  }

  html() {
    return `<button type="button" class="ui-pill" aria-pressed="${this.on}"${Part.extra(this.attrs)}${this.iconOnly ? Part.attr("aria-label", this.text) : ""}>${this.icon ? CaravanIcon.html(this.icon) + (this.iconOnly ? "" : " ") : ""}${this.iconOnly ? "" : escapeHtml(this.text)}`
      + `${Seg.count(this.count)}</button>`;
  }
}

/** An exception worth a word — autostart, an old server, a start that will not fit. The normal gets none. */
export class Badge extends Part {
  static TONES = ["idle", "good", "busy", "bad", "act"];

  constructor({ tone = "idle", text = "", icon = "", title = "", attrs = "" } = {}) {
    super();
    this.tone = Part.kind(Badge.TONES, tone, "Badge");
    this.icon = icon ? Icon.svg(icon, 14) + " " : "";
    if (!text) throw new Error("Badge: needs its words");
    this.text = String(text);
    this.title = String(title || "");
    this.attrs = attrs;
  }

  html() {
    const tone = this.tone === "idle" ? "" : ` ui-badge--${this.tone}`;
    return `<span class="ui-badge${tone}"${Part.attr("title", this.title)}${Part.extra(this.attrs)}>${this.icon}${escapeHtml(this.text)}</span>`;
  }
}

/**
 * What an object does now, in one line under its name: the tone (good — it works; busy — on its way; idle — it holds nothing;
 * bad — it failed), the title, a second line (HTML: it may carry a live figure) and the one main button (HTML). `inline`: the
 * same said in the line of a head beside the object's name (variant В of a machine's page), with no frame of its own. `titleHtml`:
 * the title's own markup, where a part of its words needs an element (the name a machine's head cuts, issue #97) — the caller
 * escapes it; the title is still required, and it is what the markup says.
 */
export class Band extends Part {
  static TONES = ["good", "busy", "idle", "bad"];

  constructor({ tone = "idle", title = "", titleHtml = "", sub = "", action = "", attrs = "", inline = false } = {}) {
    super();
    this.tone = Part.kind(Band.TONES, tone, "Band");
    if (!title) throw new Error("Band: needs a title");
    Object.assign(this, { title: String(title), titleHtml: String(titleHtml || ""), sub: String(sub || ""), action: String(action || ""), attrs,
                          inline: !!inline });
  }

  html() {
    const tone = `${this.tone === "idle" ? "" : ` ui-band--${this.tone}`}${this.inline ? " ui-band--inline" : ""}`;
    return `<div class="ui-band${tone}" role="status"${Part.extra(this.attrs)}><span class="ui-band-dot" aria-hidden="true"></span>`
      + `<div class="ui-band-text"><strong class="ui-band-title">${this.titleHtml || escapeHtml(this.title)}</strong>`
      + `${this.sub ? `<span class="ui-band-sub">${this.sub}</span>` : ""}</div>${this.action}</div>`;
  }
}

/**
 * A row of any list: its state (HTML — a switch, a dot), its name over one line of facts, its figure on the right with an
 * exception under it, and a tail (HTML — a badge, a button). `open`: the attributes of the name when the name opens the
 * object (it is a button then, labelled by `label`); `live` tints a row whose object works now. `cols` sets the columns
 * for a list whose rows carry other parts. `valueTitle` says the figure in more words than the row holds: it belongs to
 * the figure alone, so the row's own `attrs title` — the object's note — stays what it is (issue #255). `factsTip` is the whole line of facts for a
 * tip, where the line may be cut short by the row's width.
 */
export class Row extends Part {
  static NOTES = ["", "busy", "bad", "act"];

  constructor({ state = "", title = "", facts = "", factsTip = "", dots = "", noteIcon = "", comments = "", value = "", valueTitle = "", note = "", noteTone = "", tail = "", live = false, open = "",
                label = "", attrs = "", cols = "" } = {}) {
    super();
    if (!title) throw new Error("Row: needs a title");
    this.noteTone = Part.kind(Row.NOTES, noteTone, "Row note");
    if (open && !label) throw new Error("Row: a name that opens needs a label");
    Object.assign(this, { state: String(state || ""), title: String(title), facts: String(facts || ""), factsTip: String(factsTip || ""), value: String(value ?? ""),
                          valueTitle: String(valueTitle || ""), dots, noteIcon, comments,
                          note: String(note || ""), tail: String(tail || ""), live: !!live, open: String(open || ""),
                          label: String(label || ""), attrs, cols: String(cols || "") });
  }

  html() {
    // A normal comment count ends the line. A read failure leads it and also supplies the tip.
    const at = this.factsTip ? 0 : this.facts.length - this.comments.length;
    const facts = this.comments ? escapeHtml(this.facts.slice(0, at)) + Icon.svg("comment") + " " + escapeHtml(this.facts.slice(at)) : escapeHtml(this.facts);
    const inner = `<span class="ui-row-title">${escapeHtml(this.title)}</span>`
      + `${this.facts ? `<span class="ui-row-facts"${Part.attr("title", this.factsTip)}>${facts}</span>` : ""}`;
    const name = this.open
      ? `<button type="button" class="ui-row-name"${Part.attr("aria-label", this.label)} ${this.open}>${inner}</button>`
      : `<div class="ui-row-name">${inner}</div>`;
    const note = this.note ? `<span class="ui-row-note${this.noteTone ? ` ui-row-note--${this.noteTone}` : ""}">${this.noteIcon ? Icon.svg(this.noteIcon) + " " : ""}${escapeHtml(this.note)}</span>` : "";
    const value = this.value ? `<span class="ui-row-value"${Part.attr("title", this.valueTitle)}>${this.dots}${escapeHtml(this.value)}</span>` : "";
    return `<div class="ui-row${this.live ? " ui-row--live" : ""}"${this.cols ? Part.attr("style", `--ui-row-cols: ${this.cols}`) : ""}`
      + `${Part.extra(this.attrs)}><div class="ui-row-state">${this.state}</div>${name}`
      + `<div class="ui-row-figure">${value}${note}</div><div class="ui-row-tail">${this.tail}</div></div>`;
  }
}

/**
 * How full a card, the RAM or a disk is, and who holds it. `parts`: [{value, series 1–6 | kind "other" | "service" | "estimate" |
 * "estimate-cache", title}] in the meter's own unit — a colour per cell, hatching for the other processes, a cell's own colour hatched
 * for its RAM that is not its weights (issue #175), dashes for an estimate ("this is where it would go"), paler dashes for the cache and
 * buffers of one (1.3.635: the owner asked to see where
 * the model is and where its cache). The segments never add up past the whole. While the total is not known there is no bar: an empty bar would
 * read as a free card; the caller says why in the foot.
 */
export class Meter extends Part {
  static KINDS = ["other", "service", "estimate", "estimate-cache", "copy"];

  constructor({ label = "", side = "", value = "", unit = "", total = null, parts = [], foot = "", tile = true, attrs = "" } = {}) {
    super();
    if (!label) throw new Error("Meter: needs a label");
    Object.assign(this, { label: String(label), side: String(side || ""), value: String(value ?? ""), unit: String(unit || ""),
                          total: Number(total), parts: Array.isArray(parts) ? parts : [], foot: String(foot || ""), tile: !!tile, attrs });
  }

  /** The parts as shares of the total, in percent, cut where they would pass it — the rule a meter and a lane draw by; null
   *  while the total is not known. Each also carries `share`, the words of what it is of the whole (CardFigures.share, the one rounding of
   *  the page: «34%», «<1%») — of the part as it is drawn, cut where it would pass the whole, so that no part says more than 100% of a lane it
   *  fills only in part. A part only comes here with a value above 0 and a total above 0, so `share` is always a number said: there is no
   *  whole to leave unsaid once there is a bar. */
  static cut(total, parts) {
    if (!(Number(total) > 0)) return null;
    let left = 100;
    const out = [];
    for (const part of Array.isArray(parts) ? parts : []) {
      const v = Number(part?.value);
      if (!(v > 0) || left <= 0) continue;
      const width = Math.min(left, (v / Number(total)) * 100);
      left -= width;
      out.push({ part, width: Math.round(width * 100) / 100, share: CardFigures.share(width, 100) });
    }
    return out;
  }

  /** A part's looks, as the suffixes of its class: hatched or dashed by its kind, and the colour of its series (1–6). A plain piece of
   *  the first series names no colour — that colour is the part's own — while a hatched or dashed one names it even for the first:
   *  its own colour is the accent or the hatch, and an estimate is dashed AND in the colour of the assembly it stands for (issue #185),
   *  so a lane says whose memory a plan is before that cell holds any. A part that names no series is nobody's: hatched or dashed only. */
  static looks(p, part) {
    const kind = p.kind ? [`--${Part.kind(Meter.KINDS, p.kind, `${part} part`)}`] : [];
    if (!p.series) return kind;
    const s = Number(p.series);
    if (!(Number.isInteger(s) && s >= 1 && s <= 6)) throw new Error(`${part} part: no series "${p.series}" (1–6)`);
    return kind.length || s > 1 ? [...kind, `--s${s}`] : [];
  }

  /** The classes a part's look gives it: the part's own, then one per look. */
  static classes(base, p, part) {
    return [base, ...Meter.looks(p, part).map((look) => base + look)].join(" ");
  }

  /** The segments, in percent of the total, cut where they would pass it; null while the total is not known. */
  segments() {
    const cut = Meter.cut(this.total, this.parts);
    if (cut === null) return null;
    return cut.map(({ part, width }) => {
      return { cls: Meter.classes("ui-meter-seg", part, "Meter"), width, title: String(part.title || "") };
    });
  }

  html() {
    const segs = this.segments();
    const figure = this.value
      ? `<div class="ui-meter-figure"><span class="ui-meter-value">${escapeHtml(this.value)}</span>`
        + `${this.unit ? `<span class="ui-meter-unit">${escapeHtml(this.unit)}</span>` : ""}</div>` : "";
    const bar = segs === null ? ""
      : `<div class="ui-meter-bar" role="img"${Part.attr("aria-label", [this.label, this.value, this.unit].filter(Boolean).join(" "))}>`
        + `${segs.map((s) => `<span class="${s.cls}" style="width: ${s.width}%"${Part.attr("title", s.title)}></span>`).join("")}</div>`;
    return `<div class="ui-meter${this.tile ? " ui-tile" : ""}"${Part.extra(this.attrs)}><div class="ui-meter-head">`
      + `<span class="ui-meter-label">${escapeHtml(this.label)}</span>${this.side ? `<span class="ui-meter-side">${escapeHtml(this.side)}</span>` : ""}`
      + `</div>${figure}${bar}${this.foot ? `<span class="ui-meter-foot">${escapeHtml(this.foot)}</span>` : ""}</div>`;
  }
}

/**
 * A lane of a memory map (variant В of a machine's page, the owner's choice of 2026-10-25): a card or the RAM as one wide bar,
 * each holder a block of its share — a cell in its colour, its name and figure inside while the block is wide enough to carry
 * them, a button when choosing it means something (`pick`: the attributes it is bound by; `on`: the chosen one); the other
 * processes hatched; an estimate dashed ("this is where it would go"), its cache in paler dashes — and, at the right of its
 * head, how much is free. The
 * shares and looks are the meter's (Meter.cut, Meter.looks). While the total is not known there is no bar: an empty one would read
 * as a free card; the foot says why.
 */
export class Lane extends Part {
  static KINDS = Meter.KINDS;
  /** The share of the lane, in percent, a block needs to carry its words: a narrower one says them in its hover only. */
  static WIDE = 12;
  /** On a rack: the share of the row, in percent, a block needs for its figure, for the figure's number alone, for the word of other
   *  processes, and for its figure with its share of the lane after it («42.0 GB · 34%»). Below that it says them in its hover only: on the
   *  owner's machine "system" read "sy…", and the handle covered a figure's end. `share` is the figure's room (22% held a figure of about
   *  8 characters) grown to the 15 characters of «≈48.8 GB · 100%», about 40%: a block that has less would cut the end of its words with
   *  an ellipsis, and «34%» cut to «3…» reads as another number. The blocks' room is not taken from the bar to make it fit. */
  static ROOM = { figure: 22, short: 12, word: 16, share: 40 };

  /**
   * On a rack (the memory map of a machine: `rack` given, machine-head.js MachineRack) the lane is one thin row of a column of lanes: its
   * name, how much is free, its bar, and the lines that sew one cell's pieces together. What lies on it is said once for the whole rack,
   * by the list beside it (RackLegend), and block by block in the hover.
   * @param rack {bar, slots}: the share of the row this bar takes, in percent (rack-scale.js; `ui-lane--short` for one shorter than its
   *   row); how many lines run down between the lanes
   * @param links [{slot, up, down, here, from, owner, shown, series|kind}]: the line of a cell whose pieces lie on several lanes: it comes from
   *   above and goes on below, and where it has a piece here it leaves the bar at `from` percent of it, where the bar's free part starts.
   *   Only the lines of what is planned, chosen (`shown`) or under the pointer are drawn: all of them at once were a thicket
   * @param grips [{at, on, title, attrs}]: a handle at `at` percent of the bar: `on` it holds a piece, else it can be given one
   * @param metrics [{word, cls, attrs, valAttrs, sparkAttrs}]: the device's own figures at the end of the row, a cell per column of the
   *   rack; no `word` and no `valAttrs` leaves that cell empty (the RAM has no power)
   * @param pic HTML: what stands before its label, a picture of the device
   * @param labelSeries a theme series for the device's caption, or null for its usual colour
   * @param badge text of a badge under the device, or empty for none
   * @param freeTitle the hover of how much is free: its words whole where the room has them short (machine-head.js LaneRoom)
   * @param overlay HTML above the bar, with a live update anchor even while empty; null for lanes with no overlay
   * @param under HTML under the bar, out of what the bar cuts off, with the same anchor; it takes no room of the lane; null for none
   * @param say {tone, words, title, star, drop, attrs} — one word over the lane's figures on a rack, which step back under it (machine-head.js
   *   MachineRack: whether a part of a model carried may lie on the lane, issue #504): `tone` "ok", "here" or "no", `star` where the caravan
   *   advises it, `attrs` the caller's own; null for none
   */
  constructor({ label = "", side = "", free = "", freeTitle = "", total = null, blocks = [], foot = "", attrs = "", rack = null, links = [], grips = [], metrics = [],
                pic = "", overlay = null, under = null, labelSeries = null, badge = "", say = null } = {}) {
    super();
    if (!label) throw new Error("Lane: needs a label");
    Object.assign(this, { label: String(label), side: String(side || ""), free: String(free || ""), freeTitle: String(freeTitle || ""), total: Number(total), pic: String(pic || ""),
                          blocks: Array.isArray(blocks) ? blocks : [], foot: String(foot || ""), attrs, rack, overlay, under,
                          labelSeries, badge: String(badge || ""), say: say && say.words ? say : null,
                          links: Array.isArray(links) ? links : [], grips: Array.isArray(grips) ? grips : [], metrics: Array.isArray(metrics) ? metrics : [] });
  }

  /** The key of a lane's word for a live reader: what it says, its tone, its ★ and the ring under the pointer; "" for a lane that says none. */
  static sayKey({ say } = {}) {
    return say && say.words ? JSON.stringify([say.tone || "", say.words, !!say.star, say.drop || ""]) : "";
  }

  /** The word over a lane's figures (`say`): its tone, the caravan's ★ before it, its whole words in the hover. */
  static sayHtml(say) {
    const tone = ["ok", "here", "no"].includes(say.tone) ? say.tone : "no";
    const star = say.star ? `<span class="ui-lane-say-star" aria-hidden="true">${CaravanIcon.html("favorite")}</span>` : "";
    return `<span class="ui-lane-say ui-lane-say--${tone}"${Part.attr("title", say.title || say.words)}${Part.attr("data-lane-say-key", Lane.sayKey({ say }))}`
      + `${Part.extra(say.attrs)}>${star}<span class="ui-lane-say-words">${escapeHtml(say.words)}</span></span>`;
  }

  /** A rack may supply a caption with the part name and size. Keep the share in the hover when the row is narrow. */
  static inner(part, width, bar = null, share = "") {
    if (part.amount) return `<strong>${escapeHtml(part.caption || "")}</strong><span>${escapeHtml(part.amount)}</span>`;
    if (bar === null) {
      return width >= Lane.WIDE && (part.name || part.figure)
        ? `${part.name ? `<strong>${escapeHtml(part.name)}</strong>` : ""}${part.figure ? `<span>${escapeHtml(part.figure)}</span>` : ""}` : "";
    }
    const room = (width * Number(bar)) / 100;
    if (part.kind === "other") return room >= Lane.ROOM.word && part.short ? `<strong>${escapeHtml(part.short)}</strong>` : "";
    const whole = share && part.figure && room >= Lane.ROOM.share ? `${part.figure} · ${share}` : part.figure;
    const said = room >= Lane.ROOM.figure ? whole : room >= Lane.ROOM.short ? part.short : "";
    return said ? `<span>${escapeHtml(said)}</span>` : "";
  }

  /** What a block says in its hover: the words its caller gave it, and on a line of their own what share of the lane it is (`share`, the
   *  words Meter.cut gives it) — a bare «34%», for the lane it lies on is the one it is read on. Every block says it, wide or narrow: a hover
   *  says the whole of what the block says, and the face carries the share only where it has the room. A block whose caller gave no words
   *  says the share alone. */
  static hover(part, share = "") {
    return [String(part.title || ""), share].filter(Boolean).join("\n");
  }

  /** How many requests a block's cell answers now, as its `data-calls` says it (the drops that run along the block, machine-head.js): a whole
   *  number above 0, else "" — no attribute, for a cell that answers none and for one nobody said. */
  static calls(part) {
    const n = Number(part?.calls);
    return Number.isInteger(n) && n > 0 ? String(n) : "";
  }

  /** A block drawn: its look, `is-on` while its owner is chosen, `is-loading` while it is a piece of a cell on its way (a start that holds
   *  memory already, machine-head.js MachineMap.loading — issue #98), `is-freeing` while it is what a cell being stopped still holds
   *  (machine-head.js MachineMap.held, cell-stop.js — issue #124). */
  static block({ part, width, share = "" }, bar = null) {
    const cls = `${Meter.classes("ui-lane-blk", part, "Lane")}${part.on ? " is-on" : ""}${part.loading ? " is-loading" : ""}${part.freeing ? " is-freeing" : ""}`;
    const words = Lane.inner(part, width, bar, share);
    const style = ` style="width: ${width}%"` + (part.tone ? Part.attr("data-disk-tone", part.tone) : "");
    const title = Lane.hover(part, share);
    const owner = part.owner ? Part.attr("data-lane-owner", part.owner) : "";
    if (part.pick) {
      return `<button type="button" class="${cls}"${style} aria-pressed="${!!part.on}"${Part.attr("aria-label", title)}`
        + `${Part.attr("title", title)}${owner}${Part.attr("data-calls", Lane.calls(part))}${Part.extra(part.pick)}>${words}</button>`;
    }
    return `<span class="${cls}"${style}${Part.attr("title", title)}${owner}>${words}</span>`;
  }

  /** A line's own classes and owner: one for its piece between the lanes and for where it leaves the bar. */
  static lineAttrs(link, cls, states = "") {
    return `class="${cls} ${Meter.classes("ui-lane-c", link, "Lane link")}${link.shown ? " is-shown" : ""}${states}"${link.owner ? Part.attr("data-lane-owner", link.owner) : ""}`;
  }

  /** A piece of a cell's line between the lanes, and where it leaves the bar. */
  static link(link) {
    return `<i ${Lane.lineAttrs(link, "ui-lane-link", `${link.up ? " is-up" : ""}${link.down ? " is-down" : ""}${link.here ? " is-here" : ""}`)} style="--lane-slot: ${Number(link.slot) || 0}"></i>`;
  }

  static lead(link) {
    return `<i ${Lane.lineAttrs(link, "ui-lane-lead")} style="--lane-slot: ${Number(link.slot) || 0}; --lane-from: ${Number(link.from) || 0}"></i>`;
  }

  /** A handle on the bar: a button of its own, moved by the pointer or the arrow keys (its caller binds it by `attrs`). */
  static grip(grip) {
    return `<button type="button" class="ui-lane-grip${grip.on ? " is-on" : ""}" style="--lane-grip: ${Number(grip.at) || 0}"`
      + `${Part.attr("title", grip.title)}${Part.attr("aria-label", grip.title)}${Part.extra(grip.attrs)}></button>`;
  }

  /** A figure of the row: its value and its little chart, which the monitor's tick fills (charts.js). */
  static metric(metric) {
    if (!metric.valAttrs) return '<span class="ui-lane-metric"></span>';
    return `<span class="ui-lane-metric${metric.cls ? ` ${metric.cls}` : ""}"${Part.extra(metric.attrs)}><span class="ui-lane-metric-val"${Part.extra(metric.valAttrs)}>${escapeHtml(metric.word ?? "")}</span>`
      + `<span class="ui-lane-metric-spark"${Part.extra(metric.sparkAttrs)}></span></span>`;
  }

  /** The heads of the rack's columns: on the rack's grid, the tracks every lane stands on (ui.css `.ui-lanes`), so that they stand over the
   *  figures, and a head wider than its figures widens its column instead of running into the next (issue #129). */
  static heads(words) {
    return `<div class="ui-lane-heads"><div class="ui-lane-metrics">${words.map((word) => `<span class="ui-lane-metric">${escapeHtml(word)}</span>`).join("")}</div></div>`;
  }

  /** One head over all the figures' columns: what the word over each lane's figures says (`say`) — one word, so no column widens for it. */
  static wholeHead(word) {
    return `<div class="ui-lane-heads"><div class="ui-lane-metrics"><span class="ui-lane-metric ui-lane-metric--whole">${escapeHtml(word)}</span></div></div>`;
  }

  /** A lane that stays on the page takes the length of its bar (`rack.bar`): `html` says the same of a lane drawn anew. */
  static resize(el, bar) {
    el.style?.setProperty?.("--lane-bar", `${bar}%`);
    el.classList?.toggle?.("ui-lane--short", bar < 100);
  }

  /** The caption's key for a live reader that keeps the lane while its blocks stay the same. */
  static captionKey({ labelSeries, badge }) {
    return labelSeries || badge ? JSON.stringify([labelSeries ?? null, badge || ""]) : "";
  }

  html() {
    const cut = Meter.cut(this.total, this.blocks);
    const share = this.rack ? Number(this.rack.bar ?? 100) : null;
    const overlay = this.overlay === null ? "" : `<div class="ui-lane-overlay" aria-hidden="true">${this.overlay}</div>`;
    const bar = cut === null ? "" : `<div class="ui-lane-bar">${overlay}${cut.map((b) => Lane.block(b, share)).join("")}</div>`;
    const name = `${this.pic}<span class="ui-lane-label">${escapeHtml(this.label)}</span>`
      + `${this.rack?.side ? `<span class="rack-device">${this.rack.side}</span>` : this.side ? `<span class="ui-lane-side"${this.rack ? Part.attr("title", this.side) : ""}>${escapeHtml(this.side)}</span>` : ""}`;
    const labelLook = this.labelSeries ? ` ${Meter.classes("ui-lane-c", { series: this.labelSeries }, "Lane caption")}` : "";
    const head = `<div class="ui-lane-head${labelLook}"${Part.attr("data-lane-caption-key", Lane.captionKey(this))}>${name}`;
    const free = this.free ? `<span class="ui-lane-free"${Part.attr("title", this.freeTitle)}>${escapeHtml(this.free)}</span>` : "";
    const foot = this.footHtml();
    if (!this.rack) return `<div class="ui-lane"${Part.extra(this.attrs)}>${head}${free}</div>${bar}${foot}</div>`;
    const leads = cut === null ? "" : this.links.filter((l) => l.here).map((l) => Lane.lead(l)).join("");
    const under = this.under === null || cut === null ? "" : `<div class="ui-lane-under" aria-hidden="true">${this.under}</div>`;
    const style = `--lane-bar: ${share}%; --lane-slots: ${Number(this.rack.slots) || 0}`;
    return `<div class="ui-lane ui-lane--rack${share < 100 ? " ui-lane--short" : ""}${this.blocks.some(part => part.inspected) ? " rack-inspected" : ""}${this.say ? " has-say" : ""}" style="${style}"${Part.extra(this.attrs)}>${head}</div>${free}`
      + `<div class="ui-lane-line">${bar}${under}${leads}${cut === null ? "" : this.grips.map((g) => Lane.grip(g)).join("")}</div>${foot}`
      + `<div class="ui-lane-spine">${this.links.map((l) => Lane.link(l)).join("")}</div>`
      + `${this.metrics.length ? `<div class="ui-lane-metrics">${this.metrics.map((m) => Lane.metric(m)).join("")}</div>` : ""}`
      + (this.rack.facts ? `<div class="rack-facts">${this.rack.facts}</div>` : "")
      + `${this.say ? Lane.sayHtml(this.say) : ""}</div>`;
  }

  footHtml() {
    const words = this.foot ? `<span class="ui-lane-foot">${escapeHtml(this.foot)}</span>` : "";
    if (!this.badge) return words;
    const badge = new Badge({ text: this.badge }).html();
    return `<div class="ui-lane-foot ui-lane-foot--marked">${badge}${words}</div>`;
  }
}

/**
 * The list beside a rack of lanes (the owner's choice П3, 2026-11-02: the names beside each lane read as a heap, and one model on four
 * cards was said four times): each holder once, what it holds in all and where. A row of a cell is a button that chooses it; `owner` ties
 * a row to its blocks and its line, so that a pointer on either lights the other (lane-light.js).
 *
 * A row may open (the owner's choice Б, 2026-11-08): `more` is what it says and does opened, drawn under it over the page — its item is the
 * place the open part stands in, so nothing under the list moves — shown while `open`, its button saying so (aria-expanded); a row that stands
 * (`idle`) wears a hollow dot. A row whose cell answers a request now (`call`: {on, words, hint}, the owner's pick B of 2026-11-08) has the ring
 * of a cable's dot round its dot and a line under it, drawn for every row that may answer and shown while it does, so both come up and go down in
 * place (`hint`: the hover's words, `callAttrs`: its marks). Rows may be gathered under a caption, `{caption: {key, title, words, toggle, attrs}}`: a `toggle` caption is a
 * button that folds the rows it heads (they say `hidden`). Every item carries its key (`data-legend-key`), so a list written again in place
 * keeps the element of each row and its open part's buttons (machine-head.js MachineHeadLive).
 *
 * A row's figure carries its unit and stands right after its name (issue #92, the owner: «GB рядом со своими числами»): there is no head of a
 * column over the figures, which stood at the far right of the names it belonged to.
 *
 * A row may wear a mark between its dot and its name (`mark`: {glyph, title, neutral, attrs}, issue #156: the engine its assembly runs on): a
 * picture with its words in the hover, quiet where it is `neutral`. The dot before it keeps saying the row's state, and the line under the row
 * starts under the name all the same. After its figure a row may say a moment, quiet (`when`: {words, title, attrs}, issue #158: when a stopped
 * assembly last stopped), its whole words in the hover.
 *
 * A caller may put items of its own in the list (issue #455: the machine's on-demand groups, each a section of the list after its own groups):
 * `{key, html}` is its own markup, one element, standing for no row — a section's head, its foot, a press; and a row may carry its own line under
 * it (`under`, HTML: what an assembly of a group does now). `itemCls` and `itemAttrs` are the item's own classes and marks, which draw a section
 * that its items make together. An item of the caller's markup carries its sum (`data-legend-sum`): the list written again in place leaves it
 * alone while its markup is the same, so a field typed in it or a menu open in it is not written away by the rows around it moving.
 */
export class RackLegend extends Part {
  /**
   * @param rows [{key, name, figure, owner, title, series|kind, idle, on, pick, attrs, mark, when, more, moreAttrs, open, hidden, itemAttrs, itemCls,
   *   call, callAttrs, callInName, under, nameHtml, grip, carried} | {caption, hidden} | {key, note}: words that stand for a group with no
   *   row, as `empty` does for the whole list | {key, html, itemCls, itemAttrs}: the caller's own markup].
   *   `callInName`: the on-demand member whose name slot already carries the call. `grip` ({title}): the row may be carried by its grip.
   *   `carried`: the row is being carried now, and stands where it was, faint.
   * @param empty what it says when nothing holds anything
   * @param attrs the caller's own attributes of the list
   */
  constructor({ rows = [], empty = "", attrs = "" } = {}) {
    super();
    Object.assign(this, { rows: Array.isArray(rows) ? rows : [], empty: String(empty || ""), attrs });
  }

  /** The key an item stands under: its own, else its caption's, its cell's or its holder's name. */
  static keyOf(row) {
    if (row.key) return String(row.key);
    if (row.caption) return `group:${row.caption.key}`;
    return row.owner ? `cell:${row.owner}` : `other:${row.name}`;
  }

  /** A row's look, as its classes: a colour of its series or its kind, or the hollow look of a cell that stands. */
  static lookOf(row) {
    if (row.idle) return "is-idle";
    return Meter.classes("ui-lane-c", row, "Legend row");
  }

  /** The mark between a row's dot and its name, or nothing for a row that wears none. */
  static mark(row) {
    const mark = row.mark;
    if (!mark) return "";
    return `<span class="ui-legend-mark${mark.neutral ? " is-neutral" : ""}" role="img"${Part.attr("title", mark.title)}${Part.attr("aria-label", mark.title)}`
      + `${Part.extra(mark.attrs)}>${mark.html || escapeHtml(mark.glyph || "")}</span>`;
  }

  /** The moment after a row's figure, or nothing for a row that says none. */
  static when(row) {
    const when = row.when;
    if (!when) return "";
    return `<span class="ui-legend-when"${Part.attr("title", when.title)}${Part.extra(when.attrs)}>${escapeHtml(when.words || "")}</span>`;
  }

  /** The grip of a row that may be carried somewhere a pointer is the only way to (issue #456: into an on-demand group and out of it), or
   *  nothing: a picture with its words in the hover. A finger takes the row by it in any direction (ui.css `touch-action: none`), where the
   *  rest of the row lets a finger that moves up or down scroll the list. */
  static grip(row) {
    const grip = row.grip;
    if (!grip) return "";
    return `<span class="ui-legend-grip" aria-hidden="true"${Part.attr("title", grip.title)}>${CaravanIcon.html("grip")}</span>`;
  }

  static row(row) {
    const opens = row.more !== undefined;
    const calling = !!row.call?.on;
    const filling = row.fill != null;
    const cls = `ui-legend-row ${RackLegend.lookOf(row)}${row.on ? " is-on" : ""}${calling ? " is-calling" : ""}${filling ? " is-filling" : ""}`
      + `${row.carried ? " is-carried" : ""}`;
    const fill = filling ? ` style="--fill: ${Math.max(0, Math.min(100, Number(row.fill) || 0))}%"` : "";
    const words = `${RackLegend.grip(row)}<span class="ui-lane-dot" aria-hidden="true"></span>${RackLegend.mark(row)}`
      + `<strong class="ui-legend-name">${row.nameHtml ?? escapeHtml(row.name || "")}</strong>`
      + `<span class="ui-legend-figure">${escapeHtml(row.figure || "")}</span>${RackLegend.when(row)}<span class="ui-legend-chev" aria-hidden="true"></span>`;
    const owner = row.owner ? Part.attr("data-lane-owner", row.owner) : "";
    return row.pick
      ? `<button type="button" class="${cls}" aria-pressed="${!!row.on}"${opens ? ` aria-expanded="${!!row.open}"` : ""}${Part.attr("title", row.title)}${owner}${fill}${Part.extra(row.pick)}`
        + `${calling ? ' data-t-state="calling"' : ""}>${words}</button>`
      : `<div class="${cls}"${Part.attr("title", row.title)}${owner}${fill}${Part.extra(row.attrs)}>${words}</div>`;
  }

  /** A caption over a group of rows: a model's name and words, or a button that folds the rows under it. */
  static caption(caption) {
    const words = `${caption.title ? `<b>${escapeHtml(caption.title)}</b>` : ""}<span>${escapeHtml(caption.words || "")}</span>`;
    return caption.toggle !== undefined
      ? `<button type="button" class="ui-legend-cap" aria-expanded="${!!caption.toggle}"${Part.extra(caption.attrs)}><span class="ui-legend-fold" aria-hidden="true"></span>${words}</button>`
      : `<div class="ui-legend-cap"${Part.extra(caption.attrs)}>${words}</div>`;
  }

  /** The line under a row whose cell answers a request now: how many requests, how many wait, what stage the answer is in and how fast it
   *  moves there (`call.words`, and `call.hint` spells out in the hover whatever the line writes short); drawn for every row that may answer and
   *  shown while it does (`call.on`), so it comes up and goes down in place. */
  static call(row) {
    const on = !!row.call?.on;
    return `<div class="ui-legend-call ${RackLegend.lookOf(row)}${row.mark ? " has-mark" : ""}${on ? " is-on" : ""}" aria-hidden="${!on}"`
      + `${Part.attr("title", row.call?.hint)}${Part.extra(row.callAttrs)}>${escapeHtml(row.call?.words || "")}</div>`;
  }

  /** What a row says and does opened, under it: drawn always, shown while the row is open. */
  static more(row) {
    return `<div class="ui-legend-more ${RackLegend.lookOf(row)}"${Part.extra(row.moreAttrs)}${row.open ? "" : " hidden"}>${row.more}</div>`;
  }

  /** What an item shows of itself, its open part apart: the row, the caption, the words of a group with no row, or the caller's own markup. */
  static head(row) {
    if (row.html !== undefined) return String(row.html);
    if (row.caption) return RackLegend.caption(row.caption);
    return row.note !== undefined ? `<p class="ui-legend-empty">${escapeHtml(row.note)}</p>` : RackLegend.row(row);
  }

  /** Whether an item is a row of data: no caption, no words for a group, no markup of the caller's — the one kind with a line under it. */
  static plain(row) {
    return !row.caption && row.note === undefined && row.html === undefined;
  }

  /** The sum of an item of the caller's markup (FNV-1a over its text, in base 36): what the list's live patch compares to leave it alone. */
  static sum(html) {
    let hash = 0x811c9dc5;
    const text = String(html ?? "");
    for (let i = 0; i < text.length; i += 1) {
      hash ^= text.charCodeAt(i);
      hash = Math.imul(hash, 0x01000193) >>> 0;
    }
    return hash.toString(36);
  }

  static item(row) {
    const plain = RackLegend.plain(row);
    const body = `${RackLegend.head(row)}${plain && row.under ? String(row.under) : ""}`
      + `${plain && row.call !== undefined && !row.callInName ? RackLegend.call(row) : ""}`
      + `${plain && row.more !== undefined ? RackLegend.more(row) : ""}`;
    const sum = row.html !== undefined ? ` data-legend-sum="${RackLegend.sum(row.html)}"` : "";
    return `<div class="ui-legend-item${row.itemCls ? ` ${escapeHtml(row.itemCls)}` : ""}${row.open ? " is-open" : ""}" data-legend-key="${escapeHtml(RackLegend.keyOf(row))}"`
      + `${sum}${Part.extra(row.itemAttrs)}${row.hidden ? " hidden" : ""}>${body}</div>`;
  }

  html() {
    const body = this.rows.length ? this.rows.map((row) => RackLegend.item(row)).join("")
      : `<p class="ui-legend-empty">${escapeHtml(this.empty)}</p>`;
    return `<div class="ui-legend"${Part.extra(this.attrs)}>${body}</div>`;
  }
}

/** The tabs of a window or a page section; the chosen one says so (aria-selected). `cls`: the frame's own place for them. A tab may carry
 *  `sub`, a second line of smaller words under its text. */
export class Tabs extends Part {
  constructor({ label = "", tabs = [], cls = "" } = {}) {
    super();
    if (!label) throw new Error("Tabs: needs a label");
    Object.assign(this, { label: String(label), tabs: Array.isArray(tabs) ? tabs : [], cls: String(cls || "") });
  }

  html() {
    const tabs = this.tabs.map((t) => `<button type="button" role="tab" class="ui-tab" aria-selected="${!!t.on}"${Part.extra(t.attrs)}>`
      + `${t.icon ? Icon.svg(t.icon) : ""}${t.sub ? `<span class="ui-tab-two"><span>${escapeHtml(t.text ?? "")}</span><small class="ui-tab-sub">${escapeHtml(t.sub)}</small></span>` : escapeHtml(t.text ?? "")}${t.countIcon ? `<span class="ui-tab-count">${Icon.svg(t.countIcon)}</span>` : t.count === "" || t.count === null || t.count === undefined ? "" : `<span class="ui-tab-count">${escapeHtml(t.count)}</span>`}`
      + `</button>`).join("");
    return `<div class="ui-tabs${this.cls ? ` ${this.cls}` : ""}" role="tablist"${Part.attr("aria-label", this.label)}>${tabs}</div>`;
  }
}

/**
 * A strip: parts in one row that scrolls sideways (issue #115, the owner: «в одну строку, а не в 3. Пусть прокрутка будет»). Nothing in it
 * wraps, so it is as high whatever its words say; what does not fit is reached by scrolling it, and an edge fades while more lies past it
 * (ui.css). `key` names it on its page (`data-ui-strip`): a drawing of the page puts it back where it was scrolled (machine-head.js
 * MachinePanes), and the mouse wheel turns it sideways (ui-strips.js). `body`: the HTML it holds; `cls`: the caller's own place for it.
 */
export class Strip extends Part {
  constructor({ key = "", body = "", cls = "", attrs = "" } = {}) {
    super();
    if (!key) throw new Error("Strip: needs a key");
    Object.assign(this, { key: String(key), body: String(body ?? ""), cls: String(cls || ""), attrs });
  }

  html() {
    return `<div class="ui-strip${this.cls ? ` ${this.cls}` : ""}"${Part.attr("data-ui-strip", this.key)}${Part.extra(this.attrs)}>${this.body}</div>`;
  }
}

/** An object's address that copies itself: the caller binds the copy by `attrs`. */
export class Addr extends Part {
  constructor({ text = "", label = "", attrs = "" } = {}) {
    super();
    if (!text) throw new Error("Addr: needs the address");
    Object.assign(this, { text: String(text), label: String(label || ""), attrs });
  }

  html() {
    return `<button type="button" class="ui-addr"${Part.attr("title", this.label)}${Part.extra(this.attrs)}>`
      + `<span>${escapeHtml(this.text)}</span>${Icon.svg("copy", 12)}</button>`;
  }
}

/**
 * The "⋯" of an object: a button that opens what else can be done with it — what is rare, and what cannot be undone and asks first (in red, `danger`).
 * `items`: [{text, attrs, label, title, detail, danger, disabled, href, mark}], "-" for a line between groups; an item carries the attributes the board's
 * listeners already bind by; `href` makes it a link, `mark` is the markup of its icon. `toggle`: more attributes of the button. `over`: the list stands over
 * the page, where no room that scrolls cuts it (#748). ui-menus.js (UiMenus) opens and closes it: its button, Escape, a click outside it, an item chosen.
 */
export class Menu extends Part {
  constructor({ label = "", items = [], attrs = "", toggle = "", open = false, over = false, note = "", error = "" } = {}) {
    super();
    if (!label) throw new Error("Menu: needs a label");
    this.items = (Array.isArray(items) ? items : []).map((item) => {
      if (item === "-") return item;
      if (!item || !item.text) throw new Error("Menu item: needs its words");
      return item;
    });
    Object.assign(this, { label: String(label), attrs, toggle, open, over, note, error });
  }

  html() {
    const toggle = new Button({ kind: "icon", icon: "more", label: this.label, attrs: `data-ui-menu-toggle aria-haspopup="menu" aria-expanded="${!!this.open}"${Part.extra(this.toggle)}` });
    return `<div class="ui-menu"${Part.extra(this.attrs)}>${toggle.html()}`
      + `<div class="ui-menu-list" role="menu"${Part.attr("aria-label", this.label)}${this.over ? ' popover="manual"' : ""}${this.open ? "" : " hidden"}>${this.contentHtml()}</div></div>`;
  }

  /** The contents without the toggle and visibility, so a live list can compare what the menu offers. */
  contentHtml() {
    const items = this.items.map((item) => (item === "-" ? '<div class="ui-menu-sep" role="separator"></div>'
      : `<${item.href ? `a href="${escapeHtml(item.href)}"` : 'button type="button"'} role="menuitem" class="ui-menu-item${item.danger ? " ui-menu-item--danger" : ""}${item.detail ? " ui-menu-item--detailed" : ""}"`
        + `${Part.attr("aria-label", item.label)}${Part.attr("aria-description", item.detail)}${Part.attr("title", item.title)}${Part.extra(item.attrs)}${item.disabled ? " disabled" : ""}>`
        + `${item.mark ? `<span aria-hidden="true">${item.mark}</span> ` : ""}${escapeHtml(item.text)}${item.detail ? `<small>${escapeHtml(item.detail)}</small>` : ""}</${item.href ? "a" : "button"}>`)).join("");
    const note = this.note ? `<p class="ui-menu-note">${escapeHtml(this.note)}</p>` : "";
    const error = this.error ? `<p class="ui-menu-note ui-menu-note--error" role="alert">${escapeHtml(this.error)}</p>` : "";
    return error + items + note;
  }
}

/**
 * The window frame: the passport (title, facts, an address, tools), the band, the tabs, the body and the foot that says what
 * is not applied. A machine's page, a cell's window, an engine and the new cell's steps are this frame. `band`, `tabs`,
 * `body`, `foot`, `addr`, `tools`: HTML from the other parts. `foot`: null for a frame with no foot; "" for its slot, empty
 * while nothing is pending. `kind`: a window's frame, or a page's own head — the same passport and band, without a window's
 * edge, the name the page's heading (`<h1>`). A page's head is one line (issue #117): where the line is short of room its name
 * and its facts are cut, so they say themselves whole in their hover. A window's head wraps instead and says nothing twice.
 * `mark`: the object's glyph before its name (an engine's icon, issue #227), hidden from a screen reader — the name says it;
 * `about`: HTML said of the object under its name (an engine's notes). Neither is drawn while it is empty.
 */
export class Frame extends Part {
  static TAGS = ["section", "div", "article"];
  static KINDS = ["window", "page"];

  constructor({ title = "", facts = "", addr = "", tools = "", band = "", tabs = "", body = "", foot = null, label = "", attrs = "", tag = "section",
                kind = "window", mark = "", markHtml = "", about = "" } = {}) {
    super();
    if (!title) throw new Error("Frame: needs a title");
    this.tag = Part.kind(Frame.TAGS, tag, "Frame tag");
    this.kind = Part.kind(Frame.KINDS, kind, "Frame");
    Object.assign(this, { title: String(title), facts: String(facts || ""), addr: String(addr || ""), tools: String(tools || ""),
                          band: String(band || ""), tabs: String(tabs || ""), body: String(body ?? ""), foot: foot === null ? null : String(foot),
                          label: String(label || ""), attrs, mark: String(mark || ""), markHtml, about: String(about || "") });
  }

  html() {
    const page = this.kind === "page";
    const name = page ? "h1" : "strong";
    const whole = (words) => (page ? Part.attr("title", words) : "");
    const mark = this.mark || this.markHtml ? `<span class="ui-win-mark" aria-hidden="true">${this.markHtml || escapeHtml(this.mark)}</span>` : "";
    const about = this.about ? `<div class="ui-win-about">${this.about}</div>` : "";
    return `<${this.tag} class="ui-win${page ? " ui-win--page" : ""}"${Part.attr("aria-label", this.label)}${Part.extra(this.attrs)}>`
      + `<div class="ui-win-head"><div class="ui-win-id"><div class="ui-win-title-row">${mark}<${name} class="ui-win-title"${whole(this.title)}>${escapeHtml(this.title)}</${name}>`
      + `${this.facts ? `<span class="ui-win-facts"${whole(this.facts)}>${escapeHtml(this.facts)}</span>` : ""}</div>${this.addr}${about}</div>${this.tools}</div>`
      + `${this.band ? `<div class="ui-win-band">${this.band}</div>` : ""}${this.tabs}`
      + `${this.body ? `<div class="ui-win-body">${this.body}</div>` : ""}`
      + `${this.foot === null ? "" : `<div class="ui-win-foot">${this.foot}</div>`}</${this.tag}>`;
  }
}
