// The files of the caravan's settings that it has not read, as /system says them (#768): the main one, and the three of the board's lists. While a file does not read, every change
// of what is in it is refused, and the pages that say so send the person here. Two answers name such files: the list of the models' files, whose owners are in the main one
// (`ownersUnknown`, rust/crates/admin/src/models/gc.rs), and the board's picture (`unreadLists`, unread-lists.js).
import { errorWords, t } from "./i18n.js";
import { UnreadLists } from "./unread-lists.js";

export class UnreadSettings {
  /** @param files the last answer of /api/models/unused; @param picture the last one of /api/topology. Null for one that never came: nothing is said by it. */
  constructor(files, picture) {
    this.main = UnreadSettings.mainOf(files);
    // The main file by its name alone, for a row whose machines are in it: that there are none is not known then.
    this.machines = files?.ownersUnknown ? t("sysUnread", { why: files.ownersUnknown.params.file }) : "";
    const lists = new UnreadLists(picture);
    [this.clients, this.pools, this.keys] = ["clients", "pools", "keys"].map((name) => lists.words(name));
  }

  /** Why the main file does not read, by the answer about the models' files; "" while it reads. */
  static mainOf(files) { return files?.ownersUnknown ? t("sysUnread", { why: errorWords(files.ownersUnknown) }) : ""; }

  /** Every file that does not read, each with its cause and the way out; "" while they all do. */
  get words() { return [this.main, this.clients, this.pools, this.keys].filter(Boolean).join(" "); }

  /** Whether the controller gives the settings as a file: with one of them unread it gives none, and the keys it looks at only for a file that holds them. */
  saves(secrets) { return !(this.main || this.clients || this.pools || (secrets && this.keys)); }
}
