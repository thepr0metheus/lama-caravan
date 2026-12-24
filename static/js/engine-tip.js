// The note on an engine by its name in the table «Engine IDs» of /engines (issue #760, the owner's choice «1 · Заметка под мышью»): it comes while the mouse is on
// the name or the mark, and while the keyboard is on the arrow of the row. It stands over the page and moves nothing in it, whole in sight at any edge of the
// window; Esc, a press and a scroll put it away. A finger comes with a press, so it never sees the tip: there the note is read in the row opened. No note — no tip.
import { EngineGroups } from "./engine-groups.js";
import { EngineMark } from "./engine-mark.js";
import { EngineNote } from "./engine-note.js";
import { lang, t } from "./i18n.js";
import { escapeHtml } from "./utils.js";

export class EngineTip {
  /** How far it stands from the name, and from the edges of the window. */
  static GAP = 8;
  static EDGE = 10;

  /** `engine`: an engine's id → its row of the catalogue. */
  constructor({ doc, engine }) {
    Object.assign(this, { doc, engine });
    // `anchor`: the name it speaks of; `control`: the arrow the keyboard brought it by, null where the pointer did; `shut`: the name a person put it away from,
    // till the mouse leaves it.
    this.el = null; this.anchor = null; this.control = null; this.shut = null;
  }

  bind() {
    const { doc } = this;
    doc.addEventListener("pointerover", (event) => this.over(event.target));
    doc.addEventListener("pointerout", (event) => { if (!event.relatedTarget) this.over(null); });
    doc.addEventListener("focusin", (event) => this.focused(event.target));
    doc.addEventListener("focusout", () => { if (this.control) this.hide(); });
    for (const press of ["pointerdown", "click"]) doc.addEventListener(press, () => this.dismiss());
    doc.addEventListener("keydown", (event) => { if (event.key === "Escape") this.dismiss(); });
    // The keyboard's own scroll to the row it came to takes no note away.
    doc.addEventListener("scroll", () => { if (this.control) this.follow(); else this.hide(); }, { capture: true, passive: true });
    doc.defaultView?.addEventListener("resize", () => this.follow());
  }

  over(target) {
    const anchor = target?.closest?.("[data-engine-tip]") || null;
    if (anchor !== this.shut) this.shut = null;
    if (anchor && !this.shut) this.show(anchor);
    else if (!anchor && !this.control) this.hide();
  }

  focused(target) {
    if (!target.matches?.('button[data-engine-ids-act="toggle"]') || !target.matches(":focus-visible")) return;
    const anchor = target.closest("[data-engine-id-drop]").querySelector("[data-engine-tip]");
    if (anchor) this.show(anchor, target);
  }

  show(anchor, control = null) {
    if (anchor === this.anchor) return;
    this.hide();
    const engine = this.engine(anchor.dataset.engineTip), lines = EngineNote.lines(EngineNote.of(engine, t, lang));
    if (!lines.length) return;
    const el = this.doc.createElement("div");
    for (const [name, value] of Object.entries({ class: "engine-tip", popover: "manual", role: "tooltip", id: "engine-tip", "data-t": "engine-tip", "data-t-id": engine.id })) el.setAttribute(name, value);
    el.innerHTML = `<b><span class="engine-ids-mark" aria-hidden="true">${EngineMark.from(engine).html()}</span><span dir="auto">${escapeHtml(EngineGroups.label(engine))}</span></b>`
      + lines.map((line) => `<p dir="auto">${escapeHtml(line)}</p>`).join("");
    this.doc.body.appendChild(el);
    el.showPopover();
    Object.assign(this, { el, anchor, control });
    this.follow();
  }

  hide() {
    this.el?.remove();
    this.control?.removeAttribute("aria-describedby");
    Object.assign(this, { el: null, anchor: null, control: null });
  }

  dismiss() {
    this.shut = this.anchor || this.shut;
    this.hide();
  }

  /** Put where its name stands now: after a drawing, a scroll, another width of the window. */
  follow() {
    const { el, anchor } = this, { GAP, EDGE } = EngineTip;
    if (!el) return;
    if (!anchor.isConnected) { this.hide(); return; }
    this.control?.setAttribute("aria-describedby", el.id);
    const at = anchor.getBoundingClientRect(), own = el.getBoundingClientRect(), height = own.bottom - own.top;
    const { clientWidth, clientHeight } = this.doc.documentElement, within = (place, size, room) => Math.max(EDGE, Math.min(place, room - EDGE - size));
    const below = at.bottom + GAP, above = at.top - GAP - height;
    el.style.left = `${within(at.left, own.right - own.left, clientWidth)}px`;
    el.style.top = `${below + height <= clientHeight - EDGE || above < EDGE ? within(below, height, clientHeight) : above}px`;
  }
}
