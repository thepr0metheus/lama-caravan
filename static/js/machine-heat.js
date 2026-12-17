import { CaravanIcon } from "./caravan-icons.js";
// The hottest sensor of a machine, in the head of its card on the main board (issue #341). The scout reads the machine's sensors and puts
// them in its report (`nodes[].temperatures`, each `{sensor, part, tempC}`, scout 2.68); the head says ONE of them — the hottest, whatever its
// part — and its hover word lists them all, one line to a sensor.
//
// Each answer is its own word, never one for two (the coordinator's decisions in #341 and #371):
//   - a list with sensors                      → the hottest one: "🌡 76 °C · processor";
//   - an empty list `[]` and the scout's reason → the reason's words (`temperaturesUnread`, #371): "no sensors" only where the scout read
//                                                and found none; a Mac's scout says the system gives its thermometers to root alone;
//   - an empty list and no reason              → "reason not said": a scout from before the reason (2.68–2.70);
//   - no `temperatures`                        → "not reported": the scout says nothing about sensors (before 2.68).
// Why a list is empty is the scout's to say: this page never guesses it from the system's name, the cards or the report's size.
// A machine that has not reported since the controller started has no figure at all and draws nothing (issue #105, as its other figures).
//
// How it is drawn is decided here, once, for the first drawing and for the live patch that writes the head again on every 1.5 s reading of
// /api/topology: the sensors change once a scout report (60 s), so the patch writes the head only when what it would say has changed
// (`data-heat-key`), and a tick that brought nothing new touches no node.
import { t } from "./i18n.js";
import { BOARD_CLOCK } from "./board-clock.js";
import { escapeHtml } from "./utils.js";

/** The page's own numbers (the coordinator's decision, not the controller's): where a part turns yellow and red, how far below it turns back,
 *  and how old a report may be before its figure is shown dim. A part with no row here is never painted (the network chip is warm at rest: 55.5 °C). */
const LIMITS = { processor: [80, 90], card: [80, 90], disk: [50, 55], memory: [55, 65] };
const BACK = 3;           // °C below a limit at which a part comes back from the colour it entered: at the limit itself it would blink
const STALE_AFTER = 90;   // s since the machine's last report; the controller keeps the machine online to 180 s, too long for a degree
const TONES = ["", "warn", "bad"];
/** The scout's reasons for an empty list (`rules::TemperaturesUnread`, `contract/machine_temperatures.json` `unreadWords`), each with its words
 *  and its hover: one vocabulary with the scout's and the controller's, held to the table by the pins. "no-sensors" is the one that is "none". */
const REASONS = {
  "no-sensors": ["nodeHeatNone", "nodeHeatNoneTitle"],
  "no-hwmon": ["nodeHeatNoHwmon", "nodeHeatNoHwmonTitle"],
  "root-only": ["nodeHeatRootOnly", "nodeHeatRootOnlyTitle"],
  "no-reader": ["nodeHeatNoReader", "nodeHeatNoReaderTitle"],
};
const PART_WORDS = {
  processor: "nodeHeatPartProcessor", card: "nodeHeatPartCard", disk: "nodeHeatPartDisk",
  memory: "nodeHeatPartMemory", network: "nodeHeatPartNetwork",
};

/** What colour each sensor of each machine wears now, kept between two drawings — the one thing a reading cannot say by itself: a sensor at 79 °C
 *  is yellow if it was yellow a moment ago and plain if it was not. A machine's entry is made again from each report, so a sensor that left the
 *  report leaves the memory too. */
export class HeatTones {
  constructor() {
    this.held = new Map();   // machine id → Map(sensor → level 0..2)
  }

  /** The levels of `readings` ([{sensor, part, whole}], whole °C) for machine `id`, given the levels it held. The same reading twice gives the
   *  same levels: a drawing and the patch of one tick agree. */
  settle(id, readings) {
    const before = this.held.get(String(id)) || new Map();
    const now = new Map(readings.map((r) => [r.sensor, MachineHeat.level(r.part, r.whole, before.get(r.sensor) || 0)]));
    this.held.set(String(id), now);
    return now;
  }
}

export const HEAT_TONES = new HeatTones();

export class MachineHeat {
  /** @param node a machine of /api/topology; @param age seconds since its last report, or null when it has none (BOARD_CLOCK.since);
   *  @param tones where the colours are held between drawings. The age and the memory are params: a time read inside would make a pin
   *  depend on the hour it is run. */
  constructor(node, { age = null, tones = HEAT_TONES } = {}) {
    this.node = node || {};
    this.age = age;
    this.tones = tones;
    this._readings = null;
  }

  static of(node) {
    return new MachineHeat(node, { age: BOARD_CLOCK.since(node?.lastSeen) });
  }

  /** The level (0 plain, 1 yellow, 2 red) of `whole` °C for `part`, given the level it had (`before`). Entering a level takes its limit; a level
   *  already held lets go only `BACK` below its limit: 80 → 79 → 80 stays yellow all along. */
  static level(part, whole, before = 0) {
    let level = 0;
    (LIMITS[part] || []).forEach((limit, i) => {
      const rank = i + 1;
      if (whole >= (rank <= before ? limit - BACK : limit)) level = rank;
    });
    return level;
  }

  /** The sensors the report lists: the list itself, or null when the report has none (the field is absent or not a list). The one place the
   *  field is read: a second reading could tell an empty list from an absent one another way. */
  listed() {
    return Array.isArray(this.node.temperatures) ? this.node.temperatures : null;
  }

  /** Why the list is empty, in the scout's word, or null where its report says none (a scout before the word). The one place it is read. */
  reason() {
    const said = this.node.temperaturesUnread;
    return typeof said === "string" && Object.hasOwn(REASONS, said) ? said : null;
  }

  /** What the machine's report says: "waiting" (no report since the controller started: no figure), "reading" (sensors), "none" (`[]`, and
   *  the scout read and found none), "unread" (`[]`, and the scout says why it could not read), "unexplained" (`[]` with no reason: a scout
   *  before the reason), "silent" (no list at all). */
  state() {
    if (this.node.waiting) return "waiting";
    if (this.listed() === null) return "silent";
    if (this.readings().length) return "reading";
    const reason = this.reason();
    if (reason === null) return "unexplained";
    return reason === "no-sensors" ? "none" : "unread";
  }

  /** The sensors that can be said — a number and a name — hottest first, each with its whole degree and its level. A sensor with no number is
   *  not a cold one: it is left out, as a sensor with no name is (nothing to call it by). */
  readings() {
    if (this._readings) return this._readings;
    const told = this.listed() || [];
    const usable = told
      .filter((s) => s && s.tempC !== null && s.tempC !== undefined && s.tempC !== "" && Number.isFinite(Number(s.tempC))
        && (String(s.part || "") || String(s.sensor || "")))
      .map((s) => ({ sensor: String(s.sensor || ""), part: String(s.part || ""), tempC: Number(s.tempC), whole: Math.round(Number(s.tempC)) }));
    const levels = this.tones.settle(this.node.id, usable);
    this._readings = usable
      .map((r) => ({ ...r, level: levels.get(r.sensor) || 0 }))
      .sort((a, b) => b.tempC - a.tempC);   // sort is stable: of two as hot, the one the scout named first leads
    return this._readings;
  }

  /** The hottest sensor, or null when there is none to say. */
  hottest() {
    return this.readings()[0] || null;
  }

  /** What a reading is called: its part in words; a part this page has no word for is called by its sensor's short name — the chip's name
   *  up to the "@" (`r8169_0_d00:00@r8169-0-d00:00` doubles one name and does not read in a head; the whole name is in the hover word). */
  label(reading) {
    const key = PART_WORDS[reading.part];
    return key ? t(key) : (reading.sensor.split("@")[0] || reading.part);
  }

  /** The colour of the head: the hottest sensor's level by its part's limits. */
  tone() {
    return TONES[this.hottest()?.level || 0];
  }

  /** The report is older than the figure may be (or says no time at all, which is not fresh either). */
  stale() {
    return this.state() === "reading" && (this.age === null || this.age > STALE_AFTER);
  }

  /** The head's words: the hottest sensor ("🌡 76 °C · processor"), or the word of what the report does not say. */
  words() {
    const state = this.state();
    if (state === "none" || state === "unread") return t(REASONS[this.reason()][0]);
    if (state === "unexplained") return t("nodeHeatUnexplained");
    if (state === "silent") return t("nodeHeatSilent");
    const hot = state === "reading" ? this.hottest() : null;
    return hot ? t("nodeHeatWords", { temp: hot.whole, part: this.label(hot) }) : "";
  }

  /** The hover word: what the head says whole, with every sensor on a line of its own — its part, its whole name, its degree. */
  title() {
    const state = this.state();
    if (state === "none" || state === "unread") return t(REASONS[this.reason()][1]);
    if (state === "unexplained") return t("nodeHeatUnexplainedTitle");
    if (state === "silent") return t("nodeHeatSilentTitle");
    if (state === "waiting") return "";
    const lines = this.readings().map((r) => t("nodeHeatLine", { part: this.label(r), sensor: r.sensor, temp: r.whole }));
    return [t("nodeHeatListTitle"), ...lines, ...(this.stale() ? [t("nodeHeatStale", { s: STALE_AFTER })] : [])].join("\n");
  }

  classes() {
    const state = this.state();
    return ["node-heat", state === "reading" ? "" : "node-heat--quiet", this.tone() && `node-heat--${this.tone()}`,
            this.stale() && "node-heat--stale"].filter(Boolean).join(" ");
  }

  /** Everything the head would say, as one string: the patch writes the head when this differs from what it was last written with. */
  key() {
    return [this.state(), this.words(), this.classes(), this.title()].join("\u0001");
  }

  caption(compact) {
    return compact && this.state() === "reading" ? `${this.hottest().whole} °C` : this.words();
  }

  html({ compact = false } = {}) {
    const waiting = this.state() === "waiting";
    return `<span class="${this.classes()}" data-live-heat data-heat-key="${escapeHtml(this.key())}" data-t="node-heat" data-t-state="${this.state()}"`
      + (compact ? ` data-compact-heat role="img" aria-label="${escapeHtml(this.words())}"` : "")
      + ` title="${escapeHtml(this.title())}"${waiting ? " hidden" : ""}>${waiting ? "" : CaravanIcon.html("temperature") + " "}${escapeHtml(this.caption(compact))}</span>`;
  }

  /** The chip written again in place, under `root` (the machine's card). Nothing is touched while the key stands: the controller's picture comes
   *  every 1.5 s and the scout's report every 60 s. */
  patch(root) {
    const el = root?.querySelector("[data-live-heat]");
    if (!el) return;
    const key = this.key();
    if (el.dataset.heatKey === key) return;
    el.dataset.heatKey = key;
    const compact = el.dataset.compactHeat !== undefined;
    if (compact) el.setAttribute("aria-label", this.words());
    CaravanIcon.paint(el, "temperature", this.caption(compact));
    el.title = this.title();
    el.className = this.classes();
    el.hidden = this.state() === "waiting";
    el.dataset.tState = this.state();
  }
}

/** The reasons this page has words for, for the pins that hold them to the table. */
export const HEAT_REASONS = Object.keys(REASONS);
