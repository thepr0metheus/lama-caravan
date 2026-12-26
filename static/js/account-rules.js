// What the controller asks of an account's name and password (#768), said in the page's language before anything is sent: its own refusals of these are English sentences
// (rust/crates/admin/src/store/auth.rs `create_user`, `set_password`).
import { t } from "./i18n.js";
import { IsolatedWords } from "./isolated-words.js";

export class AccountRules {
  /** How many letters a password has at the least, and a name at the most. */
  static PASSWORD = 8;
  static NAME = 64;

  /** What is wrong with a password, "" for nothing. */
  static password(word) { return [...word].length < AccountRules.PASSWORD ? t("sysPeoplePassShort") : ""; }

  /** What is wrong with the name of a new person among those there are, "" for nothing. */
  static name(word, taken) {
    if (!word) return t("sysPeopleNameNeeded");
    return taken.includes(word) ? IsolatedWords.text("sysPeopleNameTaken", { name: word }) : "";
  }
}
