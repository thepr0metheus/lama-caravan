import { CaravanIcon } from "./caravan-icons.js";
// The loaded quant's chip and card in a cell's window on the machine's page (issue #73; the owner's choice «чип + карточка», 2026-11-14).
// Beside the quant's name a chip says its average bits and its quality; a press opens, under the line, what each part of the name means,
// how good the quant is, the grades from small to large and the next steps up the table, with the way to /quants. Every word and number
// is QuantName's and HfQuant's, the one reading /quants prints, so the page that explains quants and the window that shows one never drift.
//
// Which card is open is the page's, not a drawing's: the board draws the window anew on its events, and a card kept open by the page's
// HTML alone would shut with every drawing. QUANT_CARD holds the one cell whose card is open; another cell's window opens with its card shut.
import { QuantName } from "./quant-name.js";
import { t } from "./i18n.js";
import { escapeHtml } from "./utils.js";

export class QuantCard {
  constructor() {
    this.openFor = "";
    this.bound = false;
  }

  /** Whether the card of cell `cellId` is open. A window that names no cell has no card to open. */
  isOpen(cellId) {
    const id = String(cellId || "");
    return !!id && this.openFor === id;
  }

  /** Opens the card of `cellId`, or shuts it when it is open; the answer is whether it is open now. */
  toggle(cellId) {
    const id = String(cellId || "");
    this.openFor = this.isOpen(id) ? "" : id;
    return this.isOpen(id);
  }

  /** The chip and the card for quant `quant` of cell `cellId`, apart: the chip stands beside the quant's name, the card at the end of the
   *  line, where it takes a line of its own and moves nothing else. Both "" for a quant with nothing to say (QuantName.reading). */
  pieces(quant, cellId) {
    const reading = QuantName.reading(quant);
    if (!reading) return { chip: "", card: "" };
    const id = escapeHtml(String(cellId || ""));
    const open = this.isOpen(cellId);
    const word = QuantName.bandWord(reading.band);
    const words = [reading.avg == null ? "" : t("quantCardBits", { avg: String(reading.avg) }), word ? t(word) : ""]
      .filter(Boolean).join(" · ") || t("quantCardWhat");
    const chip = `<button type="button" class="machine-quant-chip${reading.tone ? ` is-${reading.tone}` : ""}" data-quant-card="${id}" data-machine-own`
      + ` data-t="machine-quant-chip" data-t-id="${id}" aria-expanded="${open}" aria-controls="quantCard-${id}"`
      + ` title="${escapeHtml(t("quantCardOpen"))}">${escapeHtml(words)} <span aria-hidden="true">${CaravanIcon.html("down")}</span></button>`;
    const card = `<div class="machine-quant-card" id="quantCard-${id}" data-machine-own data-t="machine-quant-card" data-t-id="${id}"`
      + `${open ? "" : " hidden"}>${QuantCard.linesHtml(reading)}</div>`;
    return { chip, card };
  }

  /** The card's lines: each part of the name with what it means (the digit with this quant's own average, or the table's silence), the
   *  quality band, the grades when the name carries one, the next steps up, and the way to /quants. */
  static linesHtml(reading) {
    const parts = reading.parts.map((part) => {
      if (!part.digit) return `<p>${escapeHtml(t(part.help))}</p>`;
      const said = reading.avg == null
        ? t("quantCardDigitBare", { digit: part.text })
        : t("quantCardDigit", { digit: part.text, avg: String(reading.avg), pct: String(reading.pct) });
      return `<p>${escapeHtml(said)}</p>`;
    });
    const band = reading.band ? [`<p class="machine-quant-band">${escapeHtml(t(reading.band))}</p>`] : [];
    const grades = reading.graded ? [`<p>${escapeHtml(t("quantCardGrades"))}</p>`] : [];
    const steps = reading.better.map((step) => `<code>${escapeHtml(step.quant)}</code> ${escapeHtml(String(step.avg))}`).join(" · ");
    const better = steps ? [`<p>${escapeHtml(t("quantCardBetter"))} ${steps}</p>`] : [];
    const link = `<p><a href="/quants" data-t="machine-quant-help">${escapeHtml(t("quantsHelpLink"))} ${CaravanIcon.html("forward")}</a></p>`;
    return [...parts, ...band, ...grades, ...better, link].join("");
  }

  /** One listener on the document, bound once by the page's entry: a press of a chip opens or shuts its card where it stands, and the
   *  next drawing draws the same, for the state is here. The chip and the card are the window's own (`data-machine-own`): a press on
   *  them does not choose or let go of the cell. */
  bind(doc) {
    if (this.bound || !doc?.addEventListener) return;
    this.bound = true;
    doc.addEventListener("click", (e) => {
      const chip = e.target?.closest?.("[data-quant-card]");
      if (!chip) return;
      e.preventDefault?.();
      const open = this.toggle(chip.dataset.quantCard);
      chip.setAttribute("aria-expanded", String(open));
      const card = doc.getElementById?.(chip.getAttribute("aria-controls"));
      if (card) card.hidden = !open;
    });
  }
}

export const QUANT_CARD = new QuantCard();
