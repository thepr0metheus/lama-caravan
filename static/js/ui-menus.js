// The parts' "⋯" menus come alive here (ui-parts.js, Menu), for every screen at once: one listener on the document, bound
// once by the page's entry. A menu opens by its button, and closes by its button again, by Escape (the focus back on its
// button), by a click anywhere outside it, and when one of its items is chosen — the item's own listener, the board's,
// runs as well: the menu only steps out of the way. A choice that stays in the menu may ask for confirmation above it.
// The confirmation takes its own clicks and Escape. One menu is open at a time.
//
// Escape that closes a menu is the menu's: no listener after this one sees it, and the cell window's own Escape stands
// aside while a menu is open over it (card-fold.js, FoldPeek.LAYERS) — a menu over a window closes before the window does.

export class UiMenus {
  static TOGGLE = "[data-ui-menu-toggle]";
  static LIST = ".ui-menu-list";

  constructor(doc) {
    this.doc = doc;
    this.bound = false;
  }

  bind() {
    if (this.bound || !this.doc?.addEventListener) return;
    this.bound = true;
    this.doc.addEventListener("click", (e) => this.onClick(e));
    this.doc.addEventListener("keydown", (e) => this.onKey(e));
  }

  /** The menus open now, each with its button. */
  open() {
    return [...(this.doc?.querySelectorAll?.(`${UiMenus.LIST}:not([hidden])`) || [])]
      .map((list) => ({ list, toggle: list.closest(".ui-menu")?.querySelector(UiMenus.TOGGLE) || null }));
  }

  show(list, toggle) {
    list.hidden = false;
    toggle?.setAttribute("aria-expanded", "true");
    toggle?.closest?.(".build-line")?.querySelector(".ui-legend-grip")?.setAttribute("aria-expanded", "true");
  }

  /** Close every open menu; the focus goes back to the button of the last one when `refocus`. */
  closeAll(refocus = false) {
    const open = this.open();
    for (const { list, toggle } of open) {
      list.hidden = true;
      toggle?.setAttribute("aria-expanded", "false");
      toggle?.closest?.(".build-line")?.querySelector(".ui-legend-grip")?.setAttribute("aria-expanded", "false");
    }
    if (refocus && open.length) {
      const last = open.at(-1);
      const handle = last.list.dataset?.fromGrip && last.toggle?.closest(".build-line")?.querySelector(".ui-legend-grip");
      (handle || last.toggle)?.focus?.();
    }
    return open.length > 0;
  }

  onClick(e) {
    const target = e.target;
    if (target?.closest?.("#confirmOverlay")) return;
    const grip = target?.closest?.(".build-line .ui-legend-grip");
    const toggle = grip?.closest(".build-line").querySelector(UiMenus.TOGGLE) || target?.closest?.(UiMenus.TOGGLE);
    if (toggle) {
      const list = toggle.closest(".ui-menu")?.querySelector(UiMenus.LIST);
      const wasOpen = list ? !list.hidden : false;
      this.closeAll();
      if (list && !wasOpen) {
        if (grip) list.dataset.fromGrip = "true";
        else if (list.dataset) delete list.dataset.fromGrip;
        this.show(list, toggle);
      }
      return;
    }
    const item = target?.closest?.(".ui-menu-item");
    if (item) {
      if (!item.hasAttribute("data-ui-menu-keep-open")) this.closeAll();
      return;
    }
    if (!target?.closest?.(UiMenus.LIST)) this.closeAll();
  }

  onKey(e) {
    if (this.doc.querySelector?.("#confirmOverlay:not([hidden])")) return;
    const direction = { ArrowUp: -1, ArrowDown: 1 }[e.key];
    const row = direction && e.target?.closest?.(".machine-builds .build-line");
    if (row && e.target.closest(".ui-menu,.ui-legend-grip")) {
      e.preventDefault();
      const list = row.querySelector(UiMenus.LIST);
      if (list.hidden) e.target.click();
      const items = [...list.querySelectorAll(".ui-menu-item:not(:disabled)")];
      const i = items.indexOf(e.target);
      const index = i < 0 ? (direction > 0 ? 0 : items.length - 1) : (i + direction + items.length) % items.length;
      items[index]?.focus();
      return;
    }
    if (e.key !== "Escape") return;
    if (this.closeAll(true)) e.stopImmediatePropagation?.();
  }
}

export const UI_MENUS = new UiMenus(globalThis.document);
