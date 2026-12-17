// The comments of /engines (issue #227, part 2; the feeds and their API are issue #226): the feed of each engine the card shows — read when
// the card comes to the engine — and what of it the card draws: its own tab «Comments · N» and, over the engine's machines and versions, the
// pinned ones. The feed is comment-feed.js's (CommentFeed) and its drawing comment-feed-view.js's (CommentFeedView), one for every subject a
// feed is kept on; this class keeps the engines' feeds by their ids, hands a press, a key or a sent form to the feed it was made in, and
// tells the page when a feed moved (`moved(id)`), which draws it anew where it stands and leaves the rest of the card as it is.
import { CommentFeed } from "./comment-feed.js";
import { CommentFeedView } from "./comment-feed-view.js";

export class EngineComments {
  /** The kind of subject an engine's feed is kept on (rust SubjectKind::Engine). */
  static KIND = "engine";
  /** How a control of a feed is found again after a drawing (engines-page.js PageFocus reads `data-engines-focus`). */
  static FOCUS = "comment";

  /** `call`: the page's one request; `machines()`: the fleet's machines, [{id, name}]; `moved(id)`: engine `id`'s feed moved — read,
   *  written, an edit opened —, its places on the page are to be drawn anew; `view`: the drawing, the shared one unless a test gives its own. */
  constructor({ call, machines = () => [], moved = () => {}, view = null } = {}) {
    this.call = call; this.moved = moved;
    this.view = view || new CommentFeedView({ machines, focus: (key) => `data-engines-focus="${EngineComments.FOCUS}:${key}"` });
    this.feeds = new Map();
    // The engine whose feed the card shows: coming back to it from another reads it again.
    this.shown = "";
  }

  /** The feed of engine `id`, made the first time it is asked for. */
  feed(id) {
    if (!this.feeds.has(id)) this.feeds.set(id, new CommentFeed({ kind: EngineComments.KIND, subject: id, call: this.call }));
    return this.feeds.get(id);
  }

  /** The card shows engine `id`: its feed is read — the first time, and again whenever the card comes back to it from another engine, so what
   *  others wrote meanwhile is there; the same engine drawn again reads nothing. */
  show(id) {
    if (!id || id === this.shown) return;
    this.shown = id;
    const feed = this.feed(id);
    feed.refresh().then(() => this.settled(feed));
  }

  settled(feed) {
    this.view.settle(feed);
    this.moved(feed.subject);
  }

  /** How many comments engine `id` has — null while its feed is not read: the tab then says no figure. */
  count(id) { return this.feeds.get(id)?.count ?? null; }

  /** The feed's tab of engine `id`, inside the card's place for it. */
  feedHtml(id) { return this.view.html(this.feed(id)); }

  /** The pinned comments of engine `id`, "" while there are none. */
  pinnedHtml(id) { return this.view.pinnedHtml(this.feed(id)); }

  /** The control a press just asked to be on after the drawing (the words of an edit it opened), once; "" when none. */
  takeNext() {
    const next = this.view.next;
    this.view.next = "";
    return next ? `${EngineComments.FOCUS}:${next}` : "";
  }

  // A press or a sent form in a feed drawn on the page: what the view started is drawn at once — an edit opened, a write held — and again
  // when it settled. False for what is no feed's.
  act(target, start) {
    const subject = target?.closest?.("[data-comment-feed]")?.dataset?.commentFeed;
    if (!subject) return false;
    const feed = this.feed(subject);
    const going = start(feed);
    if (!going) return false;
    this.moved(subject);
    going.then(() => this.settled(feed), () => this.settled(feed));
    return true;
  }

  clicked(target) { return this.act(target, (feed) => this.view.clicked(target, feed)); }

  submitted(form) { return this.act(form, (feed) => this.view.submitted(form, feed)); }

  /** What is typed in a feed's form, kept by the view; nothing is drawn for it. */
  input(target) {
    const subject = target?.closest?.("[data-comment-feed]")?.dataset?.commentFeed;
    return subject ? this.view.input(target, this.feed(subject)) : false;
  }
}
