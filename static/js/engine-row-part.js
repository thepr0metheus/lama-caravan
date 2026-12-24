// A part of an opened row of the table «Engine IDs» on /engines (issue #760): what it is called, the button that changes it, and what it says. The parts stand
// one under another and look alike whoever draws them — the note, a server, the row's own launch, the versions.
export class EngineRowPart {
  /** `id` tells it from the others of its row; `title`, `act` and `body` are markup. */
  static html({ id, title, act = "", body }) {
    return `<section class="engine-row-part" data-t="engine-row-part" data-t-id="${id}"><header><h3 dir="auto">${title}</h3>${act}</header>${body}</section>`;
  }
}
