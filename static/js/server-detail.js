import { CaravanIcon } from "./caravan-icons.js";
import { CELL_DETAILS } from "./cell-details-control.js";
import { CellError } from "./cell-error.js";
import { CellMemory } from "./cell-memory.js";
import { CellNote, NOTE_DRAFTS } from "./cell-note.js";
import { errorWords, t } from "./i18n.js";
import { IsolatedWords } from "./isolated-words.js";
import { MACHINE_BUILD } from "./machine-build.js";
import { MachineBuildsList } from "./machine-builds-list.js";
import { MachineSize } from "./machine-size.js";
import { SavedNow } from "./saved-now.js";
import { topology } from "./state.js";
import { escapeHtml, pill } from "./utils.js";

/** What «Build details» on the Settings step say of a saved assembly beside its settings (issue #752): its state, with why it fell, its note and the comment
 *  of its model. The set its values came from is told between them by the step itself (cell-settings-step.js). What the rest of the old details said stands
 *  where it is dealt with: the launch command under the table, the engine and the model on their own steps, the figures and the lines of the log a run fell
 *  with on the Power step. */
export class ServerDetail {
  /** How a phase is coloured; the ones that lead from one state to another are yellow. */
  static TONES = { running: "good", error: "bad", broken: "bad", stopped: "", unknown: "" };

  /** The assembly `cellId` and its machine as the board has them; its id alone finds it across the fleet: a port it has only while it runs. */
  static find(cellId) {
    const id = String(cellId || ""), of = (node) => (node.servers || []).find((server) => String(server.cellId || "") === id);
    const node = id ? (topology?.nodes || []).find(of) : null;
    return node ? { id, node, server: of(node) } : null;
  }

  /** The rows, `{ id, word, html }` each. `settle`: what was asked of it and the board does not say yet (server-line.js). None for one the board has not. */
  static rows(cellId, { motion = "", deleting = false } = {}) {
    const found = ServerDetail.find(cellId);
    if (!found) return [];
    const { id, server } = found, comment = (topology?.cellModelNotes || {})[id];
    return [
      { id: "state", word: t("bvDetailState"), html: ServerDetail.stateHtml(found, motion, deleting) },
      ServerDetail.noteRow(id),
      comment && server && { id: "model", word: t("bvDetailModelNote"), html: `<span data-t="cell-model-note-full" title="${escapeHtml(t("cellModelNoteTip"))}">${escapeHtml(comment)}</span>` },
    ].filter(Boolean);
  }

  /** The row of its note. The step is drawn many times of the rows it was once told, and the note is typed meanwhile (cell-note.js NoteDrafts): so what the row
   *  says, and whether it is `changed` — typed and not saved —, is read at each drawing. */
  static noteRow(id) {
    return { id: "note", word: t("bvDetailNote"), get changed() { return !!NOTE_DRAFTS.of(id); }, get html() { return ServerDetail.noteHtml(id); } };
  }

  /** The field with the words typed, or the note kept; the press that saves it, shut while a save is on its way; under them the note somebody else has saved
   *  since the typing began. The first line's end after the tag is the browser's own to drop. */
  static noteHtml(id) {
    const now = NOTE_DRAFTS.met(id), name = "build-note", word = escapeHtml(t("bvDetailNote"));
    return `<textarea class="nsd-note-input" maxlength="${CellNote.MOST}" rows="1" aria-label="${word}"${now === null ? "" : ` aria-describedby="${SavedNow.id(name)}"`}`
      + ` placeholder="${escapeHtml(t("cellNotePlaceholder"))}">\n${escapeHtml(NOTE_DRAFTS.shown(id))}</textarea>`
      + `<button class="ui-btn" data-cell-note-save type="button"${NOTE_DRAFTS.sending.has(id) ? ' aria-disabled="true"' : ""}>${escapeHtml(t("cellNoteSave"))}</button>`
      + `${now === null ? "" : SavedNow.html(id, name, now ? IsolatedWords.text("cellNoteNow", { note: now }) : t("cellNoteNowNone"))}`;
  }

  /** What it does now, what it holds on each card, the service that runs it; of one that fell, why. */
  static stateHtml({ node, server }, motion, deleting) {
    const phase = MachineBuildsList.phase(server, { motion });
    const words = deleting ? pill(t("cwStateDeleting"), "warn") : pill(t(MachineBuildsList.STATES[phase]), ServerDetail.TONES[phase] ?? "warn");
    const cards = CellMemory.cards(server).map(({ i, mib }) => {
      const whole = Math.round(Number((node.gpus || []).find((card) => card.index === i)?.memoryTotalMiB || 0) / 1024);
      const held = mib ? ` ${(mib / 1024).toFixed(1)}${whole ? `/${whole}` : ""}${MachineSize.suffix}` : "";
      return `<span class="node-gpu-badge">GPU${escapeHtml(`${i}${held}`)}</span>`;
    });
    if (!cards.length && phase === "running") cards.push(`<span class="node-gpu-badge node-cpu-badge" title="${escapeHtml(t("topologyCpuCellsHint"))}">CPU</span>`);
    const service = server.isSlot ? [server.service, server.pid ? `PID ${server.pid}` : ""].filter(Boolean).join(" · ") : "";
    const fell = phase === "error" && !deleting ? ServerDetail.fellHtml(server) : "";
    return [words, ...cards, service && `<bdi class="nsd-service">${escapeHtml(service)}</bdi>`, fell].filter(Boolean).join(" ");
  }

  /** Why it fell, in the words every place says it in (cell-error.js), why the machine may not bring it back (#755), and what the machine itself said. */
  static fellHtml({ lastError, crash }) {
    const { friendly, raw } = CellError.classify(lastError, crash?.tail);
    return `<p class="nsd-fell"><b>${escapeHtml(friendly)}</b>${crash?.refused ? `<span>${escapeHtml(errorWords(crash.refused))}</span>` : ""}`
      + `${raw ? `<code dir="ltr">${escapeHtml(raw)}</code>` : ""}</p>`;
  }

  // Existing details entry points select the same workspace as a rack or legend click.
  static open(cellId) {
    const found = ServerDetail.find(cellId);
    if (found) CELL_DETAILS.open(found.id, found.node.id, MACHINE_BUILD);
  }
}
