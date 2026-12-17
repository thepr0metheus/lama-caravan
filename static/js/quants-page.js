// /quants — the page that reads a quant's name aloud (issue #17, the owner: «надо где то сделать
// отдельную страницу где будут хот расшифроввать какие кванты, форматы моделей бывают и почему так,
// чем отличаются к примеру IQ4_XS от Q4_K_S что значат каждая буква»).
//
// What a quant is, the owner's example IQ4_XS vs Q4_K_S, ONE list of the quants the caravan knows,
// the formats around a model (GGUF, mmproj, MTP, F16/BF16/F32), and what every letter of a name means.
//
// One list, not two (issue #274, the owner's variant 1 «Поиск и одна таблица»): the same 44 names used
// to be printed twice — 44 chips in five bands, then the same 44 rows in nine groups of bit depth, half
// the page — with no way to find one of them. Now the bands are a sentence under the table, the depth
// groups are families that say their shared words once, and a search field and family chips do the finding.
//
// The bits and the verdict about them are NOT written here: HfQuant (hf-repo-view.js) holds the one table
// the /hf browser sorts by and makes the one quality verdict, QuantName (quant-name.js) groups it into
// families and words the bands. A second copy of either would drift from the first, which is what issue
// #274 was: the same 3.8 average bits called «the usual balance» on one line and «loses too much» on another.
//
// Two classes. QuantName is a pure reading rule with no state — a name in, its tokens out — so it is
// a class of statics like HfQuant, tested by value. QuantsPage owns the page: its document, its account
// chip, what the operator typed and which family they narrowed to, its repaint on a language change.
import { HfQuant } from "./hf-repo-view.js";
import { HeaderMachines } from "./header-machines.js";
import { HeaderFit } from "./header-fit.js";
import { applyLanguage, applyTheme, initLanguage, onLangChange, setupLangSelect, t } from "./i18n.js";
import { api, escapeHtml, fillVersionChipFromHealth, markPageState } from "./utils.js";
import { Pill } from "./ui-parts.js";

import { QuantName } from "./quant-name.js";

// QuantName is the shared reading rule (quant-name.js), re-exported so a reader of this page finds it here too.
export { QuantName };

//: The name the anatomy reads aloud: the owner's example, the smallest of the 4-bit class.
const EXAMPLE = "IQ4_XS";
//: The two the comparison stands side by side (the owner's question).
const COMPARE = ["IQ4_XS", "Q4_K_S"];
//: The formats around a model: the term is markup, the description is the dictionary's.
const FORMATS = [["gguf", "GGUF", "quantsFmtGguf"], ["mmproj", "mmproj", "quantsFmtMmproj"], ["mtp", "MTP", "quantsFmtMtp"],
  ["f16", "F16", "quantsFmtF16"], ["bf16", "BF16", "quantsFmtBf16"], ["f32", "F32", "quantsFmtF32"]];
//: A row whose name adds nothing beyond its family. A dash, not a blank: the row was read and has nothing
//: to add — which is not the same as a row whose words are unknown (those are not on the list at all).
const NOTHING_ADDED = "—";

export class QuantsPage {
  constructor(doc) {
    this.doc = doc;
    // What the operator narrowed the list to (issue #274): the words in the search field, and one family
    // or none. Fields of the page, not of the module — a second page or test starts with an open list.
    this.query = "";
    this.family = "";
  }

  // The one list: every quant the table weighs, with its family, its average bits, its band and the words
  // that are its own. Every number and word is read from QuantName and HfQuant; nothing is written here.
  static rows() {
    return QuantName.families().flatMap((group) => group.rows.map((row) => ({ ...row, family: group.key })));
  }

  // How many quants each family chip stands for — of the whole table, so a chip's number does not change
  // while the operator types and stops meaning what the chip offers.
  static counts() {
    const counts = { "": QuantsPage.rows().length };
    for (const group of QuantName.families()) counts[group.key] = group.rows.length;
    return counts;
  }

  // The list as the operator sees it now: the families they did not filter out, each with the rows its
  // search words keep. A family left with no row is not drawn as an empty shelf.
  shown() {
    const words = String(this.query || "").trim().toUpperCase().split(/\s+/).filter(Boolean);
    return QuantName.families()
      .filter((group) => !this.family || group.key === this.family)
      .map((group) => ({ ...group, rows: group.rows.filter((row) => words.every((word) => row.quant.includes(word))) }))
      .filter((group) => group.rows.length);
  }

  // How many rows stand: what the operator searched for, in the family they narrowed to.
  matches() {
    return this.shown().reduce((sum, group) => sum + group.rows.length, 0);
  }

  countText() {
    return t("quantsFindCount", { n: this.matches() });
  }

  // The anatomy: the example name split into its tokens, each chip saying its short word.
  static chipsHtml(quant) {
    const parts = QuantName.parts(quant);
    if (!parts) return `<code class="quants-token">${escapeHtml(quant)}</code>`;
    return parts.map((part) => `<span class="quants-chip${part.digit ? " is-digit" : ""}" data-t="quants-chip" data-t-id="${escapeHtml(part.text)}">`
      + `<strong>${escapeHtml(part.text)}</strong><small>${escapeHtml(t(part.word))}</small></span>`).join("");
  }

  introHtml() {
    return `<section class="quants-sect" data-t="quants-intro"><h2>${escapeHtml(t("quantsIntroTitle"))}</h2>`
      + `<p>${escapeHtml(t("quantsIntroBody"))}</p><p class="quants-rule">${escapeHtml(t("quantsIntroRule"))}</p></section>`;
  }

  // The owner's example, first (issue #274, item 7: it stood fifth of six sections, 4000 px down a 4720 px
  // page, while it is the one thing on the page that answers a question about a choice).
  compareHtml() {
    const sides = COMPARE.map((quant, at) => {
      const avg = HfQuant.avgBits(quant);
      const verdict = at === 0 ? "quantsCompareIqVerdict" : "quantsCompareQVerdict";
      return `<article class="quants-side" data-t="quants-compare-side" data-t-id="${escapeHtml(quant)}">`
        + `<div class="quants-anatomy">${QuantsPage.chipsHtml(quant)}</div>`
        + `<p class="quants-figure"><strong>${escapeHtml(String(avg))}</strong> <span>${escapeHtml(t("quantsColBits"))}</span></p>`
        + `<p class="quants-size-word">${escapeHtml(t("quantsSizeOf", { pct: QuantName.sizePct(avg) }))}</p>`
        + `<p class="quants-note">${escapeHtml(QuantName.note(quant))}</p>`
        + `<p>${escapeHtml(t(verdict))}</p></article>`;
    }).join("");
    return `<section class="quants-sect" data-t="quants-compare"><h2>${escapeHtml(t("quantsCompareTitle"))}</h2>`
      + `<p>${escapeHtml(t("quantsCompareLead"))}</p><div class="quants-compare-grid">${sides}</div>`
      + `<p class="quants-rule">${escapeHtml(t("quantsCompareVerdict"))}</p></section>`;
  }

  // What the operator narrows the list by (issue #274, item 3: «поиска нет: на странице ни одного поля
  // ввода»). Words, not a grammar: every word typed has to stand in the name, which is how a letter (K),
  // a number (4) or a whole name (IQ4_XS) all find what was meant. The family chips ask the same question
  // the group headers answer.
  findHtml() {
    const counts = QuantsPage.counts();
    const chips = [{ key: "", word: "quantsFamAll", count: counts[""] }]
      .concat(QuantName.families().map((group) => ({ key: group.key, word: group.word, count: counts[group.key] })))
      .map((chip) => new Pill({
        text: t(chip.word), count: chip.count, on: this.family === chip.key,
        attrs: ` data-t="quants-family-chip" data-t-id="${escapeHtml(chip.key || "all")}"`,
      })).map((pill) => pill.html()).join("");
    return `<div class="quants-find" data-t="quants-find">`
      + `<label class="quants-find-field"><span>${escapeHtml(t("quantsFindLabel"))}</span>`
      + `<input type="search" data-t="quants-search" value="${escapeHtml(this.query)}" placeholder="${escapeHtml(t("quantsFindPlaceholder"))}" autocomplete="off"></label>`
      + `<div class="quants-fams">${chips}</div>`
      + `<p class="quants-count" data-t="quants-count" aria-live="polite">${escapeHtml(this.countText())}</p></div>`;
  }

  // The list itself. A family's header is a row of its own, so what every name of it shares is printed once
  // (issue #274, item 4); a row keeps only the words that set it apart. The share bar is drawn as long as an
  // F16 file of the same model, so one edge is one file that was actually measured; an F32 file is twice
  // that, and its own figure next to the bar says so rather than the bar pretending it stopped at the edge.
  rowsHtml() {
    const shown = this.shown();
    if (!shown.length) {
      // Nothing stands: said, with the words that were typed. An empty list read as a whole one is the
      // defect this page has twice now — 44 names printed twice, and none of them findable.
      return `<p class="quants-nothing" data-t="quants-nothing">${escapeHtml(t("quantsFindNothing", { q: String(this.query || "").trim() }))}</p>`;
    }
    const head = `<thead><tr><th>${escapeHtml(t("quantsColQuant"))}</th><th class="r">${escapeHtml(t("quantsColBits"))}</th>`
      + `<th>${escapeHtml(t("quantsColSize"))}</th><th>${escapeHtml(t("quantsColVariant"))}</th>`
      + `<th>${escapeHtml(t("quantsColBand"))}</th></tr></thead>`;
    const body = shown.map((group) => {
      const label = `<tr class="quants-family" data-t="quants-family" data-t-id="${escapeHtml(group.key)}"><th colspan="5">`
        + `<span class="quants-family-name">${escapeHtml(t(group.word))}</span>`
        + `<span class="quants-family-note">${escapeHtml(t(group.note))}</span>`
        + `<span class="ui-count">${group.rows.length}</span></th></tr>`;
      const rows = group.rows.map((row) => {
        const tone = QuantName.tone(row.band);
        const low = HfQuant.isLow(row.quant);
        const pct = QuantName.sizePct(row.avg);
        const band = row.band
          ? `<span class="quants-band${tone ? ` is-${escapeHtml(tone)}` : ""}" data-t="quants-band" data-t-id="${escapeHtml(row.band)}"`
            + ` title="${escapeHtml(t(row.band))}">${escapeHtml(t(QuantName.bandWord(row.band)))}</span>`
          : "";
        return `<tr class="quants-row${low ? " is-low" : ""}" data-t="quants-row" data-t-id="${escapeHtml(row.quant)}">`
          + `<td><code>${escapeHtml(row.quant)}</code></td><td class="r">${escapeHtml(String(row.avg))}</td>`
          + `<td><span class="quants-size"><span class="quants-size-bar" style="width:${Math.min(100, pct)}%"></span>≈${pct}%</span></td>`
          + `<td>${escapeHtml(row.variant || NOTHING_ADDED)}</td><td>${band}</td></tr>`;
      }).join("");
      return label + rows;
    }).join("");
    return `<div class="quants-table-scroll"><table>${head}<tbody>${body}</tbody></table></div>`;
  }

  // What the Band column's words mean, in the order of the scale, with the average bits each stands for —
  // read from the one table, so the sentence cannot drift from the column beside it (issue #274: the page
  // used to print the bands as a second list of all 44 names, and their ranges overlapped).
  bandsHtml() {
    const bands = QuantName.bands().map((band) => {
      const range = band.from == null
        ? `<span class="quants-band-weights">${escapeHtml(t("quantsBandNone"))}</span>`
        : `<span class="quants-band-weights">${escapeHtml(band.from === band.to
          ? t("quantsBandOne", { n: band.from }) : t("quantsBandRange", { from: band.from, to: band.to }))}</span>`;
      return `<span class="quants-band-note${band.tone ? ` is-${escapeHtml(band.tone)}` : ""}" data-t="quants-band-note" data-t-id="${escapeHtml(band.band)}">`
        + `<b>${escapeHtml(t(band.band))}</b>${range}</span>`;
    }).join("");
    return `<p class="quants-bands" data-t="quants-bands"><span class="quants-bands-lead">${escapeHtml(t("quantsBandsLead"))}</span>${bands}</p>`;
  }

  listHtml() {
    return `<section class="quants-sect" data-t="quants-table"><h2>${escapeHtml(t("quantsTableTitle"))}</h2>`
      + `<p>${escapeHtml(t("quantsTableLead"))}</p>${this.findHtml()}`
      + `<div class="quants-rows" data-t="quants-rows">${this.rowsHtml()}</div>${this.bandsHtml()}</section>`;
  }

  // The key to the columns, under the list (issue #274, the owner's variant 1: «it is the key to the columns
  // above, not a separate lesson before them»).
  nameHtml() {
    // The legend in groups (issue #210, the owner: «тут бы хотел группы для пояснений видеть»): a flat list of
    // sixteen rows could not be read as anything but a list, while each token answers one question. Which group a
    // token stands in is QuantName's, and a group with no token is not drawn — the page's test is what says that
    // cannot quietly swallow a token.
    const groups = QuantName.legendGroups().filter((group) => group.tokens.length).map((group) => `<div class="quants-legend-group" data-t="quants-legend-group" data-t-id="${escapeHtml(group.key)}">`
      + `<h4 class="quants-legend-head" data-t="quants-legend-head" data-t-id="${escapeHtml(group.key)}">${escapeHtml(t(group.word))}</h4>`
      + group.tokens.map((tok) => `<div class="quants-legend-row" data-t="quants-legend-row" data-t-id="${escapeHtml(tok.text)}">`
        + `<code class="quants-token">${escapeHtml(tok.text)}</code><p>${escapeHtml(t(tok.help))}</p></div>`).join("")
      + "</div>").join("");
    return `<section class="quants-sect" data-t="quants-name"><h2>${escapeHtml(t("quantsNameTitle"))}</h2>`
      + `<p>${escapeHtml(t("quantsNameLead"))}</p><div class="quants-anatomy" data-t="quants-anatomy">${QuantsPage.chipsHtml(EXAMPLE)}</div>`
      + `<h3>${escapeHtml(t("quantsLegendTitle"))}</h3><div class="quants-legend">${groups}</div></section>`;
  }

  formatsHtml() {
    const rows = FORMATS.map(([id, term, key]) => `<div class="quants-format" data-t="quants-format" data-t-id="${id}">`
      + `<dt><code>${escapeHtml(term)}</code></dt><dd>${escapeHtml(t(key))}</dd></div>`).join("");
    return `<section class="quants-sect" data-t="quants-formats"><h2>${escapeHtml(t("quantsFormatsTitle"))}</h2>`
      + `<p>${escapeHtml(t("quantsFormatsLead"))}</p><dl class="quants-formats-list">${rows}</dl></section>`;
  }

  // The order of the page (issue #274, items 1 and 7): what a quant is, the owner's example of a choice,
  // the list to look things up in — and only then the key to the names and the files around a model.
  html() {
    return this.introHtml() + this.compareHtml() + this.listHtml() + this.nameHtml() + this.formatsHtml();
  }

  paint() {
    const root = this.doc.getElementById("quantsRoot");
    if (root) root.innerHTML = this.html();
  }

  // Typing repaints the rows and their count — and not the field they are typed into, so the caret stays
  // where the operator left it. A field that loses the caret on every letter is a field nobody uses.
  repaintRows() {
    const root = this.doc.getElementById("quantsRoot");
    if (!root || !root.querySelector) return;
    const rows = root.querySelector('[data-t="quants-rows"]');
    const count = root.querySelector('[data-t="quants-count"]');
    if (rows) rows.innerHTML = this.rowsHtml();
    if (count) count.textContent = this.countText();
  }

  // The account chip: shown only when the controller says who is signed in. A refusal leaves it
  // hidden — an account not known is not drawn as one.
  async load() {
    try {
      const me = await api("/api/auth/me");
      const chip = this.doc.getElementById("userChip");
      const name = this.doc.getElementById("userChipName");
      if (chip && name && me.authenticated) {
        chip.hidden = false;
        name.textContent = `${me.user || ""}${me.role === "viewer" ? t("userViewerSuffix") : ""}`;
      }
    } catch (_) { /* the chip stays hidden */ }
  }

  bind() {
    this.doc.addEventListener("input", (event) => {
      const field = event.target && event.target.closest ? event.target.closest('[data-t="quants-search"]') : null;
      if (!field) return;
      this.query = field.value || "";
      this.repaintRows();
    });
    this.doc.addEventListener("click", (event) => {
      const target = event.target;
      const menu = this.doc.getElementById("userMenu");
      if (target.closest("#userChipBtn") && menu) menu.hidden = !menu.hidden;
      else if (!target.closest("#userChip") && menu) menu.hidden = true;
      if (target.closest("#userMenuLogout")) api("/api/auth/logout", { method: "POST", body: {} }).then(() => { this.doc.defaultView.location.href = "/login"; });
      // A family chip narrows the list. The whole section is redrawn — the chip's own pressed state is part
      // of it — and the field is redrawn with the words typed in it, so nothing the operator wrote is lost.
      const chip = target.closest ? target.closest('[data-t="quants-family-chip"]') : null;
      if (chip) {
        this.family = chip.dataset.tId === "all" ? "" : (chip.dataset.tId || "");
        this.paint();
      }
    });
  }
}

// Entry point only; all page state belongs to QuantsPage, so a second page/test has its own.
document.addEventListener("DOMContentLoaded", async () => {
  await initLanguage(); applyTheme(); applyLanguage(); setupLangSelect(); fillVersionChipFromHealth();
  const page = new QuantsPage(document); page.bind(); onLangChange(() => page.paint());
  new HeaderMachines({ get: api, words: t }).bind();
  new HeaderFit().start();
  page.paint();
  markPageState("ready");
  await page.load();
});
