// Only user-supplied names and meanings override the dictionary.
import { lang, t } from "./i18n.js";
import { Counting, Dating } from "./i18n-data.js";
import { EngineGroups } from "./engine-groups.js";
import { LibraryPath } from "./library-path.js";
import { CaravanIcon } from "./caravan-icons.js";
import { escapeHtml as esc } from "./utils.js";

const topics = {
  all: ["nominationAll", "nomMeaningAll"], count: ["nominationCount", "nomMeaningCount"],
  logic: ["nominationLogic", "nomMeaningLogic"], code: ["nominationCode", "nomMeaningCode"],
  front: ["nominationFront", "nomMeaningFront"], back: ["nominationBack", "nomMeaningBack"],
  boss: ["nominationBoss", "nomMeaningBoss"], review: ["nominationReview", "nomMeaningReview"],
  computer: ["nominationComputer", "nomMeaningComputer"], finish: ["nominationFinish", "nomMeaningFinish"],
  honest: ["nominationHonest", "nomMeaningHonest"], research: ["nominationResearch", "nomMeaningResearch"],
  russian: ["nominationRussian", "nomMeaningRussian"], tools: ["nominationTools", "nomMeaningTools"],
  long: ["nominationLong", "nomMeaningLong"], images: ["nominationImages", "nomMeaningImages"],
  translation: ["nominationTranslation", "nomMeaningTranslation"],
};
const sites = {
  aa_index: "Artificial Analysis · Intelligence Index", critpt: "Artificial Analysis · CritPt",
  livebench_reasoning: "LiveBench · Reasoning", livebench_coding: "LiveBench · Coding",
  arena_webdev: "WebDev Arena", terminal41: "Artificial Analysis · Terminal-Bench 4.1",
  automation: "Artificial Analysis · AutomationBench", kodus: "Kodus Code Review · Recall",
  livebench_browser: "LiveBench · Browser", livebench_agentic: "LiveBench · Long Agentic",
  omniscience: "Artificial Analysis · AA-Omniscience", livebench_research: "LiveBench · Research",
};
const measures = {
  aa_index:"nomScaleAll", critpt:"nomScaleCount", livebench_reasoning:"nomScaleLogic", livebench_coding:"nomScaleCode",
  arena_webdev:"nomFrontNote", terminal41:"nomScaleBack", automation:"nomBossNote", kodus:"nomReviewNote",
  livebench_browser:"nomScaleComputer", livebench_agentic:"nomScaleFinish", omniscience:"nomScaleHonest", livebench_research:"nomScaleResearch",
};

export class NominationWords {
  constructor(engines) { this.engines = engines; }
  title(n) { return n.name || t(topics[n.id][0]); }
  meaning(n) { return n.meaning ?? (topics[n.id] ? t(topics[n.id][1]) : ""); }
  source(row) { return sites[row.source]; }
  scale(row) {
    const key = measures[row.source];
    const points = !["arena_webdev","kodus","automation"].includes(row.source);
    const unit = row.total || row.fresh ? t("nomSeparate") : points ? t("nomPoints") : "";
    return [key && t(key),unit,t("nomNoRepeat")].filter(Boolean).join(" ");
  }
  engine(p) {
    const row = this.engines.find(e => e.id === p.engine);
    return row ? EngineGroups.label(row) : p.engine;
  }
  facts(p) {
    const thought = p.reasoning ? t(p.reasoning === "short" ? "nomShort" : "nomLong")
      : p.thinking == null ? "" : t(p.thinking ? "nomThink" : "nomNoThink");
    return [this.engine(p), new LibraryPath(p.file).quant({allowFolder:true}), thought, p.buildGone && t("nomGone")].filter(Boolean).join(" · ");
  }
  badge(p, plain = false) {
    if (p.passes > 1 || p.builtIn) return `<i class="nm-loop">loop${p.passes > 1 ? " × " + p.passes : ""}</i>`;
    if (p.passes == null) return `<small>${t("nomUnknown")}</small>`;
    return plain ? `<i class="nm-plain">${t("nomOrdinary")}</i>` : "";
  }
  /** `before`: what stands before the name, as markup. */
  person(p, detail = "", before = "") {
    return `<span class="nm-person">${before}<b>${esc(p.name)}</b>${this.badge(p)}${detail ? `<small>${esc(detail)}</small>` : ""}</span>`;
  }
  date(at) { return Dating.of(lang).date(at); }
  by(change) { return [change.by.name || change.by.user, this.date(change.at)]; }
  author(change) { return this.by(change).join(" · "); }
  /** The same as markup. Each is read its own way: the figures of an Arabic date mix with those of the numbers beside it otherwise. */
  signed(change) { return this.by(change).map(one => `<bdi>${esc(one)}</bdi>`).join(" · "); }
  points(n) { return Counting.of(lang).figure(Math.round(n)); }
  time(seconds) {
    if (seconds == null) return "";
    const count = Counting.of(lang);
    return t("nomSeconds", { n: Number.isInteger(seconds) ? count.figure(seconds) : count.tenth(seconds) });
  }
  mark(key) { return t(({ yes:"nomRight", no:"nomWrong", timeout:"nomLate", format:"nomFormat", pending:"nomWaits" })[key] || "nomSkip"); }
  state(key) { return t(({ yes:"nomPass", no:"nomFail", part:"nomSome", none:"nomUntested", wait:"nomWaits" })[key]); }
  symbol(key) {
    const icon = { yes:"done", no:"close", part:"more" }[key];
    return icon ? `<strong class="nm-${key}" aria-label="${esc(this.state(key))}">${CaravanIcon.html(icon, 14)}</strong>` : "";
  }
  ratio(score) { return t("nomRatio",{a:score.solved,b:score.asked}); }
  /** What a participant has come to in a category, as markup: the judges' mean where they gave it scores, else the solved of those asked. The controller tells the mean as it is read,
   *  for its rows go by the solved first and by that mean then: the hint says both. */
  result(score) {
    if (score.mean === undefined) return esc(this.came(score));
    const hint = t("nomMeanHint",{a:score.solved,b:score.asked,n:Counting.of(lang).figure(score.mean)});
    return `<bdi title="${esc(hint)}">${esc(this.came(score))}</bdi>`;
  }
  /** The same in words alone, and the `number` of a site for whoever has a place by it. */
  came(score) { return score.number !== undefined ? this.points(score.number) : score.mean === undefined ? this.ratio(score) : t("nomMean",{n:score.mean}); }
  /** `points`: by how many the judges' mean differs. It is said where the two have solved as many. */
  delta(pair, points = 0) {
    const n = pair.delta;
    if (n == null) return `<small>${t("nomNoCommon")}</small>`;
    const by = n || points, label = by ? `loop ${by < 0 ? "−" : "+"}${n ? Math.abs(n) : t("nomMean",{n:Math.abs(points)})}` : t("nomTie");
    return `<b class="nm-${by > 0 ? "yes" : by < 0 ? "no" : "zero"}" title="${esc(t("nomCommon",{n:pair.common}))}">${esc(label)}</b>`;
  }
}
