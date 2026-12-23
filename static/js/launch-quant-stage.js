// The «Quant» step of the launch block (issue #749, the owner's choice of 2026-12-22, «3 · Столбики»): the row of facts over it and one card under
// it — a line that says what the file picked, looked at or run is, or how to choose one, every file of the model as a bar (quant-bars.js), and in a
// saved build how its quant is changed (stage-change.js). It is drawn of the parts the Model step made (stage-parts.js, issue #747), as the engine's
// step is. Which files there are, and what is wrong with each for the engine, is the builder's (machine-build.js `quantRowView`); nothing is decided
// here, and what nobody read is never said to be missing.
import { CaravanIcon } from "./caravan-icons.js";
import { t } from "./i18n.js";
import { EngineStage } from "./launch-engine-stage.js";
import { LibraryLack } from "./library-lack.js";
import { OwnLine } from "./own-line.js";
import { QuantBars } from "./quant-bars.js";
import { QuantFile } from "./quant-file.js";
import { QuantRow } from "./quant-row.js";
import { QuantSaid } from "./quant-said.js";
import { StageChange } from "./stage-change.js";
import { StageParts } from "./stage-parts.js";
import { escapeHtml } from "./utils.js";

export class QuantStage {
  /** A count nobody could make, by the state of the asking: its words, and its state on the page. */
  static UNREAD = { asking: ["engineFactReading", "reading"], failed: ["engineFactUnread", "unread"] };

  /** @param view what the step is drawn of: MachineBuild.pathView, or its cellView for a build that is `saved`. */
  constructor(view, { saved = false } = {}) {
    const { builder: b } = view, { runner, number } = view.nodes.engine;
    Object.assign(this, { view, builder: b, saved });
    this.row = saved ? b.engineRow(runner, number) : b.engineRow();
    const { entries, state, sources } = saved ? b.quantRowView(view.line, this.row, false) : b.quantRowView();
    // While the library is not read nobody knows of a file whether it is here.
    Object.assign(this, { files: this.unread ? [] : entries.map((entry) => new QuantSaid(entry)), state, sources });
    /** A new build may have a file that is only looked at, and none picked. It may be fetched meanwhile, or deleted, so it is looked for by its own name; a
     *  file picked is that very one, where it lay. */
    this.looks = !saved && !!b.quantView;
    const looked = this.looks && QuantRow.find(entries, b.quantView);
    /** The file the step speaks of: the saved build's own, the one looked at, or the one picked for a new build. */
    this.shown = (saved ? this.own() : this.files.find(({ entry }) => (this.looks ? entry === looked : entry.key === b.picked.quant))) || null;
    /** The name of its quant, also while nobody has said which file it is: the person is back from /hf, and Hugging Face has not answered yet; the
     *  record of a saved build names a file nobody has. */
    this.name = this.shown?.name || (saved ? String(view.facts?.quant || "") : b.quantViewName || b.held.quant?.name) || "";
    /** Of a file with that name alone it is known that it is not here — once the library is read. */
    this.lost = !this.shown && !!this.name && !this.unread && (!saved || view.facts?.lack?.state === "absent");
    /** The one file of the model is a saved build's: there is nothing to compare it with, nor to change it to. */
    this.alone = saved && this.files.length === 1 && !QuantStage.UNREAD[state] && !this.lost;
  }

  /** A new build's step. A pick changes the words of the row and of the line, never their height: no bar moves under the hand. While the library is not
   *  read there is nothing to choose from, and no card. */
  static draftHtml(view) { return new QuantStage(view).html(); }

  /** A saved build's step: the same bars, seen and not pressed, its own marked, and how its quant is changed. */
  static savedHtml(view) { return new QuantStage(view, { saved: true }).html(); }

  html() {
    const change = this.saved && StageChange.part(t("quantChange"), this.view, { only: this.alone ? t("quantChangeOne") : "" });
    const parts = [...(this.unread ? [] : [this.linePart(), this.barsPart()]), change].filter(Boolean);
    return this.factsHtml() + (parts.length ? StageParts.cardHtml(parts, 'data-t="machine-build-quant-card"') : "");
  }

  /** The files of the library are not read. */
  get unread() { return this.builder.drawn.rows === null; }

  /** The file a saved build runs, by the path its record keeps — which may name the library as its machine mounts it: of the files here the one
   *  that lies there, else the one the repositories have by that name. A quant's name does not say which file it is. null for a build that names
   *  no file, and for one nobody has. */
  own() {
    const { config: slotConfig, nodes, builder: b } = this.view, file = new QuantFile(b.fileOf({ slotConfig, engineId: nodes.engine.number }));
    if (!file.key) return null;
    return this.files.find(({ entry }) => entry.here && `/${file.place}`.endsWith(`/${entry.file.place}`))
      || this.files.find(({ entry }) => !entry.here && entry.file.key === file.key) || null;
  }

  // ── the row of facts ─────────────────────────────────────────────────────────────────────────────────

  factsHtml() {
    const { shown, name, saved, builder: b } = this;
    const quant = { id: "quant", word: t("machineBuildQuant"), text: name || t(saved ? "pathCellUnsaid" : "engineFactNone"), state: name ? "known" : "none" };
    return StageParts.factsHtml(shown ? this.fileFacts(shown) : [quant, ...(this.lost ? [this.absentFact()] : this.countFacts())],
      { attrs: `data-t="machine-build-quant-facts" data-t-id="${escapeHtml(shown?.entry.key || "")}"`, end: EngineStage.endsHtml(QuantStage.helpHtml(), !saved && name && EngineStage.emptyHtml(b, "quant")) });
  }

  /** How many quants the model has, and how many of its files may be started here. */
  countFacts() {
    const { files, state } = this, here = files.filter(({ entry }) => entry.here), whole = here.filter((file) => file.whole).length;
    const unread = (asked) => { const [key, said] = QuantStage.UNREAD[asked]; return { text: t(key), state: said }; };
    if (this.unread) return [{ id: "here", word: t("quantFactHere"), ...unread("asking") }];
    return [{ id: "model", word: t("quantFactModel"), ...(QuantStage.UNREAD[state] ? unread(state) : { text: files.length ? t("quantCount", { n: files.length }) : "", state: "known" }) },
      { id: "here", word: t("quantFactHere"), ...(whole ? { text: t("modelDiskEngineDataFiles", { n: whole }), state: "known" } : { text: t(here.length ? "quantHereNoWhole" : "quantHereNone"), state: "none" }) }];
  }

  /** What is known of one file: a size, a share nobody knows is not there. */
  fileFacts(file) {
    const { name, prefix, base, entry: { twin }, tone, grade } = file, fact = (id, key, text, more = {}) => ({ id, word: t(key), text, state: "known", ...more });
    return [
      fact("quant", "machineBuildQuant", name, { html: `${prefix && `<span class="launch-quant-prefix">${escapeHtml(prefix)}-</span>`}${escapeHtml(base)}${twin && `<span class="launch-quant-prefix"> · ${escapeHtml(twin)}</span>`}` }),
      fact("size", "machineModelsColSize", file.size), fact("bits", "quantFactBits", file.bits),
      grade ? fact("grade", "quantFactGrade", grade, { html: `<span class="launch-quant-dot is-${tone}" aria-hidden="true"></span>${escapeHtml(grade)}`, tip: file.quality })
        : fact("grade", "quantFactGrade", t("quantGradeNone"), { state: "none", tip: t("quantGradeNoneTip") }),
      fact("share", "quantFactShare", file.share), this.fileFact(file),
    ];
  }

  /** Whether the file is there: its own name, with the sign its bar has, or what is wrong with it. */
  fileFact({ state, lack, entry: { file } }) {
    const wrong = (text) => ({ id: "file", word: t("quantFactFile"), text, tip: LibraryLack.words(lack), tone: "bad", cut: true, state: "known" });
    if (state === "absent") return this.absentFact();
    if (state === "parts") return wrong(LibraryLack.short(lack));
    if (state === "broken") return wrong(t("quantCutShort"));
    const sign = state === "failed" ? "" : `<span class="launch-quant-here" aria-hidden="true">${CaravanIcon.html("done")}</span> `;
    return { id: "file", word: t("quantFactFileHere"), text: file.name, html: `${sign}<bdi class="launch-quant-file">${escapeHtml(file.name)}</bdi>`, cut: true, state: "known" };
  }

  /** A new build is only looking at such a file; a saved one does not start without it. */
  absentFact() {
    const [key, tone] = this.saved ? ["machineModelsNotHere", "bad"] : ["quantRowNotHere", "warn"];
    return { id: "file", word: t("quantFactFile"), text: t(key), tone, cut: true, state: "known" };
  }

  /** What a quant is, on /quants. It opens in this tab, and the launch being built is there when the person comes back (machine-build.js
   *  `rememberReturn`). */
  static helpHtml() {
    const words = escapeHtml(t("quantsHelpLink"));
    return `<a class="stage-link" href="/quants" data-launch-catalog title="${words}" data-t="machine-build-quant-help"><span aria-hidden="true">${CaravanIcon.html("help")}</span> <b>${words}</b></a>`;
  }

  // ── the card ─────────────────────────────────────────────────────────────────────────────────────────

  /** The line over the bars: why nothing can be picked now, the engine's step's own; what the file is; how to choose. null where there is nothing to
   *  say: a saved build is not chosen a file for. */
  linePart() {
    const shut = !this.saved && this.row && EngineStage.shutPart(this.builder), legend = this.legendHtml(), said = this.said(), attrs = 'data-t="machine-build-part" data-t-id="line"';
    if (shut) return { ...shut, beside: shut.beside + legend };
    if (!said) return legend && { attrs, beside: legend };
    const { word = "", state, words, tip = words, press = "" } = said;
    return { word, attrs,
             beside: `<span class="stage-part-cut launch-quant-words" dir="auto" title="${escapeHtml(tip)}" data-t="machine-build-quant-line" data-t-state="${state}">${escapeHtml(words)}</span>${press}${legend}` };
  }

  /** What the line says: its words and their `state`, the name it speaks of (`word`), the whole of it for the hover (`tip`), the press that goes with it. */
  said() {
    const { builder: b, row, shown, name, files, saved } = this, engine = this.view.nodes.engine;
    if (!saved && row && b.barred(row)) return { word: [engine.card?.named.label || engine.number, engine.name].filter(Boolean).join(" · "), state: "blocked", words: t("engineTileBlocked") };
    if (shown) return { word: name, ...this.fileSaid(shown) };
    if (this.lost) return { word: name, state: "absent", words: t(saved ? "quantSaidGoneBare" : "quantRowNotHere") };
    if (saved) return files.length || QuantStage.UNREAD[this.state] ? null : { state: "hint", words: b.noneWords("quant") };
    if (files.length && files.every(({ entry }) => entry.foreign)) return { state: "foreign", words: t("quantFormats", { id: engine.number, formats: OwnLine.formats(row) }), tip: t("quantFormatsTip") };
    return { state: "hint", words: this.hint() };
  }

  /** What is said of one file: why the engine does not take it, what is wrong with it and the press that fetches it; of a whole one that is only looked
   *  at, for it has come since, that it is there to be picked; else what its name means. */
  fileSaid(file) {
    const { state, lack, entry } = file, press = QuantStage.loadHtml(file);
    if (entry.foreign) return { state: "foreign", words: entry.foreign };
    if (state === "absent") return { state, words: t(this.saved ? "quantSaidGone" : "quantSaidAbsent"), press };
    const tip = LibraryLack.words(lack);
    if (file.held) return { state, words: tip };
    if (state === "parts") return { state, words: t("quantSaidParts", { found: String(lack.found), parts: String(lack.parts) }), tip, press };
    if (state === "broken") return { state, words: t("quantSaidCut"), tip, press };
    if (state === "failed") return { state, words: t("quantSaidFailed", { why: LibraryLack.short(lack) }), tip };
    if (this.looks) return { state, words: t("quantSaidHere") };
    return { state, words: file.meaning || t(entry.name === "default" ? "quantSaidUnnamed" : "quantSaidNoGrade") };
  }

  /** How to choose, by what is here. That the model has one file, or that all of them are here, is said only once Hugging Face has answered. */
  hint() {
    const { files, state } = this, one = (lack) => files.find((file) => file.state === lack);
    if (!files.length && !QuantStage.UNREAD[state]) return this.builder.noneWords("quant");
    if (!files.some((file) => file.whole)) {
      const [parts, broken] = [one("parts"), one("broken")];
      return parts ? t("quantHintNoWhole", { quant: parts.name }) : broken ? t("quantHintCut", { quant: broken.name }) : t("quantHintNone");
    }
    if (QuantStage.UNREAD[state] && !one("absent")) return t("quantHintHere");
    return t(!files.every((file) => file.whole) ? "quantHintPick" : files.length > 1 ? "quantHintAll" : "quantHintOne");
  }

  /** «Download»: /hf opened with the files of the quant ticked; nothing is downloaded by itself (issue #268). */
  static loadHtml(file) {
    return file.href && `<a class="ui-btn ui-btn--main launch-quant-load" href="${escapeHtml(file.href)}" data-launch-catalog title="${escapeHtml(t("quantFetchHint", { quant: file.entry.pick }))}" data-t="launch-quant-load">`
      + `<span aria-hidden="true">${CaravanIcon.html("download")}</span> ${escapeHtml(file.fetch)}</a>`;
  }

  /** At the line's right: what the signs of the bars mean, or that Hugging Face has not answered. Said there, it moves no bar. */
  legendHtml() {
    const { files, state, sources } = this, silent = this.builder.quantRow.silent(sources);
    const unread = state === "asking" ? t("quantRowReading") : !silent.length ? "" : silent.length < sources.length ? t("quantRowPartly", { repo: silent.join(", ") }) : t("quantRowUnreachable");
    const sign = (icon, key) => `<span class="is-${icon}"><span aria-hidden="true">${CaravanIcon.html(icon)}</span> ${escapeHtml(t(key))}</span>`;
    const legend = (key, attrs, said) => `<span class="launch-quant-legend" data-t="launch-quant-legend" data-t-state="${key}"${attrs}>${said}</span>`;
    if (unread) return legend(state, ` dir="auto" title="${escapeHtml(unread)}"`, escapeHtml(unread));
    return files.length < 2 ? "" : legend("signs", "", `<span dir="auto">${escapeHtml(t("quantLegendSize"))}</span>${files.every((file) => file.whole) ? "" : ` ${sign("done", "quantRowHere")} ${sign("download", "quantRowDownload")}`}`);
  }

  barsPart() {
    const { builder: b, files, shown, saved } = this;
    if (!files.length || this.alone) return null;
    // A file that is only looked at is marked, and is not said to be picked.
    const stateOf = (card, on) => b.constructor.cardState(card, on && !this.looks);
    return { body: new QuantBars({ files, shown, saved, cards: b.cardRooms(), stage: this.view.key, stateOf }).html(), attrs: 'data-t="machine-build-part" data-t-id="bars"' };
  }
}
