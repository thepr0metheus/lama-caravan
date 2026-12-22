// The shared pages and /hf have separate dictionaries. Neither has to load the other's words to draw the same controls.
import { CaravanIcon } from "./caravan-icons.js";
import { escapeHtml } from "./utils.js";

CaravanIcon.install(globalThis.document);

export class PageTheme {
  static stored(storage) { return storage.getItem("llamacppAdminTheme") || "dark"; }
}

export class HeaderLanguage {
  constructor(doc) {
    this.doc = doc;
    this.root = doc.getElementById("langSelect");
    this.trigger = doc.getElementById("langTrigger");
    this.code = doc.getElementById("langTriggerCode");
    this.menu = doc.getElementById("langMenu");
  }

  render(languages, current) {
    const selected = languages.find((item) => item.code === current) || languages[0];
    if (this.code) this.code.textContent = selected.code.toUpperCase();
    // A board refresh also applies the language. Leave a focused option in place while the language is unchanged.
    if (!this.menu || this.menu.dataset.renderedLang === selected.code) return;
    // The picture tells the rows apart for the eye alone: a screen reader hears the language's name, once.
    this.menu.innerHTML = languages.map(({ code, label, emoji }) => {
      const on = code === selected.code;
      return `<li class="lang-option${on ? " selected" : ""}" role="option" data-lang="${escapeHtml(code)}" aria-selected="${on}">`
        + `<span class="lang-emoji" aria-hidden="true">${escapeHtml(emoji)}</span><span class="lang-name">${escapeHtml(label)}</span></li>`;
    }).join("");
    this.menu.dataset.renderedLang = selected.code;
  }

  show(open) {
    this.menu.hidden = !open;
    this.trigger.setAttribute("aria-expanded", String(open));
  }

  bind(pick) {
    if (!this.root || !this.trigger || !this.menu) return;
    this.trigger.addEventListener("click", (event) => {
      event.stopPropagation();
      this.show(this.menu.hidden);
    });
    this.menu.addEventListener("click", (event) => {
      const option = event.target.closest(".lang-option");
      if (!option) return;
      this.show(false);
      this.trigger.focus?.();
      pick(option.dataset.lang);
    });
    this.root.addEventListener("keydown", (event) => this.key(event));
    this.doc.addEventListener("click", (event) => {
      if (!this.menu.hidden && !this.root.contains(event.target)) this.show(false);
    }, true);
    this.doc.addEventListener("keydown", (event) => {
      if (event.key === "Escape" && !this.menu.hidden) {
        this.show(false);
        this.trigger.focus?.();
      }
    });
  }

  key(event) {
    const option = event.target.closest(".lang-option");
    if (option && ["Enter", " "].includes(event.key)) {
      event.preventDefault();
      option.click();
      return;
    }
    if (event.key === "Tab" && !this.menu.hidden) {
      this.show(false);
      this.trigger.focus();
      return;
    }
    if (!["ArrowUp", "ArrowDown", "Home", "End"].includes(event.key)) return;
    const rows = Array.from(this.menu.children);
    if (!rows.length) return;
    event.preventDefault();
    this.show(true);
    const step = event.key === "ArrowDown" ? 1 : -1;
    let index = option ? (rows.indexOf(option) + rows.length + step) % rows.length : rows.indexOf(this.menu.querySelector(".selected"));
    if (event.key === "Home") index = 0;
    if (event.key === "End") index = rows.length - 1;
    rows[index].tabIndex = -1;
    rows[index].focus();
  }
}
