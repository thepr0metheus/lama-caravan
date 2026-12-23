// The assembly shown in the machine page's launch block: the node a link opens it on, its ⋯ menu, its command kept open, its address
// copied and its note saved. The node pressed is the builder's (machine-build.js `nodes`), kept per assembly across the board's drawings.
import { api, copyText, toast } from "./utils.js";
import { t } from "./i18n.js";
import { CellStage } from "./launch-cell-stage.js";
import { LaunchPath } from "./launch-path.js";
import { CELL_LINES } from "./build-values.js";

export class CellDetailsControl {
  /** A link's ?tab= by the words of the window it opened before issue #104 → the node of the path that holds that panel now: the overview,
   *  the conversation (a node of its own until issue #676) and the log are the Power node's, the model's three texts the Model node's, the
   *  settings the Settings node's. A node's own name that is no old tab (quant, place, power, model) opens that node; `params` keeps its old
   *  meaning, the model's parameters. */
  static NODES = { overview: "power", log: "power", talk: "power", description: "model", params: "model", comment: "model", engine: "engine", settings: "params" };

  /** The node a link's ?tab= names, "" when it names none: the page then opens the assembly on its usual node. */
  static nodeOf(tab) {
    const said = String(tab || "");
    if (Object.hasOwn(CellDetailsControl.NODES, said)) return CellDetailsControl.NODES[said];
    return LaunchPath.STEPS.includes(said) ? said : "";
  }

  /** The tab of the Power node a link's ?tab= names, "" when it names none: the page then shows the tab it last showed of that assembly. */
  static tabOf(tab) {
    return Object.hasOwn(CellStage.TABS, String(tab)) ? String(tab) : "";
  }

  constructor() {
    this.arrived = false;
    // The assembly the link names was looked for among this machine's and was not there: what is picked after that is the person's answer to it.
    this.sought = false;
    this.bound = false;
    // The assembly whose launch command the operator keeps open (the ⋯'s Command opens it, its summary folds it): a drawing keeps it open.
    this.command = "";
  }

  /** A link to /machine?host=…&cell=…&tab=… opens that assembly in the block, once a page, on the node and the tab it names — and so picks its model
   *  on the list (MachineBuild.inspect, issue #152), by the cells the board has just told of: the builder has drawn none yet.
   *
   *  `node`, the machine as the board tells it, may have no such assembly: deleted, or never its own (issue #652). The path then says so
   *  (`build.absent`), while the machine is on the line — of a silent one the page does not know it. The link waits on, and opens the assembly
   *  if it comes to the board, until the person picks a model or an assembly: that ends it, so the words do not come back and nothing opens
   *  over what they picked. A model put back from /params before the first drawing is no such answer: an assembly that is here opens over it. */
  arrive(node, cells, build, href = globalThis.location?.href) {
    build.absent = null;
    if (this.arrived || !href) return false;
    const url = new URL(href, "http://localhost");
    const id = url.searchParams.get("cell");
    if (!id || url.searchParams.get("host") !== String(node.id)) return false;
    const here = cells.has(id);
    this.sought ||= !here;
    if (this.sought && build.everPicked) {
      this.arrived = true;
    } else if (here) {
      this.arrived = true;
      const tab = url.searchParams.get("tab");
      build.inspect(id, CellDetailsControl.nodeOf(tab), cells, CellDetailsControl.tabOf(tab));
      return true;
    } else if (node.online) {
      build.absent = { cell: id, host: node.name || node.id };
    }
    return false;
  }

  /** The assembly's settings asked for from elsewhere (the board's card): its Settings node on this machine's page, or that page opened on it. */
  open(id, host, build, href = globalThis.location?.href) {
    const url = new URL(href || "/", "http://localhost");
    if (url.pathname === "/machine" && url.searchParams.get("host") === String(host)) {
      build.inspect(id, "params");
      build.redraw();
      build.bringPath();
    } else globalThis.location.assign(`/machine?host=${encodeURIComponent(host)}&cell=${encodeURIComponent(id)}&tab=settings`);
  }

  /** The block of the assembly a press was made in (its shell carries the assembly's live figures, `data-cell-details-live`). */
  static viewOf(target) {
    return target?.closest?.("[data-cell-details-live]") || null;
  }

  closeMenu(view) {
    const menu = view?.querySelector(".cwh-menu");
    if (!menu || menu.hidden) return false;
    menu.hidden = true;
    view.querySelector("[data-cell-window-more]")?.setAttribute("aria-expanded", "false");
    return true;
  }

  bind(doc) {
    if (this.bound || !doc?.addEventListener) return;
    this.bound = true;
    doc.addEventListener("click", e => this.click(e));
    doc.addEventListener("keydown", e => {
      if (e.key !== "Escape") return;
      for (const view of doc.querySelectorAll("[data-cell-details-live]")) if (this.closeMenu(view)) e.stopImmediatePropagation();
    });
  }

  click(event) {
    const target = event.target;
    const view = CellDetailsControl.viewOf(target);
    if (!view) {
      for (const other of target?.ownerDocument?.querySelectorAll("[data-cell-details-live]") || []) this.closeMenu(other);
      return;
    }
    const id = String(view.dataset.cellId || "");
    if (target.closest("[data-cell-window-more]")) {
      const menu = view.querySelector(".cwh-menu");
      if (menu) {
        menu.hidden = !menu.hidden;
        target.closest("button").setAttribute("aria-expanded", String(!menu.hidden));
      }
      return;
    }
    // The ⋯'s Command: the builder shows the Settings node (`data-build-step`); its command is kept open across the drawing that shows it,
    // and opened at once in the block the page holds now — the builder's drawing may have written it before this press reached here. A
    // block opened asks the controller for the build's line (build-values.js CellLines): it is asked only while a block is open.
    if (target.closest("[data-cell-details-command]")) {
      this.command = id;
      const at = globalThis.CSS?.escape ? globalThis.CSS.escape(id) : id.replace(/["\\]/g, "\\$&");
      const command = target.ownerDocument?.querySelector?.(`[data-cell-details-live][data-cell-id="${at}"] .cell-details-command`);
      if (command) command.open = true;
      CELL_LINES.open(id);
    }
    const summary = target.closest(".cell-details-command > summary");
    if (summary) {
      this.command = summary.parentElement.open ? "" : id;
      if (this.command) CELL_LINES.open(id);
    }
    const copy = target.closest("[data-cell-window-copy], [data-cell-command-copy]");
    if (copy) this.copy(copy);
    const save = target.closest("[data-cell-note-save]");
    if (save) this.saveNote(save);
    this.closeMenu(view);
  }

  async copy(button) {
    const ok = await copyText(button.dataset.cellCommandCopy || button.dataset.cellWindowCopy || "");
    toast(t(ok ? "cwCopied" : "cwCopyFailed"));
  }

  async saveNote(button) {
    const view = button.closest("[data-cell-command]");
    button.disabled = true;
    try {
      await api("/api/topology/server-slot/note", { method: "POST",
        body: JSON.stringify({ cellId: view.dataset.cellCommand, note: view.querySelector(".nsd-note-input").value }) });
      toast(t("cellNoteSaved"));
    } catch (err) { toast(err.message); }
    finally { button.disabled = false; }
  }
}

export const CELL_DETAILS = new CellDetailsControl();
