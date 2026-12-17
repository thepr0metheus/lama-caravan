import { CaravanIcon } from "./caravan-icons.js";
// The controller owns alias membership. Writes send one desired state, so edits to different aliases can coexist.
import { t } from "./i18n.js";
import { escapeHtml } from "./utils.js";

export class AliasFavorites {
  constructor(write) { this.write = write; this.ids = []; this.pending = Promise.resolve(); this.revision = 0; }

  read(data, revision = this.revision) {
    if (revision === this.revision && Array.isArray(data?.paramFavorites)) this.ids = data.paramFavorites;
  }

  has(id) { return this.ids.includes(id); }

  toggle(id) {
    this.revision += 1;
    const written = this.pending.then(async () => {
      const data = await this.write("/api/param-favorites", { id, starred: !this.has(id) });
      this.revision += 1;
      this.read(data);
      return this.has(id);
    });
    this.pending = written.catch(() => {});
    return written;
  }

  star(id, attr, writable, hooks = "") {
    const starred = this.has(id);
    const tip = escapeHtml(t("paramsStarTip"));
    if (!writable) return starred ? `<span class="cws-star on" title="${tip}">${CaravanIcon.html("favorite")}</span>` : "";
    return `<button type="button" class="cws-star${starred ? " on" : ""}" ${attr}="${escapeHtml(id)}" ${hooks} aria-pressed="${starred}" title="${tip}" aria-label="${tip}">${CaravanIcon.html("favorite")}</button>`;
  }

  // Stable partition keeps an unstarred row in the view where it already belongs.
  first(rows, id) {
    return [...rows.filter((row) => this.has(id(row))), ...rows.filter((row) => !this.has(id(row)))];
  }
}
