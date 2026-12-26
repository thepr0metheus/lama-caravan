import { CaravanIcon } from "./caravan-icons.js";
// /hardware?host=… — what a machine is made of and how fast its parts are linked (issue #109; the owner's choice «А + пути из Б»): the board of
// its parts, a panel that says all of one part or link, and under them the paths a model takes. The facts are the scout's reading through the
// controller (GET /api/fleet/hardware); what a machine cannot tell — a slot's name, what a disk or a module is sold to do — an admin writes beside
// a part (POST /api/fleet/hardware/note), and the figures take it. «Замерить» has the machine measure its own links while it is quiet (POST
// /api/fleet/hardware/measure); the page follows the steps and the figures it found stand beside the worked-out ones. A part dragged onto
// another shows the route between them and its speed (#118, 2А). The page opens with nothing chosen, and an empty spot on the board, Esc or
// the route's ✕ goes back to nothing chosen: nothing has to be chosen to look at the board.
import { HardwareArrayPanel } from "./hardware-array.js";
import { HardwareBoard } from "./hardware-board.js";
import { HardwareChipFacts } from "./hardware-chip.js";
import { HardwareFacts } from "./hardware-facts.js";
import { HardwareAdvice, HardwarePaths, HardwareRoute } from "./hardware-paths.js";
import { HardwareSlotScheme, HardwareSlots } from "./hardware-slots.js";
import { HardwareSpeeds } from "./hardware-speeds.js";
import { HeaderMachines } from "./header-machines.js";
import { HeaderFit } from "./header-fit.js";
import { applyLanguage, applyTheme, initLanguage, lang, onLangChange, setupLangSelect, t } from "./i18n.js";
import { Dating } from "./i18n-data.js";
import { api, escapeHtml, fillVersionChipFromHealth, markPageState, refusalSaid } from "./utils.js";

export class HardwarePage {
  /** Where a figure comes from: the key of its words. */
  static SOURCES = { seen: "hardwareSourceSeen", table: "hardwareSourceTable", hand: "hardwareSourceHand", measured: "hardwareSourceMeasured",
                     unknown: "hardwareSourceUnknown" };
  /** The words of a step's state. */
  static STEP_STATES = { waiting: "hardwareStepWaiting", running: "hardwareStepRunning", done: "hardwareStepDone", skipped: "hardwareStepSkipped" };
  /** How often a measurement under way is looked at, and for how long at most: its steps take some 20 s. */
  static FOLLOW_MS = 1000;
  static FOLLOW_MOST = 180;
  /** How far a press on a part moves before it is a drag, px; a press that moves less is a click. */
  static DRAG_PX = 6;
  /** The click a drag ends with comes this soon after it, ms: it is no choice, the drag already drew its route. */
  static AFTER_DRAG_MS = 400;

  constructor(doc, get = api, wait = (ms) => new Promise((done) => setTimeout(done, ms))) {
    this.doc = doc;
    this.get = get;
    this.wait = wait;
    // The measurement this page asked for or follows: null, or `{state: asking | running | done | refused, steps, words}`.
    this.run = null;
    this.host = new URLSearchParams(doc.defaultView?.location?.search || "").get("host") || "";
    // asking | read | silent (the scout does not tell) | failed
    this.state = "asking";
    this.answer = null;
    this.facts = null;
    // The slot each card and NVMe disk sits in, worked out with the facts (HardwareSlots).
    this.slots = null;
    this.role = "";
    // The chosen part or link: "" — nothing chosen — until the admin clicks one.
    this.chosen = "";
    // The route kept on the board, `{from, to}`, or null; a press that may become a drag, `{from, x, y}`; a drag under way, `{from, over, at}`.
    this.route = null;
    this.press = null;
    this.drag = null;
    this.draggedAt = -Infinity;
    this.editing = "";
    this.error = "";
  }

  admin() { return this.role === "admin"; }

  async load() {
    if (!this.host) { this.state = "failed"; this.error = t("hardwareNoHost"); this.paint(); return; }
    try {
      const [answer, me] = await Promise.all([this.get(`/api/fleet/hardware?hostId=${encodeURIComponent(this.host)}`), this.get("/api/auth/me")]);
      this.role = !me?.enabled ? "admin" : me.authenticated ? me.role : "";
      this.take(answer);
    } catch (error) { this.state = "failed"; this.error = error.message; }
    this.paint();
  }

  /** The page in the language just chosen. The parts' and the links' words are made when the answer is read: the answer is read again, or
   *  the page would paint its frame in the new language and its board in the old one. */
  relabel() {
    if (this.answer) this.take(this.answer);
    this.paint();
  }

  take(answer) {
    this.answer = answer;
    this.facts = HardwareChipFacts.of(answer);
    this.slots = new HardwareSlots(this.facts);
    this.state = this.facts.isRead() ? "read" : "silent";
  }

  /** The chosen part or link: a node, an edge, or nothing (nothing chosen, or a choice the new reading no longer has). */
  chosenThing() {
    return this.facts?.node(this.chosen) || this.facts?.edges.find((edge) => edge.id === this.chosen) || null;
  }

  paint() {
    const root = this.doc.getElementById("hardwareRoot");
    if (!root) return;
    const back = this.host ? `<a class="hw-back" href="/machine?host=${encodeURIComponent(this.host)}" data-t="hardware-back">${CaravanIcon.html("back")} ${escapeHtml(this.host)}</a>` : "";
    if (this.state === "asking") { root.innerHTML = `${back}<p class="hw-wait">${escapeHtml(t("hardwareReading"))}</p>`; return; }
    if (this.state === "failed") { root.innerHTML = `${back}<p class="hw-said" data-t="hardware-error">${escapeHtml(this.error)}</p>`; return; }
    if (this.state === "silent") {
      root.innerHTML = `${back}<p class="hw-said" data-t="hardware-silent">${t("hardwareScoutSilent", { error: this.facts.error() }, true)}</p>`;
      return;
    }
    if (this.chosen && !this.chosenThing()) this.chosen = "";
    const advice = new HardwareAdvice(this.facts).list();
    const flagged = new Map(advice.filter((each) => each.edge).map((each) => [each.edge, each.title]));
    const route = this.shownRoute();
    const drag = this.drag ? { from: this.drag.from, at: this.drag.at } : null;
    const board = new HardwareBoard(this.facts, { chosen: this.chosen, flagged, route, drag, slots: this.slots.placed });
    root.innerHTML = `${back}${this.headHtml()}${this.measureHtml()}<div class="hw-layout"><div class="hw-board-wrap">${board.html()}</div>`
      + `<aside class="hw-panel" data-t="hardware-panel" aria-live="polite">${this.panelHtml(advice, route)}</aside></div>`
      + `<h2 class="hw-section">${escapeHtml(t("hardwarePathsTitle"))}</h2><p class="hw-paths-note">${escapeHtml(t("hardwarePathsNote"))}</p>`
      + `<div class="hw-paths" data-t="hardware-paths">${this.pathsHtml()}</div>`;
    const input = root.querySelector?.(".hw-note-form input");
    if (input) input.focus();
  }

  headHtml() {
    const taken = Number(this.facts.hardware.takenAt) > 0 ? Dating.of(lang).dateTime(this.facts.hardware.takenAt) : "";
    const legend = Object.keys(HardwarePage.SOURCES).map((source) => HardwarePage.chip(source)).join("");
    return `<div class="hw-head"><h2 class="hw-host">${escapeHtml(this.host)}</h2>`
      + `<span class="hw-taken">${escapeHtml(taken ? t("hardwareTaken", { at: taken }) : "")}</span>`
      + `<span class="hw-legend">${escapeHtml(t("hardwareLegend"))} ${legend}</span>`
      + `<span class="hw-legend hw-legend-flag" data-t="hardware-legend-flag"><b class="hw-legend-bang" aria-hidden="true">!</b>${escapeHtml(t("hardwareLegendFlag"))}</span>`
      + `<span class="hw-legend hw-legend-route" data-t="hardware-legend-route"><b aria-hidden="true">${CaravanIcon.html("path")}</b>${escapeHtml(t("hardwareLegendRoute"))}</span>`
      + `${this.measureButton()}</div>`;
  }

  /** The route the board shows: the one a drag is over, else the one kept; null when there is none, or when its parts are gone from the reading. */
  shownRoute() {
    const ends = this.drag ? (this.drag.over ? [this.drag.from, this.drag.over] : null) : this.route ? [this.route.from, this.route.to] : null;
    const route = ends ? new HardwareRoute(this.facts).between(...ends) : null;
    if (!route && !this.drag) this.route = null;
    return route;
  }

  /** «Замерить», an admin's: a measurement loads the machine for some seconds. Off while one runs. */
  measureButton() {
    if (!this.admin()) return "";
    const busy = this.run?.state === "asking" || this.run?.state === "running";
    const words = t(busy ? "hardwareMeasuring" : this.run?.state === "done" ? "hardwareMeasureAgain" : "hardwareMeasure");
    return `<button type="button" class="hw-measure-button" data-measure data-t="hardware-measure-start"${busy ? " disabled" : ""}>${escapeHtml(words)}</button>`;
  }

  /** The steps of the measurement under way or just ended, each with its state and what it found or why it found nothing. */
  measureHtml() {
    if (!this.run) return "";
    const foot = { asking: t("hardwareMeasureAsking"), running: t("hardwareMeasureRunning"), done: t("hardwareMeasureDone"),
                   refused: t("hardwareMeasureRefused", { error: this.run.words }) }[this.run.state];
    const rows = (this.run.steps || []).map((step) => {
      const state = HardwarePage.STEP_STATES[step.state] ? step.state : "waiting";
      const found = step.state !== "done" || !(step.gbs > 0) ? step.reason || ""
        : step.kind === "card" ? t("hardwareMeasureCardGot", { gbs: HardwareSpeeds.said(step.gbs), back: HardwareSpeeds.said(step.fromCardGbs) || "?" })
          : `→ ${t("hardwareGbs", { n: HardwareSpeeds.said(step.gbs) })}`;
      return `<div class="hw-measure-row" data-t="hardware-measure-step" data-t-state="${escapeHtml(state)}"><span class="hw-step hw-step-${escapeHtml(state)}">`
        + `${escapeHtml(t(HardwarePage.STEP_STATES[state]))}</span><span>${escapeHtml(this.stepWords(step))}</span><span class="hw-found">${escapeHtml(found)}</span></div>`;
    }).join("");
    return `<div class="hw-measure" data-t="hardware-measure" data-t-state="${escapeHtml(this.run.state)}" aria-live="polite">${rows}<p class="hw-measure-foot">${escapeHtml(foot)}</p></div>`;
  }

  /** A step in words: the part it reads, by the name the board gives it. */
  stepWords(step) {
    const seconds = Number(step.seconds) || "?";
    if (step.kind === "memory") return t("hardwareMeasureMemory", { threads: step.threads || "?", seconds });
    if (step.kind === "network") return t("hardwareMeasureNetwork", { seconds }) + (step.interface ? ` · ${t("hardwareMeasureVia", { card: step.interface })}` : "");
    if (step.kind === "card") {
      const card = this.facts?.nodes.find((each) => each.role === "card" && each.address === step.target);
      return t("hardwareMeasureCard", { part: card?.title || step.name || step.target || "", seconds });
    }
    const node = this.facts?.nodes.find((each) => (each.array?.name || each.disk) === step.target);
    const part = node?.title || step.target || "";
    return step.fileBytes > 0 ? t("hardwareMeasureDisk", { part, mount: step.mount || "", size: HardwareFacts.size(step.fileBytes), seconds })
      : t("hardwareMeasureDiskBare", { part, mount: step.mount || "" });
  }

  /** Asks the machine to measure itself and follows the steps to their end. A machine that refuses says why; one that measures already, at
   *  another's word, is followed as if this page had asked. */
  async measure() {
    this.run = { state: "asking", steps: [], words: "" };
    this.paint();
    try {
      const said = await this.get("/api/fleet/hardware/measure", { method: "POST", body: { hostId: this.host } });
      this.run = { state: "running", steps: said?.measure?.steps || [], words: "" };
    } catch (error) {
      const now = await this.followed();
      if (now?.measure?.state !== "running") {
        this.run = { state: "refused", steps: [], words: error.message };
        this.paint();
        return;
      }
      this.run = { state: "running", steps: now.measure.steps || [], words: "" };
    }
    this.paint();
    for (let look = 0; look < HardwarePage.FOLLOW_MOST && this.run.state === "running"; look += 1) {
      await this.wait(HardwarePage.FOLLOW_MS);
      const now = await this.followed();
      if (!now?.measure || now.measure.ok === false) {
        this.run = { state: "refused", steps: this.run.steps, words: refusalSaid(now?.measure) || t("hardwareMeasureLost") };
      } else if (now.measure.state === "done") {
        this.run = { state: "done", steps: now.measure.steps || [], words: "" };
        this.take({ ...this.answer, measures: now.kept || {} });
      } else {
        this.run.steps = now.measure.steps || this.run.steps;
      }
      this.paint();
    }
    if (this.run.state === "running") {
      this.run = { state: "refused", steps: this.run.steps, words: t("hardwareMeasureLost") };
      this.paint();
    }
  }

  /** The measurement where it stands, or null when the controller could not say. */
  async followed() {
    try { return await this.get(`/api/fleet/hardware/measure?hostId=${encodeURIComponent(this.host)}`); } catch { return null; }
  }

  static chip(source) {
    const key = HardwarePage.SOURCES[source] || HardwarePage.SOURCES.unknown;
    return `<span class="hw-chip hw-chip-${escapeHtml(source in HardwarePage.SOURCES ? source : "unknown")}">${escapeHtml(t(key))}</span>`;
  }

  rowsHtml(rows) {
    return `<div class="hw-rows">${rows.map(([key, words]) => `<span>${escapeHtml(key)}</span><span>${escapeHtml(words || "")}</span>`).join("")}</div>`;
  }

  panelHtml(advice, route = null) {
    if (this.drag) {
      return route ? `${this.routeHtml(route, false)}<p class="hw-route-how">${escapeHtml(t("hardwareRouteRelease"))}</p>`
        : `<p class="hw-route-how" data-t="hardware-route-drag">${escapeHtml(t("hardwareRouteDrag"))}</p>`;
    }
    if (route) return this.routeHtml(route, true);
    const thing = this.chosenThing();
    if (!thing) {
      return `<div class="hw-nothing" data-t="hardware-nothing"><h3>${escapeHtml(t("hardwareNothingChosen"))}</h3>`
        + `<p>${escapeHtml(t("hardwareNothingChosenHow"))}</p></div>`;
    }
    if (thing.from) {
      const [one, other] = [this.facts.node(thing.from), this.facts.node(thing.to)];
      const hints = advice.filter((each) => each.edge === thing.id);
      return `<h3>${escapeHtml(`${one?.title || ""} ↔ ${other?.title || ""}`)}</h3><p class="hw-sub-line">${escapeHtml(thing.words)} ${HardwarePage.chip(thing.source)}</p>`
        + hints.map((hint) => HardwarePage.hintHtml(hint)).join("") + this.rowsHtml(thing.rows);
    }
    const hints = advice.filter((each) => each.node === thing.id);
    // An array says its speed with a bar for each disk, and its disks as rows that choose them (issue #118): a panel of its own.
    if (thing.role === "array") return new HardwareArrayPanel(this.facts, thing, HardwarePage.chip).html(hints.map((hint) => HardwarePage.hintHtml(hint)).join(""));
    const facts = (thing.facts || []).map((fact) => `<li>${escapeHtml(fact.words)} ${HardwarePage.chip(fact.source)}</li>`).join("");
    const links = this.facts.edgesOf(thing.id).map((edge) => {
      const other = this.facts.node(edge.from === thing.id ? edge.to : edge.from);
      const speed = edge.gbs ? t("hardwareGbs", { n: HardwareSpeeds.said(edge.gbs) }) : edge.kind === "array" ? "" : t("hardwareNotKnown");
      return `<button type="button" class="hw-link-row" data-edge="${escapeHtml(edge.id)}" data-t="hardware-panel-link" data-t-id="${escapeHtml(edge.id)}">`
        + `<span class="hw-link-head"><b>${escapeHtml(other?.title || "")}</b><span>${escapeHtml(speed)}</span></span>${edge.rows.length ? this.rowsHtml(edge.rows) : ""}</button>`;
    }).join("");
    // The board's second line is often a fact itself (a processor's cores, a network card's link, «Type: LPDDR4, Hynix»): the panel says it
    // once, in the facts.
    const echoed = Boolean(thing.sub) && (thing.facts || []).some((fact) => String(fact.words || "").includes(thing.sub));
    const sub = thing.sub && !echoed ? `<p class="hw-sub-line">${escapeHtml(thing.sub)}</p>` : "";
    return `<h3>${escapeHtml(thing.title)}</h3>${sub}${hints.map((hint) => HardwarePage.hintHtml(hint)).join("")}`
      + `<ul class="hw-facts">${facts}</ul>${this.notesHtml(thing)}${links ? `<div class="hw-links">${links}</div>` : ""}`;
  }

  /** A route between two parts: its speed and narrowest hop (or what is not known on it), its hops, what its speed means. A kept route has its
   *  ✕ and says how else to take it away; the one a drag is over has neither. */
  routeHtml(route, kept) {
    const speed = route.gbs ? `≈${t("hardwareGbs", { n: HardwareSpeeds.said(route.gbs) })}` : t("hardwareNotKnown");
    const why = !route.gbs ? route.effect : route.narrowest >= 0 ? t("hardwareRouteNarrowest", { hop: route.hops[route.narrowest].name }) : "";
    const clear = kept ? `<button type="button" class="hw-route-clear" data-route-clear data-t="hardware-route-clear" aria-label="${escapeHtml(t("hardwareRouteClear"))}"`
      + ` title="${escapeHtml(t("hardwareRouteClear"))}">${CaravanIcon.html("close")}</button>` : "";
    return `<div class="hw-route" data-t="hardware-route" data-t-state="${route.gbs ? "known" : "unknown"}"><div class="hw-route-head"><h3>${escapeHtml(route.title)}</h3>${clear}</div>`
      + `<div class="hw-result"><b>${escapeHtml(speed)}</b><span>${escapeHtml(why)}</span></div><div class="hw-hops">${HardwarePage.hopsHtml(route)}</div>`
      + (route.gbs && route.effect ? `<p class="hw-route-how">${escapeHtml(route.effect)}</p>` : "")
      + (kept ? `<p class="hw-route-how">${t("hardwareRouteClearHow", {}, true)}</p>` : "") + "</div>";
  }

  /** A path's hops in a row: its narrowest framed, one not known dashed, a measured one marked. */
  static hopsHtml(path) {
    return path.hops.map((hop, at) => `<span class="hw-hop${at === path.narrowest ? " hw-narrow" : ""}${hop.gbs > 0 ? "" : " hw-unknown"}">`
      + `${escapeHtml(hop.name)} <em>${escapeHtml(hop.gbs > 0 ? HardwareSpeeds.said(hop.gbs) : t("hardwareNotKnown"))}</em>`
      + `${hop.source === "measured" ? ` ${HardwarePage.chip("measured")}` : ""}</span>`).join(`<span class="hw-arrow" aria-hidden="true">${CaravanIcon.html("next")}</span>`);
  }

  static hintHtml(hint) {
    return `<div class="hw-hint" data-t="hardware-hint" data-t-id="${escapeHtml(hint.id)}"><b>${escapeHtml(hint.title)}</b><span>${escapeHtml(hint.text)}</span></div>`;
  }

  /** The fields an admin may write beside the part, each with what is written or "not known"; a viewer reads them. The slot of a part on a
   *  board the reference knows is chosen on a schematic of the board's slots (issue #118); on any other board it is written, and the row says
   *  why. */
  notesHtml(node) {
    if (!node.editable?.length) return "";
    return `<div class="hw-notes">${node.editable.map((field) => {
      const id = `${field.key}|${field.field}`;
      const value = this.facts.note(field.key)[field.field];
      const written = value === undefined || value === null || value === "" ? "" : String(value);
      const form = this.editing === id && this.admin() ? this.noteFormHtml(field, id, written) : "";
      if (field.socket && this.slots.knows(node.id)) {
        return new HardwareSlotScheme(this.slots, node.id, { admin: this.admin(), label: field.label, form, chip: HardwarePage.chip }).html();
      }
      const unknown = field.socket && !this.slots.board
        ? `<p class="hw-slot-unknown" data-t="hardware-slot-unknown-board">${escapeHtml(this.slots.unknownWords())}</p>` : "";
      if (form) return form + unknown;
      const shown = written ? `${escapeHtml(written)} ${HardwarePage.chip("hand")}` : HardwarePage.chip("unknown");
      const edit = this.admin() ? `<button type="button" class="hw-note-edit" data-note-edit="${escapeHtml(id)}" data-t="hardware-note-edit">${CaravanIcon.html("edit")} ${escapeHtml(t(written ? "hardwareNoteChange" : "hardwareNoteWrite"))}</button>` : "";
      return `<div class="hw-note"><span>${escapeHtml(field.label)}</span><span>${shown}${edit}</span></div>${unknown}`;
    }).join("")}${this.noteError ? `<p class="hw-said">${escapeHtml(this.noteError)}</p>` : ""}</div>`;
  }

  /** The form that writes one field beside a part: a note's own, or a slot the schematic has not («other — write it»). */
  noteFormHtml(field, id, written) {
    return `<form class="hw-note-form" data-note-form="${escapeHtml(id)}"><label>${escapeHtml(field.label)}<input id="hwNote" name="value" value="${escapeHtml(written)}" autocomplete="off" data-t="hardware-note-input"></label>`
      + `<button type="submit" data-t="hardware-note-save">${escapeHtml(t("hardwareNoteSave"))}</button><button type="button" data-note-cancel data-t="hardware-note-cancel">${escapeHtml(t("cancel"))}</button></form>`;
  }

  pathsHtml() {
    return new HardwarePaths(this.facts).list().map((path) => {
      const hops = HardwarePage.hopsHtml(path);
      const speed = path.gbs ? `≈${t("hardwareGbs", { n: HardwareSpeeds.said(path.gbs) })}` : t("hardwareNotKnown");
      return `<article class="hw-path" data-t="hardware-path" data-t-id="${escapeHtml(path.key)}"><h4>${escapeHtml(path.title)}</h4>`
        + `<div class="hw-hops">${hops}</div><div class="hw-result"><b>${escapeHtml(speed)}</b><span>${escapeHtml(path.effect)}</span></div></article>`;
    }).join("");
  }

  async saveNote(id, value) {
    const [key, field] = id.split("|");
    try {
      const said = await this.get("/api/fleet/hardware/note", { method: "POST", body: { hostId: this.host, part: key, field, value } });
      this.take({ ...this.answer, notes: said.notes });
      this.editing = ""; this.noteError = "";
    } catch (error) { this.noteError = t("hardwareNoteFailed", { error: error.message }); }
    this.paint();
  }

  /** Back to nothing chosen: no part, no link, no route, no drag. */
  clear() {
    this.chosen = ""; this.route = null; this.editing = ""; this.press = null; this.drag = null;
    this.paint();
  }

  /** A press on a part that can end a route: it becomes a drag once the pointer moves DRAG_PX; one that does not move stays a click. */
  pressed(event) {
    if (this.state !== "read" || event.button > 0) return;
    const id = event.target?.closest?.("[data-node]")?.dataset?.node;
    if (id && HardwareRoute.endpoint(this.facts.node(id))) this.press = { from: id, x: event.clientX, y: event.clientY };
  }

  /** The pointer moving: a press far enough becomes a drag; the part under the pointer, when it can end a route, shows the route to it. The
   *  board is drawn again only when that part changes; in between only the line follows the pointer. */
  dragged(event) {
    if (!this.press) return;
    const starting = !this.drag;
    if (starting) {
      if (Math.hypot(event.clientX - this.press.x, event.clientY - this.press.y) < HardwarePage.DRAG_PX) return;
      this.drag = { from: this.press.from, over: "", at: null };
      this.chosen = ""; this.editing = "";
    }
    this.drag.at = this.boardPoint(event);
    // What is under the pointer, asked of the page: a touch keeps sending its moves to the part it started on.
    const under = this.doc.elementFromPoint?.(event.clientX, event.clientY) || event.target;
    const id = under?.closest?.("[data-node]")?.dataset?.node || "";
    const over = id && id !== this.drag.from && HardwareRoute.endpoint(this.facts.node(id)) ? id : "";
    if (starting || over !== this.drag.over) { this.drag.over = over; this.paint(); return; }
    const line = this.doc.getElementById("hwDragLine");
    if (line && this.drag.at) { line.setAttribute("x2", this.drag.at[0]); line.setAttribute("y2", this.drag.at[1]); }
  }

  /** The pointer let go: a drag over a part keeps the route to it; one over nothing leaves nothing chosen. */
  released(event) {
    const drag = this.drag;
    this.press = null;
    if (!drag) return;
    this.drag = null;
    this.draggedAt = event.timeStamp ?? 0;
    if (drag.over) this.route = { from: drag.from, to: drag.over };
    this.paint();
  }

  /** Where the pointer is on the board, in the board's own units; null where the page has no screen to measure it on. */
  boardPoint(event) {
    const svg = this.doc.querySelector?.(".hw-board");
    const matrix = svg?.getScreenCTM?.();
    if (!matrix || !svg.createSVGPoint) return null;
    const point = svg.createSVGPoint();
    point.x = event.clientX; point.y = event.clientY;
    const at = point.matrixTransform(matrix.inverse());
    return [Math.round(at.x), Math.round(at.y)];
  }

  bind() {
    this.bindSlots();
    this.doc.addEventListener("click", (event) => {
      const target = event.target;
      if (!target?.closest) return;
      if ((event.timeStamp ?? 0) - this.draggedAt < HardwarePage.AFTER_DRAG_MS) return;
      if (target.closest("[data-measure]")) { if (this.run?.state !== "asking" && this.run?.state !== "running") this.measure(); return; }
      const edit = target.closest("[data-note-edit]");
      if (edit) { this.editing = edit.dataset.noteEdit; this.noteError = ""; this.paint(); return; }
      if (target.closest("[data-note-cancel]")) { this.editing = ""; this.paint(); return; }
      if (target.closest("[data-route-clear]")) { this.route = null; this.paint(); return; }
      const thing = target.closest("[data-node], [data-edge]");
      if (thing && this.state === "read") { this.chosen = thing.dataset.node || thing.dataset.edge; this.route = null; this.editing = ""; this.paint(); return; }
      if (target.closest(".hw-board") && this.state === "read" && (this.chosen || this.route)) this.clear();
    });
    this.doc.addEventListener("pointerdown", (event) => this.pressed(event));
    this.doc.addEventListener("pointermove", (event) => this.dragged(event));
    this.doc.addEventListener("pointerup", (event) => this.released(event));
    this.doc.addEventListener("pointercancel", () => { if (this.drag) this.clear(); else this.press = null; });
    this.doc.addEventListener("submit", (event) => {
      const form = event.target?.closest?.("[data-note-form]");
      if (!form) return;
      event.preventDefault();
      this.saveNote(form.dataset.noteForm, form.querySelector("input")?.value ?? "");
    });
    this.doc.addEventListener("keydown", (event) => {
      if (event.key === "Escape") {
        // Esc in a field being written is the field's; on the page it goes back to nothing chosen.
        if (event.target?.closest?.("input, textarea, select")) return;
        if (this.chosen || this.route || this.drag || this.press) this.clear();
        return;
      }
      if (event.key !== "Enter" && event.key !== " ") return;
      const node = event.target?.closest?.("[data-node]");
      if (!node || node.tagName !== "g") return;
      event.preventDefault();
      this.chosen = node.dataset.node; this.route = null; this.paint();
    });
  }

  /** The schematic of a part's slots: a slot that fits, clicked or pressed, is saved as the part's note and «remove» takes the note away (an
   *  admin's); the slot under the pointer or the keyboard is said in the status line, changed in place: a repaint would lose the pointer. */
  bindSlots() {
    this.doc.addEventListener("click", (event) => {
      const pick = event.target?.closest?.("[data-slot-pick]");
      if (pick && this.admin()) { this.saveNote(pick.dataset.slotNote, pick.dataset.slotPick); return; }
      const clear = event.target?.closest?.("[data-slot-clear]");
      if (clear && this.admin()) this.saveNote(clear.dataset.slotClear, "");
    });
    this.doc.addEventListener("keydown", (event) => {
      const pick = (event.key === "Enter" || event.key === " ") && event.target?.closest?.("[data-slot-pick]");
      if (!pick || !this.admin()) return;
      event.preventDefault();
      this.saveNote(pick.dataset.slotNote, pick.dataset.slotPick);
    });
    for (const kind of ["mouseover", "focusin"]) this.doc.addEventListener(kind, (event) => this.sayHoveredSlot(event.target));
  }

  /** Says the slot under `target` in the status line of the part's schematic; over the schematic but off its slots, how to choose one. */
  sayHoveredSlot(target) {
    const scheme = target?.closest?.("[data-slot-part]");
    const line = scheme && this.slots ? this.doc.getElementById("hwSlotStatus") : null;
    if (!line) return;
    const slot = target.closest("[data-slot-hover]");
    line.innerHTML = new HardwareSlotScheme(this.slots, scheme.dataset.slotPart, { admin: this.admin() }).statusHtml(slot?.dataset.slotHover || "");
  }
}

// Entry point only; all page state belongs to HardwarePage, so a test has a page of its own.
if (typeof document !== "undefined" && document.getElementById?.("hardwareRoot")) {
  document.addEventListener("DOMContentLoaded", async () => {
    await initLanguage(); applyTheme(); applyLanguage(); setupLangSelect(); fillVersionChipFromHealth();
    const page = new HardwarePage(document); page.bind(); onLangChange(() => page.relabel());
    new HeaderMachines({ get: api, words: t }).bind();
    new HeaderFit().start();
    await page.load(); markPageState(page.state === "failed" ? "error" : "ready", page.error || "");
  });
}
