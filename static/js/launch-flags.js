import { AliasCommandText } from "./alias-command-text.js";
import { t } from "./i18n.js";

// Whether the engine the launch is for knows the flags it is about to be sent (issues #205, #752). A machine's scout reads the help of the engine installed
// there; where it has not, the help of the build the caravan was checked with is the next best word, and which of the two was read is said. A flag neither
// knows is no refusal: an engine may know more than its help says.
export class LaunchFlags {
  /** `builder`: the build window (machine-build.js), with what the machines told (`flags`), the checked build's help (`fallback`), its machine and its engine;
   *  `rows`: a SettingRow of each setting, with no value where none goes (launch-rows.js). */
  constructor(builder, rows) {
    const { host, runner } = builder, report = builder.flags?.[host]?.[runner], read = report?.state === "read";
    this.host = host;
    this.read = read;
    this.known = read ? report.flags : (builder.row(runner)?.llamaConfig && builder.fallback?.flags) || null;
    this.sent = [...new Set(rows.filter((row) => row.value !== undefined).flatMap((row) => row.spelled.map((word) => AliasCommandText.flag(word)).filter(Boolean)))];
  }

  /** The line under the command: the flags nobody has heard of; "" for none. */
  get warning() {
    const flags = this.known ? this.sent.filter((flag) => !this.known.includes(flag)).join(", ") : "";
    return flags && t(this.read ? "launchFlagsUnknownOn" : "launchFlagsMissing", { flags, host: this.host });
  }

  /** What the flags were held against, for the unfolded command; "" where the launch sends none. */
  get source() {
    return !this.sent.length ? "" : t(this.read ? "launchFlagsReadOn" : this.known ? "launchFlagsFallback" : "launchFlagsUnread", { host: this.host });
  }
}
