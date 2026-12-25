// The lists of the board whose files the caravan has not read (issue #769): the clients, the pools with the accounts in them, and the accounts' keys. Drawn as an
// empty one, such a list says that there is nothing, and a person sets up again what is in the file. The controller says which files do not read and why
// (`unreadLists`, rust/crates/admin/src/topology/unread.rs); the pages say it here, where the list stands.
import { t } from "./i18n.js";
import { escapeHtml } from "./utils.js";

export class UnreadLists {
  /** @param top the board's answer. The part is absent while every file reads, and in the answer of a controller older than this page. */
  constructor(top) { this.lists = top?.unreadLists || {}; }

  /** Whether nothing is known of the list `name` — "clients", "pools" or "keys": its file has not read since the caravan started. A file that broke later
   *  leaves the list it held, and that one is drawn. */
  isUnknown(name) { return !!this.lists[name] && !this.lists[name].known; }

  /** How many the list holds: a count of a list nobody read is no zero. */
  count(name, held) { return this.isUnknown(name) ? "?" : String(held); }

  /** That the file of the list `name` does not read and what comes of it, "" while it reads. One that is gone has words of its own: the caravan started
   *  again without it begins with an empty list, so the way out of a broken file is the way to lose this one. */
  words(name) {
    const left = this.lists[name];
    if (!left) return "";
    if (left.key === "settingsGone") return t(left.known ? "listGoneHeld" : "listGone", left.params);
    return t(left.known ? "listUnreadHeld" : "listUnread", left.params);
  }

  /** A line for each of the lists `names` that does not read, "" for the ones that do. */
  html(...names) {
    return names.filter((name) => this.lists[name]).map((name) => `<p class="unread-list" role="status" data-t="unread-list" data-t-id="${name}">`
      + `${escapeHtml(this.words(name))}</p>`).join("");
  }

  /** What is drawn out of the file of the list `name`; nothing while nothing of it is known, for a default or an absence drawn then is a guess. */
  whenKnown(name, drawn) { return this.isUnknown(name) ? "" : drawn; }

  /** The same, under the words that the list does not read. */
  over(name, drawn) { return this.html(name) + this.whenKnown(name, drawn); }
}
