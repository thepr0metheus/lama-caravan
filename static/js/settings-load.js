// The settings file about to be loaded on /system, in words: what it replaces, which secrets it leaves empty, and whether the caravan goes on refusing changes
// after it. The controller decides all three (`SettingsBundle`, rust/crates/admin/src/settings/import.rs); this says them before the load and after it.
import { t } from "./i18n.js";

export class SettingsLoad {
  /** The group of the caravan's main settings: unread, it stops every change, and its words say so. Another group stops the changes of its own data. */
  static MAIN = "admin-state";

  /** @param dry what the controller says a load of the file would do: its answer with `dryRun` */
  constructor(dry) { this.dry = dry; }

  /** The secrets the file has a placeholder for and the caravan has no value of: empty after the load. */
  get emptied() { return this.dry.emptied || []; }

  /** A secret as the file names it, in the words of the page. */
  static secret(name) {
    if (name === "admin-state.hfToken") return t("settingsHfToken");
    const client = /^agent-proxies\.routes\[(.*)\]\.apiKey$/.exec(name);
    return client ? t("settingsClientKey", { id: client[1] }) : name;
  }

  /** What is said before the load of a file the caravan did not read and this one does not bring: `left`, the refusal its changes meet, with the group's name. */
  static staysUnread(left) {
    return left.part === SettingsLoad.MAIN ? t("settingsStillUnread", left.params) : t("settingsStillUnreadPart", { ...left.params, part: left.part });
  }

  /** The same after the load. */
  static stayedUnread(left) {
    return left.part === SettingsLoad.MAIN ? t("settingsLoadedStillUnread", left.params) : t("settingsLoadedStillUnreadPart", { ...left.params, part: left.part });
  }

  /** What the person is warned of before the load, a sentence each. */
  warnings() {
    return [
      ...(this.dry.stillUnread || []).map(SettingsLoad.staysUnread),
      this.emptied.length ? t("settingsEmptied", { list: this.emptied.map(SettingsLoad.secret).join(", ") }) : "",
    ].filter(Boolean);
  }

  /** The question before the load: the groups it replaces, and the warnings with it. The list of the page stands behind the question. */
  question() {
    const names = this.dry.changes.filter((change) => change.action === "replace").map((change) => change.name);
    return [t("settingsImportConfirm", { n: names.length, list: names.join(", ") || "—" }), ...this.warnings()].join("\n\n");
  }

  /** Whether the file holds accounts or cloud keys under a passphrase. */
  isLocked() { return this.dry.changes.some((change) => change.action === "locked"); }

  /** What a load said `done` to. One that left a file unread did not end its refusals: that comes first, for "loaded" reads as "over". */
  static said({ stillUnread = [], skipped = [] }) {
    const left = skipped.length ? t("settingsImportedSkipped", { list: skipped.join(", ") }) : "";
    if (stillUnread.length) return [...stillUnread.map(SettingsLoad.stayedUnread), left].filter(Boolean).join(" ");
    return left || t("settingsImported");
  }
}
