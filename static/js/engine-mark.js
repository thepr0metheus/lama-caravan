// The controller resolves the engine mark. All displays render the same fields here.
import { escapeHtml } from "./utils.js";
import { EngineNote } from "./engine-note.js";

export class EngineMark {
  /** What stands for an engine with no icon of its own: one glyph wherever an engine is drawn — the table of engine IDs, the engine
   *  step's cards, a row of the machine's list. */
  static NEUTRAL = "◌";

  /** The mark of engine `id` by the registry's `rows`; `said` is the name the board's builder gave it, for an engine the rows do not name. */
  static of(rows, id, said = "", { label = (row) => row.id, unnamed = "" } = {}) {
    const key = String(id ?? "").trim();
    const row = key ? EngineNote.rowOf(rows, key) : null;
    const name = row ? label(row) : String(said ?? "").trim() || key || unnamed;
    return EngineMark.from(row, { id: key, name });
  }

  static from(row, identity = {}) {
    return new EngineMark({ id: row?.id, icon: row?.icon, image: row?.iconImage, ...identity });
  }

  constructor({ id = "", icon = "", image = "", name = "" } = {}) {
    this.id = String(id);
    this.icon = String(icon ?? "").trim();
    this.image = /^data:image\/(png|webp);base64,[A-Za-z0-9+/]+={0,2}$/.test(image) ? image : "";
    this.name = String(name);
  }

  /** Whether the registry gave it an icon. */
  get known() {
    return this.icon !== "" || this.image !== "";
  }

  /** What it shows: its icon, else the neutral mark. */
  get glyph() {
    return this.icon || EngineMark.NEUTRAL;
  }

  html() {
    return this.image ? `<img class="engine-mark-image" src="${escapeHtml(this.image)}" alt="">` : escapeHtml(this.glyph);
  }

  /** What its hover says: the engine's name, else that nobody named the engine. */
  get title() {
    return this.name;
  }
}
