import { CaravanIcon } from "./caravan-icons.js";
// The folded line of a board card, the slot that holds the line and the card,
// and the window a cell's card opens in.
import { BOARD_CLOCK } from "./board-clock.js";
import { CardFold } from "./card-fold.js";
import { lang, t } from "./i18n.js";
import { Counting, Dating } from "./i18n-data.js";
import { escapeHtml, formatCtxTokens } from "./utils.js";

/**
 * The window a cell is set to and the most its model was trained for, in tokens: 🪟 set / 🎓 most (the owner, 2026-10-24, for
 * the line: "write the context that is set AND the most the model supports"; 2026-10-26, for a machine's page too).
 * One rule for both, so the line and a cell's row on that page cannot say its context two ways. A window past the training is warned
 * as such — not as stretched: the caravan stretches no window by itself (#651), YaRN is only where the build holds it; a number nobody
 * knows (0) is left out, and with neither there is nothing.
 *
 * The window is one of two facts, and the words say which (issue #134): the window of one request as the running server says it
 * (`served`: its /props n_ctx — llama.cpp's server shares its whole window among its parallel requests), else the window its settings
 * ask for. Until #134 both stood under one «set»: a cell of 5000 for 3 requests read «5k», then «1.8k», under the same word. The
 * Power step's row asks the same (`fact`), so the row of facts, the line and the machine's row say it alike.
 */
export class CellContext {
  constructor(ctx = {}) {
    const whole = (n) => (Number.isFinite(Number(n)) && Number(n) > 0 ? Math.floor(Number(n)) : 0);
    this.set = whole(ctx?.set);
    this.max = whole(ctx?.max);
    this.served = ctx?.served === true && this.set > 0;
  }

  get over() {
    return this.set > 0 && this.max > 0 && this.set > this.max;
  }

  get state() {
    return this.over ? "over" : this.set && this.max ? "both" : this.set ? "set" : "max";
  }

  text() {
    return [this.set ? `${CaravanIcon.html("context-window")} ${formatCtxTokens(this.set)}` : "", this.max ? `${CaravanIcon.html("trained")} ${formatCtxTokens(this.max)}` : ""].filter(Boolean).join(" / ");
  }

  title() {
    return [this.set ? t(this.served ? "cellRowCtxServed" : "cellRowCtxSet", { n: this.set }) : "",
      this.max ? t("cellRowCtxMax", { n: Counting.of(lang).figure(this.max) }) : "", this.over ? t("cellRowCtxOver") : ""]
      .filter(Boolean).join(" · ");
  }

  /** The fact of it in the row of the Power step (stage-parts.js, issue #676): the window of the most the model was trained for. What each of the
   *  two is — a request's window, as its server says it, or the one set — is in the hover, and said to a reader of the screen. */
  fact() {
    const n = formatCtxTokens(this.set);
    return { id: "context", word: t("cwTileContext"), text: !this.set ? t("cwMemUnknown") : this.max ? t("cwFactOf", { n, max: formatCtxTokens(this.max) }) : n,
             said: this.title(), state: this.set ? "known" : "unknown", tone: this.over ? "warn" : "" };
  }

  /** The chip: its class, its testability name and its id — none for the line, which its row names. */
  html({ cls = "fr-ctx", name = "cell-row-ctx", id = "" } = {}) {
    if (!this.set && !this.max) return "";
    return `<span class="${cls}${this.over ? " over" : ""}" data-t="${name}"${id ? ` data-t-id="${escapeHtml(id)}"` : ""}`
      + ` data-t-state="${this.state}" title="${escapeHtml(this.title())}">${this.text()}</span>`;
  }
}

/**
 * A cell folded into one line: what it serves, whether it runs.
 *
 * The card computes every fact once — the name the runner reports, the memory
 * chip, the start button's attributes — and hands them over; nothing here
 * re-derives them, so the line and the card cannot disagree about a cell.
 *
 * The line is the cell's by its id (`cellId`): its test hook and its address in
 * the DOM (data-cell-id, which the live patch finds it by). It names no port: a
 * cell holds one only while it runs, leased by its scout at the start (Papyrus
 * caravan-scout-port-lease), and the line used to lead with ":22011".
 */
export class CellRow {
  /** The runner of a cell whose model runs inside an engine, fit to name a
   *  class (engine-ollama) — "" for any other word. */
  static launcher(id) {
    return /^[a-z][a-z0-9-]*$/.test(String(id || "")) ? String(id) : "";
  }

  constructor(f = {}) {
    this.cellId = String(f.cellId || "");
    this.host = String(f.host || "");
    this.name = String(f.name || "");
    this.title = String(f.title || f.name || "");
    // "running", "parked" (configured, stopped) or "reserved" (no model yet).
    this.state = f.state === "running" || f.state === "reserved" ? f.state : "parked";
    this.cpu = !!f.cpu;
    // The runner of a cell whose model runs inside an engine (ollama,
    // lmstudio): the line wears its launcher's colour. "" for the caravan's own.
    this.engine = CellRow.launcher(f.engine);
    this.chip = f.chip || "";          // the card's own memory/device chip, as built
    this.launch = f.launch || "";      // the card's ▶ attributes, empty when it cannot start
    this.stop = f.stop || "";          // the card's ⏹ attributes, empty when it cannot stop
    this.why = String(f.why || "");    // what flipping the switch does now, or why it cannot
    this.warn = !!f.warn;
    // What the ⚠ is about, in the words of the rule that raised it (issue #204: the squeeze explains itself where its
    // ⚠ stands). "" when nothing has a word of its own, and the ⚠ then says its generic hover.
    this.warnHint = String(f.warnHint || "");
    // A failed cell: the line is red and says so; `reason` is what hovering it says (the window holds the whole of it).
    this.failed = !!f.failed;
    this.reason = String(f.reason || "");
    this.tps = String(f.tps || "");
    // The window the cell is set to and the most its model was trained for (CellContext); 0 is "not known" and is left out.
    this.ctx = new CellContext(f.ctx);
    // The speed is a held one — the last request's, while none runs: it is drawn quiet, and `tpsHint` says so on hover (cell-speed.js).
    this.held = !!f.held;
    this.tpsHint = String(f.tpsHint || "");
    // The switch breathes while the cell answers a request. It is not the speed above 0: a held speed stays after the request.
    this.busy = !!f.busy;
    this.motion = ["start", "stop"].includes(f.motion) ? f.motion : "";
    this.anchor = f.anchor || "";      // the cable's handle: the line owns it while folded
    // How the start goes, as the card says it (start-strip.js): a thin strip under the line, while the cell is copying, loading or
    // warming up. "" for any other state.
    this.strip = f.strip || "";
  }

  /** The line's switch: on while the cell runs, off while it is parked. It is
   *  the card's ▶ and ⏹ in one — flipping it carries their attributes, so the
   *  same confirm starts or stops the same cell. A cell that cannot be flipped
   *  now (no model yet, or nothing it may do) shows it disabled, saying why. */
  lead() {
    const on = this.state === "running";
    const act = on ? this.stop : this.launch;
    const hook = on ? "cell-row-stop" : "cell-row-start";
    const attrs = this.motion ? 'disabled aria-busy="true"' : act ? `${act} data-t="${hook}" data-t-id="${escapeHtml(this.cellId)}"` : "disabled";
    const why = escapeHtml(this.why);
    return `<button type="button" class="fr-switch" role="switch" aria-checked="${on}" ${attrs}`
      + ` title="${why}" aria-label="${why}">${this.motion ? `<span class="topology-spinner${this.motion === "stop" ? " stopping-spinner" : ""}" aria-hidden="true"></span>` : '<span class="fr-knob" aria-hidden="true"></span>'}</button>`;
  }

  /** The name the line shows — and its window's title, from this one rule. */
  shownName() {
    return this.state === "reserved" ? t("topologyReservedCellLabel") : this.name;
  }

  /** The window set and the most the model was trained for, on the line itself (CellContext). */
  ctxHtml() {
    return this.ctx.html();
  }

  html() {
    const name = this.shownName();
    const warn = this.warn
      ? `<span class="fr-warn" title="${escapeHtml(this.warnHint || t("cellRowWarnTitle"))}">${CaravanIcon.html("warn")}</span>` : "";
    const cls = ["fold-row", "cell-row", this.state, this.cpu ? "cpu" : "", this.engine ? `engine-${this.engine}` : "",
      this.busy ? "busy" : "", this.failed ? "failed" : ""]
      .filter(Boolean).join(" ");
    const failed = this.failed
      ? `<span class="fr-fail" data-t="cell-row-failed" title="${escapeHtml(this.reason)}">${escapeHtml(t("failed"))}</span>` : "";
    const id = escapeHtml(this.cellId);
    return `<div class="${cls}" role="button" tabindex="0" data-t="cell-row"${this.failed ? ' data-t-state="failed"' : ""}`
      + ` data-t-id="${id}" data-cell-id="${id}" data-cell-href="${escapeHtml(`/machine?host=${encodeURIComponent(this.host)}&cell=${encodeURIComponent(this.cellId)}`)}"`
      + ` title="${escapeHtml(this.title)}">${this.anchor}${this.lead()}`
      + `<span class="fr-name">${escapeHtml(name)}</span>${failed}${warn}`
      + `<span class="fr-tps${this.held ? " held" : ""}" data-live-rowtps${this.tpsHint ? ` title="${escapeHtml(this.tpsHint)}"` : ""}>${escapeHtml(this.tps)}</span>`
      + `${this.ctxHtml()}${this.chip}${this.strip}</div>`;
  }
}

/**
 * An agent folded into its header and one line per route it has. Only what is
 * set is shown: a route that does not exist, a model name nobody gave, a limit
 * nobody set are absent here rather than drawn as dashes. Every value is still
 * changed where it always was — on the full card, which floats open on hover.
 */
export class AgentRow {
  constructor(f = {}) {
    this.key = String(f.key || "");
    this.name = String(f.name || "");
    this.kind = String(f.kind || "");
    this.seen = Number(f.seen) || 0;
    // A route is there by its role: it has no number of its own any more (2026-11-07).
    this.routes = (f.routes || []).filter((r) => r && r.role);
  }

  // The dot before an agent's name says whether a request came through its ports: lit, with
  // the time of the last one; hollow while none has. It was lit for every agent, and a client
  // made by hand a minute ago looked as alive as one that served all day (2026-10-08).
  static dot(seen, cls = "ar-dot", now = BOARD_CLOCK.now() * 1000) {
    const sec = Number(seen) || 0;
    if (!sec) return `<span class="${cls} unseen" title="${escapeHtml(t("agentDotUnseen"))}"></span>`;
    const when = new Date(sec * 1000);
    const text = when.toDateString() === new Date(now).toDateString()
      ? Dating.of(lang).time(when)
      : Dating.of(lang).day(when);
    return `<span class="${cls}" title="${escapeHtml(t("agentDotSeen", { time: text }))}"></span>`;
  }

  route(r) {
    const face = r.face || { cls: "route-confirmed-tag", icon: "confirmed", tip: "" };
    const facts = [
      r.model ? `<span class="ar-model">${escapeHtml(r.model)}${r.locked ? ` ${CaravanIcon.html("locked")}` : ""}</span>` : "",
      r.waitSec ? `<span class="ar-meta">${CaravanIcon.html("queue")} ${escapeHtml(t("routeWaitLabel", { sec: String(r.waitSec) }))}</span>` : "",
      r.limit ? `<span class="ar-meta">${CaravanIcon.html("context-limit")} ${escapeHtml(t("routeCtxLimit", { value: String(r.limit) }))}</span>` : "",
    ].join("");
    return `<div class="ar-route ${escapeHtml(r.role)}">${r.anchor || ""}`
      + `<span class="${face.cls}" title="${escapeHtml(face.tip ? t(face.tip) : "")}">${CaravanIcon.html(face.icon)}</span>`
      + `<span class="ar-role" title="${escapeHtml(r.address || "")}">${r.role === "fallback" ? `${CaravanIcon.html("failover")} ` : ""}${escapeHtml(String(r.role))}</span>`
      + `${facts}${r.errBadge || ""}</div>`;
  }

  html() {
    return `<div class="fold-row agent-row" role="button" tabindex="0" data-t="agent-row"`
      + ` data-t-id="${escapeHtml(this.key)}"><div class="ar-head">${AgentRow.dot(this.seen)}`
      + `<strong>${escapeHtml(this.name)}</strong><span class="ar-kind">${escapeHtml(this.kind)}</span></div>`
      + `${this.routes.map((r) => this.route(r)).join("")}</div>`;
  }
}

/**
 * A machine's eye over its list of cells: pressed, the cells that are not
 * running are hidden, and it says how many — hidden is named, not silent.
 */
export class CellEye {
  constructor({ hostId, on = false, hidden = 0 } = {}) {
    this.hostId = String(hostId || "");
    this.on = !!on;
    this.hidden = Math.max(0, Number(hidden) || 0);
  }

  html() {
    const words = escapeHtml(this.on ? t("cellsHideIdleOn", { count: String(this.hidden) }) : t("cellsHideIdleOff"));
    const id = escapeHtml(this.hostId);
    const count = this.on ? `<span class="node-eye-count">${this.hidden}</span>` : "";
    return `<button type="button" class="node-eye" data-cell-eye="${id}" data-t="node-hide-idle" data-t-id="${id}"`
      + ` aria-pressed="${this.on}" title="${words}" aria-label="${words}">`
      + CaravanIcon.html(this.on ? "hidden" : "vision", 14)
      + `${count}</button>`;
  }
}

/**
 * A machine's chips over its list of cells (2026-09-25): all of them, or only
 * the ones one launcher runs — the caravan itself, or an engine next to it.
 * Each chip says how many cells it holds; an engine's carries a dot while its
 * server answers, and none when the machine did not report it. The pressed
 * chip is the list shown. `anchors` are the handles of the engine models made
 * router outputs directly: their cables land at the chips' edge, as a cell's
 * land at its line.
 */
export class CellFilter {
  constructor({ hostId, chosen = "", options = [], anchors = "" } = {}) {
    this.hostId = String(hostId || "");
    this.chosen = String(chosen || "");
    this.anchors = String(anchors || "");
    this.options = (Array.isArray(options) ? options : []).map((o) => ({
      id: String(o?.id || ""),
      label: String(o?.label || ""),
      count: Math.max(0, Math.floor(Number(o?.count) || 0)),
      up: typeof o?.up === "boolean" ? o.up : null,
      title: String(o?.title || ""),
    }));
  }

  html() {
    if (!this.options.length) return "";
    const host = escapeHtml(this.hostId);
    const chips = this.options.map((o) => {
      // An engine's chip wears its colour; "" (all) and the caravan keep the board's.
      const engine = o.id && o.id !== "caravan" ? CellRow.launcher(o.id) : "";
      const dot = o.up === null ? "" : `<span class="ncf-dot${o.up ? " up" : ""}" aria-hidden="true"></span>`;
      return `<button type="button" class="ncf-chip${engine ? ` engine-${engine}` : ""}" data-cell-filter="${host}"`
        + ` data-cell-filter-id="${escapeHtml(o.id)}" data-t="node-cell-filter" data-t-id="${host}:${escapeHtml(o.id || "all")}"`
        + ` aria-pressed="${o.id === this.chosen}" title="${escapeHtml(o.title)}">${dot}${escapeHtml(o.label)}`
        + `<span class="ncf-count">${o.count}</span></button>`;
    }).join("");
    return `<div class="node-cell-filter" role="group" aria-label="${escapeHtml(t("cellsFilterLabel"))}">`
      + `${this.anchors}${chips}</div>`;
  }
}

/**
 * An engine's server, in one strip over its machine's chips (2026-09-26, the
 * operator's choice B, always shown): the switch starts or stops it, then
 * its name, what it holds and a download; under them where it listens and
 * what it has to say. The builder computes each piece — the switch with its
 * attributes and reason, the memory with its live hooks — and nothing here
 * re-derives them. The strip keeps the engine's test hook (node-engine) and
 * the live patch's handle on its memory. The caravan's own strip is the same
 * strip (2026-09-26, round 8's A): no switch — the caravan starts its cells,
 * not a server — its own hook, and no second line when it has nothing to say.
 */
export class EngineStrip {
  constructor({ key, engine = "", state = "", label = "", version = "", build = "", lever = "", boot = "", memory = "",
                where = "", notes = "", title = "", hook = "node-engine" } = {}) {
    this.hook = String(hook || "node-engine");
    this.key = String(key || "");
    this.engine = CellRow.launcher(engine);
    this.state = String(state || "");
    this.label = String(label || "");
    this.version = String(version || "");
    this.build = build || "";        // the launcher's build as a chip, with its own buttons (the caravan's llama.cpp)
    this.lever = lever || "";
    this.boot = boot || "";
    this.memory = memory || "";
    this.where = where || "";
    this.notes = notes || "";
    this.title = String(title || "");
  }

  html() {
    const version = this.version ? `<span class="es-ver">${escapeHtml(this.version)}</span>` : "";
    return `<div class="engine-strip${this.engine ? ` engine-${this.engine}` : ""}" data-t="${escapeHtml(this.hook)}"`
      + ` data-t-id="${escapeHtml(this.key)}" data-t-state="${escapeHtml(this.state)}" title="${escapeHtml(this.title)}">`
      + `<div class="es-main">${this.lever}<strong class="es-name">${escapeHtml(this.label)}</strong>${version}${this.build}`
      + `<span class="es-fill"></span>${this.boot}${this.memory}</div>`
      + `${this.where || this.notes ? `<div class="es-sub">${this.where}${this.notes}</div>` : ""}</div>`;
  }
}

/**
 * A model its engine holds and no cell serves yet: a line of the cells' shape,
 * dashed, with "+" where a cell's switch stands — "+" makes the cell, with
 * this model (a port is its run's, leased when it starts). No cable lands on it.
 * The builder hands over what the model is and what may be done to it; the
 * delete waits under the pointer, the unload of a model held outside any cell
 * does not. "+" keeps its test hook while it waits — disabled, saying why —
 * so a test finds it in the one state worth checking.
 */
export class ShelfLine {
  constructor({ key, engine = "", name = "", remote = "", job = "", params = "", memory = "", reserve = "", why = "",
                acts = "", error = "", loaded = false } = {}) {
    this.key = String(key || "");
    this.engine = CellRow.launcher(engine);
    this.name = String(name || "");
    this.remote = remote || "";
    this.job = job || "";
    this.params = String(params || "");
    this.memory = memory || "";
    this.reserve = reserve || "";    // what "+" reserves with, "" when no cell can be made now
    this.why = String(why || "");
    this.acts = acts || "";
    this.error = error || "";
    this.loaded = !!loaded;
  }

  html() {
    const why = escapeHtml(this.why);
    const plus = `<button type="button" class="sl-plus" data-t="engine-model-reserve" data-t-id="${escapeHtml(this.key)}"`
      + ` ${this.reserve || "disabled"} title="${why}" aria-label="${why}">${CaravanIcon.html("add")}</button>`;
    const params = this.params ? `<span class="sl-params">${escapeHtml(this.params)}</span>` : "";
    return `<div class="shelf-line${this.engine ? ` engine-${this.engine}` : ""}${this.loaded ? " loaded" : ""}"`
      + ` data-t="engine-model" data-t-id="${escapeHtml(this.key)}">${plus}`
      + `<span class="sl-name" title="${escapeHtml(this.name)}">${escapeHtml(this.name)}</span>${this.remote}${this.job}`
      + `${params}${this.acts}${this.memory}${this.error}</div>`;
  }
}

/**
 * The place a folding card stands in its lane. While folded it holds the line,
 * which never moves, and the full card: an agent's floats over the lane on
 * hover, a cell's opens as a window on a click — so the lane never reflows
 * under the pointer and no cable has to move. Pinned (agents only), it holds
 * the full card in place and the control that folds it back.
 */
export class FoldSlot {
  constructor({ key, lane, mode, line = "", card = "", peek = false, open = false } = {}) {
    this.key = String(key || "");
    this.lane = lane === "clients" ? "clients" : "cells";
    this.mode = mode === "pinned" ? "pinned" : "line";
    this.line = line;
    this.card = card;
    this.peek = !!peek && this.mode === "line";
    this.open = !!open && this.mode === "line";
  }

  /** Whether this lane pins cards in place — not one whose cards open in a window. */
  pins() { return CardFold.OPENS[this.lane] === "float"; }

  control() {
    const pinned = this.mode === "pinned";
    return `<button type="button" class="fold-pin" data-fold-pin="1" data-t="${pinned ? "fold-unpin" : "fold-pin"}"`
      + ` data-t-id="${escapeHtml(this.key)}" title="${escapeHtml(t(pinned ? "foldUnpinTitle" : "foldPinTitle"))}">`
      + `${pinned ? CaravanIcon.html("up") : CaravanIcon.html("pin")}</button>`;
  }

  html() {
    const marks = `${this.peek ? " peek" : ""}${this.open ? " open" : ""}`;
    return `<div class="fold-slot ${this.lane}-fold${marks}"`
      + ` data-fold-key="${escapeHtml(this.key)}" data-fold-lane="${this.lane}" data-fold-mode="${this.mode}">`
      + `${this.mode === "line" ? this.line : ""}${this.card}${this.pins() ? this.control() : ""}</div>`;
  }
}
