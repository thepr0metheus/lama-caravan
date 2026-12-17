import { MachineSize } from "./machine-size.js";
import { CaravanIcon } from "./caravan-icons.js";
// The quant step as one line you scroll sideways (issue #268, the owner's approved «Микс A2», notes 5299–5300): a dot-axis of quality
// on top, a carousel of equal-width short cards under it, and one line below naming the selected quant — its weight, its share of F16,
// whether it is on the machine — with a single «download» for a selected quant the machine lacks. That button does not download: it opens
// /hf with the quant's files already ticked, and the download starts only when the operator presses /hf's own button (no auto-download).
//
// The line replaces the old three-column grid that ran down two or three screens (issue #263 drew that row). Worst is at the left, best at
// the right; the selected card is centred with its neighbours, and the axis above marks the same quant, so the choice and its place are on
// one screen. A quant the one table of bits does not weigh (UD-Q2_0) stands among its own by nominal bits, grey and dashed with a «?», not
// after the reference: an absence of rank, named, not a file dropped to the end.
//
// Every number is QuantName's and HfQuant's — the one reading /quants and the chips print — so the axis, the cards and the line never weigh
// a file differently. The drawing is pure and static (checked by value, apart from any page); the scrolling is the page's, kept across
// drawings by the singleton QUANT_CAROUSEL, as QUANT_CARD keeps which chip is open. The hub reading and the merge stay QuantRow's.
import { t } from "./i18n.js";
import { escapeHtml } from "./utils.js";
import { QuantName } from "./quant-name.js";
import { HfQuant } from "./hf-repo-view.js";
import { PAIR } from "./quant-row.js";
// The card's state is the builder's one rule (MachineBuild.cardState), asked at drawing time — the module ring is safe: nothing here touches
// the builder while the modules are read, only when a card is drawn.
import { MachineBuild } from "./machine-build.js";

// The axis spans the table's own range: the least average it weighs (IQ1_S, 0.5) to the reference (F16, 16). A log spread, so the low
// quants — where the choice is hard — are not crowded into one corner. The ends carry the direction words; a dot sits at its average.
const AXIS_LO = 0.5;
const AXIS_HI = 16;

export class QuantCarousel {
  constructor() {
    this.bound = false;
    // stage key (`MachineBuild.pathKey`) -> { scroll, selected }: where the operator left the line, and which quant was centred, so a
    // redraw that keeps the selection keeps the scroll, and a new selection centres anew.
    this.pos = new Map();
  }

  /** Where an average stands on the axis, in percent (4…96, leaving room for the end dots). Pure: the same place on every drawing. */
  static pos(avg) {
    const lo = Math.log(AXIS_LO);
    const hi = Math.log(AXIS_HI);
    const at = (Math.log(Math.max(AXIS_LO, Math.min(AXIS_HI, Number(avg) || AXIS_LO))) - lo) / (hi - lo);
    return Math.round((4 + 92 * at) * 10) / 10;
  }

  /** The chip's words and tone for an entry: its average bits and its band, the same the here-cards' chips print. A name the table does not
   *  weigh wears its nominal bits and a «?» — the quality is unknown, said, not guessed; a name nothing reads asks what it means. */
  static chip(entry) {
    const reading = QuantName.reading(entry.name);
    if (reading && reading.avg != null) {
      const band = QuantName.bandWord(reading.band);
      return { words: [t("quantCardBits", { avg: String(reading.avg) }), band ? t(band) : ""].filter(Boolean).join(" · "), tone: reading.tone || "" };
    }
    const bits = HfQuant.bits(entry.name);
    if (reading || bits > 0) return { words: `${t("quantCardBits", { avg: String(bits) })} · ?`, tone: "" };
    return { words: t("quantCardWhat"), tone: "" };
  }

  /** The weight as the line says it: gigabytes, the library's own measure (QuantRow.gb), rounded as the cards round it. "" for no weight.
   *  A here entry carries its weight on its card (`sizeGb`), an absent one on the entry; both read by the one measure. */
  static size(entry) {
    const gb = Number(entry.sizeGb ?? entry.card?.sizeGb) || 0;
    return gb > 0 ? MachineSize.compact(gb) : "";
  }

  /** Where the «download» of a missing quant leads: /hf with the repository and the quant named, so the page opens it and ticks its files
   *  (issue #268, no auto-download). The one place the URL is written; /hf reads the same two parameters (`HfPage.start`). Same tab — the
   *  caravan's navigation never opens a window of its own (check_same_tab_links.py). */
  static hfUrl(repo, quant) {
    return `/hf?repo=${encodeURIComponent(repo)}&pick=${encodeURIComponent(quant)}`;
  }

  /** The dot-axis of quality (issue #210's scale, drawn as the owner's slider): a dot per quant the table weighs, at its average, coloured
   *  by its band's token; the selected dot larger and named, an absent one faded. A quant the table does not weigh has no dot — the line
   *  below still holds it. The ends say worse and better; the absence of a place (nothing picked, or a name unweighed) is said in its words. */
  static axisHtml(entries, selected) {
    const dots = entries.filter((entry) => entry.avg != null).map((entry) => {
      const on = !!selected && entry.key === selected.key;
      const tone = QuantName.tone(QuantName.band(entry.name));
      const cls = `launch-quant-dot${tone ? ` is-${tone}` : ""}${entry.here ? "" : " is-absent"}${on ? " is-on" : ""}`;
      const label = on ? `<span class="launch-quant-dot-label">${escapeHtml(entry.name)}</span>` : "";
      return `<span class="${cls}" style="left:${QuantCarousel.pos(entry.avg)}%" data-t="launch-quant-dot" data-t-id="${escapeHtml(entry.name)}"`
        + `${on ? ' aria-current="true"' : ""}>${label}</span>`;
    }).join("");
    const reading = selected ? QuantName.reading(selected.name) : null;
    const at = reading ? reading.at : null;
    const note = at !== null ? "" : (selected ? t("pathScaleNoPlace", { file: selected.name }) : t("pathScalePickFirst"));
    const state = at !== null ? "placed" : selected ? "unknown" : "none";
    return `<div class="launch-quant-axis" data-t="launch-quant-axis" data-t-state="${state}">`
      + `<div class="launch-quant-axis-bar">${dots}</div>`
      + `<div class="launch-quant-axis-ends"><span>${escapeHtml(t("quantRowWorse"))}</span><span>${escapeHtml(t("quantRowBetter"))}</span></div>`
      + (note ? `<p class="launch-quant-axis-note">${escapeHtml(note)}</p>` : "") + `</div>`;
  }

  /** The status badge every card wears (issue #268, the owner's chosen mockup «Вариант 1»): whether the file is already on the machine, said
   *  in words + colour + shape on the card itself, not only in the line of the selected — the dashed frame alone read too quietly on the dark
   *  ground. A here file: «✓ на машине», green and solid; a file the machine lacks: «⤓ скачать», grey and dashed. The words are the line's own
   *  (quantRowHere / quantRowDownload), so the card and the line never say the state two ways.
   *  The lacking badge leads to /hf in EVERY mode (issue #270): a read-only (saved) assembly cannot pick or focus, so there it is a real link
   *  (keyboard-reachable); a pressable card is a button, so there the badge is a span carrying data-quant-download — the panel's one download
   *  handler opens /hf with the files ticked, same tab, no auto-download. The card itself is still pressed to view it. */
  static statusHtml(here, href = "", pair = "") {
    const mark = here ? CaravanIcon.html("installed") : CaravanIcon.html("download");
    const words = t(here ? "quantRowHere" : "quantRowDownload");
    const cls = `launch-quant-card-status${here ? " is-here" : " is-absent"}`;
    const inner = `<span class="launch-quant-card-status-mark" aria-hidden="true">${mark}</span>${escapeHtml(words)}`;
    if (!here && href) return `<a class="${cls}" href="${escapeHtml(href)}">${inner}</a>`;
    if (!here && pair) return `<span class="${cls}" data-quant-download="${escapeHtml(pair)}">${inner}</span>`;
    return `<span class="${cls}">${inner}</span>`;
  }

  /** One short card of the line: the name, the chip and a status badge — whether the file is already on the machine (issue #268, the owner's
   *  chosen «Вариант 1»: the dashed frame alone read too quietly, so the state is said on every card, in words + colour + shape). The weight
   *  and the full reading stand in the line below, once, not on every card (issue #268: the grid repeated them on each). A file that is here is pressed into the build (the
   *  builder's own hook) and may be carried; a quant the machine lacks is pressed to view it (`data-quant-focus`), never carried — there is
   *  no file to lift. Both are equal width, the chip on one line. The selected card wears the tick. The state and the refusal are the
   *  builder's own (`cardState`, `aria-disabled`), so a card never says two things about one file; read-only (a saved assembly) it is a still
   *  thing, marked with `aria-current`, as the grid's read-only card is. */
  static cardHtml(entry, { on = false, pressable = true } = {}) {
    const chip = QuantCarousel.chip(entry);
    const tick = on ? `<span class="launch-quant-tick" aria-hidden="true">${CaravanIcon.html("installed")}</span>` : "";
    const name = `<span class="launch-quant-card-name">${escapeHtml(entry.name)}</span>`;
    const chipHtml = `<span class="machine-quant-chip${chip.tone ? ` is-${chip.tone}` : ""}${entry.here ? "" : " is-absent"}" aria-hidden="true">${escapeHtml(chip.words)}</span>`;
    const key = escapeHtml(entry.key);
    if (entry.here) {
      const card = entry.card || {};
      const state = MachineBuild.cardState(card, on);
      const cls = `launch-quant-card is-quant${on ? " is-on" : ""}${card.ok && card.group === "other" ? " is-unverified" : ""}${card.ok && card.failed ? " is-failed" : ""}${card.ok ? "" : card.unwanted ? " is-blocked" : " is-dim"}`;
      const title = card.why ? ` title="${escapeHtml(card.why)}"` : "";
      const refused = !card.ok;
      const hook = pressable ? ` data-build-card="quant" data-build-key="${key}"` : "";
      const mark = pressable ? ` aria-pressed="${on}"${refused ? ' aria-disabled="true"' : ""}` : `${on ? ' aria-current="true"' : ""}`;
      const tag = pressable ? "button" : "div";
      // A build with a verdict (parts missing, a cut file, a failed load — issue #136, #155) says it on its own line, as the grid's card said
      // it under its name: a short card is name and chip, but a broken file's verdict is not hidden in a hover. A plain weight is not repeated
      // here — it stands in the line of the selected below, once (issue #268).
      const verdict = card.lack ? `<span class="launch-quant-card-verdict">${escapeHtml(String(card.detail || ""))}</span>` : "";
      return `<${tag}${pressable ? ' type="button"' : ""} class="${cls}" data-quant-key="${key}"${hook} data-machine-own data-t="machine-build-card"`
        + ` data-t-id="quant:${key}" data-t-state="${state}"${title}${mark}>${tick}${name}${chipHtml}${verdict}${QuantCarousel.statusHtml(true)}</${tag}>`;
    }
    const unweighed = entry.avg == null ? " is-unweighed" : "";
    const cls = `launch-quant-card is-absent${on ? " is-on" : ""}${unweighed}`;
    const hook = pressable ? ` data-quant-focus="${key}" data-quant-name="${escapeHtml(entry.name)}"` : "";
    const mark = pressable ? ` aria-pressed="${on}"` : `${on ? ' aria-current="true"' : ""}`;
    const tag = pressable ? "button" : "div";
    return `<${tag}${pressable ? ' type="button"' : ""} class="${cls}" data-quant-key="${key}"${hook} data-machine-own data-t="quant-row-absent"`
      + ` data-t-id="${escapeHtml(entry.quant)}"${mark}>${tick}${name}${chipHtml}${QuantCarousel.statusHtml(false, pressable ? "" : QuantCarousel.hfUrl(entry.repo, entry.quant), entry.repo + PAIR + entry.quant)}</${tag}>`;
  }

  /** The carousel: the direction words at the edges, an arrow each side, and the cards in a viewport that scrolls sideways — by swipe, by
   *  wheel, by the arrows. The /quants help tile rides at the end of the line. The stage key and the selected key ride the block so the
   *  page's scroll survives a redraw and a new selection centres (`QUANT_CAROUSEL.mounted`). */
  static carouselHtml(view, entries, selected, pressable) {
    const b = view.builder;
    const cards = entries.map((entry) => QuantCarousel.cardHtml(entry, { on: !!selected && entry.key === selected.key, pressable })).join("");
    const help = `<a href="/quants" class="launch-stage-tile is-quant launch-quant-help" data-t="machine-build-quant-help"`
      + ` aria-label="${escapeHtml(t("quantsHelpLink"))}" title="${escapeHtml(t("quantsHelpLink"))}"><span aria-hidden="true">${CaravanIcon.html("help")}</span><span>${escapeHtml(t("quantsHelpLink"))}</span></a>`;
    const edges = entries.length > 1;
    const arrow = (dir, word) => `<button type="button" class="launch-quant-arrow" data-quant-arrow="${dir}" data-machine-own`
      + ` aria-label="${escapeHtml(t(word))}"><span aria-hidden="true">${dir < 0 ? CaravanIcon.html("previous") : CaravanIcon.html("forward")}</span></button>`;
    const stageKey = escapeHtml(b.pathKey ? b.pathKey() : "");
    const selectedKey = escapeHtml(selected ? selected.key : "");
    return `<div class="launch-quant-carousel" data-quant-carousel data-t="launch-quant-carousel" data-stage-key="${stageKey}" data-selected="${selectedKey}">`
      + (edges ? arrow(-1, "quantRowScrollWorse") : "")
      + `<div class="launch-quant-viewport" data-quant-viewport tabindex="0"><div class="launch-quant-track">${cards}${help}</div></div>`
      + (edges ? arrow(1, "quantRowScrollBetter") : "")
      + `</div>`
      + (edges ? `<p class="launch-quant-swipe">${escapeHtml(t("quantRowSwipe"))}</p>` : "");
  }

  /** The line below: the selected quant named, its weight, its chip, its share of F16 and whether it is on the machine — one line, once.
   *  A quant the machine lacks carries the single «download» that opens /hf with its files ticked (no auto-download), and the hint saying
   *  where it leads. A file that is here has no button: it is already on the machine. Read-only (a saved assembly) names its quant the same. */
  static selrowHtml(entry, { pressable = true } = {}) {
    const chip = QuantCarousel.chip(entry);
    const reading = QuantName.reading(entry.name);
    // A here file's weight stands here once (its card carries only a verdict, if it has one); a file with a verdict says it on its card, so the
    // line does not repeat it. An absent quant's weight is its hub files' sum.
    const size = entry.here && entry.card?.lack ? "" : QuantCarousel.size(entry);
    const share = reading && reading.pct != null ? t("quantRowShare", { pct: String(reading.pct) }) : "";
    const state = t(entry.here ? "quantRowHere" : "quantRowNotHere");
    const why = entry.here && entry.card?.why ? entry.card.why : "";
    const facts = [size, chip.words, share, state, why].filter(Boolean).join(" · ");
    const fetch = !entry.here && pressable
      ? `<button type="button" class="launch-quant-fetch" data-quant-download="${escapeHtml(entry.repo + PAIR + entry.quant)}" data-machine-own`
        + ` data-t="quant-row-fetch" data-t-id="${escapeHtml(entry.quant)}">${escapeHtml(t("quantRowDownload"))}</button>`
      : "";
    const hint = !entry.here && pressable ? `<p class="launch-quant-fetch-hint">${escapeHtml(t("quantRowFetchHint"))}</p>` : "";
    return `<div class="launch-quant-selrow" data-t="launch-quant-selrow" data-t-id="${escapeHtml(entry.key)}">`
      + `<span class="launch-quant-selrow-name">${escapeHtml(entry.name)}</span>`
      + `<span class="launch-quant-selrow-facts">${escapeHtml(facts)}</span>${fetch}</div>${hint}`;
  }

  /** The whole step's body: the axis on top, the carousel under it, the line of the selected below, and the hub reading's own absence (still
   *  asking, or not reached) in its words — never drawn as «the model has no other quants». `pressable` — the draft picks; a saved assembly
   *  reads (`pressable:false`) and marks its own quant (`onName`). The unweighed note stands when the row holds a name the table does not weigh. */
  static html(view, { pressable = true, onName = null } = {}) {
    const b = view.builder;
    const { entries, state } = b.quantRowView();
    const selectedKey = pressable
      ? (b.quantView || b.picked.quant)
      : (entries.find((entry) => onName != null && String(entry.name).toUpperCase() === String(onName).toUpperCase())?.key || "");
    const selected = entries.find((entry) => entry.key === selectedKey) || null;
    const note = state === "asking" ? t("quantRowReading") : state === "failed" ? t("quantRowUnreachable") : "";
    const unweighed = entries.find((entry) => entry.avg == null);
    const unweighedNote = unweighed ? `<p class="launch-quant-unweighed">${escapeHtml(t("quantRowUnweighed", { quant: unweighed.name }))}</p>` : "";
    return `<div class="launch-quant" data-t="launch-quant-row" data-t-state="${state}">`
      + QuantCarousel.axisHtml(entries, selected)
      + QuantCarousel.carouselHtml(view, entries, selected, pressable)
      + (selected ? QuantCarousel.selrowHtml(selected, { pressable }) : "")
      + unweighedNote
      + (note ? `<p class="launch-stage-note" data-t="quant-row-note" data-t-state="${state}">${escapeHtml(note)}</p>` : "")
      + `</div>`;
  }

  // ── the page's scroll ──────────────────────────────────────────────────────────────────────────────────

  /** One listener set on the document, bound once by the page's entry: an arrow scrolls the line a card's width, the wheel turns sideways
   *  over the viewport, and a scroll is remembered for the redraw. The arrows and the viewport are the line's own (`data-machine-own`): a
   *  press on them does not choose or let go of a cell. */
  bind(doc) {
    if (this.bound || !doc?.addEventListener) return;
    this.bound = true;
    doc.addEventListener("click", (e) => {
      const arrow = e.target?.closest?.("[data-quant-arrow]");
      if (!arrow) return;
      const viewport = arrow.closest("[data-quant-carousel]")?.querySelector("[data-quant-viewport]");
      if (!viewport) return;
      e.preventDefault?.();
      const dir = Number(arrow.dataset.quantArrow) || 1;
      viewport.scrollBy?.({ left: dir * QuantCarousel.cardStep(viewport), behavior: "smooth" });
    });
    doc.addEventListener("wheel", (e) => {
      const viewport = e.target?.closest?.("[data-quant-viewport]");
      if (!viewport || Math.abs(e.deltaY) <= Math.abs(e.deltaX)) return;
      e.preventDefault();
      viewport.scrollLeft += e.deltaY;
    }, { passive: false });
    doc.addEventListener("scroll", (e) => {
      const viewport = e.target;
      if (!viewport?.matches?.("[data-quant-viewport]")) return;
      const key = viewport.closest("[data-quant-carousel]")?.dataset.stageKey || "";
      const rec = this.pos.get(key) || {};
      rec.scroll = viewport.scrollLeft;
      this.pos.set(key, rec);
    }, true);
  }

  /** A card's width plus the gap: how far an arrow turns the line. */
  static cardStep(viewport) {
    const card = viewport.querySelector(".launch-quant-card");
    const width = card?.getBoundingClientRect?.().width;
    return width ? width + 8 : 218;
  }

  /** After the stage is drawn again: centre the selected card when the selection changed, else keep where the operator scrolled. The board
   *  writes the stage anew on its events; a scroll kept by the markup alone would jump to the start with every drawing. */
  mounted(doc) {
    for (const carousel of doc?.querySelectorAll?.("[data-quant-carousel]") || []) {
      const viewport = carousel.querySelector("[data-quant-viewport]");
      if (!viewport) continue;
      const key = carousel.dataset.stageKey || "";
      const selected = carousel.dataset.selected || "";
      const rec = this.pos.get(key) || {};
      if (selected && selected !== rec.selected) {
        const card = [...viewport.querySelectorAll(".launch-quant-card")].find((c) => c.dataset.quantKey === selected);
        const box = card?.getBoundingClientRect?.();
        const room = viewport.getBoundingClientRect?.();
        if (box && room) viewport.scrollLeft += (box.left - room.left) + box.width / 2 - room.width / 2;
      } else {
        viewport.scrollLeft = rec.scroll || 0;
      }
      rec.selected = selected;
      rec.scroll = viewport.scrollLeft;
      this.pos.set(key, rec);
    }
  }
}

export const QUANT_CAROUSEL = new QuantCarousel();
