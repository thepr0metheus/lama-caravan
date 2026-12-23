import { CaravanIcon } from "./caravan-icons.js";
import { escapeHtml } from "./utils.js";

/** A fixed assembly is a snapshot, not a second set. Releasing it keeps the builder's selections and edits. */
export class LaunchAssembly {
  constructor() { this.release(); }
  get fixed() { return this.current !== null; }
  fix(launch) {
    if (!launch || this.fixed) return false;
    this.current = { ...launch, fields: { ...launch.fields } };
    return true;
  }
  release() { this.current = null; }
  read() { return this.current ? { ...this.current, fields: { ...this.current.fields } } : null; }
}

/** The two switches of the launch path, drawn from what launch-switch-state.js SwitchState decided and from nothing else (issue #87,
 *  variant Г): a press carries the action the state hands in (the board's Start or Stop with its confirmation, the plan's start, the
 *  builder's lock), so the drawing decides nothing a later look of the block would have to decide again. */
export class LaunchSafety {
  /** Every class a switch's state is drawn by (`classesOf`), in one order: LaunchSafetyMotion carries exactly these. */
  static CLASSES = ["is-on", "is-open", "is-live", "is-armed", "is-active", "is-moving", "is-trouble"];

  /** The classes a switch's state is drawn by, each one fact of its SwitchState: the lever at I, the cover lifted, a press allowed, the
   *  power's stripes, and the lamp — green, amber, red. */
  static classesOf(state) {
    return [state.on && "is-on", state.open && "is-open", state.live && "is-live", state.armed && "is-armed",
            state.lamp === "on" && "is-active", state.lamp === "moving" && "is-moving", state.lamp === "trouble" && "is-trouble"].filter(Boolean);
  }

  /** One switch, as it stands in the path among its steps (issue #104, the owner's form 2 «Путь сбоку»; the mockup's `size="xs"`): its case,
   *  and at its right its label, which never changes, over the line of what is happening now. The hover says that line, and what a press
   *  does or why it may not be pressed. `key` tells a draft's switches and each cell's apart — the hooks a hand pressing it from elsewhere
   *  (main.js, the rack's stop) and the motion between two drawings (LaunchSafetyMotion) find it by. `around` draws the words as something
   *  more than words: the power's are the press that shows its step (launch-path.js). The case is never a part of it. */
  static html(state, key = "", around = (words) => words) {
    const id = escapeHtml(`${key}:${state.kind}`);
    return `<div class="launch-safety-switch is-${state.kind}${LaunchSafety.classesOf(state).map((name) => ` ${name}`).join("")}" title="${escapeHtml(state.why)}">`
      + LaunchSafety.caseHtml(state, key)
      + around(`<span class="launch-safety-words"><span class="launch-safety-label">${escapeHtml(state.label)}</span>`
        + `<span class="launch-safety-state" data-t="launch-safety-state" data-t-id="${id}">${escapeHtml(state.words)}</span></span>`) + "</div>";
  }

  /** The case of a switch: the toggle with its lever and the marks I and O beside its track (the one of the side it stands on lit,
   *  launch-safety.css), the cover — its glyph a lock while a press is not allowed — and the lamp. The hover says the line and what a press
   *  does or why it may not be pressed, on the toggle too, which is what a pointer rests on: a disabled Start said nothing there (issue #87).
   *  One on its way that may not be pressed carries no action and keeps the keyboard, which a disabled one throws to the page: the assembly it
   *  stops stands in a moment, and the next press is of the same toggle (issue #676). */
  static caseHtml(state, key = "") {
    const id = escapeHtml(`${key}:${state.kind}`);
    const shut = state.lamp === "moving" ? 'aria-disabled="true"' : "disabled";
    const glyph = !state.live ? CaravanIcon.html("locked") : state.kind === "power" ? CaravanIcon.html("power") : CaravanIcon.html("fixed");
    return `<div class="launch-safety-case"><button type="button" class="launch-safety-toggle" role="switch" aria-checked="${state.on}" title="${escapeHtml(state.why)}"`
      + ` aria-label="${escapeHtml(`${state.label}: ${state.words}`)}"${state.lamp === "moving" ? ' aria-busy="true"' : ""}${state.live ? ` ${state.attrs}` : ` ${shut}`}`
      + ` data-machine-own data-t="launch-safety-toggle" data-t-id="${id}" data-t-state="${escapeHtml(state.state)}">`
      + `<span class="launch-safety-lever" aria-hidden="true"><span class="launch-safety-circuit"></span></span>`
      + `<span class="launch-safety-positions" aria-hidden="true"><span>I</span><span>O</span></span></button>`
      + `<span class="launch-safety-cover" aria-hidden="true"><span>${glyph}</span></span><span class="launch-safety-led" aria-hidden="true"></span></div>`;
  }

  /** The selector of the toggle of a switch, by the key it is drawn under and its kind: what a hand pressing it from elsewhere looks for. */
  static toggleOf(key, kind) {
    return `[data-t="launch-safety-toggle"][data-t-id="${`${key}:${kind}`.replace(/["\\]/g, "\\$&")}"]`;
  }
}

/** The state each switch was last seen in, so a drawing that replaces it can still move it smoothly (issue #4).
 *
 * The panel is written whole on every change — the live patch (machine-models.js patchBuild) and the full drawing
 * (machine-head.js MachinePanes.replace) both set new HTML — so the lever, the cover, the ready blur and the LED would
 * jump to their new place on a fresh element and the transitions in launch-safety.css would never run (the marks I and O
 * and the lamp's colour too, issue #87). This carries each
 * switch from the state it was in to the new one: back to the old state with its transitions held still (`is-still`),
 * then released into the new, and the CSS transition runs. A switch is known by its toggle's key (`key:kind`), so a draft
 * and a cell, and two cells, never carry into one another; the first sight of a key only remembers, it does not move.
 * Under prefers-reduced-motion nothing is carried: the new state stands as drawn. */
export class LaunchSafetyMotion {
  static STATES = LaunchSafety.CLASSES;

  constructor() { this.last = new Map(); }

  static reduced(doc) { return !!doc?.defaultView?.matchMedia?.("(prefers-reduced-motion: reduce)")?.matches; }

  static stateOf(el) { return LaunchSafetyMotion.STATES.filter((name) => el.classList.contains(name)); }

  static keyOf(el) { return el.querySelector(".launch-safety-toggle")?.dataset?.tId || ""; }

  /** Called right after the panel's new HTML is in the document. */
  settle(root, doc) {
    if (!root?.querySelectorAll) return;
    const reduced = LaunchSafetyMotion.reduced(doc);
    for (const el of root.querySelectorAll(".launch-safety-switch")) {
      const key = LaunchSafetyMotion.keyOf(el);
      const now = LaunchSafetyMotion.stateOf(el);
      const before = this.last.get(key);
      this.last.set(key, now);
      if (reduced || !before || before.join(" ") === now.join(" ")) continue;
      el.classList.add("is-still");
      el.classList.remove(...LaunchSafetyMotion.STATES);
      el.classList.add(...before);
      void el.offsetWidth; // the old state takes hold with its transitions held still
      el.classList.remove("is-still", ...LaunchSafetyMotion.STATES);
      el.classList.add(...now);
    }
  }
}

export const LAUNCH_SAFETY_MOTION = new LaunchSafetyMotion();
