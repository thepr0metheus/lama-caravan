// An entry of the engines' catalogue as a page writes it (`POST /api/engine-catalog/put`, issue #772): the window «Engine Strata» of /engines (engine-edit-window.js) and
// the «Engine ID» step of a machine's page (engine-step.js) both do. The caravan wants the engine's name in every entry, and keeps the note and the icon nobody said. The
// name a page read may have been changed in another window since, and sent back with a note it took the new one away. So a name nobody typed is read anew before the write.
import { EngineGroups } from "./engine-groups.js";
import { EngineNote } from "./engine-note.js";
import { t } from "./i18n.js";

export class EngineEntry {
  /** @param call the page's `api`, which throws a refusal */
  constructor(call) { this.call = call; }

  /** `said`: what a person says of engine `id` — any of `name`, `note`, `icon`. `called`: what the page calls an engine the catalogue has no row of. The answer is the whole
   *  catalogue as the caravan keeps it then. */
  async write({ id, name, ...said }, called = id) {
    const body = { id, name: name ?? await this.nameNow(id, called), ...said };
    return (await this.call("/api/engine-catalog/put", { method: "POST", body })).engines;
  }

  /** What the caravan calls engine `id` now. A list that did not come is no word that it has no name: nothing is written then. */
  async nameNow(id, called) {
    const { engines } = await this.call("/api/engine-catalog");
    if (!Array.isArray(engines)) throw new Error(t("enginesPageUnread"));
    const row = EngineNote.rowOf(engines, id);
    return row ? EngineGroups.label(row) : called;
  }
}
