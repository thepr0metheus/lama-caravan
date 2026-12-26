import { CaravanIcon } from "./caravan-icons.js";
// A cell's note in its row on the machine's page (the owner, 2026-11-03: "I want to be able to sign the cells, to give them a comment of my own, visible here").
// The note is the one the cell always had: the controller keeps it in the cell's slot (fleet/server_cells.rs set_note, `POST /api/topology/server-slot/note`
// with the cell's id) and the topology carries all of them as `cellNotes`, cellId → words; the card on the main board and the cell's window said it, the row
// on the machine's page did not. Here it is drawn in the row, and asked for from there. One note, read and written by every place that shows it.
//
// A cell is known by its id alone: it holds a port only while it runs, so the note is neither kept nor asked for by one, and the question names no port.
//
// What is typed and not saved is one thing too, wherever it was typed — in the cell's details or in the question (NoteDrafts, issue #764).
import { HiddenFields } from "./hidden-fields.js";
import { appPrompt } from "./dialogs.js";
import { errorWords, t } from "./i18n.js";
import { setTopology, topology } from "./state.js";
import { api, escapeHtml, toast } from "./utils.js";

export class CellNote {
  /** The longest note the controller keeps (set_note), as the question says it; the cell's details take as many (their box's maxlength). */
  static MOST = 280;

  /** The note of cell `cellId`, as the page holds it now; "" for none. */
  static of(cellId) {
    const said = (topology?.cellNotes || {})[String(cellId)];
    return typeof said === "string" ? CellNote.plain(said) : "";
  }

  /** The words of a note as the controller keeps them and a field holds them: no space around them, a line ended one way. */
  static plain(text) { return text.replace(/\r\n?/g, "\n").trim(); }

  /** Why cell `name` did not take its note, in the reader's language. No answer of the controller's is the network's silence, or a gateway's page. */
  static refused(name, err) {
    if (!err.data) return t("onDemandNoAnswer", { error: err.message });
    if (err.status === 404) return t("engineMoveBuildGone", { cell: name });
    return t("hardwareNoteFailed", { error: err.status === 403 ? t("authRoleViewer") : errorWords(err) });
  }

  /** What a press of the line is read back from (bind): the cell's id, and the name the page gives it — the question names the cell by it. */
  static attrs(cellId, name) {
    const shown = String(name || "").trim();
    return `data-cell-note="${escapeHtml(String(cellId))}"${shown ? ` data-cell-note-name="${escapeHtml(shown)}"` : ""} data-machine-own`;
  }

  /** The note as a line of the cell's row: its words after the 💬 the card has, one line however long, the whole of it in the tip; a press asks for
   *  it again. Nothing for a cell with none. `name` is what the row calls the cell. */
  static lineHtml(cellId, name = "") {
    const note = CellNote.of(cellId);
    if (!note) return "";
    const id = escapeHtml(String(cellId));
    return `<button type="button" class="machine-model-note" ${CellNote.attrs(cellId, name)}`
      + ` data-t="machine-model-note" data-t-id="${id}" title="${escapeHtml(`${note}\n\n${t("cellNoteChange")}`)}">${CaravanIcon.html("note")} ${escapeHtml(note)}</button>`;
  }

  /** Asks for the note of cell `cellId` — the words its field holds in the box, the cell named as the row names it (`name`), by its id when the row gives
   *  none — and keeps what was typed; empty words take it off. Words that did not change send nothing, those typed before and not saved but for one:
   *  they are what the person agrees to. */
  static async edit(cellId, refresh, { name = "" } = {}) {
    const id = String(cellId), cell = String(name || "").trim() || id;
    // The box has one line: a browser would join the lines of a note there without a space between them.
    const shown = NOTE_DRAFTS.shown(id).trim().replace(/\s*\n\s*/g, " ");
    const typed = await HiddenFields.note(appPrompt(t("cellNotePrompt", { cell, most: String(CellNote.MOST) }),
      { value: shown, placeholder: t("cellNotePlaceholder"), confirmLabel: t("cellNoteSave") }));
    if (typed === null || typed === undefined) return;
    if (String(typed).trim() !== shown) NOTE_DRAFTS.type(id, typed);
    if (!NOTE_DRAFTS.of(id)) return;
    await NOTE_DRAFTS.save(id, cell);
    await refresh();
  }

  /** Wires every note and ✎ under `root` (the page binds again after each redraw): a click asks for the note — the asking's promise is the handler's answer,
   *  for whoever waits on it — and goes on up the page, where the «⋯» it was chosen in is put away. A button that names no cell asks nothing. */
  static bind(root, refresh) {
    root?.querySelectorAll("[data-cell-note]").forEach((btn) => {
      btn.addEventListener("click", () => {
        const cellId = String(btn.dataset.cellNote || "");
        return cellId ? CellNote.edit(cellId, refresh, { name: btn.dataset.cellNoteName || "" }) : null;
      });
    });
  }
}

/** The words typed into the notes of the cells and not saved (issue #764). They are the page's, by the cell's id, for as long as they say something else than the
 *  note the controller keeps: no drawing of the page and no other cell shown takes them away, and a page left has none. */
export class NoteDrafts {
  static ROUTE = "/api/topology/server-slot/note";

  constructor() {
    /** By the cell's id: `text`, the words typed, and `from`, the note that was kept when the typing began. */
    this.typed = new Map();
    /** By the cell's id: the words typed last, whether they are an edit or not. */
    this.last = new Map();
    /** The cells whose words are on their way to the controller. */
    this.sending = new Set();
  }

  /** What is typed of cell `id` and not saved, null for nothing. Words that are the note kept by now, whoever saved them, are let go: they are no edit. */
  of(id) {
    const draft = this.typed.get(id);
    if (draft && CellNote.plain(draft.text) === CellNote.of(id)) this.typed.delete(id);
    return this.typed.get(id) ?? null;
  }

  /** The words the field of cell `id` holds: those typed and not saved, else the note kept. That one stands there as it was typed, with the spaces around it:
   *  they are no edit, but the hand has put them there, and the next word is typed after one. */
  shown(id) {
    const now = CellNote.of(id), last = this.last.get(id) ?? now;
    return this.of(id)?.text ?? (CellNote.plain(last) === now ? last : now);
  }

  type(id, text) {
    this.typed.set(id, { text: String(text), from: this.of(id)?.from ?? CellNote.of(id) });
    this.last.set(id, String(text));
  }

  /** The note kept now where it is not the one typed over: somebody else has saved it meanwhile, "" for one they took off. null — nobody has. A save of the
   *  page's own on its way is nobody else's: a reading of the board may tell of it before its answer does. */
  met(id) {
    const draft = this.of(id), now = CellNote.of(id);
    return draft && !this.sending.has(id) && now !== draft.from ? now : null;
  }

  /** Sends the words typed as the note of cell `id`, called `name`; empty words take it off. One save of a cell at a time. The note is the page's at the answer,
   *  so that a reading of the board that set out before it brings no old one back, and the words sent are no draft any more — those typed since are. A
   *  refusal says why and takes nothing. With nothing typed nothing is sent: the note that stands may be somebody's newer one. */
  async save(id, name = id) {
    const draft = this.of(id);
    if (this.sending.has(id)) return;
    if (!draft) {
      toast(t(CellNote.of(id) ? "cellNoteSaved" : "cellNoteNowNone"));
      return;
    }
    this.sending.add(id);
    try {
      const { note } = await api(NoteDrafts.ROUTE, { method: "POST", body: JSON.stringify({ cellId: id, note: CellNote.plain(draft.text) }) });
      setTopology({ ...topology, cellNotes: { ...topology?.cellNotes, [id]: note } });
      if (this.typed.get(id)?.text === draft.text) this.typed.delete(id);
      else if (this.typed.has(id)) this.typed.get(id).from = CellNote.of(id);
      toast(t(note ? "cellNoteSaved" : "cellNoteRemoved"));
    } catch (err) {
      toast(CellNote.refused(name, err));
    } finally {
      this.sending.delete(id);
    }
  }
}

export const NOTE_DRAFTS = new NoteDrafts();
