import { CaravanIcon } from "./caravan-icons.js";
// The block «Engine IDs» over the engines list and the card (#649, step 2, the owner's mockup a5 of 2026-12-12): one table, a row per ID —
// its grip, its number and name, its engine, its version with the rule it follows («by package» or «exact»), how many assemblies take it,
// in how many aliases it has a command, and the machines that lack its version — and an administrator's «Name…», «Reassign…» and
// «Delete». The block folds. A list not read says so, and an empty list says it is empty: neither is drawn as a table with no rows.
// What it draws is EngineIds' (the list) and the page's (the engines' names); it writes nothing.
import { AliasRefusal } from "./alias-refusal.js";
import { EngineIdLabel } from "./engine-id-label.js";
import { t } from "./i18n.js";
import { Badge, Button } from "./ui-parts.js";
import { escapeHtml } from "./utils.js";

export class EngineIdsView {
  /** The hook of each act on a row, written whole so the registry of hooks finds it. */
  static HOOKS = { name: "engine-ids-name", reassign: "engine-ids-reassign", delete: "engine-ids-delete" };

  /** `ids`: EngineIds; `engineName`: an engine's id → its name as the page says it ("" for none). */
  constructor(ids, { engineName = (id) => id } = {}) { Object.assign(this, { ids, engineName }); }

  html() {
    const ids = this.ids, folded = ids.folded;
    const fold = new Button({ kind: "icon", icon: folded ? "right" : "down", label: t(folded ? "engineIdsFoldOpen" : "engineIdsFoldShut"),
      attrs: `data-engine-ids-act="fold" aria-expanded="${!folded}" data-engines-focus="engine-ids-fold" data-t="engine-ids-fold"` }).html();
    const add = ids.admin() && ids.known ? new Button({ kind: "main", icon: "plus", text: t("engineIdsNew"), attrs: 'data-engine-ids-act="new" data-engines-focus="engine-ids-new" data-t="engine-ids-new"' }).html() : "";
    const sub = ids.known ? `<small>${escapeHtml(t("engineIdsSub", { n: ids.rows.length }))}</small>` : "";
    return `<section class="engine-ids${folded ? " is-folded" : ""}" id="engine-ids" data-t="engine-ids" data-t-state="${ids.state}" data-t-fold="${folded ? "folded" : "open"}"`
      + ` aria-label="${escapeHtml(t("engineIdsTitle"))}"><div class="engine-ids-head">${fold}<h2>${escapeHtml(t("engineIdsTitle"))}</h2>${sub}<span class="engine-ids-grow"></span>${add}</div>`
      + (folded ? "" : `<div class="engine-ids-body">${this.bodyHtml()}</div>`) + `</section>`;
  }

  bodyHtml() {
    const ids = this.ids;
    const say = (state, words) => `<p class="engine-ids-note" data-t="engine-ids-note" data-t-state="${state}">${escapeHtml(words)}</p>`;
    if (ids.state === "asking") return say("reading", t("engineIdsReading"));
    if (ids.state === "failed") return say("failed", ids.error || t("engineIdsUnread"));
    if (!ids.rows.length) return say("empty", t("engineIdsEmpty"));
    const admin = ids.admin();
    const refused = ids.refused ? new AliasRefusal(ids.refused).html('data-t="engine-ids-refusal"') : "";
    const head = ["", t("engineIdsColId"), t("engineIdsColEngine"), t("engineIdsColVersion"), t("engineIdsColAssemblies"), t("engineIdsColCommands"), t("engineIdsColMissing"), ""]
      .map((word, at) => `<th scope="col"${at === 4 || at === 5 ? ' class="engine-ids-num"' : ""}>${escapeHtml(word)}</th>`).join("");
    return `${refused}<table class="engine-ids-table" data-t="engine-ids-table"><thead><tr>${head}</tr></thead><tbody>${ids.rows.map((row) => this.rowHtml(row, admin)).join("")}</tbody></table>`
      + `<div class="engine-ids-foot"><span>${t("engineIdsFoot1", {}, true)}</span><span>${escapeHtml(t("engineIdsFoot2"))}</span></div>`;
  }

  /** The words of an ID's version: the version it stands on and the rule it follows; «no version» for an engine that has none. */
  versionHtml(row) {
    if (!row.resolvedVersion) return `<span class="engine-ids-none">${escapeHtml(t("engineIdsNoVersion"))}</span>`;
    const exact = row.version?.kind === "exact";
    return `<code>${escapeHtml(row.resolvedVersion)}</code> ${new Badge({ tone: exact ? "act" : "good", text: t(exact ? "engineIdsRuleExact" : "engineIdsRulePackage"),
      attrs: `data-t="engine-ids-rule" data-t-state="${exact ? "exact" : "package"}"` }).html()}`;
  }

  missingHtml(row) {
    // An ID with no version has nothing to be missing from a machine: a dash, never «on every machine».
    if (!row.resolvedVersion) return `<span class="engine-ids-none" data-t="engine-ids-missing" data-t-state="na">—</span>`;
    const names = (row.missingMachines || []).map((one) => one.name || one.hostId).join(", ");
    return names ? `<span class="engine-ids-miss" title="${escapeHtml(t("engineIdsMissingTitle"))}" data-t="engine-ids-missing" data-t-state="some">${escapeHtml(t("engineIdsMissingOn", { machines: names }))}</span>`
      : `<span class="engine-ids-ok" data-t="engine-ids-missing" data-t-state="none">${escapeHtml(t("engineIdsMissingOk"))}</span>`;
  }

  rowHtml(row, admin) {
    const number = escapeHtml(row.number);
    const act = (kind, key, act) => new Button({ kind, text: t(key), attrs: `data-engine-ids-act="${act}" data-engine-ids-id="${number}" data-engines-focus="engine-ids-${act}:${number}" data-t="${EngineIdsView.HOOKS[act]}" data-t-id="${number}"`, disabled: !!this.ids.busy }).html();
    const acts = admin ? `<td class="engine-ids-acts">${act("plain", "engineIdsName", "name")}${act("plain", "engineIdsReassign", "reassign")}${act("danger", "engineIdsDelete", "delete")}</td>` : "<td></td>";
    const grip = admin ? `<span class="engine-ids-grip" title="${escapeHtml(t("engineIdsGrip"))}" aria-hidden="true">${CaravanIcon.html("grip")}</span>` : "";
    const engine = row.engine ? escapeHtml(this.engineName(row.engine)) : escapeHtml(t("paramsEngineNone"));
    return `<tr${admin ? ` draggable="true" data-engine-id-drag="${number}" data-engine-id-drop="${number}"` : ""} data-t="engine-ids-row" data-t-id="${number}">`
      + `<td class="engine-ids-gripcell">${grip}</td><td>${new EngineIdLabel(row).html()}</td><td>${engine}</td><td>${this.versionHtml(row)}</td>`
      + `<td class="engine-ids-num" data-t="engine-ids-assemblies">${Number(row.assemblies) || 0}</td><td class="engine-ids-num" data-t="engine-ids-commands">${Number(row.commands) || 0}</td>`
      + `<td>${this.missingHtml(row)}</td>${acts}</tr>`;
  }
}
