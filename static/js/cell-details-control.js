// The assembly shown in the machine page's launch block: the node a link opens it on, its ⋯ menu, its address copied and its note typed and saved. The node
// pressed is the builder's (machine-build.js `nodes`), kept per assembly across the board's drawings; the ⋯'s launch command and details are the Settings
// node's (cell-settings.js).
import { copyText, toast } from "./utils.js";
import { CellDetails } from "./cell-details.js";
import { NOTE_DRAFTS } from "./cell-note.js";
import { CellSettingsStep } from "./cell-settings-step.js";
import { t } from "./i18n.js";
import { InPlace } from "./in-place.js";
import { CellStage } from "./launch-cell-stage.js";
import { LaunchPath } from "./launch-path.js";
import { ServerDetail } from "./server-detail.js";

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
    const button = view?.querySelector('[data-cell-window-more][aria-expanded="true"]');
    if (!button) return false;
    button.nextElementSibling.hidden = true;
    button.setAttribute("aria-expanded", "false");
    return true;
  }

  bind(doc) {
    if (this.bound || !doc?.addEventListener) return;
    this.bound = true;
    doc.addEventListener("click", e => this.click(e));
    doc.addEventListener("input", e => this.typed(e.target));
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
    const more = target.closest("[data-cell-window-more]");
    if (more) {
      // The path and the Place card each have their own copy of the tools.
      const menu = more.nextElementSibling;
      const opening = menu.hidden;
      this.closeMenu(view);
      if (opening) {
        menu.hidden = false;
        more.setAttribute("aria-expanded", "true");
      }
      return;
    }
    const copy = target.closest("[data-cell-window-copy]");
    if (copy) this.copy(copy);
    const save = target.closest("[data-cell-note-save]");
    if (save) this.saveNote(save);
    this.closeMenu(view);
  }

  async copy(button) {
    const ok = await copyText(button.dataset.cellWindowCopy || "");
    toast(t(ok ? "cwCopied" : "cwCopyFailed"));
  }

  /** A word typed into the note of an assembly is the page's until it is saved (cell-note.js NoteDrafts). */
  typed(field) {
    if (!field?.matches?.(".nsd-note-input")) return;
    NOTE_DRAFTS.type(CellDetailsControl.noted(field), field.value);
    this.followNote(field.ownerDocument);
  }

  /** The assembly whose details `el` stands in. */
  static noted(el) { return el.closest("[data-cell-command]").dataset.cellCommand; }

  async saveNote(button) {
    const doc = button.ownerDocument, id = CellDetailsControl.noted(button);
    const saved = NOTE_DRAFTS.save(id, CellDetails.titleIn(doc, id) || id);
    this.followNote(doc);
    await saved;
    this.followNote(doc);
  }

  /** The note of the assembly shown, drawn where it stands as it is now: a word was typed, a save set out or came back, the board was read (topology-render.js) —
   *  also a reading the page is not drawn of, because of the very caret in this field: somebody else's note is told at once. */
  followNote(doc) {
    for (const row of doc.querySelectorAll('[data-cell-command] > [data-in-place="note"]')) {
      InPlace.write(row, CellSettingsStep.detailHtml(ServerDetail.noteRow(CellDetailsControl.noted(row))));
    }
  }
}

export const CELL_DETAILS = new CellDetailsControl();
