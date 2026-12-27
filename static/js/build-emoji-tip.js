// The window with all the places of a build, over the emoji it has in the drawer (#792). It comes with the mouse on the emoji, with the keyboard on the row and with a
// finger on the emoji, and stands beside the page and not in it: the drawer draws its rows anew every few seconds, and the window stays with the row it speaks of.
// It goes when the mouse, the keyboard or the finger goes elsewhere, with a scroll, when a row is carried, with its row, and with Escape.
import { t } from "./i18n.js";
import { NominationMark } from "./nomination-mark.js";
import { escapeHtml as esc } from "./utils.js";

export class BuildEmojiTip {
  /** How far it stands from the emoji, and how close it comes to the edges of the drawer and of the window. */
  static GAP = 7;
  static EDGE = 8;
  static WIDEST = 400;

  /** `emoji`: what the controller said of the places (BuildEmoji). */
  constructor(emoji) {
    this.emoji = emoji;
    // `cell`: the build it speaks of; `on`: the category whose emoji is pointed at; `by`: what brought it — "mouse", "keys" or "touch"; `said`: what is written in it;
    // `at`: where the emoji stood when it was put beside them.
    Object.assign(this, { el: null, cell: "", on: "", by: "", said: "", at: null });
    this.shut = { mouse: "", keys: "" };   // the build whose window Escape put away, until the mouse or the keyboard leaves its row
  }

  bind(doc) {
    this.doc = doc;
    doc.addEventListener("pointerover", (event) => { if (event.pointerType !== "touch") this.over(event.target); });
    doc.addEventListener("pointerout", (event) => { if (event.pointerType !== "touch" && !event.relatedTarget) this.over(null); });
    doc.addEventListener("pointermove", (event) => { if (event.buttons && this.carries) this.hide(); });
    doc.addEventListener("focusin", (event) => this.focused(event.target));
    // A drawing takes the row off the page with the keyboard on it, and gives the keyboard to the new one at once: where it is now is known after that.
    doc.addEventListener("focusout", () => queueMicrotask(() => this.focused(doc.activeElement)));
    doc.addEventListener("pointerdown", (event) => {
      this.touch = event.pointerType === "touch";
      if (this.touch && !BuildEmojiTip.under(event.target)) this.hide();
    }, true);
    doc.addEventListener("click", (event) => this.touched(event), true);
    doc.addEventListener("keydown", (event) => { if (event.key === "Escape") this.escaped(event); }, true);
    doc.addEventListener("scroll", () => this.scrolled(), { capture: true, passive: true });
    doc.defaultView?.addEventListener("resize", () => this.drawn());
  }

  /** The emoji of a row that `target` is one of. */
  static under(target) { return target?.closest?.(".build-emoji") ?? null; }

  get carries() { return this.doc.documentElement.classList.contains("machine-dragging"); }

  over(target) {
    const at = BuildEmojiTip.under(target), cell = at?.dataset.tId ?? "";
    if (cell !== this.shut.mouse) this.shut.mouse = "";
    if (at) this.show(cell, "mouse", target.closest("[data-nomination]")?.dataset.nomination);
    else if (this.by === "mouse") this.hide();
  }

  focused(target) {
    const at = target?.matches(".build-pick") && target.querySelector(".build-emoji"), cell = at ? at.dataset.tId : "";
    if (cell !== this.shut.keys) this.shut.keys = "";
    if (at && target.matches(":focus-visible")) this.show(cell, "keys");
    else if (this.by === "keys") this.hide();
  }

  /** A finger has no mouse to rest on an emoji: it presses there, and the press asks for the window and does not choose the build. */
  touched(event) {
    const at = this.touch && BuildEmojiTip.under(event.target);
    if (!at) return;
    event.preventDefault();
    event.stopImmediatePropagation();
    this.show(at.dataset.tId, "touch", event.target.closest("[data-nomination]")?.dataset.nomination);
  }

  /** The first Escape is of this window, the next one of the drawer under it. */
  escaped(event) {
    if (!this.el) return;
    event.preventDefault();
    event.stopImmediatePropagation();
    // The mouse and the keyboard leave the row and come again; a finger only presses anew.
    if (this.by !== "touch") this.shut[this.by] = this.cell;
    this.hide();
  }

  /** The place of the row says whether somebody has scrolled: a list that was drawn anew scrolls back to where it stood. The keyboard's own scroll brings its row. */
  scrolled() {
    if (!this.el) return;
    const at = this.anchor()?.getBoundingClientRect();
    if (!at || (at.top === this.at.top && at.left === this.at.left)) return;
    const list = this.anchor().closest("[data-machine-legend]").getBoundingClientRect();
    if (this.by === "keys" && at.bottom > list.top && at.top < list.bottom) this.place();
    else this.hide();
  }

  show(cell, by, on = "") {
    if (this.carries || this.shut[by] === cell) return;
    Object.assign(this, { cell, by, on });
    if (!this.el) {
      this.el = this.doc.createElement("div");
      for (const [name, value] of Object.entries({ class: "build-emoji-tip", popover: "manual", role: "tooltip", "data-t": "build-places" })) this.el.setAttribute(name, value);
      this.doc.body.appendChild(this.el);
      this.el.showPopover();
    }
    this.drawn();
  }

  hide() {
    this.el?.remove();
    Object.assign(this, { el: null, cell: "", on: "", by: "", said: "", at: null });
  }

  /** The emoji it speaks of as they stand in the drawer now; none where their row is gone or put away, and where the build is first in nothing any more: its row may still stand as it
   *  was, for it is not written anew while somebody presses it. */
  anchor() {
    const at = this.emoji.open() && this.emoji.of(this.cell).length && this.doc.querySelector(`.build-emoji[data-t-id="${CSS.escape(this.cell)}"]`);
    return at && !at.closest("[hidden]") ? at : null;
  }

  /** The list was drawn: the window stays with its row and says what is known now. */
  drawn() {
    if (!this.el) return;
    const at = this.anchor();
    if (!at) { this.hide(); return; }
    const html = this.html(at.closest(".build-pick").querySelector(".build-name").textContent);
    if (html !== this.said) this.el.innerHTML = this.said = html;
    this.el.dataset.tId = this.cell;
    this.place();
  }

  html(name) {
    const { words } = this.emoji, places = this.emoji.of(this.cell), loops = places.map((one) => words.badge(one)), alike = new Set(loops).size === 1;
    const rows = places.map(({ n, place, ...came }, i) => {
      const first = place !== places[i - 1]?.place, look = [first && "is-first", n.id === this.on && "is-on"].filter(Boolean).join(" ");
      return `<tr class="${look}"><td>${first ? NominationMark.place(place) : ""}</td><td>${NominationMark.emoji(n.emoji, { site: !n.own })}</td>`
        + `<td>${esc(words.title(n))}${alike ? "" : loops[i]}</td><td>${esc(words.came(came))}</td><td>${n.compared}</td></tr>`;
    });
    const site = places.some(({ n }) => !n.own) ? `<small>${esc(t("buildPlacesColours"))}</small>` : "";
    return `<b>${esc(name)}${alike ? loops[0] : ""}</b><p>${esc(t("buildPlacesTitle", { n: places.length }))}</p>`
      + `<table><thead><tr><th></th><th></th><th></th><th>${esc(t("buildPlacesResult"))}</th><th>${esc(t("buildPlacesPeople"))}</th></tr></thead><tbody>${rows.join("")}</tbody></table>${site}`;
  }

  /** Under the emoji, or over them where it has no room there: inside the drawer from side to side, and in the window always. */
  place() {
    const { GAP, EDGE, WIDEST } = BuildEmojiTip, { el } = this, { clientWidth, clientHeight } = this.doc.documentElement, anchor = this.anchor();
    const at = this.at = anchor.getBoundingClientRect(), drawer = anchor.closest(".edge-panel").getBoundingClientRect();
    el.style.maxWidth = `${Math.min(WIDEST, drawer.right - drawer.left - 2 * EDGE)}px`;
    const own = el.getBoundingClientRect(), width = own.right - own.left, height = own.bottom - own.top;
    const below = at.bottom + GAP, above = at.top - GAP - height, floor = Math.min(drawer.bottom, clientHeight) - EDGE;
    el.style.left = `${Math.max(EDGE, Math.min(at.left, Math.min(drawer.right, clientWidth) - EDGE - width))}px`;
    el.style.top = `${below + height <= floor ? below : above >= EDGE ? above : Math.max(EDGE, Math.min(below, clientHeight - EDGE - height))}px`;
  }
}
