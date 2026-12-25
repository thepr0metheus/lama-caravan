// The stars of /hf. A press is drawn at once and the whole list goes to the controller, which keeps it: what the controller did not take is drawn as it has it, and
// the page says why.
import { agreed } from "./utils.js";

export class HfStars {
  /** `catalog`: the lists of the page; `post` sends one and gives the controller's answer; `drawn` draws the page again; `failed` says why a press was not kept. */
  constructor(catalog, { post, drawn, failed }) { Object.assign(this, { catalog, post, drawn, failed }); }

  /** The star of `id`. A star pressed since then sent this one along: the answer to that press decides for both. */
  async press(id) {
    const { catalog } = this, favorites = catalog.toggleFavorite(id), pressed = catalog.favoriteIds;
    this.drawn();
    try {
      agreed(await this.post("/api/hf/favorites", { favorites }));
      catalog.keptFavoriteIds = pressed;
    } catch (error) {
      if (catalog.favoriteIds === pressed) { catalog.favoriteIds = catalog.keptFavoriteIds; this.drawn(); }
      this.failed(error);
    }
  }
}
