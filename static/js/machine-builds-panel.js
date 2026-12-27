import { MachineBuildTargets } from "./machine-build-targets.js";
import { MachineBuildsList } from "./machine-builds-list.js";
import { BUILD_EMOJI } from "./build-emoji.js";
// #733. Page-local drawer controls. The persistent identity of a row is its assembly number, never its visible position.
import { CaravanIcon } from "./caravan-icons.js";
import { RackLegend } from "./ui-parts.js";
import { t } from "./i18n.js";
import { escapeHtml } from "./utils.js";

export class MachineBuildsPanel {
  static pages = new WeakMap();

  constructor(host) {
    this.host = host;
    this.query = "";
    this.folded = new Set();
  }

  static of(panel) {
    const host = panel?.querySelector?.("[data-build-host]")?.dataset?.buildHost;
    if (!host) return null;
    const doc = panel.ownerDocument;
    if (this.pages.get(doc)?.host !== host) this.pages.set(doc, new MachineBuildsPanel(host));
    return this.pages.get(doc);
  }

  static summary(node, counts) {
    return [node?.name || node?.id, MachineBuildsList.waits(node) ? t("nodeScoutWaiting") : MachineBuildsList.summary(counts, "buildsRunning")].filter(Boolean).join(" · ");
  }

  static head(node, counts, title) {
    const search = escapeHtml(t("buildsFind"));
    const summary = escapeHtml(this.summary(node, counts));
    const mixed = counts.checking && counts.checking < counts.cells ? " data-build-mixed" : "";
    return `<div class="build-heading" data-build-host="${escapeHtml(node?.id || "")}">${CaravanIcon.html("models")}`
      + `<span><b>${title}</b><small data-build-summary${mixed} title="${summary}">${summary}</small></span></div>`
      + `<label class="build-search">${CaravanIcon.html("search")}<input type="search" data-t="builds-search" autocomplete="off" placeholder="${search}" aria-label="${search}"></label>`;
  }

  /** The hint under the list and the region a refusal of a group's switch is said aloud in (on-demand-view.js `say`): drawn empty. */
  static foot() {
    return `<div class="build-foot">${CaravanIcon.html("grip")}${escapeHtml(t("buildsHint"))}</div>`
      + '<p class="sr-only" role="alert" data-t="on-demand-list-voice"></p>';
  }

  static bind(doc) {
    // UiMenus closes on outside clicks. Keep this drawer's choice across its own display controls only.
    doc.addEventListener("click", e => {
      const control = e.target.closest?.("[data-drawer-close],.edge-label");
      const tab = control?.closest?.("#machine-edge-builds");
      if (!tab) return;
      const panel = tab.querySelector(".machine-builds");
      const state = this.of(panel);
      if (!state) return;
      if (tab.dataset.open === "pinned" || !control.matches(".edge-label")) state.menu = this.openMenu(panel);
      if (state.menu) doc.addEventListener("click", () => {
        if (tab.dataset.open) this.showMenu(panel, state.menu);
      }, { once: true });
    }, true);
    doc.addEventListener("input", e => {
      const panel = e.target.closest?.(".machine-builds");
      if (!panel || !e.target.matches(".build-search input")) return;
      const state = this.of(panel);
      const previous = this.remember(panel);
      state.query = e.target.value;
      state.apply(panel);
      this.scroll(panel, previous);
      BUILD_EMOJI.drawn(panel);
    });
    doc.addEventListener("click", e => {
      const button = e.target.closest?.("[data-build-fold]");
      if (!button) return;
      const panel = button.closest(".machine-builds");
      const state = this.of(panel);
      if (!state) return;
      const previous = this.remember(panel);
      const { buildFold } = button.dataset;
      if (buildFold && !state.folded.delete(buildFold)) state.folded.add(buildFold);
      state.apply(panel);
      this.scroll(panel, previous);
      BUILD_EMOJI.drawn(panel);
    });
    // A group's menu opens in the list, under its heading. At the list's lower edge that is out of sight: the list brings it up whole (#737).
    doc.addEventListener("click", e => {
      const list = e.target.closest?.("[data-ui-menu-toggle]")?.closest("[data-machine-legend]");
      const menu = list?.querySelector(".ui-menu-list:not([hidden])");
      if (menu) list.scrollTop += Math.max(0, Math.ceil(menu.getBoundingClientRect().bottom - list.getBoundingClientRect().bottom));
    });
  }

  apply(panel) {
    const field = panel.querySelector(".build-search input");
    if (field.value !== this.query) field.value = this.query;
    const query = this.query.trim().toLowerCase();
    const counts = new Map();
    let hits = 0;
    for (const item of panel.querySelectorAll("[data-build-search],.on-demand-list-item--in")) {
      const group = item.dataset.odListGroup;
      const match = !query || !!item.dataset.buildSearch?.includes(query);
      const hidden = !match || this.folded.has(group);
      if (item.hidden !== hidden) item.hidden = hidden;
      if (match && item.hasAttribute("data-build-search")) {
        hits++;
        counts.set(group, (counts.get(group) || 0) + 1);
      }
    }
    for (const fold of panel.querySelectorAll("[data-build-fold]")) {
      const id = fold.dataset.buildFold;
      fold.setAttribute("aria-expanded", String(!this.folded.has(id)));
      const label = fold.querySelector("[data-build-count]");
      label.dataset.total ??= label.textContent;
      const count = query ? (counts.get(id) || 0) + "/" + label.dataset.total : label.dataset.total;
      if (label.textContent !== count) label.textContent = count;
    }
    MachineBuildTargets.paint(panel);
    const empty = panel.querySelector("[data-build-no-results]");
    if (empty) empty.hidden = !query || hits > 0;
  }

  static openMenu(panel) {
    const list = panel.querySelector(".ui-menu-list:not([hidden])");
    return list && list.parentElement.dataset.tId;
  }

  static remember(panel) {
    const list = panel?.querySelector?.("[data-machine-legend]");
    if (!list?.children) return null;
    const field = panel.querySelector(".build-search input");
    // The panel scales while opening. offsetTop and scrollTop both use unscaled CSS pixels.
    const first = list.scrollTop && [...list.children].find(el => !el.hidden && el.offsetTop + el.offsetHeight > list.scrollTop);
    return { key: first?.dataset?.legendKey, id: first?.dataset?.buildId, offset: first ? first.offsetTop - list.scrollTop : 0, height: first?.offsetHeight, scroll: list.scrollTop,
      start: field?.selectionStart, end: field?.selectionEnd, direction: field?.selectionDirection,
      menu: this.openMenu(panel) };
  }

  static scroll(panel, previous) {
    if (!previous) return;
    const list = panel.querySelector("[data-machine-legend]");
    const first = previous.key && [...list.children].find(el => !el.hidden && (previous.id
      ? el.dataset.buildId === previous.id : el.dataset.legendKey === previous.key));
    // Keep some of the button visible even if its new height is less than the old clipped portion.
    list.scrollTop = first ? first.offsetTop - (first.offsetHeight < previous.height ? Math.max(previous.offset, 3 - first.offsetHeight) : previous.offset) : previous.scroll;
  }

  static showMenu(panel, id) {
    const menu = [...panel.querySelectorAll(".ui-menu")].find(el => el.dataset.tId === id);
    if (!menu || menu.closest("[hidden]")) return;
    const popup = menu.querySelector(".ui-menu-list");
    popup.hidden = false;
    menu.querySelector("[data-ui-menu-toggle]").setAttribute("aria-expanded", "true");
  }

  static restore(root, previous) {
    const panel = root.querySelector?.(".machine-builds");
    const state = this.of(panel);
    if (!state) return;
    state.apply(panel);
    if (!previous) return;
    if (previous.menu) this.showMenu(panel, previous.menu);
    panel.querySelector(".build-search input").setSelectionRange(previous.start, previous.end, previous.direction);
    this.scroll(panel, previous);
  }

  /** The page or the list was drawn: the rows stand where they stay, the drawer is open as it was and the keyboard is back in it. */
  static settled(root) {
    BUILD_EMOJI.drawn(root.querySelector?.(".machine-builds"));
  }

  static update(list, rows, root, head, drawer) {
    const panel = list?.closest?.(".machine-builds");
    if (!panel) return false;
    const summary = panel.querySelector("[data-build-summary]");
    const counts = head.band.counts();
    const words = this.summary(head.node, counts);
    if (summary.textContent !== words) {
      summary.textContent = words;
      summary.title = words;
      summary.toggleAttribute("data-build-mixed", !!counts.checking && counts.checking < counts.cells);
    }
    const items = new Map([...list.children].map(el => [el.dataset.legendKey, el]));
    const next = rows.map(row => [RackLegend.keyOf(row), RackLegend.sumOf(row)]);
    const same = (el, row, sum) => el?.dataset.legendSum === sum && (!row.build ||
      (el.dataset.buildSearch === row.search && el.className === "ui-legend-item " + row.itemCls));
    // What moves by itself is written into the items that stay: they never become others by it (#737).
    rows.forEach((row, i) => { if (row.live && same(items.get(next[i][0]), row, next[i][1])) row.live.write(items.get(next[i][0])); });
    if (items.size === rows.length && next.every(([key, sum], i) => list.children[i].dataset.legendKey === key && same(items.get(key), rows[i], sum))) {
      this.settled(root);
      return true;
    }
    const previous = this.remember(panel);
    const active = root.ownerDocument.activeElement;
    const focused = list.contains(active) && drawer.focused(root, active);
    rows.forEach((row, i) => {
      const [key, sum] = next[i];
      let el = items.get(key);
      items.delete(key);
      if (!same(el, row, sum)) {
        const template = root.ownerDocument.createElement("template");
        template.innerHTML = RackLegend.item(row);
        const fresh = template.content.firstElementChild;
        fresh.dataset.legendSum = sum;
        if (el) el.replaceWith(fresh);
        el = fresh;
      }
      if (list.children[i] !== el) list.insertBefore(el, list.children[i] || null);
    });
    for (const el of items.values()) el.remove();
    this.restore(root, previous);
    if (focused && active !== root.ownerDocument.activeElement && !head.map.plan?.dragging) {
      drawer.resume(root, focused);
    }
    this.settled(root);
    return true;
  }
}
