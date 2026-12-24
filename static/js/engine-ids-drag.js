// The order of the engine IDs by drag (#649, step 2): a row of the block is taken by its grip and dropped on another — on its upper half to
// stand before it, on its lower half to stand after it, on the last one's lower half to stand last. The order is the one the tabs of
// /params follow, so the drop is written at once (EngineIds.move) and the list is read again from the controller. Only an administrator
// drags; a drop on nothing, or on the row itself, writes nothing.
export class EngineIdsDrag {
  /** `doc`: the page's document; `ids`: EngineIds. */
  constructor({ doc, ids }) {
    Object.assign(this, { doc, ids });
    this.number = ""; this.mark = null;
  }

  bind() {
    this.doc.addEventListener("dragstart", (event) => this.start(event));
    this.doc.addEventListener("dragover", (event) => this.over(event));
    this.doc.addEventListener("drop", (event) => this.drop(event));
    this.doc.addEventListener("dragend", () => this.end());
  }

  start(event) {
    // Every drag starts here: one that is not a row's (text, a link) forgets the last row, whose `dragend` may never have come (its row
    // was drawn anew while it was dragged).
    this.end();
    if (!this.ids.admin()) return;
    const row = event.target.closest?.("[data-engine-id-drag]");
    if (!row) return;
    this.number = row.dataset.engineIdDrag;
    event.dataTransfer.effectAllowed = "move";
    event.dataTransfer.setData("text/plain", this.number);
  }

  /** Where a drop on `row` at `clientY` would land: the number of the row it goes before, "" for the end, null for nowhere. */
  place(row, clientY) {
    const number = row.dataset.engineIdDrop;
    if (!number || number === this.number) return null;
    const box = row.getBoundingClientRect?.();
    const lower = box && box.height > 0 && clientY > box.top + box.height / 2;
    if (!lower) return { before: number, side: "before" };
    const next = row.nextElementSibling?.dataset?.engineIdDrop;
    return next === this.number ? null : { before: next || "", side: "after" };
  }

  over(event) {
    const row = this.number ? event.target.closest?.("[data-engine-id-drop]") : null;
    const place = row ? this.place(row, event.clientY) : null;
    if (!place) return this.unmark();
    event.preventDefault(); event.dataTransfer.dropEffect = "move";
    this.show(row, place.side);
  }

  /** The line where the row would land. Written at each move of the mouse: a drawing of the page takes it off a row that stands. */
  show(row, side) {
    if (this.mark?.row !== row || this.mark.side !== side) this.unmark();
    row.classList.add(`is-drop-${side}`);
    this.mark = { row, side };
  }

  unmark() {
    if (this.mark) this.mark.row.classList.remove(`is-drop-${this.mark.side}`);
    this.mark = null;
  }

  drop(event) {
    const row = this.number ? event.target.closest?.("[data-engine-id-drop]") : null;
    const place = row ? this.place(row, event.clientY) : null;
    if (!place) return;
    event.preventDefault();
    const number = this.number;
    this.end();
    this.ids.move(number, place.before || null);
  }

  end() { this.number = ""; this.unmark(); }
}
