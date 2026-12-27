import { HtmlText } from "./escape-html.js";
import { CaravanIcon } from "./caravan-icons.js";
import { TourPlace, TourSight, TourTarget } from "./tour-place.js";
// Dependency-free onboarding tour engine + floating "?" button.
// No app imports on purpose: the /hf page reuses it without pulling i18n-data.
// Tours are declared elsewhere (onboarding-tours.js for the board/routing,
// hf-text.js for /hf) and passed in; strings arrive pre-translated.

const BTN_SEEN_KEY = "caravanTourBtnUsed";

// Only one tour at a time: starting a new one stops the previous instance
// (button clicked while a tour is already open = restart, not stacking).
let activeTour = null;

export function createTour(config) {
  // labels may be a function so a language switch mid-tour re-resolves them.
  const L = () => (typeof config.labels === "function" ? config.labels() : config.labels) || {};
  let steps = [];
  let idx = 0;
  let root = null;
  let spot = null;
  let card = null;
  let beat = null;
  const sight = new TourSight();

  function liveSteps() {
    return (config.steps() || []).filter((s) => s.center || TourTarget.of(s));
  }

  function build() {
    root = document.createElement("div");
    root.className = "ob-root";
    root.innerHTML = `
      <div class="ob-spot" aria-hidden="true"></div>
      <div class="ob-card" role="dialog" aria-modal="true">
        <button class="ob-close" type="button" aria-label="${L().skip || "Close"}">${CaravanIcon.html("close")}</button>
        <h3 class="ob-title"></h3>
        <div class="ob-body"></div>
        <div class="ob-foot">
          <span class="ob-count"></span>
          <span class="ob-nav">
            <button class="ob-back" type="button"></button>
            <button class="ob-next" type="button"></button>
          </span>
        </div>
      </div>`;
    spot = root.querySelector(".ob-spot");
    card = root.querySelector(".ob-card");
    root.querySelector(".ob-close").addEventListener("click", stop);
    root.querySelector(".ob-back").addEventListener("click", () => go(idx - 1));
    root.querySelector(".ob-next").addEventListener("click", () => go(idx + 1));
    document.body.appendChild(root);
    window.addEventListener("resize", laid, { passive: true });
    window.addEventListener("scroll", position, { passive: true, capture: true });
    document.addEventListener("keydown", onKey, true);
    // An answer that came late grows the step or moves it, and tells no one.
    beat = setInterval(position, 250);
  }

  function onKey(ev) {
    if (ev.key === "Escape") { ev.stopPropagation(); stop(); }
    else if (ev.key === "ArrowRight") go(idx + 1);
    else if (ev.key === "ArrowLeft") go(idx - 1);
  }

  /** The ring and the card where the step stands now, and the step in sight (tour-place.js). */
  function position() {
    const step = steps[idx];
    if (!root || !step) return;
    const vw = window.innerWidth, vh = window.innerHeight, cw = Math.min(360, vw - 24);
    card.style.width = `${cw}px`;
    const ch = card.offsetHeight || 180, target = step.center ? null : TourTarget.of(step);
    let place = { ring: { left: vw / 2, top: vh / 2, right: vw / 2, bottom: vh / 2 }, card: [(vw - cw) / 2, Math.max(16, (vh - ch) / 2)] };
    if (target) {
      const at = (box) => TourPlace.of(box, [cw, ch], [vw, vh], step.end), seen = sight.look(target, (box) => at(box).lacks);
      if (!seen) return;   // the ring is already where the step will come
      place = at(seen);
    }
    const { ring, card: [x, y] } = place;
    spot.classList.toggle("ob-spot-center", !target);
    Object.assign(spot.style, { left: `${ring.left}px`, top: `${ring.top}px`, width: `${Math.max(0, ring.right - ring.left)}px`, height: `${Math.max(0, ring.bottom - ring.top)}px` });
    Object.assign(card.style, { left: `${x}px`, top: `${y}px` });
  }

  function laid() {
    sight.laid();
    position();
  }

  function render() {
    const step = steps[idx];
    if (!step) { stop(); return; }
    root.querySelector(".ob-title").textContent = step.title || "";
    root.querySelector(".ob-body").innerHTML = CaravanIcon.tour(step.body || "");
    if (step.onRender) step.onRender(root.querySelector(".ob-body"), { rerender: rebuildStep });
    root.querySelector(".ob-count").textContent = `${idx + 1}/${steps.length}`;
    const back = root.querySelector(".ob-back");
    const before = L().back || "← Back";
    CaravanIcon.paint(back, before.startsWith("→") ? "next" : "back", before.replace(/^[←→] /, ""));
    back.style.visibility = idx === 0 ? "hidden" : "visible";
    const next = root.querySelector(".ob-next");
    const after = L().next || "Next →";
    if (idx === steps.length - 1) next.textContent = L().done || "Done";
    else next.innerHTML = HtmlText.escape(after.replace(/ [←→]$/, "")) + " " + CaravanIcon.html(after.endsWith("←") ? "back" : "next");
    sight.show();
    position();
  }

  // Re-resolve steps (e.g. after a language switch) and redraw in place. The words of a language may come once the tour is closed.
  function rebuildStep() {
    if (!root) return;
    const kept = idx;
    steps = liveSteps();
    if (!steps.length) { stop(); return; }
    idx = Math.min(kept, steps.length - 1);
    render();
  }

  function go(next) {
    if (next < 0) return;
    if (next >= steps.length) { stop(true); return; }
    idx = next;
    render();
  }

  function start() {
    if (activeTour) activeTour.stop();
    steps = liveSteps();
    if (!steps.length) return;
    idx = 0;
    build();
    render();
    activeTour = api;
  }

  function stop(finished) {
    if (activeTour === api) activeTour = null;
    if (!root) return;
    window.removeEventListener("resize", laid);
    window.removeEventListener("scroll", position, { capture: true });
    document.removeEventListener("keydown", onKey, true);
    clearInterval(beat);
    root.remove();
    root = spot = card = null;
    if (config.onStop) config.onStop(!!finished);
  }

  const api = { start, stop, active: () => !!root };
  return api;
}

// Tour buttons live in each page's header (static HTML or a JS-rendered
// template) and are marked with [data-ob-tour]. One document-level click
// delegation survives header re-renders; a decorator interval keeps
// late-rendered buttons titled and pulsing until the tour is used once.
export function initTourButtons(opts) {
  document.addEventListener("click", (ev) => {
    const btn = ev.target.closest("[data-ob-tour]");
    if (!btn) return;
    ev.preventDefault();
    localStorage.setItem(BTN_SEEN_KEY, "1");
    document.querySelectorAll("[data-ob-tour]").forEach((b) => b.classList.remove("ob-btn-pulse"));
    opts.onClick();
  });
  const decorate = () => {
    const title = typeof opts.title === "function" ? opts.title() : opts.title;
    document.querySelectorAll("[data-ob-tour]").forEach((b) => {
      if (title) { b.title = title; b.setAttribute("aria-label", title); }
      b.classList.toggle("ob-btn-pulse", !localStorage.getItem(BTN_SEEN_KEY));
    });
  };
  decorate();
  setInterval(decorate, 1500);
  // Fallback: if the page has no header button (none rendered within 4 s),
  // mount the old floating one so the tour stays reachable.
  setTimeout(() => {
    if (document.querySelector("[data-ob-tour]")) return;
    const btn = document.createElement("button");
    btn.type = "button";
    btn.className = "ob-btn-float";
    btn.innerHTML = CaravanIcon.html("help");
    btn.setAttribute("data-ob-tour", "");
    document.body.appendChild(btn);
    decorate();
  }, 4000);
}

// First-visit auto start: waits until `ready()` is true (app loader gone,
// content rendered), then runs `fn` once per storage key.
//
// Cancelled by the first real interaction. `ready()` can lag the page being
// USABLE by many seconds (slow fleet fetch), and someone who has already
// started clicking has answered the question the welcome tour exists to ask —
// the overlay landing on their next click steals it mid-action. Cancelling
// also RECORDS the seen-flag rather than deferring: a surprise tour on the
// next visit, interrupting someone who by then knows the page even better, is
// the same mistake later. The pulsing ? button remains the standing invitation.
export function autoStartOnce(key, ready, fn, timeoutMs = 20000) {
  const storageKey = `caravanTourSeen:${key}`;
  if (localStorage.getItem(storageKey)) return;
  let interacted = false;
  const note = () => { interacted = true; unhook(); localStorage.setItem(storageKey, "1"); };
  const unhook = () => {
    document.removeEventListener("pointerdown", note, true);
    document.removeEventListener("keydown", note, true);
  };
  document.addEventListener("pointerdown", note, true);
  document.addEventListener("keydown", note, true);
  const startedAt = Date.now();
  const timer = setInterval(() => {
    if (interacted || Date.now() - startedAt > timeoutMs) { clearInterval(timer); unhook(); return; }
    let ok = false;
    try { ok = ready(); } catch { ok = false; }
    if (!ok) return;
    clearInterval(timer);
    localStorage.setItem(storageKey, "1");
    // The grace delay is itself a window a click can land in — re-check.
    setTimeout(() => { unhook(); if (!interacted) fn(); }, 600);
  }, 400);
}

export function markTourSeen(key) {
  localStorage.setItem(`caravanTourSeen:${key}`, "1");
}
