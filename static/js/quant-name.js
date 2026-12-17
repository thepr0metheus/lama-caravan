// The pure reading of a quant's name and its quality — no page, no DOM, no state. /quants (quants-page.js) and the
// machine's assembly window (machine-head.js, issue #73) both read it: one source of the tokens, the quality bands and
// the size share, so the numbers never drift between the page that explains quants and the window that shows one.
// The bits themselves are HfQuant's (hf-repo-view.js) — the one table /hf sorts by; nothing is re-written here. The vendor
// prefixes and the base rule are HfQuant's too (issue #217): they stand beside the dictionary's vocabulary that carries
// the prefixed labels, and this reading asks there instead of keeping a second list.
import { HfQuant } from "./hf-repo-view.js";
import { t } from "./i18n.js";

//: What a token of a quant's name talks about — the group the legend explains it under (issue #210, the owner:
//: «тут бы хотел группы для пояснений видеть»). The composition is the page's own: a token answers one of five
//: questions, and every token has exactly one answer. A token with no group is a defect, and the page's test is
//: what says so — a legend that quietly drops a row is how a flat list comes back.
const GROUPS = [
  { key: "family", word: "quantsLegendFamily" }, // how the values themselves are chosen: Q, IQ, a vendor's own way
  { key: "block", word: "quantsLegendBlock" }, // how weights are gathered into blocks: K, the legacy _0 and _1
  { key: "grade", word: "quantsLegendGrade" }, // how big a file of that family is: XS … XXL
  { key: "bits", word: "quantsLegendBits" }, // how deep the quant is: the digit
  { key: "extra", word: "quantsLegendExtra" }, // what else the name says: a codebook that is not uniform
];
//: The letter tokens of a quant name, each with its short word (the table's note, the chip's label),
//: its full explanation (the legend) and the group the legend puts it in. One table: the anatomy, the
//: legend and the notes all read it. `row` says what a row of /quants adds to its family's header, when
//: the header has already said the token's word: the legacy family's header says «Legacy», so its rows
//: say only «+ offset» — and `row: null` says the row adds nothing at all (issue #274).
const TOKENS = [
  { text: "Q", word: "quantsWordQ", help: "quantsTokQ", group: "family" },
  { text: "IQ", word: "quantsWordIQ", help: "quantsTokIQ", group: "family" },
  { text: "K", word: "quantsWordK", help: "quantsTokK", group: "block" },
  { text: "0", word: "quantsWord0", help: "quantsTok0", group: "block", row: null },
  { text: "1", word: "quantsWord1", help: "quantsTok1", group: "block", row: "quantsWord1Row" },
  //: The size grades stand in the table by size, small before large (issue #312): the legend prints a
  //: group's rows in this table's order, so a row's place here is the place the reader's eye walks.
  { text: "XXS", word: "quantsWordXXS", help: "quantsTokXXS", group: "grade" },
  { text: "XS", word: "quantsWordXS", help: "quantsTokXS", group: "grade" },
  { text: "S", word: "quantsWordS", help: "quantsTokS", group: "grade" },
  { text: "M", word: "quantsWordM", help: "quantsTokM", group: "grade" },
  { text: "L", word: "quantsWordL", help: "quantsTokL", group: "grade" },
  { text: "XL", word: "quantsWordXL", help: "quantsTokXL", group: "grade" },
  { text: "XXL", word: "quantsWordXXL", help: "quantsTokXXL", group: "grade" },
  { text: "NL", word: "quantsWordNL", help: "quantsTokNL", group: "extra" },
];
//: The digit after Q/IQ: the nominal bits per weight. Its legend row shows the range, a name its own digit.
const DIGIT = { text: "1–8", word: "quantsWordDigit", help: "quantsTokDigit", digit: true, group: "bits" };
//: The full-precision formats are whole names, not letter tokens; their explanations are the formats section's.
const FLOATS = {
  F16: { word: "quantsWordF16", help: "quantsFmtF16" },
  BF16: { word: "quantsWordBf16", help: "quantsFmtBf16" },
  F32: { word: "quantsWordF32", help: "quantsFmtF32" },
};

//: The vendor prefixes as tokens of a name: a prefix says how the values were chosen, so it is a family's
//: token — in the reading of a name and in the legend's rows both, said once here. The prefixes themselves
//: are HfQuant's (the dictionary's, issue #217); this only says which question they answer.
const prefixTokens = () => HfQuant.prefixes().map((prefix) => ({ ...prefix, group: "family" }));

export class QuantName {
  // A name in, its tokens out; null when the name is not one this rule can read — an absence,
  // not a guess. Pure: no state, no dictionary, the same answer on every page that asks.
  static parts(quant) {
    const q = String(quant || "").toUpperCase();
    const float = FLOATS[q];
    if (float) return [{ text: q, ...float }];
    // A vendor prefix (UD- = Unsloth Dynamic, issue #72) stands before the base scheme, joined by a dash: read it as a token of
    // its own, then the rest as any quant. The prefixes are HfQuant's (the dictionary's, issue #217). A dash that is no known
    // prefix is left to the base rule below (which reads the _ names).
    const dash = q.indexOf("-");
    if (dash > 0) {
      const prefix = prefixTokens().find((p) => p.text === q.slice(0, dash));
      if (prefix) {
        const rest = QuantName.parts(q.slice(dash + 1));
        return rest ? [{ ...prefix }, ...rest] : null;
      }
    }
    const match = q.match(/^(IQ|Q)(\d)(?:_([A-Z0-9_]+))?$/);
    if (!match) return null;
    const tail = (match[3] || "").split("_").filter(Boolean);
    const rest = tail.map((text) => TOKENS.find((tok) => tok.text === text));
    if (rest.some((tok) => !tok)) return null;
    return [TOKENS.find((tok) => tok.text === match[1]), { ...DIGIT, text: match[2] }, ...rest];
  }

  // The one-line note of a name: the short words of its tokens, the digit left to the bits column. The
  // machine's quant card prints it («what it means»); /quants does not — its table says the family once in the
  // header and keeps the rest in a column of its own (issue #274). "" for a name the rule cannot read.
  static note(quant) {
    const parts = QuantName.parts(quant);
    if (!parts) return "";
    return parts.filter((part) => !part.digit).map((part) => t(part.word)).join(" · ");
  }

  // The name without its vendor prefix (UD-IQ4_XS → IQ4_XS): HfQuant's one rule, beside the dictionary's vocabulary
  // (issues #73, #217). Kept as the reading's own door: the pages that ask QuantName ask it here.
  static base(quant) {
    return HfQuant.base(quant);
  }

  // The legend's rows: every letter token, the digit and the vendor prefixes, in the table's order.
  static legend() {
    return [...TOKENS, DIGIT, ...prefixTokens()];
  }

  // The legend's groups (issue #210): the same rows, each under the one question it answers. Every token of
  // legend() has a group and stands in exactly one — the page's test is what holds that, because a legend that
  // lost a row would still look like a tidy page.
  static legendGroups() {
    const rows = QuantName.legend();
    return GROUPS.map((group) => ({ ...group, tokens: rows.filter((row) => row.group === group.key) }));
  }

  //: The short word of a quality band (the chip on a quant's card, the word the Band column of /quants prints).
  //: The band's sentence, the
  //: words a page prints over a group of quants, is the quantsQuality* key itself; these are the same bands in
  //: the few words a card's line has room for.
  static BANDS = {
    quantsQualityLow: "quantCardBandLow",
    quantsQualityMid: "quantCardBandMid",
    quantsQualityHigh: "quantCardBandHigh",
    quantsQualityTop: "quantCardBandTop",
    quantsQualityRef: "quantCardBandRef",
  };

  static bandWord(band) {
    return QuantName.BANDS[String(band)] || "";
  }

  //: The band a quant stands in — which of the five words of BANDS and STEPS below it earns. The verdict is
  //: HfQuant's, made by the average bits the one table of weights holds (issue #274: it used to be keyed by
  //: the digit in a name, and the page's table, the card's chip, the launch's dot and /hf's fold each spelled
  //: the rule again — four places where «loses too much» could start meaning a different number).
  static band(quant) {
    return HfQuant.band(quant);
  }

  //: The families the weighed names fall into (issue #274, the owner's variant 1 «Поиск и одна таблица»): a
  //: family is what a group's header says once, so the rows under it keep only what their own name adds.
  //: `word` is the chip's and the header's short name, `note` the one thing the header adds about the family.
  static FAMILIES = [
    { key: "float", word: "quantsFamFloat", note: "quantsFamFloatNote" },
    { key: "k", word: "quantsFamK", note: "quantsFamKNote" },
    { key: "legacy", word: "quantsFamLegacy", note: "quantsFamLegacyNote" },
    { key: "iq", word: "quantsFamIq", note: "quantsFamIqNote" },
  ];

  //: Which family a name belongs to, read off the tokens parts() finds — never a second guess about the
  //: letters. null for a name this rule cannot read: it belongs to no family rather than to the nearest one.
  static family(quant) {
    const parts = QuantName.parts(quant);
    if (!parts) return null;
    const texts = parts.map((part) => part.text);
    if (texts.some((text) => FLOATS[text])) return "float";
    if (texts.includes("IQ")) return "iq";
    if (texts.includes("K")) return "k";
    if (texts.includes("0") || texts.includes("1")) return "legacy";
    return null;
  }

  //: The tokens every one of these names carries — what the family's header says, so its rows do not have to
  //: say it again (issue #274, item 4: «classic · K-quant · extra-large» stood six times over the same shelf).
  static sharedTokens(names) {
    const sets = names.map((name) => new Set((QuantName.parts(name) || []).map((part) => part.text)));
    return [...(sets[0] || [])].filter((text) => sets.every((set) => set.has(text)));
  }

  //: What a row says that its family's header does not: the words of the name's tokens except the digit (the
  //: bits column's) and except what every row of the family carries. Only tokens that answer one of the
  //: legend's questions count — a whole-format name (F16, BF16) answers none of them and adds nothing beyond
  //: the name the first column already prints. "" when nothing is left: the page draws a dash for that, which
  //: is a row with nothing to add, not one whose words are unknown.
  static variant(quant, shared = []) {
    const parts = QuantName.parts(quant);
    if (!parts) return "";
    return parts.filter((part) => part.group && !part.digit && !shared.includes(part.text) && part.row !== null)
      .map((part) => t(part.row || part.word)).join(" · ");
  }

  //: The one list the /quants page prints (issue #274): every quant the table weighs, in the family its name
  //: falls into, the families ordered by the most bits one of them weighs — the reference first, then down to
  //: what loses most. Each row carries its average bits, its band and the words that are its own; the header's
  //: words are computed from the whole family, so typing a search word does not change what a family is called.
  //: A family with nothing weighed in it is not drawn; a name the table does not weigh is not on the list at all.
  static families() {
    const weighed = HfQuant.known().map((quant) => ({ quant, avg: HfQuant.avgBits(quant), band: HfQuant.band(quant) }));
    const groups = [];
    for (const family of QuantName.FAMILIES) {
      const names = weighed.filter((row) => QuantName.family(row.quant) === family.key);
      if (!names.length) continue;                       // an empty shelf is not drawn as a shelf
      const shared = QuantName.sharedTokens(names.map((row) => row.quant));
      const rows = names.map((row) => ({ ...row, variant: QuantName.variant(row.quant, shared) }))
        .sort((a, b) => (b.avg - a.avg) || String(a.quant).localeCompare(String(b.quant)));
      groups.push({ ...family, rows, top: Math.max(...rows.map((row) => row.avg)) });
    }
    return groups.sort((a, b) => b.top - a.top);
  }

  //: The five quality bands, most lost first — the direction the owner asked for (issue #210: «от самых
  //: малых и потерных до близких к оригиналу»). These are the very bands the page's column and the card's chip
  //: say: a second set of bands would be a second opinion about the same weights.
  static STEPS = ["quantsQualityLow", "quantsQualityMid", "quantsQualityHigh", "quantsQualityTop", "quantsQualityRef"];

  //: What each band looks like: the name of its colour in ui.css, one for every place a band is drawn — the
  //: chip on a quant's card, the word of the Band column, the dot of the launch's axis. "" for a band this
  //: table has no colour for — a page draws no colour rather than guessing one.
  static TONES = {
    quantsQualityLow: "low", quantsQualityMid: "mid", quantsQualityHigh: "high",
    quantsQualityTop: "top", quantsQualityRef: "ref",
  };

  static tone(band) {
    return QuantName.TONES[String(band)] || "";
  }

  // Where a band stands among the five, counted from what loses most: 0 is the worst, the last is the reference
  // (the order the axis of the launch's quant step walks). null for a band this list has no place for — a page
  // asked this of an unknown band says "not known", it does not draw a place.
  static step(band) {
    const at = QuantName.STEPS.indexOf(String(band));
    return at < 0 ? null : at;
  }

  // The quality bands and what each of them stands for, in average bits per weight, worst first (issue #210,
  // the owner: «кванты на шкале разместить — шкала качества»; issue #274: the page used to print the same 44
  // quants twice — here as chips, under it as rows — and the ranges overlapped, because the bands were keyed
  // by the digit in a name while the ranges it printed were averages). The ranges are read from the same table
  // the rows are read from, so the sentence under the table cannot drift from the numbers in it. A band with
  // nothing in it says no weights rather than drawing a zero — with the table whole it does not happen, and the
  // page's test is where it would be caught.
  static bands() {
    const weighed = HfQuant.known().map((quant) => ({ quant, avg: HfQuant.avgBits(quant) })).filter((row) => row.avg != null);
    return QuantName.STEPS.map((band) => {
      const weights = weighed.filter((row) => HfQuant.band(row.quant) === band).map((row) => row.avg);
      return {
        band, tone: QuantName.tone(band), count: weights.length,
        from: weights.length ? Math.min(...weights) : null,
        to: weights.length ? Math.max(...weights) : null,
      };
    });
  }

  // The share of an F16 file of the same model, roughly: half the bits, half the file.
  static sizePct(avg) {
    return Math.round((avg / HfQuant.bits("F16")) * 100);
  }

  //: The size grades from small to large: what the window's card lists for a name that carries one.
  //: Read off the table's grade rows, not written again here (issue #312): the order of the sizes is one
  //: fact, and the place it is said is the place the legend prints it — the second list is what drifted.
  static GRADES = TOKENS.filter((tok) => tok.group === "grade").map((tok) => tok.text);

  // The next steps up the one table (HfQuant's, the bits /quants prints): the quants with more average bits than this one, the
  // nearest first, one per average (IQ4_NL and Q4_0 both weigh 4: the first the table lists stands for both), at most `count`.
  // The full-precision formats are the reference, not a step: they are never named better. A quant the table does not weigh,
  // and the top of it, have none: [].
  static better(quant, count = 3) {
    const avg = HfQuant.avgBits(QuantName.base(quant));
    if (avg == null) return [];
    const steps = HfQuant.known().filter((q) => !FLOATS[q]).map((q) => ({ quant: q, avg: HfQuant.avgBits(q) }))
      .filter((step) => step.avg > avg).sort((a, b) => a.avg - b.avg);
    return steps.filter((step, at) => !at || step.avg !== steps[at - 1].avg).slice(0, count);
  }

  // What a cell's window says of its quant (issue #73), and where it stands among the five bands (issue #210):
  // the parts of the name, its average bits and share of F16, its quality band with the colour that band wears
  // and the place it holds among them (null when the band is unknown to the list), whether it carries a size grade,
  // and the next steps up. null when there is nothing to say — no part
  // to read and no bits to weigh: an absence, not a guess. A name the rule reads but the table does not weigh has its parts and
  // no average, band, step or steps.
  static reading(quant) {
    const name = String(quant || "").trim();
    if (!name) return null;
    const parts = QuantName.parts(name) || [];
    const base = QuantName.base(name);
    const avg = HfQuant.avgBits(base);
    if (!parts.length && avg == null) return null;
    const band = HfQuant.band(base);
    return {
      name, parts, avg,
      pct: avg == null ? null : QuantName.sizePct(avg),
      band, tone: QuantName.tone(band), at: QuantName.step(band),
      graded: parts.some((part) => QuantName.GRADES.includes(part.text)),
      better: QuantName.better(name),
    };
  }
}