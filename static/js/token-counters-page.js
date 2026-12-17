import { CaravanIcon } from "./caravan-icons.js";
// /tokens — what the caravan generated (issue #184, the owner: «подсчитывать, хранить и показывать кол-во
// сгенерированных токенов и выводить на отдельной странице новой. и чтобы можно смотреть было по 1 7 30
// дней и за все время»; issue #273 redrew the page as one table, the owner's chosen «Одна таблица»).
//
// The sums are the counters' own (rust/crates/admin/src/monitoring/token_counters.rs): a store by day that
// outlives the proxy's journal, which is what makes «за всё время» answerable at all. This page adds nothing
// up except the one thing a fold needs — the sum of the rows it folds — and decides nothing about what a
// token word means: it draws the figures the counters answer with.
//
// The first screen answers two questions (issue #273: «кто израсходовал токены» and «как менялась нагрузка»):
// the totals carry a line of the window's days, and one table lists every model of every owner who answered,
// sorted, with its share of the window drawn in the row. What is small folds into one row by share, not by
// the order the rows came in; the fold opens on a press. The order of the rows is named under the table and
// is changed by a press on a column head — by generated, by requests, by share.
//
// Three states, and each says itself in words (patterns: absence named, not drawn as a normal value):
//   * a figure the counters hold — a number, the eye's reading first and the exact figure under it;
//   * no figure and requests above nought — the answers measured no tokens (whisper, a TTS request, an
//     engine that states neither timings nor usage), so the row says «токены не измеряются»;
//   * no figure and no requests either — nothing was asked of that model in the period; the dash says that.
// A nought is printed only where some answer really measured nought tokens. The share of an unmeasured row
// is the same absence, one dash, not the same words twice in one row — the generated cell says the words.

import { HeaderMachines } from "./header-machines.js";
import { HeaderFit } from "./header-fit.js";
import { applyLanguage, applyTheme, initLanguage, lang, onLangChange, setupLangSelect, t } from "./i18n.js";
import { Counting } from "./i18n-data.js";
import { api, escapeHtml, fillVersionChipFromHealth, markPageState } from "./utils.js";

export class TokenCountersPage {
  // The periods to switch between, in the order the operator reads them. The counters say which words they
  // answer for (`TokenCounters::PERIODS`); the endpoint refuses another.
  static PERIODS = ["day", "week", "month", "all"];
  // The month: the widest window that is still a window, and what the counters answer when asked for none.
  static DEFAULT_PERIOD = "month";
  // The tiles of the totals strip: the figure's word in the counters, and the dictionary's word under it.
  static FIGURES = [["generated", "tokensGenerated"], ["prompt", "tokensPrompt"], ["cached", "tokensCached"], ["requests", "tokensRequests"]];
  // The orderings the operator can name and press (issue #273: «Порядок строк назван, и его можно сменить:
  // по сгенерированным, по запросам, по доле»). Generated is the default — the same order the counters give.
  static SORTS = ["generated", "requests", "share"];
  // The head of a column names its order; these, and only these, can be pressed.
  static SORTED_COLUMNS = ["share", "generated", "requests"];
  // What the counters call an owner who answered: a machine's cell, a cloud provider, or a record that named nobody.
  static KINDS = { machine: "tokensKindMachine", cloud: "tokensKindCloud", none: "tokensKindNone" };
  // The share of the window under which a model row folds into the one tail row (issue #273: «что складывается
  // в одну строку, а что остаётся карточкой, решает доля, а не порядок, в котором карточки пришли»).
  static SHARE_FOLD = 0.01;
  // A fold of one or two rows saves no screen and hides no list; those rows stand on their own.
  static TAIL_MIN = 3;

  constructor(doc) {
    this.doc = doc;
    this.period = TokenCountersPage.DEFAULT_PERIOD;
    this.counters = null;
    this.error = "";
    this.loading = true;
    // The order of the rows and its direction (−1 worst last, as read first); the fold open or shut.
    this.sort = "generated";
    this.dir = -1;
    this.tailOpen = false;
  }

  // A count as the reader's language writes it, exact: 12345 → "12 345" (ru), "12,345" (en). Never a dash —
  // where there is no count to show, `reading` below says so in words. The one rule of figures, i18n-data.js Counting.
  static number(value) {
    return Counting.of(lang).figure(Number(value) || 0);
  }

  // The same count as the eye reads it at a glance (issue #273: «Длинное число читается глазом сразу, точная
  // цифра остаётся доступной»): «11,6 млн» beside its exact 11 601 101 under it.
  static short(value) {
    return Counting.of(lang).short(Number(value) || 0);
  }

  // A share of the window, written by the language: 0.437 → «43,7 %».
  static percent(part) {
    return Counting.of(lang).percent(part);
  }

  // What one figure of a sum says: its text and the class it is drawn in. The three states are decided here,
  // once, so no cell of this page can call a measured nought an unmeasured one, or the other way round.
  static reading(sum, word) {
    const said = sum ? sum[word] : undefined;
    if (typeof said === "number") return { text: TokenCountersPage.number(said), cls: "" };
    const asked = sum && typeof sum.requests === "number" ? sum.requests : 0;
    // absent-ok: a row that was asked nothing has no figure to wait for; a row that was asked and answered
    // without stating its tokens is a different fact, and says itself.
    return asked > 0
      ? { text: t("tokensNotMeasured"), cls: "is-unmeasured" }
      : { text: "—", cls: "is-quiet" };
  }

  // The line under a figure: what the same row adds up over all the counters hold. Gone when the period
  // asked for all time already, or when this figure was never measured at all.
  static lifetimeHtml(counters, sum, word, period) {
    const ever = period === "all" ? null : (sum && sum.lifetime) || (counters ? counters.lifetime : null);
    if (!ever || typeof ever[word] !== "number") return "";
    return `<small>${escapeHtml(t("tokensAllTime"))} ${escapeHtml(TokenCountersPage.number(ever[word]))}</small>`;
  }

  // Every model of every owner as one row's worth of facts, the table's own shape. The counters answer per
  // owner and per model; the table stands the same rows in one list — this is where that flattening lives,
  // once, so the share, the fold and the order all read rows that mean the same thing.
  static rowsOf(counters) {
    return (counters.providers || []).flatMap((owner) => (owner.models || []).map((model) => ({
      kind: owner.kind,
      who: owner.id,
      name: owner.name,
      repository: model.repository,
      period: model.period || {},
      lifetime: model.lifetime || {},
    })));
  }

  // A share of the window, written by the language: 0.437 → «43,7 %». A measured share too small for the
  // language's one decimal is said as «<0,1 %», not as «0 %»: a nought there would draw a real trickle as
  // nothing, which is the one lie this page refuses (patterns: absence named, not drawn as a normal value).
  static shareText(share) {
    return share > 0 && share < 0.0005 ? `<${TokenCountersPage.percent(0.001)}` : TokenCountersPage.percent(share);
  }

  // The share of a sum of generated tokens of the whole's: a number when both sides measured, and nothing
  // to draw when either did not — a share of unmeasured tokens is not a nought.
  static shareOf(part, whole) {
    const mine = part ? part.generated : undefined;
    const all = whole ? whole.generated : undefined;
    return typeof mine === "number" && typeof all === "number" && all > 0 ? mine / all : undefined;
  }

  // Rows in the named order: those with a figure of the sort word first (the standing direction), those
  // without it last however the direction turns — an unmeasured row is not the smallest, it is the unknown.
  static order(rows, word, dir) {
    const value = (row) => (word === "share" ? row.share : row.period[word]);
    return [...rows].sort((left, right) => {
      const a = value(left);
      const b = value(right);
      const gone = (said) => (typeof said === "number" ? 0 : 1);
      if (gone(a) || gone(b)) return gone(a) - gone(b);
      return dir === 1 ? a - b : b - a;
    });
  }

  // The one visible line and the rows folded into the tail: every row whose share of the window is under
  // `SHARE_FOLD`, and every row with no share to compare (its tokens were never measured, or it was never
  // asked). A fold shorter than `TAIL_MIN` rows is not worth one row's height and stands unfolded.
  static fold(rows) {
    const tail = rows.filter((row) => !(typeof row.share === "number" && row.share >= TokenCountersPage.SHARE_FOLD));
    if (tail.length < TokenCountersPage.TAIL_MIN) return { visible: rows, tail: [] };
    return { visible: rows.filter((row) => !tail.includes(row)), tail };
  }

  // The sum of the folded rows — the only adding this page does, and only for the one row it draws in
  // their place. The counters' rule of sums, kept: a figure none of the rows measured stays absent, a
  // figure some measured is its true nought and its nought prints.
  static mergeSums(sums) {
    const out = { requests: sums.reduce((n, sum) => n + (typeof sum.requests === "number" ? sum.requests : 0), 0) };
    for (const word of ["generated", "prompt", "cached"]) {
      for (const sum of sums) {
        if (typeof sum[word] === "number") out[word] = (out[word] === undefined ? 0 : out[word]) + sum[word];
      }
    }
    return out;
  }

  // The switch between periods: four buttons, the standing one pressed.
  periodHtml() {
    const buttons = TokenCountersPage.PERIODS.map((period) => `<button class="tokens-period${period === this.period ? " is-current" : ""}" type="button"
        data-t="tokens-period" data-t-id="${period}" data-tokens-period="${period}" aria-pressed="${period === this.period}">${escapeHtml(t(`tokensPeriod_${period}`))}</button>`)
      .join("");
    return `<div class="tokens-periods" data-t="tokens-periods" role="group" aria-label="${escapeHtml(t("tokensPeriodsLabel"))}">${buttons}</div>`;
  }

  // The window the figures are of: the days it spans, how many of them have rows, and how the window stands
  // against the same window one period back (issue #273: «Видно, как окно изменилось относительно такого же
  // прошлого окна»). `all` spans no window and has no window back — the counters answer with no `previous`,
  // and the line says no change it cannot know.
  windowHtml() {
    const said = this.counters;
    if (!said) return "";
    const span = !said.from ? t("tokensAllTime") : (said.from === said.to ? said.to : `${said.from} — ${said.to}`);
    return `<p class="tokens-window" data-t="tokens-window">${escapeHtml(span)} · ${escapeHtml(t("tokensDays", { n: Number(said.dayCount) || 0 }))}`
      + this.deltaHtml() + `</p>`;
  }

  // The change of the window against the same window one period back, by what was written. No line of it
  // when either window has no measured figure to compare, or the window back has none to divide by —
  // absence drawn as «▲ 100%» would be the page's worst lie.
  deltaHtml() {
    const said = this.counters;
    const prev = said ? said.previous : null;
    const cur = (said && said.totals) || {};
    if (!prev || typeof prev.generated !== "number" || prev.generated <= 0 || typeof cur.generated !== "number") return "";
    const delta = (cur.generated - prev.generated) / prev.generated;
    const state = delta > 0 ? "up" : delta < 0 ? "down" : "even";
    const arrow = delta > 0 ? CaravanIcon.html("rise") : delta < 0 ? CaravanIcon.html("fall") : CaravanIcon.html("unchanged");
    return ` · <span data-t="tokens-delta" data-t-state="${state}">${arrow}${escapeHtml(TokenCountersPage.percent(Math.abs(delta)))}`
      + ` ${escapeHtml(t("tokensVsPrevious"))}</span>`;
  }

  // The line of the window inside a tile: each day the counters hold gets a breath of the tile's height,
  // its own sums above the floor. Days are the counters' order of the window, oldest first; a day the file
  // has no row for stands as a gap, and a day that measured nought stands as a hairline — what was not
  // asked and what was asked and wrote nothing are still the two different absences.
  static sparkHtml(days, word) {
    const held = (days || []).filter((day) => typeof day[word] === "number");
    if (!held.length) return "";
    const max = Math.max(...held.map((day) => day[word]));
    const bars = (days || []).map((day) => {
      const title = `${day.day}${typeof day[word] === "number" ? ` · ${TokenCountersPage.number(day[word])}` : ""}`;
      if (typeof day[word] !== "number") return `<i class="is-none" title="${escapeHtml(title)}"></i>`;
      const height = max > 0 ? Math.max(Math.round((day[word] / max) * 100), day[word] > 0 ? 4 : 1) : 1;
      return `<i style="height:${height}%" title="${escapeHtml(title)}"></i>`;
    }).join("");
    return `<span class="tokens-spark" data-t="tokens-spark" data-t-id="${word}" aria-hidden="true">${bars}</span>`;
  }

  // The totals of the period: one tile per figure — the reading of the eye, the exact figure kept under it,
  // the all-time sum under that, and the line of the window's days along the tile's floor.
  totalsHtml() {
    const totals = (this.counters && this.counters.totals) || {};
    const days = (this.counters && this.counters.days) || [];
    const tiles = TokenCountersPage.FIGURES.map(([word, label]) => {
      const now = TokenCountersPage.reading(totals, word);
      const said = totals[word];
      const figure = typeof said === "number" ? TokenCountersPage.short(said) : now.text;
      const exact = typeof said === "number" && figure !== TokenCountersPage.number(said)
        ? `<small>${escapeHtml(TokenCountersPage.number(said))}</small>`
        : "";
      return `<div class="tokens-tile" data-t="tokens-total" data-t-id="${word}"><strong class="${now.cls}">${escapeHtml(figure)}</strong>`
        + `<span>${escapeHtml(t(label))}</span>${exact}${TokenCountersPage.lifetimeHtml(this.counters, totals, word, this.period)}`
        + TokenCountersPage.sparkHtml(days, word) + `</div>`;
    }).join("");
    return `<div class="tokens-totals" data-t="tokens-totals">${tiles}</div>`;
  }

  // The table of every model of every owner, in the named order, the small folded into one row. The order
  // is said in words under the table and pressed in the column heads.
  tableHtml() {
    const counters = this.counters || {};
    const rows = TokenCountersPage.rowsOf(counters);
    for (const row of rows) {
      row.share = TokenCountersPage.shareOf(row.period, counters.totals);
      row.ever = TokenCountersPage.shareOf(row.lifetime, counters.lifetime);
    }
    const ordered = TokenCountersPage.order(rows, this.sort, this.dir);
    const { visible, tail } = TokenCountersPage.fold(ordered);
    const heads = ["model", "share", "generated", "prompt", "cached", "requests"].map((word) => this.headHtml(word)).join("");
    const rowsHtml = visible.map((row) => this.modelRow(row)).join("")
      + (tail.length ? this.tailRow(tail) + (this.tailOpen ? tail.map((row) => this.modelRow(row)).join("") : "") : "");
    const table = `<div class="tokens-table-scroll" data-t="tokens-table"><table><thead><tr>${heads}</tr></thead><tbody>${rowsHtml}</tbody></table></div>`;
    const arrow = this.dir === 1 ? CaravanIcon.html("ascending") : CaravanIcon.html("descending");
    const order = `<p class="tokens-order" data-t="tokens-order">${escapeHtml(t("tokensSortLabel"))} ${escapeHtml(t(`tokensSort_${this.sort}`))} ${arrow}</p>`;
    return order + table;
  }

  // One head: a word, and a press where a press can change the order. The head of the standing order tells
  // the screen which way it sorts (aria-sort), so the named order is the drawn order.
  headHtml(word) {
    const label = word === "model" ? "tokensColModel"
      : word === "share" ? "tokensColShare"
      : word === "prompt" ? "tokensPrompt"
      : word === "cached" ? "tokensCached"
      : (TokenCountersPage.FIGURES.find(([name]) => name === word) || [word, word])[1];
    const cls = word !== "model" ? ' class="r"' : "";
    if (!TokenCountersPage.SORTED_COLUMNS.includes(word)) return `<th${cls}>${escapeHtml(t(label))}</th>`;
    const aria = this.sort === word ? (this.dir === 1 ? "ascending" : "descending") : "none";
    return `<th${cls} aria-sort="${aria}"><button type="button" class="tokens-th-sort" data-t="tokens-head" data-t-id="${word}"`
      + ` data-tokens-sort="${word}"${this.sort === word ? ' aria-current="true"' : ""}>${escapeHtml(t(label))}</button></th>`;
  }

  // One model of one owner: who answered and which model it was, its share of the window drawn as a bar,
  // and its figures — the eye's reading with the exact figure under it. The owner stands once under the
  // model's name, and the figures of the owner appear nowhere else (issue #273: «Одна и та же цифра об одном
  // и том же звучит на странице один раз» — the old card said the model's sums twice).
  modelRow(row) {
    const kind = TokenCountersPage.KINDS[row.kind] || "tokensKindNone";
    const name = row.repository
      ? `<code>${escapeHtml(row.repository)}</code>`
      : `<span class="is-quiet">${escapeHtml(t("tokensModelUnnamed"))}</span>`;
    const who = [row.name && row.name !== row.who ? escapeHtml(row.name) : "", row.who ? `<code>${escapeHtml(row.who)}</code>` : ""]
      .filter(Boolean).join(" · ");
    const id = `${row.kind}:${row.who}/${row.repository}`;
    return `<tr data-t="tokens-model" data-t-id="${escapeHtml(id)}">`
      + `<td><span class="tokens-kind" data-t="tokens-kind" data-t-id="${escapeHtml(row.kind)}">${escapeHtml(t(kind))}</span> ${name}`
      + (who ? `<small>${who}</small>` : "") + `</td>`
      + this.shareCell(row)
      + this.figureCells(row.period) + `</tr>`;
  }

  // The four figures of a row, in the order the heads stand. This is that order — the one place it lives,
  // so a model row and the tail row can never drift apart from each other or from the heads.
  figureCells(sums) {
    return this.figureCell(sums, "generated") + this.figureCell(sums, "prompt", false)
      + this.figureCell(sums, "cached", false) + this.figureCell(sums, "requests");
  }

  // The share of the window: the eye's percentage, a bar of it, and — when the period is a window and the
  // model has ever written — the same share of all time under it. An unmeasured row is one dash: the words
  // «токены не измеряются» the generated cell says, the share cell does not repeat.
  shareCell(row) {
    if (typeof row.share !== "number") {
      const cls = row.period.requests > 0 ? "is-unmeasured" : "is-quiet";
      return `<td class="r"><strong class="${cls}">—</strong></td>`;
    }
    const ever = typeof row.ever === "number" && this.period !== "all" ? `<small>${escapeHtml(t("tokensAllTime"))} ${escapeHtml(TokenCountersPage.shareText(row.ever))}</small>` : "";
    const bar = Math.max(Math.round(row.share * 1000) / 10, 1.5);
    return `<td class="r"><strong>${escapeHtml(TokenCountersPage.shareText(row.share))}</strong>`
      + `<span class="tokens-share-bar" aria-hidden="true"><i style="width:${bar}%"></i></span>${ever}</td>`;
  }

  // One figure of a row: the eye's reading and the exact figure under it when the reading rounded; a state
  // where there is no figure, by the one rule of `reading`. The words «токены не измеряются» a row says once
  // — in its generated cell; the rest of the row's unmeasured cells keep the same state in their class and
  // a dash, so the absence is named and not repeated six times across one row.
  figureCell(sum, word, named) {
    const now = TokenCountersPage.reading(sum, word);
    const said = sum ? sum[word] : undefined;
    if (typeof said !== "number") {
      const text = named === false && now.cls === "is-unmeasured" ? "—" : now.text;
      return `<td class="r"><strong class="${now.cls}">${escapeHtml(text)}</strong></td>`;
    }
    const figure = TokenCountersPage.short(said);
    const exact = figure === TokenCountersPage.number(said) ? "" : `<small>${escapeHtml(TokenCountersPage.number(said))}</small>`;
    return `<td class="r"><strong>${escapeHtml(figure)}</strong>${exact}</td>`;
  }

  // The folded tail as one row: how many models hide in it, their sums added by the counters' own rule,
  // and the two facts the fold would otherwise swallow — the smallest row's figure, and how many of its
  // requests named no model at all (issue #273: «model not named» с 11 134 запросами стоит где-то в хвосте).
  tailRow(tail) {
    const sums = TokenCountersPage.mergeSums(tail.map((row) => row.period));
    const notes = [];
    const least = tail.map((row) => row.period.generated).filter((said) => typeof said === "number");
    if (least.length) notes.push(t("tokensTailLeast", { n: Math.min(...least) }));
    const unnamed = tail.reduce((n, row) => n + (!row.repository && typeof row.period.requests === "number" ? row.period.requests : 0), 0);
    if (unnamed) notes.push(t("tokensTailUnnamed", { n: unnamed }));
    const head = this.tailOpen ? t("tokensTailHide") : t("tokensTailMore", { n: tail.length });
    return `<tr class="tokens-tail" data-t="tokens-tail" data-t-state="${this.tailOpen ? "open" : "folded"}" data-tokens-tail-toggle>`
      + `<td><button type="button" class="tokens-tail-toggle" data-tokens-tail-toggle aria-expanded="${this.tailOpen}">`
      + `${escapeHtml(head)}</button>${notes.length ? `<small>${escapeHtml(notes.join(" · "))}</small>` : ""}</td>`
      + this.shareCell({ share: TokenCountersPage.shareOf(sums, (this.counters || {}).totals), period: sums, ever: undefined })
      + this.figureCells(sums) + `</tr>`;
  }

  // The owners who answered, in one table. Two absences, said apart: nothing has ever been counted, and
  // nothing in this window.
  providersHtml() {
    if (this.counters && TokenCountersPage.rowsOf(this.counters).length) return this.tableHtml();
    const ever = this.counters && this.counters.lifetime;
    const never = !this.counters || !ever || !ever.requests;
    return `<p class="tokens-empty" data-t="tokens-empty" data-t-state="${never ? "never" : "quiet"}">${escapeHtml(t(never ? "tokensEmptyNever" : "tokensEmptyPeriod"))}</p>`;
  }

  html() {
    if (this.loading) return `<p class="tokens-loading" data-t="tokens-loading">${escapeHtml(t("tokensLoading"))}</p>`;
    if (this.error) return `<p class="tokens-error" data-t="tokens-error" role="alert">${escapeHtml(this.error)}</p>`;
    return `<section class="tokens-sect" data-t="tokens-window-sect">${this.periodHtml()}${this.windowHtml()}${this.totalsHtml()}</section>`
      + `<section class="tokens-sect" data-t="tokens-providers">${this.providersHtml()}</section>`
      + `<p class="tokens-about" data-t="tokens-about">${escapeHtml(t("tokensAbout"))}</p>`;
  }

  paint() {
    const root = this.doc.getElementById("tokensRoot");
    if (root) root.innerHTML = this.html();
  }

  // The counters of the standing period. A refusal is named on the page and not swallowed: the period the
  // counters do not answer for deserves a reader's eyes, not an empty board.
  async load() {
    this.loading = true;
    this.error = "";
    this.paint();
    try {
      const answer = await api(`/api/token-counters?period=${encodeURIComponent(this.period)}`);
      this.counters = answer.counters || null;
    } catch (error) {
      this.counters = null;
      this.error = String((error && error.message) || error);
    }
    this.loading = false;
    this.paint();
  }

  // The account chip: shown only when the controller says who is signed in. A refusal leaves it hidden —
  // an account not known is not drawn as one.
  async loadAccount() {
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
    this.doc.addEventListener("click", (event) => {
      const target = event.target;
      const switchTo = target.closest("[data-tokens-period]");
      if (switchTo) {
        const period = switchTo.dataset.tokensPeriod;
        if (period !== this.period) { this.period = period; this.load(); }
        return;
      }
      // A press on a column head names the order; a second press on the same head turns the order around.
      const sorter = target.closest("[data-tokens-sort]");
      if (sorter) {
        const word = sorter.dataset.tokensSort;
        if (this.sort === word) this.dir = -this.dir;
        else { this.sort = word; this.dir = -1; }
        this.paint();
        return;
      }
      // A press on the folded tail opens it; the same press shuts it.
      if (target.closest("[data-tokens-tail-toggle]")) {
        this.tailOpen = !this.tailOpen;
        this.paint();
        return;
      }
      const menu = this.doc.getElementById("userMenu");
      if (target.closest("#userChipBtn") && menu) menu.hidden = !menu.hidden;
      else if (!target.closest("#userChip") && menu) menu.hidden = true;
      if (target.closest("#userMenuLogout")) api("/api/auth/logout", { method: "POST", body: {} }).then(() => { this.doc.defaultView.location.href = "/login"; });
    });
  }
}

// Entry point only; all page state belongs to TokenCountersPage, so a second page/test has its own.
document.addEventListener("DOMContentLoaded", async () => {
  await initLanguage(); applyTheme(); applyLanguage(); setupLangSelect(); fillVersionChipFromHealth();
  const page = new TokenCountersPage(document);
  page.bind();
  onLangChange(() => page.paint());
  new HeaderMachines({ get: api, words: t }).bind();
  new HeaderFit().start();
  page.paint();
  markPageState("ready");
  await Promise.all([page.load(), page.loadAccount()]);
});
