// The kinds of work a benchmark shows, in plain words (issue #332; the owner, 2026-11-30: «подписал бы, что меряет
// этот анализ — в чём лучше? в планировании? ответственности? в бэке? в фронте? — простыми терминами»).
//
// The vocabulary is the catalogue's (`catalogue.kinds`, one Rust table, issue #331), and each benchmark's `shows`
// names its kinds, the main one first. This class draws two things from them: the words under a benchmark's name,
// and the legend that says what each word means and which benchmarks on the page show it. A kind no benchmark shows
// is said out loud — «nothing on this page measures it yet» — and never left out: a missing row would read as
// forgotten, not as unmeasured. A catalogue with no vocabulary at all (an older controller) draws neither: the page
// does not know, so it says nothing rather than a guess.
import { t } from "./i18n.js";
import { escapeHtml } from "./utils.js";

export class BenchKinds {
  constructor(catalogue) {
    this.known = Array.isArray(catalogue && catalogue.kinds) ? catalogue.kinds : null;
    this.benches = (catalogue && catalogue.benches) || [];
  }

  /** Whether the catalogue names its kinds of work at all. */
  said() { return this.known !== null; }

  kind(id) { return (this.known || []).find((kind) => kind.id === id); }

  /** The benchmarks on the page that show one kind, in the page's order. */
  shownBy(id) { return this.benches.filter((bench) => (bench.shows || []).includes(id)); }

  /** The words under a benchmark's name: one word a kind, its sentence on hover. A kind the vocabulary does not
   * name is drawn as its key and marked: a defect shown, not hidden. */
  chipsHtml(bench) {
    const shows = bench.shows || [];
    if (!this.said() || !shows.length) return "";
    const chips = shows.map((id) => {
      const kind = this.kind(id);
      if (!kind) return `<span class="bench-kind is-unknown" data-t="bench-kind" data-t-id="${escapeHtml(id)}">${escapeHtml(id)}</span>`;
      return `<span class="bench-kind" data-t="bench-kind" data-t-id="${escapeHtml(id)}" title="${escapeHtml(t(kind.descKey))}">${escapeHtml(t(kind.labelKey))}</span>`;
    }).join("");
    return `<span class="bench-kinds" data-t="bench-kinds">${chips}</span>`;
  }

  /** The legend: every kind, what it means, and the benchmarks on the page that show it — or that none does yet. */
  legendHtml() {
    if (!this.said() || !this.known.length) return "";
    const rows = this.known.map((kind) => {
      const benches = this.shownBy(kind.id);
      const where = benches.length
        ? escapeHtml(benches.map((bench) => bench.name).join(", "))
        : `<span class="bench-kind-none" data-t="bench-kind-none">${escapeHtml(t("benchKindNone"))}</span>`;
      return `<tr data-t="bench-kind-row" data-t-id="${escapeHtml(kind.id)}" data-t-state="${benches.length ? "shown" : "none"}">`
        + `<th><span class="bench-kind">${escapeHtml(t(kind.labelKey))}</span></th>`
        + `<td>${escapeHtml(t(kind.descKey))}</td><td>${where}</td></tr>`;
    }).join("");
    return `<section class="bench-sect" data-t="bench-kinds-legend"><h3>${escapeHtml(t("benchKindsTitle"))}</h3>`
      + `<p class="bench-muted">${escapeHtml(t("benchKindsLead"))}</p>`
      + `<div class="bench-table-scroll"><table class="bench-table bench-kinds-table"><thead><tr>`
      + `<th>${escapeHtml(t("benchKindsColWork"))}</th><th>${escapeHtml(t("benchKindsColMeaning"))}</th>`
      + `<th>${escapeHtml(t("benchKindsColBenches"))}</th></tr></thead><tbody>${rows}</tbody></table></div></section>`;
  }
}
