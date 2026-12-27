// What a page says of a build while a check of the nominations has it (#778): the controller's word `check`, `{passes}`, beside the build in the board's
// answer and in the group's. A check may run a build with a number of passes through its layers that the build is not saved with: its saved settings stay,
// it answers nobody but the check, and a request brings the build up by its saved line.
import { t } from "./i18n.js";

/** The word `check` of one build; absent — no check has it. */
export class CheckRun {
  /** Whether the run is the check's own: `passes` is the number it was given, 0 for one pass. Null is a run by the saved settings, which serves everybody. One
   *  that is `unsure` serves nobody either: its machine rebooted, or named another run in its place, and nobody can say with how many passes that one goes. */
  static apart(check) { return Number.isInteger(check?.passes) || check?.unsure === true; }

  /** What goes on, in words; "" where no check has the build. */
  static words(check) {
    if (!check) return "";
    if (!Number.isInteger(check.passes)) return t("checkRuns");
    return check.passes > 1 ? t("checkRunsLoop", { n: String(check.passes) }) : t("checkRunsOnce");
  }
}
