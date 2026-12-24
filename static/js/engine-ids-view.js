import { CaravanIcon } from "./caravan-icons.js";
// The block «Engine IDs» over the engines list and the card (#649 step 2, #719 Variant A): one table, 6 columns (+ grip & actions).
// Rows without `row.launch` (catalog/code engines) stay identical to before. Rows with `row.launch` gain a clickable status badge in
// «Version» that expands a details card beneath the row (command with highlighted slots, health path, first-start memory note, adapter
// files, review date without agent names, previous revisions with revert) and a «Launch…» button left of «Name…».
import { AliasRefusal } from "./alias-refusal.js";
import { EngineIdLabel } from "./engine-id-label.js";
import { EngineIds } from "./engine-ids.js";
import { lang, t } from "./i18n.js";
import { Dating } from "./i18n-data.js";
import { Badge, Button } from "./ui-parts.js";
import { escapeHtml } from "./utils.js";

export class EngineIdsView {
  /** A block with no strip over its table (#760): a bare one in a snapshot. */
  static NO_STRIP = { html: () => "", hiddenHtml: () => "" };

  /** The hook of each act on a row, written whole so the registry of hooks finds it. */
  static HOOKS = { offers: "engine-ids-offers", launch: "engine-ids-launch", name: "engine-ids-name", reassign: "engine-ids-reassign", delete: "engine-ids-delete" };
  static SLOTS = /\{(home|adapter|model|host|port|name|extra|commands)\}/g;

  /** Highlight Caravan launch placeholders safely inside escaped command HTML. */
  static commandHtml(command) {
    const raw = String(command || "");
    let out = "", last = 0;
    for (const match of raw.matchAll(EngineIdsView.SLOTS)) {
      out += escapeHtml(raw.slice(last, match.index));
      out += `<span class="eid-slot">${escapeHtml(match[0])}</span>`;
      last = match.index + match[0].length;
    }
    return out + escapeHtml(raw.slice(last));
  }

  /** Format byte size compactly for adapter file chips (e.g. `1,1 KiB` / `820 B`). */
  static sizeText(bytes) {
    const n = Number(bytes) || 0;
    if (n < 1024) return t("engineIdsSizeBytes", { n });
    return t("engineIdsSizeKib", { n: (n / 1024).toFixed(1) });
  }

  /** Short calendar date without agent names (e.g. `18.12`). */
  static shortDate(epoch) {
    return Dating.of(lang).dayFigures(epoch) || "—";
  }

  /** `ids`: EngineIds; `engineName`: an engine's id → its name as the page says it ("" for none); `strip`: EngineMovesView, what stands over the table. */
  constructor(ids, { engineName = (id) => id, strip = EngineIdsView.NO_STRIP } = {}) { Object.assign(this, { ids, engineName, strip }); }

  html() {
    const ids = this.ids, folded = ids.folded;
    const fold = new Button({ kind: "icon", icon: folded ? "right" : "down", label: t(folded ? "engineIdsFoldOpen" : "engineIdsFoldShut"),
      attrs: `data-engine-ids-act="fold" aria-expanded="${!folded}" data-engines-focus="engine-ids-fold" data-t="engine-ids-fold"` }).html();
    const add = ids.admin() && ids.known ? new Button({ kind: "main", icon: "plus", text: t("engineIdsNew"), attrs: 'data-engine-ids-act="new" data-engines-focus="engine-ids-new" data-t="engine-ids-new"' }).html() : "";
    // «Поставить движок» (#714): the words for an agent that installs an engine; they do not wait for the list, nothing in them is of it.
    const install = ids.admin() ? new Button({ kind: "plain", icon: "plus", text: t("engineIdsInstall"), attrs: 'data-engine-ids-act="install" data-engines-focus="engine-ids-install" data-t="engine-ids-install"' }).html() : "";
    const sub = ids.known ? `<small>${escapeHtml(t("engineIdsSub", { n: ids.rows.length }))}</small>` : "";
    return `<section class="engine-ids${folded ? " is-folded" : ""}" id="engine-ids" data-t="engine-ids" data-t-state="${ids.state}" data-t-fold="${folded ? "folded" : "open"}"`
      + ` aria-label="${escapeHtml(t("engineIdsTitle"))}"><div class="engine-ids-head">${fold}<h2>${escapeHtml(t("engineIdsTitle"))}</h2>${sub}<span class="engine-ids-grow"></span>${this.stripped && !folded ? this.strip.hiddenHtml() : ""}${install}${add}</div>`
      + (folded ? "" : `<div class="engine-ids-body">${this.bodyHtml()}</div>`) + `</section>`;
  }

  /** Whether the table stands there, and the strip over it: for an administrator, once both are read. */
  get stripped() { return this.ids.known && this.ids.rows.length > 0 && this.ids.admin(); }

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
    return `${refused}${this.stripped ? this.strip.html() : ""}<table class="engine-ids-table" data-t="engine-ids-table"><thead><tr>${head}</tr></thead><tbody>${ids.rows.map((row) => this.rowHtml(row, admin)).join("")}</tbody></table>`
      + `<div class="engine-ids-foot"><span>${t("engineIdsFoot1", {}, true)}</span><span>${escapeHtml(t("engineIdsFoot2"))}</span></div>`
      + `<div class="engine-ids-foot" data-t="engine-ids-number-note"><span>${escapeHtml(t("engineIdsFoot3"))}</span></div>`;
  }

  /** Clickable status pill shown in «Version» only for rows with custom `row.launch` (#719 Variant A). */
  launchBadgeHtml(row, open) {
    const launch = row.launch;
    if (!launch) return "";
    const adapter = launch.adapter, arrow = CaravanIcon.html(open ? "down" : "right");
    let cls = "eid-launch-badge", label = t("engineIdsLaunchOwn"), state = "own";
    if (adapter) {
      if (adapter.ready) { label = t("engineIdsLaunchAdapterRev", { n: adapter.current }); state = "ready"; }
      else { cls = "eid-launch-badge is-busy"; label = t("engineIdsLaunchAdapterUnready"); state = "unready"; }
    }
    const number = escapeHtml(row.number);
    return ` <button type="button" class="ui-badge ${cls}" data-engine-ids-act="toggle-launch" data-engine-ids-id="${number}"`
      + ` aria-expanded="${open}" data-t="engine-ids-launch-badge" data-t-id="${number}" data-t-state="${state}">${arrow} ${escapeHtml(label)}</button>`;
  }

  /** The words of an ID's version: unchanged for code engines; custom-launch rows append the expandable badge. */
  versionHtml(row, open = false) {
    const badge = this.launchBadgeHtml(row, open);
    if (!row.resolvedVersion) return `<span class="engine-ids-none">${escapeHtml(t("engineIdsNoVersion"))}</span>${badge}`;
    const exact = row.version?.kind === "exact";
    return `<code>${escapeHtml(row.resolvedVersion)}</code> ${new Badge({ tone: exact ? "act" : "good", text: t(exact ? "engineIdsRuleExact" : "engineIdsRulePackage"),
      attrs: `data-t="engine-ids-rule" data-t-state="${exact ? "exact" : "package"}"` }).html()}${badge}`;
  }

  missingHtml(row) {
    // An ID with no version has nothing to be missing from a machine: a dash, never «on every machine».
    if (!row.resolvedVersion) return `<span class="engine-ids-none" data-t="engine-ids-missing" data-t-state="na">—</span>`;
    const names = (row.missingMachines || []).map((one) => one.name || one.hostId).join(", ");
    return names ? `<span class="engine-ids-miss" title="${escapeHtml(t("engineIdsMissingTitle"))}" data-t="engine-ids-missing" data-t-state="some">${escapeHtml(t("engineIdsMissingOn", { machines: names }))}</span>`
      : `<span class="engine-ids-ok" data-t="engine-ids-missing" data-t-state="none">${escapeHtml(t("engineIdsMissingOk"))}</span>`;
  }

  /** Expanded launch details row directly beneath a custom-launch engine ID row (#719 Variant A). */
  detailRowHtml(row, admin) {
    const launch = row.launch, adapter = launch.adapter || null, number = escapeHtml(row.number);
    const unready = !!adapter && !adapter.ready;
    const warn = unready
      ? `<div class="eid-warn-band" data-t="engine-ids-launch-warn" data-t-id="${number}"><span><strong>${escapeHtml(t("engineIdsLaunchUnreadyHead"))}</strong> ${escapeHtml(t("engineIdsLaunchUnreadyBody", { n: adapter.current }))}</span>`
        + (admin ? new Button({ kind: "plain", text: t("engineIdsLaunchOpenFiles"), attrs: `data-engine-ids-act="launch" data-engine-ids-id="${number}" data-t="engine-ids-launch-open"` }).html() : "")
        + `</div>`
      : "";
    const healthRight = adapter
      ? `<div><code>${escapeHtml(launch.health)}</code>${adapter.ready ? ` ${new Badge({ tone: "good", text: t("engineIdsHealth200") }).html()}` : ""}</div>`
        + `<span class="eid-hint">${escapeHtml(t("engineIdsFirstStartMem"))}</span>`
      : `<div><code>${escapeHtml(launch.health)}</code> · <span class="engine-ids-none">${escapeHtml(t("engineIdsAdapterNotNeeded"))}</span></div>`
        + `<span class="eid-hint">${escapeHtml(t("engineIdsFirstStartMem"))}</span>`;
    const formats = Array.isArray(row.weightFormats) && row.weightFormats.length
      ? `<div class="eid-kv" data-t="engine-ids-weight-formats" data-t-id="${number}"><span class="eid-kv-label">${escapeHtml(t("engineIdsWeightFormats"))}</span>`
        + `<div class="eid-files">${row.weightFormats.map((f) => `<code class="eid-file-chip">.${escapeHtml(f)}</code>`).join("")}</div></div>`
      : "";
    const adapterBox = adapter ? this.adapterBoxHtml(adapter) : "";
    const foot = this.detailFootHtml(row, admin);
    return `<tr class="eid-detail-row" data-t="engine-ids-launch-detail" data-t-id="${number}"><td colspan="8">`
      + `<div class="eid-detail-card${unready ? " is-warn" : ""}">${warn}<div class="eid-detail-grid">`
      + `<div class="eid-kv"><span class="eid-kv-label">${escapeHtml(t("engineIdsLaunchCommand"))}</span><pre class="eid-cmd">${EngineIdsView.commandHtml(launch.command)}</pre></div>`
      + `<div class="eid-kv"><span class="eid-kv-label">${escapeHtml(t(adapter ? "engineIdsLaunchHealth" : "engineIdsLaunchHealthAndAdapter"))}</span>${healthRight}</div>`
      + `</div>${formats}${adapterBox}${foot}</div></td></tr>`;
  }

  adapterBoxHtml(adapter) {
    const chips = (adapter.files || []).map((f) =>
      `<span class="eid-file-chip">${escapeHtml(f.name)} · ${escapeHtml(EngineIdsView.sizeText(f.size))}</span>`
    ).join("");
    // Strictly no agent name in the table — only verification status and short date.
    const status = adapter.ready
      ? new Badge({ tone: "good", text: t("engineIdsAdapterReviewedDate", { date: EngineIdsView.shortDate(adapter.reviewedAt) }), attrs: 'data-t="engine-ids-adapter-status" data-t-state="ready"' }).html()
      : new Badge({ tone: "busy", text: t("engineIdsAdapterAwaiting"), attrs: 'data-t="engine-ids-adapter-status" data-t-state="pending"' }).html();
    return `<div class="eid-adapter-box"><span class="eid-kv-label">${escapeHtml(t("engineIdsAdapterRevTitle", { n: adapter.current }))}</span>`
      + `<div class="eid-files">${chips}${status}</div></div>`;
  }

  detailFootHtml(row, admin) {
    const adapter = row.launch?.adapter, number = escapeHtml(row.number);
    const prev = (adapter?.revisions || []).filter((r) => r.rev !== adapter.current).sort((a, b) => b.rev - a.rev);
    const revsHtml = prev.length
      ? `<div class="eid-revs"><span>${escapeHtml(t("engineIdsAdapterPrevRevs"))} ${prev.map((r) => `<code>v${r.rev}</code> (${escapeHtml(EngineIdsView.shortDate(r.createdAt))}, ${escapeHtml(t("engineIdsFileCount", { n: (r.files || []).length }))})`).join(", ")}</span>`
        + (admin ? prev.map((r) => new Button({ kind: "plain", text: t("engineIdsAdapterRevertTo", { n: r.rev }),
          attrs: `data-engine-ids-act="revert-adapter" data-engine-ids-id="${number}" data-engine-ids-rev="${r.rev}" data-t="engine-ids-adapter-revert" data-t-id="${number}:v${r.rev}"`,
          disabled: !!this.ids.busy }).html()).join("") : "")
        + `</div>`
      : "<span></span>";
    const editBtn = admin ? new Button({ kind: "plain", text: t("engineIdsEditLaunch"),
      attrs: `data-engine-ids-act="launch" data-engine-ids-id="${number}" data-t="engine-ids-launch-edit"` }).html() : "";
    if (!prev.length && !editBtn) return "";
    return `<div class="eid-detail-foot">${revsHtml}${editBtn}</div>`;
  }

  rowHtml(row, admin) {
    const number = escapeHtml(row.number), hasLaunch = !!row.launch, open = hasLaunch && this.ids.expanded?.has(row.number);
    const act = (kind, key, act) => new Button({ kind, text: t(key), attrs: `data-engine-ids-act="${act}" data-engine-ids-id="${number}" data-engines-focus="engine-ids-${act}:${number}" data-t="${EngineIdsView.HOOKS[act]}" data-t-id="${number}"`, disabled: !!this.ids.busy }).html();
    const launchBtn = hasLaunch ? act("plain", "engineIdsLaunchBtn", "launch") : "";
    const offered = EngineIds.offered(row);
    const takeBtn = offered ? act("main", "engineIdsOffersTake", "offers") : "";
    const offers = offered ? `<span class="eid-offered" data-t="engine-ids-offered" data-t-id="${number}">${escapeHtml(t("engineIdsOffered", { n: offered }))}</span>` : "";
    const acts = admin ? `<td class="engine-ids-acts">${takeBtn}${launchBtn}${act("plain", "engineIdsName", "name")}${act("plain", "engineIdsReassign", "reassign")}${act("danger", "engineIdsDelete", "delete")}</td>` : "<td></td>";
    const grip = admin ? `<span class="engine-ids-grip" title="${escapeHtml(t("engineIdsGrip"))}" aria-hidden="true">${CaravanIcon.html("grip")}</span>` : "";
    const engine = row.engine ? escapeHtml(this.engineName(row.engine)) : escapeHtml(t("paramsEngineNone"));
    const mainRow = `<tr${open ? ' class="eid-row-open"' : ""}${admin ? ` draggable="true" data-engine-id-drag="${number}" data-engine-id-drop="${number}"` : ""} data-t="engine-ids-row" data-t-id="${number}">`
      + `<td class="engine-ids-gripcell">${grip}</td><td>${new EngineIdLabel(row).html()}</td><td>${engine}</td><td>${this.versionHtml(row, open)}${offers}</td>`
      + `<td class="engine-ids-num" data-t="engine-ids-assemblies">${Number(row.assemblies) || 0}</td><td class="engine-ids-num" data-t="engine-ids-commands">${Number(row.commands) || 0}</td>`
      + `<td>${this.missingHtml(row)}</td>${acts}</tr>`;
    return open ? mainRow + this.detailRowHtml(row, admin) : mainRow;
  }
}
