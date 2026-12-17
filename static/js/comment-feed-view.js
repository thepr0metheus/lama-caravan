import { CaravanIcon } from "./caravan-icons.js";
// The drawing of a comment feed (comment-feed.js CommentFeed, issue #226) and what a reader does in it: one view for every subject a feed
// is kept on — an engine's card on /engines now (issue #227, part 2), a model's later by the owner's word — so a comment looks and reads the
// same wherever it stands. The feed decides nothing here: what this reader may do is the controller's word (`mayAdd`, `mayChange`), and a
// button it would refuse is not drawn — a viewer reads the feed with no button at all.
//
// The feed's tab: the comments first — the pinned first, then the newest —, or, while there are none, that there are none, named in words
// (issue #298, variant А «Лента первой, форма по кнопке»): the tab exists for what others wrote, and its form took the whole of it before
// them. The form of a new comment stands behind a button and opens by it; the words of the last refused write stand where they were. Each
// comment carries its author, when it was written and changed, its labels and, for its author or an admin, Pin, Edit and Delete (Delete
// asks first). The pinned comments are drawn apart too, where the subject is acted on (`pinnedHtml`: over an engine's machines and versions,
// issue #227 — later before «Update» and «Delete», issue #222).
//
// What is typed survives every drawing: the form's words and an open edit are kept here, by feed, until they are sent and kept.
import { appConfirm } from "./dialogs.js";
import { lang as pageLang, t } from "./i18n.js";
import { Dating } from "./i18n-data.js";
import { Button } from "./ui-parts.js";
import { escapeHtml } from "./utils.js";

/** When a comment was written or changed (epoch seconds), in the page's language and its way of writing a date, its digits Latin as the page's
 *  figures are: short in its line — day and month, the year only when it is not this one — and whole in its hover. */
export class CommentMoment {
  constructor(at, { lang = "en", now = Date.now(), timeZone = undefined } = {}) {
    this.at = Number(at);
    this.lang = typeof lang === "string" && lang !== "" ? lang : "en";
    Object.assign(this, { now: Number(now), timeZone });
  }

  short() {
    return Dating.of(this.lang).dayNum(this.at, { now: this.now, timeZone: this.timeZone });
  }

  whole() {
    return Dating.of(this.lang).whole(this.at, this.timeZone);
  }

  /** The moment as a `<time datetime>` says it. */
  iso() { return new Date(this.at * 1000).toISOString(); }
}

export class CommentFeedView {
  /** The words of a refused write, by the write. */
  static REFUSED = { add: "commentsNotAdded", edit: "commentsNotSaved", remove: "commentsNotRemoved", pin: "commentsNotPinned" };
  /** Why a reader may not add a comment, in words (CommentFeed.why); a viewer reads the feed with nothing said of what he cannot do. */
  static CLOSED = { unknown: "commentsSubjectGone", full: "commentsFeedFull" };
  /** The fields of a form, in their order, by the words that name them. */
  static FIELDS = { text: "commentsTextLabel", version: "commentsVersionLabel", machine: "commentsMachineLabel" };

  /** `machines()`: the fleet's machines, [{id, name}] — a comment's machine is kept by its id and named by its name; `confirm`: asks before a
   *  comment is deleted (dialogs.js appConfirm); `focus(key)`: the attribute a page finds a control again by after a drawing; `lang`, `now`,
   *  `timeZone`: how a moment is said. */
  constructor({ machines = () => [], confirm = appConfirm, focus = () => "", lang = () => pageLang, now = () => Date.now(), timeZone = undefined } = {}) {
    Object.assign(this, { machines, confirm, focus, lang, now, timeZone });
    // By feed (CommentFeed.key): the words of a new comment typed and not sent, and the comment open for an edit with its words.
    this.drafts = new Map(); this.edits = new Map();
    // The feeds whose form of a new comment the reader opened by its button (issue #298): the button owns this, and a redraw of the feed
    // keeps the form open — typing a word redraws the card, and a form that folded itself under the reader's hands lost his words.
    this.open = new Set();
    // The control a press wants the keyboard on once its drawing is done (the words of the edit it opened, the Edit it closed), by its
    // focus key; the page takes it once.
    this.next = "";
  }

  moment(at) { return new CommentMoment(at, { lang: this.lang(), now: this.now(), timeZone: this.timeZone }); }

  /** The machine `id` by its name in the fleet; a machine the fleet no longer has is said by the id the comment keeps. */
  machineName(id) {
    const machine = (this.machines() || []).find((one) => String(one?.id) === id);
    return machine ? String(machine.name || machine.id) : id;
  }

  /** What a comment is about beside its subject, in words, in the controller's order: none when it says none. */
  labels(comment) {
    return [comment.version ? ["version", t("commentsAboutVersion", { version: comment.version })] : null,
            comment.machine ? ["machine", t("commentsAboutMachine", { machine: this.machineName(comment.machine) })] : null].filter(Boolean);
  }

  /** The comments as the tab shows them: the pinned first, then the newest first; the feed itself keeps them oldest first. */
  ordered(feed) {
    return feed.comments.map((comment, at) => ({ comment, at }))
      .sort((a, b) => (Number(b.comment.pinned) - Number(a.comment.pinned)) || (b.comment.createdAt - a.comment.createdAt) || (b.at - a.at))
      .map(({ comment }) => comment);
  }

  // ── the feed's tab ──

  /** The feed of `feed` whole: while it is read for the first time, those words; when it could not be read, why; else the comments (or the
   *  named emptiness of them) first, the last refusal, and the way to write — the form when it stands open, the button that opens it
   *  while it does not (issue #298, variant А «Лента первой, форма по кнопке»). */
  html(feed) {
    const box = (state, body) => `<div class="comment-feed" data-comment-feed="${escapeHtml(feed.subject)}" data-t="comment-feed" data-t-id="${escapeHtml(feed.key)}"`
      + ` data-t-state="${state}">${body}</div>`;
    if (feed.state === "asking") return box("reading", `<p class="comment-feed-note">${escapeHtml(t("commentsReading"))}</p>`);
    if (feed.state === "failed") return box("failed", `<p class="comment-feed-note comment-feed-note--bad" role="alert">${escapeHtml(t("commentsUnread", { why: feed.error }))}</p>`);
    const comments = this.ordered(feed);
    const writing = this.writing(feed);
    return box(comments.length ? "some" : "empty",
      this.listHtml(feed, comments, writing) + this.refusalHtml(feed) + this.writingHtml(feed, writing));
  }

  /** The comments, or, while there are none, the emptiness named in words: a reader of an empty tab is told it is empty and what belongs
   *  here, not left under a form that took its place (issue #298). The words of what belongs here are the form's own — and are not shown
   *  twice, so they stand in the empty box only while the form, which says them in its field, does not stand open. */
  listHtml(feed, comments, writing = false) {
    if (!comments.length) {
      return `<div class="comment-none" data-t="comment-none"><span class="comment-none-ico" aria-hidden="true">${CaravanIcon.html("comment")}</span>`
        + `<p class="comment-none-words">${escapeHtml(t("commentsNone"))}</p>`
        + (writing ? "" : `<p class="comment-feed-note">${escapeHtml(t("commentsTextPlaceholder"))}</p>`) + `</div>`;
    }
    return `<ol class="comment-list" aria-label="${escapeHtml(t("commentsListLabel"))}">${comments.map((comment) => this.itemHtml(feed, comment)).join("")}</ol>`;
  }

  /** Whether the form of a new comment stands open: by the button, and always while it holds words that were typed and not sent or answers
   *  a refusal — a folded form would hide what the person wrote and what the controller said to it. */
  writing(feed) {
    const said = this.drafts.get(feed.key);
    return this.open.has(feed.key) || !!(said && (said.text || said.version || said.machine)) || !!feed.refusal;
  }

  /** The way to write: the form when it stands open, with the quiet word that folds it away again; else the button that opens it, in the
   *  words of what it does; and for a reader who may not write — the subject gone, the feed full — why not, and for a viewer nothing. */
  writingHtml(feed, writing = this.writing(feed)) {
    if (!feed.mayAdd) {
      const why = feed.why();
      const words = CommentFeedView.CLOSED[why];
      return words ? `<p class="comment-feed-note" data-t="comment-closed" data-t-state="${why}">${escapeHtml(t(words, { n: feed.limits.comments }))}</p>` : "";
    }
    if (writing) {
      const close = new Button({ kind: "quiet", text: t("cancel"),
        attrs: `data-comment-close="1" data-t="comment-form-close" ${this.focus("new:close")}` }).html();
      return this.formHtml(feed, null) + `<div class="comment-form-fold">${close}</div>`;
    }
    // Among comments the button is a plain one of them; in a tab that holds nothing else, it is the thing the tab asks for (issue #298).
    // The word of what the button reveals belongs to the empty tab, where nothing else says what may be written here.
    const empty = !feed.comments.length;
    return new Button({ kind: empty ? "main" : "plain", text: t("commentsAdd"),
      attrs: `data-comment-open="1" data-t="comment-form-open" ${this.focus("new:open")}` }).html()
      + (empty ? `<p class="comment-feed-note" data-t="comment-form-hint">${escapeHtml(t("commentsFormHint"))}</p>` : "");
  }

  /** What the last write was refused with, in the controller's words; the line stands empty while there is none, so a reader of the screen
   *  hears the refusal when it comes. */
  refusalHtml(feed) {
    const said = feed.refusal ? t(CommentFeedView.REFUSED[feed.refusal.action], { why: feed.refusal.words }) : "";
    return `<p class="comment-feed-refusal" role="status" data-t="comment-refusal"${said ? ' data-t-state="said"' : ""}>${escapeHtml(said)}</p>`;
  }

  /** One comment: its head — the author, when, the edit, its pin and labels, the acts its author or an admin has — and its words; the comment
   *  open for an edit is its form instead of its words. */
  itemHtml(feed, comment) {
    const id = escapeHtml(comment.id);
    const written = this.moment(comment.createdAt);
    const edited = comment.editedAt === null ? "" : this.moment(comment.editedAt);
    const tags = [comment.pinned ? `<span class="comment-tag comment-tag--pin">${escapeHtml(t("commentsPinnedLabel"))}</span>` : "",
                  ...this.labels(comment).map(([label, words]) => `<span class="comment-tag" data-t="comment-label" data-t-id="${label}">${escapeHtml(words)}</span>`)].join("");
    const editing = this.edits.get(feed.key)?.id === comment.id;
    return `<li class="comment-item${comment.pinned ? " comment-item--pinned" : ""}" data-t="comment-item" data-t-id="${id}" data-t-state="${comment.pinned ? "pinned" : "plain"}">`
      + `<div class="comment-head"><strong class="comment-author">${escapeHtml(comment.author)}</strong>`
      + `<time class="comment-when" datetime="${written.iso()}" title="${escapeHtml(written.whole())}">${escapeHtml(written.short())}</time>`
      + (edited ? `<span class="comment-edited" title="${escapeHtml(edited.whole())}">${escapeHtml(t("commentsEdited", { when: edited.short() }))}</span>` : "")
      + (tags ? `<span class="comment-tags">${tags}</span>` : "")
      + (comment.mayChange && !editing ? this.actsHtml(feed, comment) : "") + `</div>`
      + (editing ? this.formHtml(feed, comment) : `<p class="comment-text">${escapeHtml(comment.text)}</p>`) + `</li>`;
  }

  /** Pin (or Unpin), Edit and Delete of a comment its reader may change; held while a write goes. */
  actsHtml(feed, comment) {
    const id = escapeHtml(comment.id);
    const button = (text, attrs, kind = "quiet") => new Button({ kind, text, attrs, disabled: feed.busy }).html();
    return `<span class="comment-acts">`
      + button(t(comment.pinned ? "commentsUnpin" : "commentsPin"), `data-comment-pin="${id}" data-comment-pinned="${comment.pinned ? "1" : "0"}" data-t="comment-pin" data-t-id="${id}" ${this.focus(`pin:${comment.id}`)}`)
      + button(t("commentsEdit"), `data-comment-edit="${id}" data-t="comment-edit" data-t-id="${id}" ${this.focus(`edit:${comment.id}`)}`)
      + button(t("deleteAction"), `data-comment-remove="${id}" data-t="comment-remove" data-t-id="${id}" ${this.focus(`remove:${comment.id}`)}`)
      + `</span>`;
  }

  /** The form of a new comment (`comment` null) or of comment `comment`'s edit: its words, the version and the machine it is about, and the
   *  button that sends it — held while a write goes. What was typed and not sent stands in it. */
  formHtml(feed, comment) {
    const editing = comment !== null;
    const said = editing ? this.edits.get(feed.key) : this.drafts.get(feed.key) || { text: "", version: "", machine: "" };
    const where = editing ? `edit:${comment.id}` : "new";
    const field = (key, input) => `<label class="comment-field comment-field--${key}"><span>${escapeHtml(t(CommentFeedView.FIELDS[key]))}</span>${input}</label>`;
    const text = `<textarea name="text" data-comment-field="text" data-t="comment-text" rows="${editing ? 4 : 3}" maxlength="${feed.limits.text}" required`
      + ` placeholder="${escapeHtml(t("commentsTextPlaceholder"))}" ${this.focus(`${where}:text`)}>${escapeHtml(said.text)}</textarea>`;
    const version = `<input name="version" data-comment-field="version" data-t="comment-version" maxlength="${feed.limits.label}" autocomplete="off" spellcheck="false"`
      + ` placeholder="${escapeHtml(t("commentsVersionPlaceholder"))}" value="${escapeHtml(said.version)}" ${this.focus(`${where}:version`)}>`;
    const machine = `<select name="machine" data-comment-field="machine" data-t="comment-machine" ${this.focus(`${where}:machine`)}>${this.machineOptions(said.machine)}</select>`;
    const send = new Button({ kind: editing ? "plain" : "main", text: t(editing ? "save" : "commentsAdd"), submit: true, disabled: feed.busy,
                              attrs: `data-t="comment-submit" ${this.focus(`${where}:send`)}` }).html();
    const cancel = editing ? new Button({ kind: "quiet", text: t("cancel"), attrs: `data-comment-cancel="${escapeHtml(comment.id)}" data-t="comment-cancel" ${this.focus(`${where}:cancel`)}` }).html() : "";
    const hooks = editing ? `data-comment-form="edit" data-comment-id="${escapeHtml(comment.id)}" data-t="comment-edit-form" data-t-id="${escapeHtml(comment.id)}"`
      : 'data-comment-form="add" data-t="comment-form"';
    return `<form class="comment-form" ${hooks}>`
      + field("text", text) + `<div class="comment-form-row">${field("version", version)}${field("machine", machine)}`
      + `<span class="comment-form-acts">${send}${cancel}</span></div></form>`;
  }

  /** The machines a comment may be about: none, and each machine of the fleet by its name; a machine a comment keeps that the fleet no longer
   *  has stays chosen by its id, so an edit does not take its label away unasked. */
  machineOptions(chosen) {
    const fleet = (this.machines() || []).map((one) => ({ id: String(one?.id ?? ""), name: String(one?.name || one?.id || "") })).filter((one) => one.id);
    if (chosen && !fleet.some((one) => one.id === chosen)) fleet.push({ id: chosen, name: chosen });
    const option = (id, name) => `<option value="${escapeHtml(id)}"${id === chosen ? " selected" : ""}>${escapeHtml(name)}</option>`;
    return option("", t("commentsMachineNone")) + fleet.map((one) => option(one.id, one.name)).join("");
  }

  // ── the pinned, where the subject is acted on ──

  /** The pinned comments of `feed`, oldest first, each with its author, its day and its labels: "" while the feed is not read or pins none —
   *  never a box that says nothing. */
  pinnedHtml(feed) {
    const pinned = feed.pinned();
    if (!pinned.length) return "";
    return `<div class="comment-pinned-list" role="group" aria-label="${escapeHtml(t("commentsPinnedList"))}" data-t="comment-pinned-list">`
      + pinned.map((comment) => {
        const when = this.moment(comment.createdAt);
        const meta = [comment.author, when.short(), ...this.labels(comment).map(([, words]) => words)].join(" · ");
        return `<div class="comment-pinned" data-t="comment-pinned" data-t-id="${escapeHtml(comment.id)}">`
          + `<span class="comment-pinned-label">${escapeHtml(t("commentsPinnedLabel"))}</span><div class="comment-pinned-body">`
          + `<p class="comment-pinned-text" title="${escapeHtml(comment.text)}">${escapeHtml(comment.text)}</p>`
          + `<span class="comment-pinned-meta" title="${escapeHtml(when.whole())}">— ${escapeHtml(meta)}</span></div></div>`;
      }).join("") + `</div>`;
  }

  // ── what a reader does ──

  /** What is typed in a form of `feed`, kept for every drawing to come. */
  input(target, feed) {
    const form = target?.closest?.("[data-comment-form]");
    const key = target?.dataset?.commentField;
    if (!form || !key) return false;
    if (form.dataset.commentForm === "edit") {
      const open = this.edits.get(feed.key);
      if (open && open.id === form.dataset.commentId) open[key] = target.value;
    } else this.drafts.set(feed.key, { ...(this.drafts.get(feed.key) || { text: "", version: "", machine: "" }), [key]: target.value });
    return true;
  }

  /** A press in the feed of `feed`: null when it is none of the feed's; else what it started, settled when it is done — the form of a new
   *  comment opened or folded away, an edit opened or closed at once, a pin or a deletion when the controller answered (a deletion after the
   *  reader said yes). */
  clicked(target, feed) {
    const by = (selector) => target?.closest?.(selector);
    const edit = by("[data-comment-edit]"), cancel = by("[data-comment-cancel]"), pin = by("[data-comment-pin]"), remove = by("[data-comment-remove]");
    if (edit) {
      const comment = feed.find(edit.dataset.commentEdit);
      if (comment?.mayChange) {
        this.edits.set(feed.key, { id: comment.id, text: comment.text, version: comment.version, machine: comment.machine });
        this.next = `edit:${comment.id}:text`;
      }
      return Promise.resolve(false);
    }
    if (cancel) {
      this.edits.delete(feed.key);
      this.next = `edit:${cancel.dataset.commentCancel}`;
      return Promise.resolve(false);
    }
    if (pin) return feed.pin(pin.dataset.commentPin, pin.dataset.commentPinned !== "1");
    if (remove) return this.remove(feed, remove.dataset.commentRemove);
    if (by("[data-comment-open]")) {
      this.open.add(feed.key);
      this.next = "new:text";
      return Promise.resolve(false);
    }
    if (by("[data-comment-close]")) {
      this.open.delete(feed.key);
      this.next = "new:open";
      return Promise.resolve(false);
    }
    return null;
  }

  /** Comment `id` deleted, once its reader said yes: a deletion cannot be taken back. */
  async remove(feed, id) {
    const comment = feed.find(id);
    if (!comment?.mayChange || feed.busy) return false;
    const asked = t("commentsRemoveConfirm", { author: comment.author, when: this.moment(comment.createdAt).whole() });
    if (!(await this.confirm(asked, { danger: true, confirmLabel: t("deleteAction") }))) return false;
    const done = await feed.remove(id);
    if (done && this.edits.get(feed.key)?.id === id) this.edits.delete(feed.key);
    return done;
  }

  /** A form of `feed` sent: a new comment or an edit, with what its fields say. Whether its words are a comment is the controller's rule
   *  (words only of spaces are refused, in its words): the form's own `required` only keeps an empty box from going. A kept write lets go of
   *  what was typed; a refused one keeps it, beside the refusal. */
  submitted(form, feed) {
    if (!form?.dataset?.commentForm) return null;
    const value = (name) => String(form.querySelector?.(`[name="${name}"]`)?.value ?? "");
    const said = { text: value("text"), version: value("version").trim(), machine: value("machine") };
    if (form.dataset.commentForm === "edit") {
      const id = form.dataset.commentId || "";
      return feed.edit(id, said).then((done) => {
        if (done) { this.edits.delete(feed.key); this.next = `edit:${id}`; }
        return done;
      });
    }
    return feed.add(said).then((done) => {
      // A kept comment folds the form away — its words are in the feed now — and a refused one stands open beside what the controller said.
      if (done) { this.drafts.delete(feed.key); this.open.delete(feed.key); }
      return done;
    });
  }

  /** An edit open on a comment the feed no longer has is closed: nothing is left typed against a comment that is gone. */
  settle(feed) {
    const open = this.edits.get(feed.key);
    if (open && !feed.find(open.id)?.mayChange) this.edits.delete(feed.key);
  }
}
