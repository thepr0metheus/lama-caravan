import { MachineBuildsPanel } from "./machine-builds-panel.js";
import { CaravanIcon } from "./caravan-icons.js";
// The machine's three edge panels (#491, #671). Hover and keyboard focus preview a panel. A press pins it until dismissal.
// The state lives on the tab, so a closed tab can retain keyboard focus without reopening via the board monitor's :focus-within.
import { t } from "./i18n.js";
import { escapeHtml } from "./utils.js";

export class MachineDrawer {
  static TAB = '[data-t="machine-edge-tab"]';
  static OPEN = ".machine-drawer .edge-tab[data-open]";
  static BUILDS = "#machine-edge-builds[data-open]";
  static DISK = '[data-t="machine-edge-panel"][data-t-id="disk"]';

  constructor(models, disk, builds, counts, node) {
    Object.assign(this, { models, disk, builds, counts, node });
  }

  tab(id, title, hint, content, panelClass = "") {
    const label = escapeHtml(t(title));
    const key = "machine-edge-" + id;
    const builds = id === "builds";
    const heading = builds ? MachineBuildsPanel.head(this.node, this.counts, label) : label;
    return `<section id="${key}" class="edge-tab" data-t="machine-edge-tab" data-t-id="${id}">`
      + `<button type="button" class="edge-label" aria-expanded="false" aria-controls="${key}-panel" title="${escapeHtml(t(hint))}">`
      + `<span>${label}</span>${id === "builds" ? MachineDrawer.dot(this.counts) : ""}</button>`
      + `<div id="${key}-panel" class="edge-panel${panelClass}" data-t="machine-edge-panel" data-t-id="${id}" role="region" aria-label="${label}">`
      + `<div class="machine-panel-head">${heading}<button type="button" data-drawer-close aria-label="${escapeHtml(t("close"))}">${CaravanIcon.html("close")}</button></div>`
      + content + (builds ? MachineBuildsPanel.foot() : "") + "</div></section>";
  }

  static status({ running, cells }) {
    return running ? t("machineBandRunning", { n: running, m: cells }) : "";
  }

  static dot(counts) {
    const status = MachineDrawer.status(counts);
    return `<i class="machine-running" role="img" aria-label="${escapeHtml(status)}"${status ? "" : " hidden"}></i>`;
  }

  html() {
    return `<aside class="edge-drawer machine-drawer" data-t="machine-edge-drawer">`
      + this.tab("models", "machineModelsTitle", "machineDrawerModelsHint", this.models, " wide machine-main")
      + this.tab("disk", "modelDiskDisk", "machineDrawerDiskHint", this.disk)
      + this.tab("builds", "cellsDividerLabel", "machineDrawerBuildsHint", this.builds, " machine-builds")
      + "</aside>";
  }

  static show(tab, mode, restoring = false) {
    const opening = !restoring && mode && !tab.dataset.open && tab.id === "machine-edge-builds";
    for (const other of tab.parentElement.querySelectorAll(MachineDrawer.TAB)) {
      if (other === tab && mode) other.dataset.open = mode;
      else delete other.dataset.open;
      other.querySelector(".edge-label").setAttribute("aria-expanded", String(other === tab && !!mode));
    }
    if (opening) tab.dispatchEvent(new CustomEvent("builds-open", { bubbles: true }));
  }

  static close(tab) {
    tab.querySelector(".edge-label").focus({ preventScroll: true });
    MachineDrawer.show(tab, null);
  }

  static bind(doc, layerAbove) {
    MachineBuildsPanel.bind(doc);
    const open = () => doc.querySelector(MachineDrawer.OPEN);
    const dragging = () => doc.documentElement.classList.contains("machine-dragging");
    doc.addEventListener("pointerover", (e) => {
      if (e.pointerType !== "mouse" || e.buttons || dragging()) return;
      const tab = e.target.closest(".edge-label")?.closest(MachineDrawer.TAB);
      if (tab && !tab.contains(e.relatedTarget) && open()?.dataset.open !== "pinned") MachineDrawer.show(tab, "hover");
    });
    doc.addEventListener("pointerout", (e) => {
      const tab = e.target.closest(MachineDrawer.TAB);
      if (tab?.dataset.open === "hover" && !tab.contains(e.relatedTarget) && !dragging() && !e.buttons) MachineDrawer.show(tab, null);
    });
    doc.addEventListener("focusin", (e) => {
      const tab = e.target.closest(MachineDrawer.TAB);
      if (tab && e.target.matches(".edge-label:focus-visible") && !tab.dataset.open) MachineDrawer.show(tab, "focus");
      if (tab && e.target.closest(".edge-panel")) MachineDrawer.show(tab, "pinned");
    });
    doc.addEventListener("focusout", (e) => {
      const tab = e.target.closest(MachineDrawer.TAB);
      if (tab?.dataset.open && e.relatedTarget && !tab.contains(e.relatedTarget) && !dragging() && !layerAbove(doc)) MachineDrawer.show(tab, null);
    });
    let began = null;
    doc.addEventListener("pointerdown", (e) => { began = e.target; }, true);
    doc.addEventListener("click", (e) => {
      // The confirmation buttons hide their dialog before the click bubbles here.
      if (e.target.closest("#confirmOverlay")) return;
      const tab = e.target.closest(MachineDrawer.TAB);
      // A click on the tab itself is one on the shade of its pinned panel, or a press begun on one part of the tab and let go over another: that one is of
      // the part it began on (#750).
      const at = e.target === tab && began ? began : e.target;
      if (tab && at.closest(".edge-label")) {
        if (tab.dataset.open === "pinned") MachineDrawer.close(tab);
        else MachineDrawer.show(tab, "pinned");
      } else if (tab && (at === tab || e.target.closest("[data-drawer-close]"))) MachineDrawer.close(tab);
      else if (!tab && open() && !layerAbove(doc)) MachineDrawer.close(open());
    });
    doc.addEventListener("keydown", (e) => {
      const drawer = e.target.closest?.(".machine-drawer");
      if (drawer && e.target.matches(".edge-label") && ["ArrowUp", "ArrowDown"].includes(e.key)) {
        e.preventDefault();
        const labels = [...drawer.querySelectorAll(".edge-label")];
        const step = e.key === "ArrowDown" ? 1 : -1;
        labels[(labels.indexOf(e.target) + step + labels.length) % labels.length].focus({ preventScroll: true });
        return;
      }
      if (e.key !== "Escape" || e.defaultPrevented || dragging() || !open() || layerAbove(doc)) return;
      e.preventDefault();
      e.stopImmediatePropagation();
      MachineDrawer.close(open());
    });
  }

  /** Leave room below the lanes for the group targets, even with the phone's wrapped header. */
  static exposeMap(doc) {
    const map = doc.querySelector?.(".machine-map");
    if (map?.getBoundingClientRect?.().bottom > doc.defaultView?.innerHeight * 0.6) map.scrollIntoView({ block: "start" });
  }

  /** Touch can capture the pointer on its source. Read the real drop surface, including a tab reached from a lane. */
  static carry(doc, el, y) {
    const tab = el?.closest?.(".edge-label")?.closest?.(MachineDrawer.TAB);
    if (tab && tab.dataset.open !== "pinned") MachineDrawer.show(tab, "pinned");
    const builds = doc.querySelector?.(MachineDrawer.BUILDS);
    if (!builds) return false;
    // Keep a list drag over its original rows. Going above the panel exposes the lanes even on a phone.
    const fromList = doc.documentElement?.classList?.contains?.("machine-from-builds");
    if (fromList) {
      if (y >= builds.querySelector(".machine-builds").getBoundingClientRect().top) return false;
      MachineDrawer.exposeMap(doc);
      doc.documentElement.classList.remove("machine-from-builds");
    }
    const bottom = doc.querySelector(".machine-map").getBoundingClientRect().bottom + "px";
    if (builds.style.getPropertyValue("--map-bottom") === bottom) return !!fromList;
    builds.style.setProperty("--map-bottom", bottom);
    return true;
  }

  /** A redraw must keep the focused tab open and return the keyboard to its control. A control of a group's panel says whose panel it stands in
   *  (`panel`, the group's id): a drawing that takes the panel away has an anchor for the keyboard — the group's own «…» (on-demand-view.js). */
  static focused(root, control) {
    const tab = control?.closest?.(MachineDrawer.TAB);
    if (!tab || !root?.contains?.(tab)) return null;
    return { pick: control.dataset.machinePick, fold: control.dataset.buildFold, tab: tab.dataset.tId, mode: tab.dataset.open, hook: control.dataset.t, id: control.dataset.tId,
             close: control.matches("[data-drawer-close]"), menu: control.closest(".ui-menu")?.dataset.tId,
             action: control.dataset.odListPress, group: control.dataset.odListGroup,
             panel: control.closest("[data-od-list-form]")?.dataset.odListForm || null,
             figure: control.dataset.odListFigure ? control : null };
  }

  static menuControl(tab, focus) {
    const menu = [...tab.querySelectorAll(".ui-menu")].find((el) => el.dataset.tId === focus.menu);
    if (!menu) return null;
    const item = focus.action && [...menu.querySelectorAll("[data-od-list-press]")].find((el) =>
      el.dataset.odListPress === focus.action && el.dataset.odListGroup === focus.group && !el.disabled && !el.closest("[hidden]"));
    return item || menu.querySelector("[data-ui-menu-toggle]");
  }

  /** Number inputs expose no selectionStart. Reuse the editor while the same figure is being edited. */
  static figureControl(tab, field) {
    const fresh = [...tab.querySelectorAll("[data-od-list-figure]")].find((el) =>
      el.dataset.odListFigure === field.dataset.odListFigure && el.name === field.name);
    if (!fresh || fresh === field || fresh.value !== field.value) return fresh;
    fresh.replaceWith(field);
    return field;
  }

  static resume(root, focus) {
    const tab = [...root.querySelectorAll(MachineDrawer.TAB)].find((el) => el.dataset.tId === focus.tab);
    if (!tab) return;
    MachineDrawer.show(tab, focus.mode, true);
    const control = focus.close ? tab.querySelector("[data-drawer-close]")
      : focus.pick ? [...tab.querySelectorAll("[data-machine-pick]")].find(el => el.dataset.machinePick === focus.pick)
      : focus.fold ? [...tab.querySelectorAll("[data-build-fold]")].find(el => el.dataset.buildFold === focus.fold)
      : focus.figure ? MachineDrawer.figureControl(tab, focus.figure)
      : focus.menu ? MachineDrawer.menuControl(tab, focus)
      : focus.hook && [...tab.querySelectorAll("[data-t]")].find((el) => el.dataset.t === focus.hook && el.dataset.tId === focus.id && !el.hidden);
    // A control of a group's panel the drawing took away (its Save closed the panel): while the group stands the keyboard rests on the
    // group's «…», the anchor every write of the group returns to; once the group is gone with the panel (a delete) it rests on the tab's label.
    const anchor = !control && focus.panel ? [...tab.querySelectorAll('[data-t="on-demand-list-menu"]')]
      .find((el) => el.dataset.tId === focus.panel)?.querySelector("[data-ui-menu-toggle]") : null;
    const label = tab.querySelector(".edge-label");
    (control || anchor || label).focus({ preventScroll: true });
    if (!focus.mode) MachineDrawer.show(tab, null);
  }
}
