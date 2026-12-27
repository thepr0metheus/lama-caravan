// The emoji before the name of a category on /benchmarks (#792), and the choice a press on it opens: a ready one, one's own, or none. An emoji is of one category: what another has
// is pale here and says whose it is. What one emoji is and whose it is the controller alone decides (`Emojis`), and what it refuses is said in the choice.
// The choice stands beside the rows and not in them: the page may draw itself anew while somebody chooses.
import { errorWords, t } from "./i18n.js";
import { NominationEdit } from "./nomination-edit.js";
import { NominationMark } from "./nomination-mark.js";
import { escapeHtml as esc, toast } from "./utils.js";

export class NominationEmoji {
  /** The ready ones as they stand in the choice, eight in a row: those the first twelve have, then the ones for categories to come. Each is written as the controller writes it. */
  static READY = [
    "🧠", "🧮", "🧩", "💻", "🎨", "⚙️", "👔", "🐞",
    "👆", "🏁", "😇", "📚", "🏆", "🎯", "🔬", "🧰",
    "🪆", "📜", "🖼️", "🌐", "🎓", "🕵️", "⚡", "🔥",
    "🚀", "🛡️", "🗣️", "🎧", "📷", "🧪", "🗂️", "💡",
  ];
  /** Where the arrows go from one of them. */
  static STEPS = { ArrowRight: 1, ArrowLeft: -1, ArrowDown: 8, ArrowUp: -8 };
  /** How far the choice stands from its button, and from the edges of the window. */
  static GAP = 6;
  static EDGE = 6;

  /** What stands before the name `title` of the category `n`. Whoever may not change it has no button there, and a category without an emoji shows him nothing. */
  static html(n, title, admin) {
    const face = n.emoji ? NominationMark.emoji(n.emoji) : "";
    if (!admin) return `<span class="nm-emoji" aria-hidden="true">${face}</span>`;
    const does = t(n.emoji ? "nomEmojiChange" : "nomEmojiAdd"), label = [title, n.emoji].filter(Boolean).join(" ") + " · " + does;
    return `<button type="button" class="nm-emoji" data-t="nom-emoji" data-do="emoji" data-value="${esc(n.id)}" aria-haspopup="dialog" aria-expanded="false"
      title="${esc(does)}" aria-label="${esc(label)}">${face || '<span class="nm-emoji-none">+</span>'}</button>`;
  }

  constructor(page) {
    const { doc } = page;
    Object.assign(this, { page, doc });
    this.reset();
    doc.addEventListener("pointerdown", (event) => this.pointed(event.target));
    doc.addEventListener("click", (event) => { if (this.el?.contains(event.target)) this.pressed(event.target.closest("[data-emoji]")); });
    doc.addEventListener("change", (event) => { if (event.target === this.field && !this.leads) this.own(); });
    doc.addEventListener("keydown", (event) => this.key(event), true);
    doc.defaultView?.addEventListener("resize", () => this.follow());
  }

  /** `id`: the category whose emoji is chosen now, "" while the choice is shut. `leads`: a press goes to something else in the choice, and what was typed is not meant any more. `drawn`: the
   *  ready ones as they stand there now. `refused`: what the caravan did not take. */
  reset() { Object.assign(this, { id: "", el: null, field: null, up: false, leads: false, busy: false, drawn: "", refused: "" }); }

  get nomination() { return this.page.data.nominations[this.id]; }
  get button() { return this.page.control({ do: "emoji", value: this.id }); }
  title(n) { return this.page.rows.words.title(n); }

  toggle(id) {
    const again = this.id === id;
    this.hide();
    if (!again) this.show(id);
  }

  show(id) {
    const el = this.doc.createElement("div");
    for (const [name, value] of Object.entries({ class: "nm-emoji-choice", popover: "manual", role: "dialog", "data-t": "nom-emoji-choice", "data-t-id": id })) el.setAttribute(name, value);
    el.innerHTML = `<b></b><div class="nm-emoji-grid"></div><div class="nm-emoji-own"><label><span></span><input maxlength="40" autocomplete="off"></label><button type="button" data-emoji=""></button></div><p role="alert"></p>`;
    this.doc.body.appendChild(el);
    el.showPopover();
    Object.assign(this, { id, el, field: el.querySelector("input") });
    this.draw();
    this.follow(true);
    this.ready.find((one) => one.getAttribute("tabindex") === "0").focus({ preventScroll: true });
  }

  /** Puts the choice away. The keyboard goes back to the button where it was in the choice, or where the choice is done (`done`). */
  hide(done = false) {
    const { el, id, button } = this;
    if (!el) return;
    const held = done || el.contains(this.doc.activeElement);
    this.reset();
    el.remove();
    button?.setAttribute("aria-expanded", "false");
    if (held) this.page.focus("emoji", id);
  }

  /** The page has drawn its rows anew: another button stands there now, and other categories may have other emoji. */
  painted() {
    if (!this.el) return;
    if (!this.button) return void this.hide();
    this.draw();
    this.follow();
  }

  get ready() { return [...this.el.querySelector(".nm-emoji-grid").children]; }

  draw() {
    const { el, nomination: n } = this, title = t("nomEmojiTitle", { name: this.title(n) }), remove = el.querySelector(".nm-emoji-own button");
    el.setAttribute("aria-label", title);
    el.querySelector("b").textContent = title;
    el.querySelector("label span").textContent = t("nomEmojiOwn");
    remove.textContent = t("nomRemove");
    remove.disabled = !n.emoji;
    const grid = this.grid(n);
    if (grid !== this.drawn) {
      // The one with the keyboard is drawn anew with the others.
      const on = el.querySelector(".nm-emoji-grid").contains(this.doc.activeElement) ? this.doc.activeElement.dataset.emoji : null;
      el.querySelector(".nm-emoji-grid").innerHTML = this.drawn = grid;
      if (on !== null) this.stop(this.ready.find((one) => one.dataset.emoji === on));
    }
    this.button.setAttribute("aria-expanded", "true");
  }

  grid(n) {
    const whose = new Map(Object.values(this.page.data.nominations).filter((other) => other.emoji && other.id !== n.id).map((other) => [other.emoji, other]));
    const stop = NominationEmoji.READY.includes(n.emoji) ? n.emoji : NominationEmoji.READY[0];
    return NominationEmoji.READY.map((emoji) => {
      const taken = whose.has(emoji) ? ` aria-disabled="true" title="${esc(this.taken(whose.get(emoji)))}"` : "";
      return `<button type="button" data-emoji="${emoji}" aria-pressed="${emoji === n.emoji}" tabindex="${emoji === stop ? 0 : -1}"${taken}>${NominationMark.emoji(emoji)}</button>`;
    }).join("");
  }

  taken(other) { return t("nominationEmojiTaken", { name: this.title(other) }); }

  say(words) {
    this.el.querySelector("[role=\"alert\"]").textContent = words;
    this.follow();
  }

  /** The keyboard goes to one of the ready ones, and Tab comes back to that one. */
  stop(one) {
    for (const other of this.ready) other.setAttribute("tabindex", other === one ? "0" : "-1");
    one.focus({ preventScroll: true });
  }

  /** A press beside the choice puts it away. What was typed goes to the caravan first: the field is left by that very press, and says so (`change`). It says nothing of what was sent already. */
  pointed(target) {
    if (!this.el) return;
    this.leads = !!target.closest(".nm-emoji-choice [data-emoji]");
    if (this.el.contains(target) || this.button?.contains(target)) return;
    if (["", this.refused].includes(this.field.value.trim()) || this.doc.activeElement !== this.field) this.hide();
  }

  key(event) {
    if (!this.el) return;
    if (event.key === "Escape") {
      event.preventDefault();
      event.stopPropagation();
      return void this.hide(true);
    }
    if (event.key === "Enter" && event.target === this.field && !event.isComposing) return void this.own();
    const { ready } = this, at = ready.indexOf(event.target), by = NominationEmoji.STEPS[event.key];
    if (at < 0 || !by) return;
    event.preventDefault();
    this.stop(ready[(at + by + ready.length) % ready.length]);
  }

  pressed(one) {
    this.leads = false;
    if (!one) return;
    if (one.getAttribute("aria-disabled") === "true") return void this.say(one.getAttribute("title"));
    this.take(one.dataset.emoji);
  }

  own() {
    const text = this.field.value.trim();
    if (text) this.take(text);
  }

  /** Gives the category `emoji`, "" for none. The choice may be shut, or stand at another category, before the caravan answers. */
  async take(emoji) {
    if (this.busy) return;
    const { page, id, el } = this;
    if (emoji === this.nomination.emoji) return void this.hide(true);
    this.busy = true;
    const edit = new NominationEdit(page.data.revision, {}, (op, body) => page.editor.post(op, body), () => page.load());
    try {
      await edit.send("save", { id, emoji });
      await page.load();
      if (this.el === el) this.hide(true);
    } catch (error) {
      if (this.el !== el) return void toast(this.refusal(error));
      this.refused = emoji;
      this.say(this.refusal(error));
    } finally {
      if (this.el === el) this.busy = false;
    }
  }

  /** Why the caravan did not take it. The categories may have been read anew by then (`NominationEdit`): the last change is what came between. */
  refusal(error) {
    const { data, rows } = this.page, { key, params } = error.data ?? {};
    if (key === "nominationEmojiTaken") return this.taken(data.nominations[params.nomination]);
    if (error.status === 409 && data.changes.length) return t("nomChanged", { who: rows.words.author(data.changes.at(-1)) });
    return errorWords(error);
  }

  /** Puts the choice by its button: under it, or over it where there is no room below (`anew`: which of the two is decided now). It stands on the page and goes with it when that is scrolled. */
  follow(anew = false) {
    const { el, button } = this, { GAP, EDGE } = NominationEmoji;
    if (!button) return;
    const at = button.getBoundingClientRect(), own = el.getBoundingClientRect(), high = own.bottom - own.top, wide = own.right - own.left;
    const { clientWidth, clientHeight } = this.doc.documentElement;
    if (anew) this.up = at.bottom + GAP + high > clientHeight - EDGE && at.top - GAP - high >= EDGE;
    el.style.left = `${window.scrollX + Math.max(EDGE, Math.min(at.left, clientWidth - EDGE - wide))}px`;
    el.style.top = `${window.scrollY + (this.up ? at.top - GAP - high : at.bottom + GAP)}px`;
  }
}
