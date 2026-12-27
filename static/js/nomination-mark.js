// How a category is told where its name has no room (#792): its emoji, and the place somebody has in it. /benchmarks and the builds of a machine draw them alike.
import { t } from "./i18n.js";
import { escapeHtml as esc } from "./utils.js";

export class NominationMark {
  static PLACES = ["nomPlaceFirst", "nomPlaceSecond", "nomPlaceThird"];
  /** What keeps the room of a place before the name of somebody who has none, in a list where others have. */
  static NO_PLACE = '<b class="nm-place is-none"></b>';

  /** `site`: the place is by the numbers of somebody else's site, and the emoji is grey. `id`: the category, where the mouse asks which one it is. */
  static emoji(emoji, { site = false, id = "" } = {}) {
    return `<span class="nm-mark${site ? " is-site" : ""}"${id && ` data-nomination="${esc(id)}"`}>${esc(emoji)}</span>`;
  }

  /** The place 1, 2 or 3 in words: «1st place». */
  static words(place) { return t(this.PLACES[place - 1]); }

  /** The same as a digit on gold, silver or bronze. */
  static place(place) {
    const words = esc(this.words(place));
    return `<b class="nm-place nm-place-${place}" role="img" aria-label="${words}" title="${words}">${place}</b>`;
  }
}
