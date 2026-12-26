// What the controller says of a settings file chosen on /system (system-settings-file.js), in words: which secrets a load of it leaves empty, and whether the caravan goes on
// refusing changes after it. The controller decides both (`SettingsBundle`, rust/crates/admin/src/settings/import.rs); this says them before the load and after it.
import { t } from "./i18n.js";

export class SettingsLoad {
  /** The group of the caravan's main settings: unread, it stops every change, and its words say so. Another group stops the changes of its own data. */
  static MAIN = "admin-state";

  /** @param answer the controller's answer to a load of the file: to a trial of it (`dryRun`), or to the load itself */
  constructor(answer) { this.answer = answer; }

  /** The secrets the file has a placeholder for and the caravan has no value of: empty after the load. */
  get emptied() { return this.answer.emptied || []; }

  /** A secret as the file names it, in the words of the page. */
  static secret(name) {
    if (name === "admin-state.hfToken") return t("settingsHfToken");
    const client = /^agent-proxies\.routes\[(.*)\]\.apiKey$/.exec(name);
    return client ? t("settingsClientKey", { id: client[1] }) : name;
  }

  /** The files the caravan did not read and this one does not bring: the refusal their changes meet, with the group's name. */
  get unread() { return this.answer.stillUnread || []; }

  /** What is said of one of them before the load. */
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
      ...this.unread.map(SettingsLoad.staysUnread),
      this.emptied.length ? t("settingsEmptied", { list: this.emptied.map(SettingsLoad.secret).join(", ") }) : "",
    ].filter(Boolean);
  }

  /** That the file is loaded. One that left a file unread did not end its refusals, and that is said instead: "loaded" alone reads as "over". */
  done() { return this.unread.map(SettingsLoad.stayedUnread).join(" ") || t("sysFileLoaded"); }
}
