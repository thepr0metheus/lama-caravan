// The comments on one of the caravan's subjects (issue #226: an engine now, a model's feed later by the owner's word), as the controller
// keeps them (rust/crates/admin/src/domain/comments): who wrote each and when, its words, what it is about beside its subject — a version, a
// machine —, whether it is pinned, and what this reader may do. The controller decides the rights (`mayAdd`, each comment's `mayChange`:
// every account but a viewer writes, the author or an admin changes) and says its limits; the page only reads them, so a button the
// controller would refuse is not drawn and nothing is decided twice.
//
// One feed per subject, read by `GET /api/comments` and written by its four writes (`/api/comments/add|edit|remove|pin`). Every write
// answers the feed whole, so what the page draws after a write is what the controller keeps. A refused write keeps its words for the page
// and reads the feed again: a comment taken away elsewhere, or a feed filled meanwhile, is then drawn as it is now. Only the newest
// question lands: an answer that comes after a newer one was taken says nothing.
//
// The drawing is comment-feed-view.js's (CommentFeedView), the place on a page its owner's (engine-comments.js on /engines): nothing here
// knows HTML or words.

/** One comment of an answer, read strictly: a comment the page cannot read whole refuses the answer — never a half comment drawn. */
export class FeedComment {
  /** The labels a comment may carry beside its subject, in the order the controller says them (CommentLabels::NAMES). */
  static LABELS = ["version", "machine"];
  /** A comment's id as the controller makes one: `cmt-` and eight hex digits (CommentId). */
  static ID = /^cmt-[0-9a-f]{8}$/;

  /** The comment `said` of an answer, or the refusal that names what in it cannot be read. */
  static read(said) {
    if (!said || typeof said !== "object" || Array.isArray(said)) throw new Error("a comment is no map");
    const id = typeof said.id === "string" && FeedComment.ID.test(said.id) ? said.id : "";
    if (!id) throw new Error("a comment has no id");
    const lacks = (what) => new Error(`comment ${id} has no ${what}`);
    if (typeof said.author !== "string" || !said.author) throw lacks("author");
    if (!Number.isFinite(said.createdAt)) throw lacks("moment it was written");
    if (said.editedAt !== undefined && !Number.isFinite(said.editedAt)) throw lacks("moment of its edit");
    if (typeof said.text !== "string" || !said.text) throw lacks("words");
    for (const label of FeedComment.LABELS) {
      if (said[label] !== undefined && (typeof said[label] !== "string" || !said[label])) throw lacks(`${label} as one line`);
    }
    if (typeof said.pinned !== "boolean") throw lacks("pin of true or false");
    if (typeof said.mayChange !== "boolean") throw lacks("word whether this reader may change it");
    return new FeedComment({ ...said, editedAt: said.editedAt ?? null });
  }

  constructor({ id = "", author = "", createdAt = 0, editedAt = null, text = "", version = "", machine = "", pinned = false, mayChange = false } = {}) {
    Object.assign(this, { id: String(id), author: String(author), createdAt: Number(createdAt), editedAt: editedAt === null ? null : Number(editedAt),
                          text: String(text), version: String(version ?? ""), machine: String(machine ?? ""), pinned: !!pinned, mayChange: !!mayChange });
  }
}

export class CommentFeed {
  /** How the feed stands: being read for the first time, read (a later reading may be on its way, the last answer still drawn), or not read
   *  — and why. */
  static READS = ["asking", "read", "failed"];
  /** The writes, each a path of its own under /api/comments. */
  static WRITES = ["add", "edit", "remove", "pin"];

  /** `kind` and `subject`: what the feed is on, as the controller names it (an engine's id for kind "engine"); `call(path, options)`: the
   *  page's one request (utils.js api), which throws the controller's refusal with its words. */
  constructor({ kind = "", subject = "", call } = {}) {
    if (!kind || !subject) throw new Error("CommentFeed: needs its kind and its subject");
    if (typeof call !== "function") throw new Error("CommentFeed: needs the page's request");
    Object.assign(this, { kind: String(kind), subject: String(subject), call });
    this.state = "asking"; this.error = "";
    this.known = false; this.mayAdd = false; this.limits = null; this.comments = [];
    // The write on its way, one at a time; the words the last one was refused with, and which it was.
    this.busy = false; this.refusal = null;
    // The number of the newest question asked: an answer to an older one lands nowhere.
    this.asked = 0;
  }

  /** What the feed is on, in one word: a page keeps its feeds by it. */
  get key() { return `${this.kind}:${this.subject}`; }

  path() {
    return `/api/comments?kind=${encodeURIComponent(this.kind)}&subject=${encodeURIComponent(this.subject)}`;
  }

  /** Reads the feed. A feed read before keeps its answer drawn while the new one comes; a reading that fails says why, and nothing of the
   *  last answer is drawn as if it were now. */
  async load() {
    const turn = ++this.asked;
    let answer;
    try {
      answer = await this.call(this.path());
    } catch (error) {
      if (turn === this.asked) this.fail(error);
      return;
    }
    this.land(turn, answer);
  }

  /** The answer to question `turn`, taken while it is still the newest — an older one says nothing; one the page cannot read fails the feed
   *  with the reason. */
  land(turn, answer) {
    if (turn !== this.asked) return;
    try {
      this.take(answer);
    } catch (error) {
      this.fail(error);
    }
  }

  fail(error) {
    this.state = "failed";
    this.error = String(error?.message || error || "");
  }

  /** A fresh look at the feed, when its subject is shown again: the words an older write was refused with go with the old look. */
  refresh() {
    this.refusal = null;
    return this.load();
  }

  /** An answer of the controller's, read strictly: the subject it names must be this feed's, and every part of it must be what the
   *  controller says (the rights, the limits, the comments). One the page cannot read whole fails the feed with the reason. */
  take(answer) {
    if (!answer || answer.ok !== true) throw new Error("the answer is not a feed");
    if (answer.kind !== this.kind || answer.subject !== this.subject) throw new Error(`the answer is the feed of ${answer.kind}:${answer.subject}`);
    if (typeof answer.known !== "boolean" || typeof answer.mayAdd !== "boolean") throw new Error("the answer does not say what this reader may do");
    const limits = answer.limits || {};
    const whole = (n) => Number.isInteger(n) && n > 0;
    if (!whole(limits.text) || !whole(limits.label) || !whole(limits.comments)) throw new Error("the answer does not say its limits");
    if (!Array.isArray(answer.comments)) throw new Error("the answer has no comments");
    const comments = answer.comments.map((said) => FeedComment.read(said));
    Object.assign(this, { state: "read", error: "", known: answer.known, mayAdd: answer.mayAdd, comments,
                          limits: { text: limits.text, label: limits.label, comments: limits.comments } });
  }

  /** How many comments the feed holds — null while it is not read: an unread feed is no «0». */
  get count() { return this.state === "read" ? this.comments.length : null; }

  /** The pinned comments, oldest first — none while the feed is not read. */
  pinned() { return this.state === "read" ? this.comments.filter((comment) => comment.pinned) : []; }

  /** The comment `id` of the feed read, or null. */
  find(id) { return this.comments.find((comment) => comment.id === id) || null; }

  /** Why this reader may not add one, from what the answer says (mayAdd = writes and known and room): "" when it may, or while the feed is
   *  not read; "unknown" — the caravan no longer knows the subject, whose comments stay readable; "full" — the feed keeps the most it
   *  holds; "readonly" — the account reads only (a viewer). */
  why() {
    if (this.state !== "read" || this.mayAdd) return "";
    if (!this.known) return "unknown";
    return this.comments.length >= this.limits.comments ? "full" : "readonly";
  }

  /** One write `action` with `body`: held while it goes; true when the controller kept it. Its answer is the feed, taken whole — one the page
   *  cannot read fails the feed in words, as a reading would, and is no refusal: the write was kept. A refusal keeps its words and reads the
   *  feed again. A second write while one goes is not sent. */
  async write(action, body) {
    if (!CommentFeed.WRITES.includes(action)) throw new Error(`CommentFeed: no write "${action}" (${CommentFeed.WRITES.join(", ")})`);
    if (this.busy) return false;
    this.busy = true; this.refusal = null;
    const turn = ++this.asked;
    let answer;
    try {
      answer = await this.call(`/api/comments/${action}`, { method: "POST", body: { kind: this.kind, subject: this.subject, ...body } });
    } catch (error) {
      this.refusal = { action, words: String(error?.message || error || "") };
      this.busy = false;
      await this.load();
      return false;
    }
    this.busy = false;
    this.land(turn, answer);
    return true;
  }

  /** A new comment: its words and, when said, the version and the machine it is about. A label not said is not sent. */
  add({ text = "", version = "", machine = "" } = {}) {
    const labels = Object.fromEntries([["version", version], ["machine", machine]].filter(([, said]) => String(said).trim() !== ""));
    return this.write("add", { text, ...labels });
  }

  /** Comment `id` changed: its words and its labels whole — an empty label is taken away, as the controller reads it. */
  edit(id, { text = "", version = "", machine = "" } = {}) {
    return this.write("edit", { comment: id, text, version, machine });
  }

  remove(id) { return this.write("remove", { comment: id }); }

  pin(id, pinned) { return this.write("pin", { comment: id, pinned: !!pinned }); }
}
