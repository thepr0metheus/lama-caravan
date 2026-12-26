// Model files deleted from the controller's disk: one question, one request, and what came of it (issue #762).
//
// /models, /system and /hf delete through here, as the controller has one door for a deletion (POST /api/models/gc). /hf used to have a door
// and a question of its own: neither knew of the assemblies that name a file, and every file of that name went. What goes is what the question
// named, its files and the assemblies that name them (issue #271): the request says both, and the controller refuses it whole when by then
// another assembly names one of the files. The page's list is then read again and the question asked again, with that assembly in it.
import { appConfirm } from "./dialogs.js";
import { errorWords, t } from "./i18n.js";
import { IsolatedWords } from "./isolated-words.js";
import { api, fmtGb, isStale, isUnanswered, toast } from "./utils.js";

/** What goes with the `rows` of a page's list, each as /api/models/unused and /api/hf/local-check say a file: its path in the models folder, its
 *  size, the assemblies that name it (`referencedBy`) and those of them that run on it now (`readBy`). */
class DeletionPlan {
  /** The controller's own launch config among those that name a file: no assembly, so its file stays, and is named before the press. */
  static OWN_CONFIG = "legacy";

  constructor(rows) {
    const own = (row) => (row.referencedBy || []).includes(DeletionPlan.OWN_CONFIG);
    this.rows = rows.filter((row) => !own(row));
    this.files = this.rows.map((row) => row.path);
    this.staying = rows.filter(own).map((row) => row.path);
    this.cells = [...new Set(this.rows.flatMap((row) => row.referencedBy || []))];
  }

  /** The question, under `head` where it is asked again. */
  question(head) {
    const bytes = this.rows.reduce((sum, row) => sum + row.sizeBytes, 0), running = this.rows.some((row) => (row.readBy || []).length > 0);
    const lines = [`${t("gcConfirm", { count: String(this.files.length) })} (${IsolatedWords.mark(fmtGb(bytes))})`];
    if (this.cells.length) lines.push(IsolatedWords.text("gcConfirmCells", { names: this.cells }) + (running ? ` ${t("gcConfirmCellsRunning")}` : ""));
    if (this.staying.length) lines.push(t("gcConfirmLegacy"), ...this.staying);
    return { head, lines, paths: this.files };
  }

  /** What is said instead of a question where nothing of the rows can go. */
  notice() {
    return { head: t(this.staying.length ? "gcConfirmLegacy" : "gcListChanged"), lines: [], paths: this.staying, ok: t("okAction") };
  }
}

/** What came of a deletion, as the controller answers it. */
class DeletionAnswer {
  constructor(said) { this.said = said; }

  /** What went, a sentence each: the files, their assemblies, the work copies of Strata on the machines (issue #2) and the copies that stayed there. A folder
   *  that went in part stayed by its path, and freed what it freed (#768). */
  went() {
    const { deleted, freedGb, cells } = this.said, copies = this.said.strata, removed = copies.filter((copy) => copy.ok === true), left = copies.length - removed.length;
    const gb = removed.reduce((sum, copy) => sum + Number(copy.freedBytes || 0), 0) / 2 ** 30;
    return [(deleted.length || freedGb > 0) && t("gcFreed", { gb: String(freedGb) }), cells.length && t("gcCellsDeleted", { count: String(cells.length) }),
      removed.length && t("gcStrataFreed", { count: String(removed.length), gb: gb.toFixed(2) }), left && t("gcStrataKept", { count: String(left) })].filter(Boolean);
  }

  /** Why a file stayed: by its key in the reader's language, else in the words the disk or the controller said. */
  static why(row) {
    return errorWords({ ...row, params: Object.fromEntries(Object.entries(row.params || {}).map(([name, word]) => [name, IsolatedWords.mark(word)])) });
  }

  /** Everything went: one line that passes by. Something stayed: a window that waits for its reader, each path with its reason under it, and the assemblies that
   *  were stopped and stay. One of those stays with every file gone too, where its words mean another file of that name (#768): its server is to be started. */
  say(page) {
    const { kept, stopped } = this.said, went = this.went(), idle = stopped.map(({ hostId, cellId }) => `${hostId}:${cellId}`);
    if (!kept.length && !idle.length) return page.toast(went.join(" · ") || t("gcListChanged"));
    const head = kept.length ? t("gcKeptTitle") : went.shift();
    const lines = [went.join("\n"), ...kept.map((row) => `${row.path}\n${DeletionAnswer.why(row)}`), idle.length && IsolatedWords.text("gcStoppedKept", { names: idle })].filter(Boolean);
    return page.tell({ head, lines, paths: [], ok: t("okAction") });
  }

  /** What is said where no answer came (#768): the controller deletes a large folder for longer than a gateway waits, and goes on to the end. It was called a
   *  failure, with the model gone from the disk. */
  static none(error) {
    return { head: [t("gcNoAnswer"), error.status && `(${error.status})`].filter(Boolean).join(" "), lines: [t("gcNoAnswerMaybe")], paths: [], ok: t("okAction") };
  }
}

export class ModelDeletion {
  /** What `ask` answers where what the question named is another by the answer: nobody agreed to that, so it is asked about again. */
  static ANOTHER = "another";

  /** `page`: rows() — what is picked, as its list has it now; refresh() — reads that list again; ask({head, lines, paths}) — whether to go on, or ANOTHER;
   *  tell({head, lines, paths, ok}) — a window with nothing to answer, until it is closed; toast(words); failed(error) — a request the controller refused; and
   *  `button`, the press the deletion was asked from. */
  constructor(page) { this.page = page; }

  async run() {
    for (let head = ""; await this.once(head);) head = t("gcListChanged");
  }

  /** One question and its request. True where it is to be asked again: the controller refused because of an assembly the question did not name, or the page has seen that what it
   *  named is another by now. */
  async once(head) {
    const plan = new DeletionPlan(this.page.rows());
    if (!plan.files.length) return void this.page.tell(plan.notice());
    const yes = await this.page.ask(plan.question(head));
    if (yes === ModelDeletion.ANOTHER) return true;
    if (!yes) return false;
    const { said, error } = await this.send(plan), drawn = this.page.refresh();
    if (said) new DeletionAnswer(said).say(this.page);
    else if (isUnanswered(error)) await this.unanswered(error);
    else if (!isStale(error)) this.page.failed(error);
    await drawn;
    return isStale(error);
  }

  /** No answer came, and the deletion may still go on: the list is read once more when the window that says so is closed. */
  async unanswered(error) {
    await this.page.tell(DeletionAnswer.none(error));
    await this.page.refresh();
  }

  async send({ files, cells }) {
    this.hold(true);
    try { return { said: await api("/api/models/gc", { method: "POST", body: { files, withCells: cells } }) }; }
    catch (error) { return { error }; }
    finally { this.hold(false); }
  }

  /** The press waits for the controller: off, with the mark of work on it. */
  hold(on) {
    this.page.button.disabled = on;
    this.page.button.classList.toggle("btn-busy", on);
  }
}

/** The same in the shared window and toast, for /models; /system and /hf have windows of their own (free-space-window.js, hf-dialog.js). `rows`, `refresh` and `button` as above. */
export class DialogDeletion extends ModelDeletion {
  constructor({ rows, refresh, button }) {
    super({
      rows, refresh, button, toast,
      ask: ({ head, lines }) => appConfirm(lines.join("\n"), { title: head, confirmLabel: t("gcDelete") }),
      tell: ({ head, lines, paths, ok }) => appConfirm(lines.join("\n\n"), { title: head, detail: paths.join("\n"), confirmLabel: ok, danger: false, notice: true }),
      failed: (error) => toast(error.message),
    });
  }
}
