// How high the bars of the quant step stand, and which lines of memory are drawn over them (issue #749, the owner's choice of 2026-12-22,
// «3 · Столбики»): the files and the cards in one scale, so that a glance says whether a file goes into a card. The numbers are the accepted
// mock-up's. Pure: the files' sizes and the machine's cards in, the picture's figures out.
import { t } from "./i18n.js";
import { MachineSize } from "./machine-size.js";

export class QuantScale {
  /** A file of full precision more than CUT times the next one is cut, and counts as CUT_AT of that one. */
  static CUT = 1.4;
  static CUT_AT = 1.12;
  /** How much higher than the tallest bar a line may stand and still be drawn: a card's, and the one of all the cards together. */
  static CARD = 1.7;
  static SUM = 1.25;
  /** The room over the highest line, for its words, and over the whole picture. */
  static OVER_LINE = 1.13;
  static OVER_ALL = 1.02;

  /** @param files `{ gib, reference }` a file: its size, null where nobody knows it, and whether it is of full precision.
   *  @param cards `{ name, gib }` a card of the machine: its memory, null where it says none. */
  constructor(files, cards) {
    const sizes = files.filter((file) => file.gib > 0).sort((a, b) => b.gib - a.gib);
    this.full = 0; this.lines = []; this.above = "";
    if (!sizes.length) return;
    const [first, second] = sizes, cut = second && first.reference && first.gib > second.gib * QuantScale.CUT;
    const top = cut ? second.gib * QuantScale.CUT_AT : first.gib, low = sizes.at(-1).gib;
    const { own, sum } = QuantScale.memory(cards);
    const lines = [...own.filter((line) => line.gib <= top * QuantScale.CARD), ...(sum && sum.gib <= top * QuantScale.SUM ? [sum] : [])];
    const under = lines.filter((line) => line.gib < low).pop();
    this.lines = lines.filter((line) => line.gib >= low || line === under);
    if (!lines.length && own.length) this.above = t("quantMemoryAbove", { card: own[0].words });
    this.full = Math.max(top, ...this.lines.map((line) => line.gib * QuantScale.OVER_LINE)) * QuantScale.OVER_ALL;
  }

  /** The machine's memory as lines, from the lowest: `own` — a line a card that says its memory, equal cards one line —, `sum` — all the cards
   *  together; null for one card, and where one of them does not say its memory: their sum is not known then. */
  static memory(cards) {
    const own = new Map();
    for (const card of cards.filter((one) => one.gib > 0)) {
      const words = [card.name, QuantScale.words(card.gib)].filter(Boolean).join(" · ");
      own.set(words, { gib: card.gib, words, n: (own.get(words)?.n || 0) + 1 });
    }
    const whole = cards.length > 1 && cards.every((card) => card.gib > 0) ? cards.reduce((gib, card) => gib + card.gib, 0) : 0;
    return { own: [...own.values()].map(({ gib, words, n }) => ({ gib, words: n > 1 ? `${n} × ${words}` : words })).sort((a, b) => a.gib - b.gib),
             sum: whole ? { gib: whole, words: `${t(cards.length > 2 ? "quantMemoryAll" : "quantMemoryBoth")} · ${QuantScale.words(whole)}` } : null };
  }

  /** A size in words: «24,0 ГиБ». */
  static words(gib) {
    return t("trainGib", { n: MachineSize.figure(gib) });
  }

  /** How high a size stands, in percent of the picture; null for one nobody knows. A file that is cut stands to the very top: above every line. */
  height(gib) {
    return gib > 0 ? Math.min(100, Math.round(gib / this.full * 1000) / 10) : null;
  }

  cuts(gib) {
    return gib > this.full;
  }
}
