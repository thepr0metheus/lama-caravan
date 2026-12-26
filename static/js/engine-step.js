// What a build of the machine's page runs on, as its «Engine ID» step says it (issue #748). The path at the left and the stage at the right ask
// this one answer, so that they never name one engine two ways. A saved build is told by the board (the name of its engine and its id in the
// registry) and by its own record (the number of its ID); the one being built, by the card picked. The ID's version, its own name and the other
// versions of its engine come from the table of the aliases; while that is not read only what the board said stands.
import { AliasCatalog } from "./alias-catalog.js";
import { EngineEntry } from "./engine-entry.js";
import { EngineGroups } from "./engine-groups.js";
import { EngineIdGrid } from "./engine-id-grid.js";
import { EngineMark } from "./engine-mark.js";
import { EngineNote } from "./engine-note.js";
import { t } from "./i18n.js";
import { OwnLine } from "./own-line.js";
import { RunnerOffer } from "./runner-offer.js";

export class EngineStep {
  /** @param builder the build window (machine-build.js MachineBuild): its reading of the aliases, its cards of the engine IDs, the engines' catalog. */
  constructor(builder) {
    this.builder = builder;
  }

  /** The table of the aliases as an object, or null while it is not read or is not one. */
  table() {
    try { return new AliasCatalog(this.builder.aliasesRead().data); } catch { return null; }
  }

  /** The row of the ID a build stands on: of the number its record says while that ID is of the build's engine, else the first of its engine
   *  (AliasCatalog.buildId). A build that starts by its ID's own line (`line`) has nothing but the number to say which engine it is. */
  idOf(runner, said, line = false) {
    const table = this.table(), number = line ? String(said || "") : table && runner ? table.buildId(String(said || ""), runner) : "";
    return number && table ? table.engineId(number) : null;
  }

  /** What the step says of the build the board calls `cell` — `{ runner, runnerId }` — and whose record is `server` — `{ engineId, ownLine }`:
   *  the path's words (`words`; `line` where they are a name, kept on one line, launch-path-line.js) with whether anything stands there (`done`),
   *  and what the stage tells apart: the ID's number and its card (engine-id-grid.js, null while the ID is not known), the engine's id, name, mark
   *  ("" for one with no icon) and type, whether it picks its model itself (`ownModel`), the cards of every ID (`cards`), and `unread` — "reading"
   *  or "unread" while the table is not read. What the board calls the engine of a build that starts by its ID's own line is no word on it:
   *  its record may still name the one it stood on before. */
  of(cell, server) {
    const b = this.builder, line = !!OwnLine.of(server), told = line ? {} : cell;
    const row = this.idOf(String(told.runnerId || ""), server?.engineId, line);
    const runner = String(row?.engine || told.runnerId || ""), number = String(row?.number || (line ? server.engineId || "" : ""));
    const cards = row ? b.engines() : [], card = cards.find((one) => one.key === number) || null;
    const known = EngineNote.rowOf(b.engineCatalog, runner), registered = b.row(runner), mark = EngineMark.from(known || registered);
    const name = String(card?.name || known?.name || told.runner || ""), said = card ? EngineIdGrid.said(card, t) : number || name;
    return { words: said || t("pathCellUnsaid"), done: !!said, number, line: !!number, runner, name, mark: mark.known ? mark.html() : "", kind: EngineGroups.jobsSaid(known), card, cards,
             ownModel: !!registered && !RunnerOffer.offered(registered), unread: this.table() ? "" : b.aliasesRead().asking ? "reading" : "unread" };
  }
  /** The owner's note of engine `runner` written into the engines' catalog, its one store (issue #52, #279), by the page's `call`. The whole catalog as the
   *  controller keeps it comes back, and this page draws from it then on. The engine keeps the name it has there now (engine-entry.js); one the catalog has no
   *  row of is called there as this page calls it. A name guessed was written over the owner's (issue #772), so where the catalog does not come nothing is
   *  sent. The answer is a text's (machine-models.js `saveText`). */
  async writeNote(runner, note, call) {
    const b = this.builder, entry = new EngineEntry(call), called = b.engines().find((card) => card.runner === runner)?.named.engine;
    const name = await entry.nameNow(runner, called || runner).catch(() => { throw new Error(t("cwEngineNoteNotSaved")); });
    const engines = await entry.write({ id: runner, name, note });
    if (Array.isArray(engines)) b.engineCatalog = engines;
    return { ok: true, note: EngineNote.noteOf(engines, runner) ?? "" };
  }
}
