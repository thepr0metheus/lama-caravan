// The strip over the table of engine IDs on /engines (issue #760, the owner's choice of 2026-12-23): a line for each engine that has something to say — builds on an
// old version while a newer one is installed, commands an agent offered for the new version, what came of the last move, old versions no build stands on, what was
// deleted — with its buttons beside it. A line says one thing at a time (EngineAges `kind`), stands by the engine's name and stays in its place when a press changes
// its words. What it moves and deletes is asked in the two windows it opens; a press on «Put back» or «✕» is written at once. The page starts, stops and installs
// nothing here. For an administrator only: the others have nothing to press. It is drawn with the block of the engine IDs, and in its place by itself where only
// it changed.
import { EngineAges } from "./engine-ages.js";
import { EngineMoveWindow } from "./engine-move-window.js";
import { EngineMovesWords } from "./engine-moves-words.js";
import { EngineRemoveWindow } from "./engine-remove-window.js";
import { lang, t } from "./i18n.js";
import { Counting } from "./i18n-data.js";
import { IsolatedWords } from "./isolated-words.js";
import { Button, Icon } from "./ui-parts.js";
import { escapeHtml } from "./utils.js";

export class EngineMovesView {
  /** `moves`: EngineMoves; `ids`: EngineIds, whose commands and machines the windows name; `focus`: the page's PageFocus; `engineName`: an engine's id → its
   *  name; `openOffers`: the window of an engine ID's offers. */
  constructor(moves, { doc, focus, ids, engineName, openOffers }) {
    Object.assign(this, { moves, doc, focus, engineName, openOffers });
    this.words = new EngineMovesWords({ engineName });
    const needs = { doc, moves, ids, words: this.words, closed: (engine) => this.land(engine) };
    this.moving = new EngineMoveWindow(needs);
    this.removing = new EngineRemoveWindow(needs);
    this.drawn = "";
  }

  /** The strip, drawn with the block. Its place stands there empty too: a line that comes later is written into it. */
  html() {
    this.drawn = this.linesHtml();
    return `<div class="engine-moves" data-engine-moves data-t="engine-moves" role="group" aria-label="${escapeHtml(t("engineMovesStrip"))}">${this.drawn}</div>`;
  }

  linesHtml() {
    const name = (ages) => this.engineName(ages.engine), said = this.moves.answers.get("");
    const lines = [...this.moves.engines].sort((a, b) => name(a).localeCompare(name(b), lang)).map((ages) => this.lineHtml(ages)).join("");
    const failed = this.moves.error ? t("engineMovesUnread", { why: this.words.why(this.moves.error) }) : said?.error ? this.words.why(said.error) : "";
    return `${failed ? `<p class="engine-moves-unread" role="alert" dir="auto" data-t="engine-moves-unread">${escapeHtml(failed)}</p>` : ""}${lines}`;
  }

  /** What was put away, in the head of the block: a press shows it again. */
  hiddenHtml() {
    const n = this.moves.engines.filter((one) => one.covered).length;
    const show = n ? new Button({ kind: "quiet", text: t("engineMovesHidden", { n: Counting.of(lang).figure(n) }), disabled: this.moves.busy,
      attrs: 'data-engine-moves-act="hidden" data-engine-moves-engine="" data-engines-focus="engine-moves-hidden:" data-t="engine-moves-hidden"' }).html() : "";
    return `<span data-engine-moves-hidden>${show}</span>`;
  }

  /** The strip drawn in its place where it says another thing by now. */
  paint() {
    const home = this.doc.querySelector?.("[data-engine-moves]"), hidden = this.doc.querySelector?.("[data-engine-moves-hidden]");
    if (!home || this.linesHtml() === this.drawn) { this.follow(); return; }
    const key = this.focus.take();
    home.outerHTML = this.html(); hidden.outerHTML = this.hiddenHtml();
    this.focus.give(key); this.settle(key);
  }

  /** The open window stands on the answer the strip is drawn by. */
  follow() { this.moving.follow(); this.removing.follow(); }

  /** After a drawing, by the page or by the strip itself. Where it took the pressed button away the keyboard comes to the line that says what came of the press. */
  settle(key) {
    this.follow();
    const [, engine] = /^engine-moves-\w+:(.*)$/.exec(key || "") || [];
    if (engine !== undefined) this.land(engine);
  }

  land(engine) {
    if (!this.focus.lost()) return;
    const line = this.doc.querySelector?.(`[data-engine-moves-line="${CSS.escape(engine)}"]`) || this.doc.querySelector?.("[data-engine-moves-line]")
      || this.doc.querySelector?.('[data-engine-ids-act="fold"]');
    line?.focus?.();
  }

  // ── a line
  lineHtml(ages) {
    if (!ages.kind) return "";
    const { tone, says, acts } = this.said(ages), engine = escapeHtml(ages.engine), shut = this.moves.busy || !!ages.going;
    const button = ([act, kind, text]) => new Button({ kind, text, disabled: shut, attrs: this.actAttrs(act, engine) }).html();
    const away = t(tone === "warn" ? "engineMovesHide" : "engineMovesClose");
    return `<div class="engine-moves-line is-${tone}" tabindex="-1" data-engine-moves-line="${engine}" data-engines-focus="engine-moves-line:${engine}" data-t="engine-moves-line"`
      + ` data-t-id="${engine}" data-t-state="${ages.going ? "removing" : ages.kind}" data-t-tone="${tone}">`
      + `<div class="engine-moves-say"><p class="engine-moves-words" dir="auto"${this.reasons(ages)}>${tone === "good" && !ages.going ? `${Icon.svg("done", 14)} ` : ""}${says.join(escapeHtml(t("engineMovesStop")))}</p>`
      + `<div class="engine-moves-acts">${acts.filter(Boolean).map(button).join("")}</div>${this.answerHtml(ages)}</div>`
      + `${new Button({ kind: "icon", icon: "close", label: away, title: away, disabled: shut, attrs: this.actAttrs(tone === "warn" ? "hide" : "close", engine) }).html()}</div>`;
  }

  actAttrs(act, engine) {
    return `data-engine-moves-act="${act}" data-engine-moves-engine="${engine}" data-engines-focus="engine-moves-${act}:${engine}" data-t="engine-moves-act" data-t-id="${engine}:${act}"`;
  }

  /** What the last press was answered with: the line stands as it was, and says why. */
  answerHtml(ages) {
    const answer = this.moves.answers.get(ages.engine);
    if (!answer?.stands(ages)) return "";
    const says = answer.error ? [escapeHtml(this.words.why(answer.error))]
      : answer.skipped.map((one) => IsolatedWords.html("engineMovesNamed", { names: EngineMovesWords.build(ages, one), why: this.words.why(one.why) }));
    return `<p class="engine-moves-answer" role="alert" dir="auto" data-t="engine-moves-answer" data-t-id="${escapeHtml(ages.engine)}">${says.join("<br>")}</p>`;
  }

  /** Why the builds that did not start did not, for the one who holds the mouse over their names: the machine's page says it whole. */
  reasons(ages) {
    const failed = ages.kind === "failed" ? ages.moved.failed : [];
    const said = failed.map((build) => IsolatedWords.text("engineMovesNamed", { names: EngineMovesWords.build(ages, build), why: this.words.why(build.why) }));
    return said.length ? ` title="${escapeHtml(said.join("\n"))}"` : "";
  }

  /** What the line of an engine says and offers: `says` — its sentences as markup, `acts` — `[act, look, words]` of its buttons. */
  said(ages) {
    const say = (key, words, vars) => IsolatedWords.html(key, words, vars), { kind, going, stuck, done } = ages;
    const line = this[{ failed: "failed", moved: "moved", offers: "older", move: "older", old: "free", removed: "removed" }[kind]](ages, this.engineName(ages.engine), say);
    // While a version goes the line says that and nothing else: what is said next depends on how it ends.
    if (going) return { ...line, says: [say("engineMovesRemoving", { engine: this.engineName(ages.engine), version: ages.short(going.version) })] };
    const short = (versions) => versions.map((one) => ages.short(one.version)), says = [...line.says];
    if (done.length && kind !== "removed") says.push(say("engineMovesGone", { versions: short(done) }, { v: done.length }));
    if (kind === "offers") says.push(say("engineIdsOffered", {}, { n: EngineAges.target(ages.newest).offers }));
    if (!stuck.length) return { ...line, says };
    // Versions that stay for one reason are named together.
    const reasons = Map.groupBy(stuck, (one) => (one.state === "stopped" ? t("engineMovesStopped") : this.words.why(one.why)));
    for (const [why, versions] of reasons) says.push(say("engineMovesUnremoved", { versions: short(versions), why }, { v: versions.length }));
    return { tone: "bad", says, acts: [["retry", "main", t("trainRetry")], ...line.acts.map((act) => act && [act[0], act[1] === "main" ? "plain" : act[1], act[2]])] };
  }

  /** Builds of the last move did not start on the version: they go back, and the old version is not offered to be deleted. */
  failed(ages, engine, say) {
    const { to, builds, started, failed, back } = ages.moved, figure = (list) => Counting.of(lang).figure(list.length);
    const ends = failed.filter((build) => build.back), one = failed.length === 1;
    return { tone: "bad",
      says: [say("engineMovesStarted", { engine, to: ages.short(to), started: figure(started), all: figure(builds) }),
             say(one ? "engineMovesFailedOne" : "engineMovesFailedMany", { names: EngineMovesWords.builds(ages, failed) }), ...this.others(ages, say)],
      acts: [ends.length && ["failed", "main", one ? IsolatedWords.text("engineMovesBackOne", { version: ages.short(ends[0].from.version) }) : t("engineMovesBackThem")],
             back.length > ends.length && ["back", "plain", back.length < builds.length ? t("engineMovesBackSome", { n: back.length }) : t("engineMovesBackAll")]] };
  }

  moved(ages, engine, say) {
    const { to, builds, started, back, rest } = ages.moved, figure = (n) => Counting.of(lang).figure(n);
    const says = [say("engineMovesDone", { engine, to: ages.short(to), started: figure(started.length), all: figure(builds.length) }, { n: builds.length })];
    if (rest.length) says.push(say("engineMovesRest", { versions: this.versionsOf(ages, rest), n: figure(rest.length) }));
    return { tone: "good", says: [...says, ...this.others(ages, say)],
      acts: [back.length && ["back", "plain", back.length < builds.length ? t("engineMovesBackSome", { n: back.length }) : t("engineMovesBack")],
             rest.length && ages.newest && ["rest", "plain", t("engineMovesOpenRest")], this.removal(ages)] };
  }

  /** The builds of the last move the line does not count, or cannot put back, by name. */
  others(ages, say) {
    const { elsewhere, held } = ages.moved, says = [];
    if (elsewhere.length) says.push(say("engineMovesElsewhere", { names: EngineMovesWords.builds(ages, elsewhere) }));
    const reasons = Map.groupBy(held, (build) => this.words.why(build.held));
    for (const [why, builds] of reasons) says.push(say("engineMovesNamed", { names: EngineMovesWords.builds(ages, builds), why }));
    return says;
  }

  /** Builds on old versions while a newer one is installed. An agent's commands for the new version are taken before the builds go there. */
  older(ages, engine, say) {
    const older = ages.older(), versions = this.versionsOf(ages, older);
    return { tone: "warn", says: [say("engineMovesOlder", { engine, versions, newest: ages.short(ages.newest.version) }, { n: older.length, v: versions.length })],
      acts: ages.kind === "offers" ? [["offers", "main", t("engineIdsOffersTake")]] : [["open", "main", t("engineMovesOpen")], this.removal(ages)] };
  }

  /** Old versions no build stands on. */
  free(ages, engine, say) {
    const { free } = ages, bytes = EngineAges.bytes(free), words = { engine, versions: free.map((one) => ages.short(one.version)) }, vars = { v: free.length };
    return { tone: "warn", acts: [this.removal(ages)],
      says: [bytes ? say("engineMovesFree", { ...words, size: EngineMovesWords.size(bytes) }, vars) : say("engineMovesFreeUnsized", words, vars)] };
  }

  /** What was deleted. Nothing of it where the machine kept them all: then the line says why. */
  removed(ages, engine, say) {
    const { done } = ages, bytes = done.reduce((sum, one) => sum + one.bytes, 0), words = { engine, versions: done.map((one) => ages.short(one.version)) }, vars = { v: done.length };
    const says = !done.length ? [`<bdi>${escapeHtml(engine)}</bdi>`]
      : [bytes ? say("engineMovesRemoved", { ...words, size: EngineMovesWords.size(bytes) }, vars) : say("engineMovesRemovedUnsized", words, vars)];
    return { tone: "good", acts: [], says };
  }

  removal(ages) { return ages.removable && ["remove", "danger", t("engineMovesRemove")]; }

  /** The versions `builds` stand on, the newest first, as the line says them. */
  versionsOf(ages, builds) {
    return ages.versions.filter((one) => builds.some((build) => build.version === one.version)).map((one) => ages.short(one.version));
  }

  // ── a press
  clicked(target) {
    const press = target?.closest?.("[data-engine-moves-act]");
    if (!press) return false;
    // The answer that came since the strip was drawn may say another thing: the person sees it before anything is written by it.
    if (this.moves.admin() && this.linesHtml() !== this.drawn) this.paint();
    else if (this.moves.admin()) this.act(press.dataset.engineMovesAct, press.dataset.engineMovesEngine);
    return true;
  }

  act(act, engine) {
    const { moves } = this, ages = moves.of(engine), cells = (builds) => builds.map((build) => build.cellId);
    if (act === "hidden") void moves.showHidden();
    else if (act === "open") void this.moving.open(engine);
    else if (act === "rest") void this.moving.open(engine, ages.moved.to);
    else if (act === "offers") void this.openOffers(EngineAges.target(ages.newest).number);
    else if (act === "back") void moves.back(engine, cells(ages.moved.back));
    else if (act === "failed") void moves.back(engine, cells(ages.moved.failed.filter((build) => build.back)));
    else if (act === "remove") this.removing.open(engine);
    else if (act === "retry") void moves.retry(engine);
    else if (act === "hide") void moves.hide(engine);
    else if (act === "close") void moves.close(engine);
  }
}
