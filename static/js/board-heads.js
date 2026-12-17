// A column of the main board can hold more than one section: the machines, and the cloud providers under them (index.html). Its title
// stands over the body that scrolls and is not in it (the owner, 2026-10-18: "the headings outside the area I scroll, shown always"), and
// it said "Machines" over the providers' accounts once the body was scrolled down to them (issue #83, 2026-11-14). The title names the
// section the body shows at its top now: the column's first section until the next section's own head (its title inside the body, which
// scrolls with it) reaches the top, then that section.
//
// The markup says it all: the title carries `data-board-col-heads` (the first section's name) and a word for each section
// (`data-board-head-of`), and a section's head inside the body `data-board-section-head`. main.js asks on every scroll of a board column.
export class ColumnHeads {
  // A head this close to the body's top has reached it: a scroll can stop a fraction of a pixel short of a box's edge.
  static REACHED_PX = 1;

  /** The section at the top of a body: the last whose head has reached the top (`at`, px below the body's top, negative once scrolled
   *  past; the heads in their order), or `first` while none has. */
  static current(heads, first) {
    let name = first;
    for (const head of heads || []) {
      if (Number(head?.at) <= ColumnHeads.REACHED_PX) name = head.name;
    }
    return name;
  }

  /** The title over `body` names its section again — that section's word shown, the others' hidden. A body whose column has no such
   *  title (the clients') is let be. */
  follow(body) {
    const title = body?.closest?.(".board-col")?.querySelector?.(":scope > [data-board-col-heads]");
    if (!title) return;
    const top = body.getBoundingClientRect().top;
    const heads = [...body.querySelectorAll("[data-board-section-head]")]
      .map((head) => ({ name: head.dataset.boardSectionHead, at: head.getBoundingClientRect().top - top }));
    const name = ColumnHeads.current(heads, title.dataset.boardColHeads);
    if (title.dataset.boardSection === name) return;
    title.dataset.boardSection = name;
    title.querySelectorAll("[data-board-head-of]").forEach((word) => { word.hidden = word.dataset.boardHeadOf !== name; });
  }
}

export const COLUMN_HEADS = new ColumnHeads();
