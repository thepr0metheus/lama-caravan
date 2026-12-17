// Who installed a version of an engine through the controller (issue #330, the controller's #390): `installers` of
// `GET /api/engines/installed`, per machine, `engine@version` → `{kind: "operator", user, at}` or
// `{kind: "agent", agentId, name, at, operationId}`. The controller records it once the machine's scout took the install and takes it away
// with the removed version. A version it names not was installed before the records were kept, or by hand — NOT KNOWN: the page says
// nothing of it, never «by nobody» and never «by an operator». The page copies no rule of who may install (that is the grant and the
// trust of the controller, #296): it reads the record and says it in its words.
import { lang, t } from "./i18n.js";
import { Dating } from "./i18n-data.js";
import { escapeHtml } from "./utils.js";

export class EngineInstaller {
  static KINDS = ["agent", "operator"];

  /** The record of `engine@version` among a machine's `installers`, or null — none is kept, or what is kept is not a record of a known kind. */
  static read(installers, engine, version) {
    const record = installers && typeof installers === "object" ? installers[`${engine}@${version}`] : null;
    if (!record || typeof record !== "object" || !EngineInstaller.KINDS.includes(record.kind)) return null;
    return record;
  }

  /** The line under a version: who installed it and when, with the account's id and the operation in its hover; "" where nobody is known.
   *  An agent is its name (its id where it has none), an operator the account's name — whatever the controller said. */
  static html(record) {
    if (!record) return "";
    const agent = record.kind === "agent";
    const who = agent ? String(record.name || record.agentId || "") : String(record.user || "");
    const when = Number(record.at) > 0 ? Dating.of(lang).dateTime(Number(record.at)) : "";
    const words = t(agent ? "engineInstallerAgent" : "engineInstallerOperator", { who }) + (when ? ` · ${when}` : "");
    const title = agent ? [record.agentId, record.operationId].filter(Boolean).join(" · ") : "";
    return `<span class="engines-version-by" data-t="engines-version-by" data-t-state="${escapeHtml(record.kind)}"`
      + `${title ? ` title="${escapeHtml(title)}"` : ""}>${escapeHtml(words)}</span>`;
  }
}
