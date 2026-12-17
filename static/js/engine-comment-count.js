// What a row of the list at the left of /engines says of the comments of its engine (issue #343; the figure is the controller's, #339:
// `comments` in each row of GET /api/engine-catalog — the length of the same feed the card's tab reads — or, where that feed cannot be
// read, `commentsUnreadable` with the controller's words in place of the figure). Five answers, never folded into one another:
//   count      — `comments` is 1 or more: «💬 3»;
//   silent     — `comments` is 0, a named fact: the row says nothing of comments (the owner's mockup: no mark for an engine nobody wrote on,
//                and a «💬 0» on every row would be a mark that says nothing);
//   unreadable — the controller could not read the feed and says why: «💬» and its words as it said them, not a 0 and not a dash;
//   unknown    — the row has neither key (a controller older than #339 does not speak of comments): nothing, the row stands as it was;
//   malformed  — a key the page cannot read (a figure that is no count, words that are no words): said in the page's words, not guessed.
// The feed of the engine the card shows is read by the page itself (EngineComments), and a write moves it at once: where the page has read
// that feed (`live`, a count), its figure stands in place of the catalog's, read when the page was drawn — one engine, one figure.
export class EngineCommentCount {
  static KINDS = ["count", "silent", "unreadable", "unknown", "malformed"];

  /** The answer for catalog row `row`; `live`: the figure of the engine's feed as the page has read it, null while it has not. */
  static of(row, live = null) {
    if (Number.isInteger(live) && live >= 0) return new EngineCommentCount(live ? "count" : "silent", { n: live });
    if (row && Object.hasOwn(row, "comments")) {
      const n = row.comments;
      return Number.isInteger(n) && n >= 0 ? new EngineCommentCount(n ? "count" : "silent", { n }) : new EngineCommentCount("malformed", { said: n });
    }
    if (row && Object.hasOwn(row, "commentsUnreadable")) {
      const words = row.commentsUnreadable;
      return typeof words === "string" && words.trim() ? new EngineCommentCount("unreadable", { words: words.trim() })
                                                       : new EngineCommentCount("malformed", { said: words });
    }
    return new EngineCommentCount("unknown");
  }

  constructor(kind, { n = 0, words = "", said = null } = {}) {
    if (!EngineCommentCount.KINDS.includes(kind)) throw new Error(`EngineCommentCount: no answer «${kind}»`);
    Object.assign(this, { kind, n, words, said });
  }

  /** The words of the row's facts line, "" where the row says nothing of comments. */
  fact(t) {
    switch (this.kind) {
      case "count": return t("enginesFactComments", { n: this.n });
      case "unreadable": return this.words;
      case "malformed": return t("enginesFactCommentsMalformed", { said: JSON.stringify(this.said) ?? String(this.said) });
      default: return "";
    }
  }

  /** The whole of the words for a tip, where the line cuts them short: only the refusal is long. */
  tip(t) { return this.kind === "unreadable" || this.kind === "malformed" ? this.fact(t) : ""; }
}
