// The bar's machines, on every page: a button that opens the machines connected to the caravan, each a link to its own page (the owner,
// 2026-10-29: "and buttons to all the connected machines, by a drop-down list is fine"), and the way to a machine's hardware map (issue #117,
// the owner: «его надо было куда-то в этот ряд, а не второй строкой» — it stood in the head of a machine's page and pushed it onto a second
// line). The bar is one template (scripts/gen_header.py), and a page's own script starts this class: /hf, which does not load the shared
// dictionary, hands in its own table, which holds these keys with the same words.
//
// A list is read when its button is pressed, each time: a machine connected a moment ago is in it, and a page that nobody opens the list on
// asks nothing. What is not known is said: while it reads, when it failed and why, when there are no machines.
import { BoardView } from "./board-view.js";
import { escapeHtml } from "./utils.js";

/** Where a machine's hardware map stands (issue #109): /hardware?host=<id>, and which machine a page shows there. The map's page reads the
 *  same address (hardware-page.js); scripts/test_js_header_machines.py holds the two to one address. */
export class HardwareView {
  static PATH = "/hardware";
  static PARAM = "host";

  /** `loc`: where the page stands (`location`), a parameter so a test needs no window. */
  constructor(loc = globalThis.location) {
    const onMap = String(loc?.pathname || "") === HardwareView.PATH;
    const id = new URLSearchParams(String(loc?.search || "")).get(HardwareView.PARAM);
    // The machine whose map this page shows; "" on the map that names none, which says so; null on any other page.
    this.machine = onMap ? String(id || "").trim() : null;
  }

  /** The address of a machine's map. */
  static url(hostId) { return `${HardwareView.PATH}?${HardwareView.PARAM}=${encodeURIComponent(String(hostId))}`; }
}

/** One of the bar's lists of machines: its button, the menu it opens, and where each machine's row leads. */
export class MachineList {
  /** The bar's two lists: the machines' pages, and their hardware maps (issue #117). Each is where it stands in the bar and where its rows lead;
   *  a third would be a row here. */
  static KINDS = {
    pages: { box: "headerMachines", button: "headerMachinesBtn", menu: "headerMachinesMenu", row: "header-machine", url: (id) => BoardView.url(id) },
    hardware: { box: "headerHardware", button: "headerHardwareBtn", menu: "headerHardwareMenu", row: "header-hardware-machine",
                url: (id) => HardwareView.url(id) },
  };

  /** `here`: the machine this page shows of the list's kind — its ROW says so, the button does not (issue #277, п. 5: the button opens a
   *  list, it is not the page the reader is on); "" for a page of the kind that names none — that page IS the list's own, and the button
   *  says so; null on a page of another kind. */
  constructor(kind, { doc, get, words, here = null }) {
    if (!(kind in MachineList.KINDS)) throw new Error(`MachineList: no kind "${kind}" (${Object.keys(MachineList.KINDS).join(", ")})`);
    this.kind = MachineList.KINDS[kind];
    this.doc = doc;
    this.get = get;       // (url) → a promise of the parsed answer; it throws when the controller refuses
    this.words = words;   // (key, values) → the words in the page's language
    this.here = here === null || here === undefined ? null : String(here);
    this.asked = 0;       // the newest reading: an older one that lands later says nothing
    this.box = this.button = this.menu = null;
  }

  // Binds once; false on a page whose bar has no such list (a test's bare page).
  bind() {
    const $ = (id) => this.doc?.getElementById?.(id);
    this.box = $(this.kind.box);
    this.button = $(this.kind.button);
    this.menu = $(this.kind.menu);
    if (!this.box || !this.button || !this.menu) return false;
    // Only the kind's own page that names no machine (the map that names none) is the button's page; a page OF a machine is named by its
    // row in the menu, not by the button that opens the list (issue #277, п. 5: 🖥 glowed «current page» on a machine's page).
    if (this.here === "") this.button.setAttribute("aria-current", "page");
    this.button.addEventListener("click", (event) => {
      event.stopPropagation();
      return this.menu.hidden ? this.open() : this.close();
    });
    // Capture phase, as the account menu's: the board's delegated click router stops most clicks before a bubbling listener sees them.
    this.doc.addEventListener("click", (event) => { if (!this.box.contains(event.target)) this.close(); }, true);
    this.doc.addEventListener("keydown", (event) => { if (event.key === "Escape" && !this.menu.hidden) this.close(); });
    return true;
  }

  close() {
    this.menu.hidden = true;
    this.button.setAttribute("aria-expanded", "false");
  }

  async open() {
    this.menu.hidden = false;
    this.button.setAttribute("aria-expanded", "true");
    const asked = ++this.asked;
    this.menu.innerHTML = this.noteHtml(this.words("headerMachinesReading"));
    const html = await this.get("/api/machines").then((answer) => this.listHtml(answer),
      (err) => this.noteHtml(this.words("headerMachinesFailed", { error: err?.message || String(err) })));
    if (asked === this.asked) this.menu.innerHTML = html;
  }

  noteHtml(words) {
    return `<div class="topbar-machines-note" data-t="header-machines-note">${escapeHtml(words)}</div>`;
  }

  // An answer with no list is not "no machines": that says the fleet is empty, and it may be nothing of the kind.
  listHtml(answer) {
    if (!Array.isArray(answer?.machines)) return this.noteHtml(this.words("headerMachinesFailed", { error: "no list in the answer" }));
    if (!answer.machines.length) return this.noteHtml(this.words("headerMachinesNone"));
    return answer.machines.map((machine) => this.rowHtml(machine)).join("");
  }

  rowHtml({ id, name, online }) {
    const key = String(id);
    const here = this.here === key ? ' aria-current="page"' : "";
    const off = online ? "" : `<span class="topbar-machine-off">${escapeHtml(this.words("headerMachineOff"))}</span>`;
    return `<a class="topbar-machine" role="menuitem" href="${escapeHtml(this.kind.url(key))}" data-t="${this.kind.row}" data-t-id="${escapeHtml(key)}"${here}>`
      + `<span class="topbar-machine-dot${online ? " on" : ""}" aria-hidden="true"></span><span>${escapeHtml(String(name || key))}</span>${off}</a>`;
  }
}

/** The bar's machines: the list of their pages, and the way to a machine's hardware map. */
export class HeaderMachines {
  /** `view`: where this page stands among the board's two views (a machine's page names its machine); `map`: which machine's hardware map it
   *  shows, if it is the map's page. */
  constructor({ doc = globalThis.document, get, words, view = new BoardView(), map = new HardwareView() } = {}) {
    this.doc = doc;
    this.view = view;
    this.pages = new MachineList("pages", { doc, get, words, here: view.machine });
    this.maps = new MachineList("hardware", { doc, get, words, here: map.machine });
    // What the way to the hardware map is on this page: "link", "list", or "" before binding and on a bar without it.
    this.hardware = "";
  }

  // Binds once; false on a page whose bar has no list of machines (a test's bare page).
  bind() {
    if (!this.pages.bind()) return false;
    this.hardware = this.bindHardware();
    return true;
  }

  /** The way to a hardware map (issue #117). On a machine's page it is a link to that machine's map, as the head of the page had it. Anywhere
   *  else no machine is named, and /hardware with none can only say so: the list of the machines stands there instead, each row to its map.
   *  Says which it is: "link", "list", or "" on a bar without it. */
  bindHardware() {
    const link = this.doc?.getElementById?.("headerHardwareLink");
    const button = this.doc?.getElementById?.("headerHardwareBtn");
    if (!link || !button) return "";
    if (this.view.machine) {
      link.setAttribute("href", HardwareView.url(this.view.machine));
      link.hidden = false;
      button.hidden = true;
      return "link";
    }
    return this.maps.bind() ? "list" : "";
  }
}
