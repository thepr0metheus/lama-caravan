// How an engine ID starts when it is not by its engine's package (#719): the command with the places the caravan fills in, the address that says the server is
// ready, the endings of the weight files it reads, the files of its adapter with the day they were checked, and the revisions before. A part of an opened row
// of /engines; the window «Launch…» (EngineIdLaunchWindow) changes it all. No agent is named here: only that another one checked the files, and when.
import { EngineRowPart } from "./engine-row-part.js";
import { lang, t } from "./i18n.js";
import { Counting, Dating } from "./i18n-data.js";
import { IsolatedWords } from "./isolated-words.js";
import { Badge, Button } from "./ui-parts.js";
import { escapeHtml } from "./utils.js";

export class EngineIdLaunchView {
  static SLOTS = /\{(home|adapter|model|host|port|name|extra|commands)\}/g;

  /** `ids`: EngineIds — who looks, and whether a write is on its way. */
  constructor(ids) { this.ids = ids; }

  /** The command with the places the caravan fills in marked. */
  static commandHtml(command) {
    let out = "", last = 0;
    for (const match of command.matchAll(EngineIdLaunchView.SLOTS)) {
      out += `${escapeHtml(command.slice(last, match.index))}<span class="eid-slot">${escapeHtml(match[0])}</span>`;
      last = match.index + match[0].length;
    }
    return out + escapeHtml(command.slice(last));
  }

  /** A file's size, e.g. «1,1 KiB» or «820 B». */
  static sizeText(bytes) {
    const n = Number(bytes) || 0;
    return n < 1024 ? t("engineIdsSizeBytes", { n }) : t("engineIdsSizeKib", { n: Counting.of(lang).tenth(n / 1024) });
  }

  /** A day without its year, e.g. «18.12». */
  static shortDate(epoch) { return Dating.of(lang).dayFigures(epoch) || "—"; }

  /** What goes for good with the engine IDs of `rows` when they are deleted: the command each starts by, and its adapter. A sentence of those with an adapter and one
   *  of those with the command alone, as markup; none of an ID that starts by its package. */
  static goes(rows) {
    const own = rows.filter((row) => row.launch), said = (key, some) => (some.length ? [IsolatedWords.html(key, { ids: some.map((row) => row.number) }, { n: some.length })] : []);
    return [...said("engineIdsGoesAdapter", own.filter((row) => row.launch.adapter)), ...said("engineIdsGoesLaunch", own.filter((row) => !row.launch.adapter))];
  }

  /** The part of row `row`; "" where it starts by its package. */
  html(row) {
    if (!row.launch) return "";
    const { launch: { command, health, adapter }, weightFormats } = row, label = (words) => `<h4>${escapeHtml(words)}</h4>`;
    const ready = !adapter ? `<span class="engine-ids-none">${escapeHtml(t("engineIdsAdapterNotNeeded"))}</span>` : adapter.ready ? new Badge({ tone: "good", text: t("engineIdsHealth200") }).html() : "";
    const formats = weightFormats?.length ? `${label(t("engineIdsWeightFormats"))}<div class="eid-files" data-t="engine-ids-weight-formats" data-t-id="${escapeHtml(row.number)}">${weightFormats.map((one) => `<code class="eid-file-chip">.${escapeHtml(one)}</code>`).join("")}</div>` : "";
    return EngineRowPart.html({ id: "launch", title: escapeHtml(t("engineRowLaunch")), act: this.windowButton(row, "engineIdsEditLaunch", 'data-t="engine-ids-launch-edit"'),
      body: `${this.unreadyHtml(row)}<pre class="eid-cmd" dir="ltr">${EngineIdLaunchView.commandHtml(command)}</pre>${label(t("engineIdsLaunchHealth"))}<p><code>${escapeHtml(health)}</code> ${ready}</p>`
        + `<p class="eid-hint" dir="auto">${escapeHtml(t("engineIdsFirstStartMem"))}</p>${formats}${adapter ? this.adapterHtml(row, label) : ""}` });
  }

  /** An administrator's button that opens the window «Launch…». */
  windowButton({ number }, key, hook) {
    return this.ids.admin() ? new Button({ text: t(key), label: `${t(key)} ${number}`, attrs: `dir="auto" data-engine-ids-act="launch" data-engine-ids-id="${escapeHtml(number)}" ${hook}` }).html() : "";
  }

  /** The adapter nobody has checked: no assembly starts by it. */
  unreadyHtml(row) {
    const { adapter } = row.launch;
    return !adapter || adapter.ready ? "" : `<div class="eid-warn-band" data-t="engine-ids-launch-warn" data-t-id="${escapeHtml(row.number)}"><span dir="auto"><strong>${escapeHtml(t("engineIdsLaunchUnreadyHead"))}</strong> `
      + `${escapeHtml(t("engineIdsLaunchUnreadyBody", { n: adapter.current }))}</span>${this.windowButton(row, "engineIdsLaunchOpenFiles", 'data-t="engine-ids-launch-open"')}</div>`;
  }

  /** The files of the adapter, whether they were checked, and what was before them. */
  adapterHtml(row, label) {
    const { adapter } = row.launch, { shortDate, sizeText } = EngineIdLaunchView, number = escapeHtml(row.number);
    const files = (adapter.files || []).map((file) => `<span class="eid-file-chip">${escapeHtml(file.name)} · <bdi>${escapeHtml(sizeText(file.size))}</bdi></span>`).join("");
    const checked = adapter.ready ? new Badge({ tone: "good", text: t("engineIdsAdapterReviewedDate", { date: shortDate(adapter.reviewedAt) }), attrs: 'data-t="engine-ids-adapter-status" data-t-state="ready"' })
      : new Badge({ tone: "busy", text: t("engineIdsAdapterAwaiting"), attrs: 'data-t="engine-ids-adapter-status" data-t-state="pending"' });
    const before = (adapter.revisions || []).filter((one) => one.rev !== adapter.current).sort((a, b) => b.rev - a.rev);
    const said = before.map((one) => `<code>v${one.rev}</code> (<bdi>${escapeHtml(shortDate(one.createdAt))}</bdi>)`).join(", ");
    const back = this.ids.admin() ? before.map((one) => new Button({ text: t("engineIdsAdapterRevertTo", { n: one.rev }), label: `${t("engineIdsAdapterRevertTo", { n: one.rev })} ${row.number}`, disabled: !!this.ids.busy,
      attrs: `dir="auto" data-engine-ids-act="revert-adapter" data-engine-ids-id="${number}" data-engine-ids-rev="${one.rev}" data-engines-focus="engine-ids-revert:${number}:${one.rev}" data-t="engine-ids-adapter-revert" data-t-id="${number}:v${one.rev}"` }).html()).join("") : "";
    return `${label(t("engineIdsAdapterRevTitle", { n: adapter.current }))}<div class="eid-files">${files}${checked.html()}</div>`
      + (before.length ? `<div class="eid-revs"><span>${escapeHtml(t("engineIdsAdapterPrevRevs"))} ${said}</span>${back}</div>` : "");
  }
}
