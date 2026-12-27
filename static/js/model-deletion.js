// Model files deleted from the controller's disk: one question, one request, and what came of it (issue #762).
//
// /models, /system and /hf delete through here, as the controller has one door for a deletion (POST /api/models/gc). /hf used to have a door
// and a question of its own: neither knew of the assemblies that name a file, and every file of that name went. What goes is what the question
// named, its files and the assemblies that name them (issue #271): the request says both, and the controller refuses it whole when by then
// another assembly names one of the files. The page's list is then read again and the question asked again, with that assembly in it.
import { appConfirm } from "./dialogs.js";
import { errorWords, t } from "./i18n.js";
import { IsolatedWords } from "./isolated-words.js";
import { ModelOwners } from "./model-owners.js";
import { PoolQuestion } from "./pool-question.js";
import { api, fmtGb, isStale, isUnanswered, toast } from "./utils.js";

/** What goes with the `rows` of a page's list, each as /api/models/unused and /api/hf/local-check say a file: its path in the models folder, its
 *  size, the assemblies that name it (`referencedBy`) and those of them that run on it now (`readBy`). They are named by their marks: `name` says one in words.
 *  A model that is a folder is one row too: it says so by its `kind`, and how many files lie in it by `files`, where that was read. */
class DeletionPlan {
  /** How many files a window names; it says how many there are. */
  static NAMED = 12;

  static named(names) { return names.length > DeletionPlan.NAMED ? [...names.slice(0, DeletionPlan.NAMED), "…"] : names; }

  /** `listed`: the path of every file the page's list knows, one without a row on the page too. */
  constructor(rows, name, listed) {
    // The controller's own launch config among those that name a file: no assembly, so its file stays, and is named before the press.
    const own = (row) => new ModelOwners(row.referencedBy).ownConfig;
    this.rows = rows.filter((row) => !own(row));
    this.files = this.rows.map((row) => row.path);
    this.staying = rows.filter(own).map((row) => row.path);
    this.name = name;
    this.cells = [...new Set(this.rows.flatMap((row) => row.referencedBy || []))];
    // A folder goes with all it holds, and weighs it: a GGUF that lay in it went too, and the question did not say so (issue #772).
    const inside = (path) => this.files.some((folder) => path.startsWith(`${folder}/`));
    this.inside = listed.filter((path) => inside(path) && !this.files.includes(path));
    this.bytes = this.rows.reduce((sum, row) => sum + (inside(row.path) ? 0 : row.sizeBytes), 0);
  }

  /** What goes, and how many files lie in the folders of it. A folder is called a folder, by its path where nothing else goes: the question said «1 model file» of one that holds dozens
   *  (issue #787). The controller has not told the number of one: nothing is said of files, for the sum of the others is not the number. */
  what() {
    const folders = this.rows.filter((row) => row.kind), count = folders.length, files = this.rows.length - count;
    if (!count) return [t("gcConfirm", { count: files })];
    const told = folders.every((row) => Number.isInteger(row.files)), held = folders.reduce((sum, row) => sum + row.files, 0);
    if (count > 1 || files) return [files ? t("gcConfirmBoth", { files, folders: count }) : t("gcConfirmFolders", { count }), ...(told ? [t("gcConfirmHeld", { folders: count, files: held })] : [])];
    const name = folders[0].path;
    return [told ? IsolatedWords.text("gcConfirmFolderHolds", { name }, { files: held }) : IsolatedWords.text("gcConfirmFolder", { name })];
  }

  /** The question, under `head` where it is asked again. */
  question(head, preview) {
    const running = this.rows.some((row) => (row.readBy || []).length > 0);
    const [what, ...held] = this.what(), lines = [`${what} (${IsolatedWords.mark(fmtGb(this.bytes))})`, ...held];
    if (this.inside.length) lines.push(IsolatedWords.text("gcConfirmInside", { names: DeletionPlan.named(this.inside) }, { count: String(this.inside.length) }));
    if (this.cells.length) {
      const owners = new ModelOwners(this.cells);
      const cells = preview.models?.length ? t("poolFileCells", { n: this.cells.length }) + "\n" + owners.line(this.name)
        : IsolatedWords.text("gcConfirmCells", { names: owners.names(this.name) });
      lines.push(running ? [cells, t("gcConfirmCellsRunning")].join(preview.models?.length ? "\n" : " ") : cells);
    }
    if (preview.unknown) lines.push(t("poolUnreadHint"));
    if (this.staying.length) lines.push(t("gcConfirmLegacy"), ...this.staying);
    return { head, lines, paths: this.files };
  }

  /** What is said instead of a question where nothing of the rows can go. */
  notice() {
    return { head: t(this.staying.length ? "gcConfirmLegacy" : "gcListChanged"), lines: [], paths: this.staying, ok: t("okAction") };
  }
}

/** What came of a deletion, as the controller answers it; `name` as the question said the assemblies. */
class DeletionAnswer {
  constructor(said, name) { Object.assign(this, { said, name }); }

  /** What went, a sentence each: the files, their assemblies, the work copies of Strata on the machines (issue #2) and the copies that stayed there. A folder
   *  that went in part stayed by its path, and freed what it freed (#768). */
  went() {
    const { deleted, freedGb, cells } = this.said, copies = this.said.strata, removed = copies.filter((copy) => copy.ok === true), left = copies.length - removed.length;
    const gb = removed.reduce((sum, copy) => sum + Number(copy.freedBytes || 0), 0) / 2 ** 30;
    return [(deleted.length || freedGb > 0) && t("gcFreed", { gb: String(freedGb) }), cells.length && t("gcCellsDeleted", { count: String(cells.length) }),
      removed.length && t("gcStrataFreed", { count: String(removed.length), gb: gb.toFixed(2) }), left && t("gcStrataKept", { count: String(left) })].filter(Boolean);
  }

  /** Why a file stayed: by its key in the reader's language, else in the words the disk or the controller said. A folder that went in part names what is
   *  left of it: no row of a page does, for what is left is no model (issue #772). */
  static why(row) {
    const why = errorWords({ ...row, params: Object.fromEntries(Object.entries(row.params || {}).map(([name, word]) => [name, IsolatedWords.mark(word)])) });
    const { left = [] } = row;
    return left.length ? `${why}\n${IsolatedWords.text("gcKeptLeft", { count: left.length, names: DeletionPlan.named(left) })}` : why;
  }

  /** Everything went: one line that passes by. Something stayed: a window that waits for its reader, each path with its reason under it, and the assemblies that
   *  were stopped and stay. One of those stays with every file gone too, where its words mean another file of that name (#768): its server is to be started. */
  say(page) {
    const { kept, stopped } = this.said, went = this.went(), idle = new ModelOwners(stopped.map(({ hostId, cellId }) => `${hostId}:${cellId}`)).names(this.name);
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

  /** `page`: rows() — what is picked, as its list has it now; list() — the answer that list is of, for the names of the assemblies (`ModelOwners.by`) and the `files` that lie
   *  in a folder; refresh() — reads it again; ask({head, lines, paths}) — whether to go on, or ANOTHER;
   *  tell({head, lines, paths, ok}) — a window with nothing to answer, until it is closed; toast(words); failed(error) — a request the controller refused; and
   *  hold(on) — the press the deletion was asked from waits for the controller, or waits no longer. */
  constructor(page) { this.page = page; }

  async run() {
    for (let head = ""; await this.once(head);) head = t("gcListChanged");
  }

  /** One question and its request. True where it is to be asked again: the controller refused because of an assembly the question did not name, or the page has seen that what it
   *  named is another by now. */
  async once(head) {
    const list = this.page.list(), plan = new DeletionPlan(this.page.rows(), ModelOwners.by(list), (list?.files || []).map((row) => row.path));
    if (!plan.files.length) return void this.page.tell(plan.notice());
    let preview = {};
    if (plan.cells.length) {
      try { preview = await PoolQuestion.read(plan.cells.map(owner => owner.split(":").at(-1)), plan.files); }
      catch (error) { this.page.failed(error); return false; }
    }
    const question = plan.question(head, preview);
    const yes = preview.models?.length
      ? await new PoolQuestion(preview.models, question).ask(head, t("gcDelete"))
      : await this.page.ask(question);
    if (preview.models?.length) this.page.back?.();
    if (yes === ModelDeletion.ANOTHER) return true;
    if (!yes) return false;
    const { said, error } = await this.send(plan, yes.poolChoices), drawn = this.page.refresh();
    if (said) new DeletionAnswer(said, plan.name).say(this.page);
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

  async send({ files, cells }, poolChoices) {
    this.page.hold(true);
    try { return { said: await api("/api/models/gc", { method: "POST", body: { files, withCells: cells, poolChoices } }) }; }
    catch (error) { return { error }; }
    finally { this.page.hold(false); }
  }
}

/** The same in the shared window and toast, for /models; /system and /hf have windows of their own (free-space-window.js, hf-dialog.js). `rows`, `list` and `refresh` as above; `button`,
 *  the press itself, which no drawing of the page replaces: held, it is off, with the mark of work on it. */
export class DialogDeletion extends ModelDeletion {
  constructor({ rows, list, refresh, button }) {
    super({
      rows, list, refresh, toast, back: () => button.focus(),
      hold: (on) => { button.disabled = on; button.classList.toggle("btn-busy", on); },
      ask: ({ head, lines }) => appConfirm(lines.join("\n"), { title: head, confirmLabel: t("gcDelete") }),
      tell: ({ head, lines, paths, ok }) => appConfirm(lines.join("\n\n"), { title: head, detail: paths.join("\n"), confirmLabel: ok, danger: false, notice: true }),
      failed: (error) => toast(error.message),
    });
  }
}
