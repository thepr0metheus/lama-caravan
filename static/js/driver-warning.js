// What stands against a machine's next boot, in words (2026-09-26: a kernel the automatic updates had installed came up without its signed driver, and nothing had said so). The
// controller draws the conclusion from the scout's facts (rust/crates/admin/src/domain/driver_outlook.rs); here it is only worded, once for the board and for /system.
import { t } from "./i18n.js";

export class DriverWarning {
  /** Why the card of a machine will not come back → the key of its words. */
  static LOST = { missing: "driverNextBootMissing", unsigned: "driverNextBootUnsigned", "untrusted-key": "driverNextBootUntrusted" };

  /** One of a machine's `driverWarnings`: { kind, … }. */
  constructor(said) { this.said = said || {}; }

  /** Whether after the next boot the machine has no card. */
  get lost() { return this.said.kind === "nextBootNoDriver"; }

  /** What it says to a person, with what to do about it; nothing for a warning the caravan has no words for. */
  get words() {
    const { kind, reason, kernel, package: name, installed, loaded } = this.said;
    if (kind === "rebootForDriver") return t("driverRebootNeeded", { installed: String(installed || ""), loaded: String(loaded || "") });
    if (!this.lost || !DriverWarning.LOST[reason]) return "";
    return `${t(DriverWarning.LOST[reason], { kernel: String(kernel || "") })} ${name ? t("driverInstallPackage", { package: String(name) }) : t("driverInstallGeneric")}`;
  }
}
