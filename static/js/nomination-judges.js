// What the page says of the judges of a category (#779): how many answers wait for them, how far each of them is, and what each gave once the names are open.
// Until then the controller tells neither a name nor a score, so there is none here to hide.
import { t, errorWords, lang } from "./i18n.js";
import { Counting, Dating } from "./i18n-data.js";
import { escapeHtml as esc } from "./utils.js";

export class NominationJudges {
  constructor(rows) {
    this.rows = rows;
    this.page = rows.page;
    this.told = rows.data.judging ?? {};
  }

  /** What the controller says of category `id`. Nothing there is nothing to say: no answer waits, and nobody judges. */
  of(id) { return this.told.of?.[id] ?? {}; }

  /** The round of `id` whose scores are still shut, judges at work or done. One nobody finished in its day (`void`) is over. */
  round(id) {
    const { round } = this.of(id);
    return ["on","ended"].includes(round?.state) ? round : null;
  }

  /** Whether the names of `id` are open to whoever has the password: not while judges score everything anew. */
  opened(id) { return Boolean(this.of(id).opened) && this.round(id)?.kind !== "again"; }

  /* ---- the words ---- */
  /** A mean as it is read, to one figure after the comma. The controller rounds the means of the rows by the same rule (`JudgesMean`), and one table holds the two:
   *  contract/judges_mean.json. A half goes up, one put together of thirds too, which is a hair under it. */
  static shown(mean) { return Math.round(mean * 10 + 1e-9) / 10; }

  /** The same in the page's figures: whole where nothing stands after the comma, as a score is. */
  static points(n) { return Counting.of(lang).figure(NominationJudges.shown(n)); }

  /** The name of a judge: an agent's, or an account's, which the reader finds as «myself» when it is the reader's own. */
  name(judge) {
    const said = judge.agent ?? judge.name;
    return judge.own && said === this.page.user ? t("nomJudgeSelf") : said;
  }

  /** The model beside the name, as the agent named it. A person has none, and an agent that has not begun has not said yet. */
  model(judge) { return judge.own || judge.model === undefined ? "" : judge.model ?? t("nomJudgeNoModel"); }

  who(judge) {
    const model = this.model(judge);
    return `<b>${esc(this.name(judge))}</b>${model ? ` <span class="nm-muted">${esc(model)}</span>` : ""}`;
  }

  /** Whether judges are at work somewhere: what the page says of them is not what it will be in a minute. */
  get working() { return Object.keys(this.told.of ?? {}).some(id => this.round(id)?.state === "on"); }

  /** How many judges of `id` are done, of those at work. */
  done(id) { return this.round(id)?.done ?? 0; }

  /** The judges of `id` who are still at work: «Finish without the rest» leaves them out. A viewer is told how many judges there are and not who they are. */
  late(id) {
    const { judges } = this.round(id) ?? {};
    return Array.isArray(judges) ? judges.filter(judge => !judge.done && !judge.out) : [];
  }

  /** One phrase for a row that is shut, none where no answer waits. */
  line(id) {
    const round = this.round(id), { waiting } = this.of(id);
    if (round?.state === "ended") return t("nomJudgesDone");
    if (round) return t("nomJudgesAt",{done:round.done,of:Array.isArray(round.judges) ? round.judges.length : round.judges});
    return waiting ? t("nomWait",{n:waiting}) : "";
  }

  /** What else goes with a forgotten password: the work of the judges, and the answers they have not scored. An answer scored before and judged anew keeps
   *  the scores it had. */
  lost() {
    const ids = Object.keys(this.told.of ?? {});
    return [ids.some(id => this.round(id)) && t("nomForgetRound"),ids.some(id => this.of(id).waiting && this.round(id)?.kind !== "again") && t("nomForgetWait")]
      .filter(Boolean);
  }

  /** What an answer came to: the judges' mean where they scored it, else the mark. */
  verdict(answer) {
    if (answer?.mean === undefined) return this.rows.words.mark(answer?.mark);
    return t(answer.mark === "yes" ? "nomJudgedYes" : "nomJudgedNo",{n:NominationJudges.points(answer.mean)});
  }

  /* ---- how it looks ---- */
  button(action, label, id, main = false) { return this.rows.button(action,t(label),id,main ? 'class="nm-main"' : ""); }

  /** Under the summary of the page: the first category that waits, with what is to be done about it. */
  summary() {
    // A file of the answers that does not read is said once, by the answers themselves.
    if (this.told.refused) return this.page.answers.refused() ? "" : `<p class="nm-no" dir="auto" data-t="nom-judges-refused">${esc(errorWords(this.told.refused))}</p>`;
    const row = this.rows.list.rows.find(r => this.line(r.id));
    if (!row) return "";
    return `<p class="nm-flex" data-t="nom-judges-summary"><span><b>${esc(this.rows.words.title(row))}</b> · <span class="nm-warn">${esc(this.line(row.id))}</span></span>
      ${this.next(row.id,"nm-small")}</p>`;
  }

  /** The one press a shut category waits for now, none for whoever may not press it. */
  next(id, kind = "nm-main") {
    const round = this.round(id);
    const [action, label] = round?.state === "ended" ? ["names","nomJudgesOpen"] : round ? [] : ["judge","nomJudgesChoose"];
    return action && this.page.admin && (round || this.of(id).deals?.waiting) ? this.rows.button(action,t(label),id,`class="${kind}"`) : "";
  }

  panel(id) {
    const round = this.round(id), { waiting, lost, round:last } = this.of(id);
    if (round) return this.atWork(id,round);
    const said = [last?.state === "void" && t("nomJudgesVoid"), waiting && `${this.line(id)}. ${t("nomWaitBlind")}`, lost && t("nomWaitLost",{n:lost})];
    return said.some(Boolean) ? this.box(said.filter(Boolean).join(" "),"",this.next(id)) : "";
  }

  /** `said` is a phrase, `more` the lines under it. */
  box(said, more, buttons) {
    return `<div class="nm-court" data-t="nom-judges"><span><span dir="auto">${esc(said)}</span>${more}</span>${buttons && `<span class="nm-flex">${buttons}</span>`}</div>`;
  }

  /** How far each judge is. A viewer is told how many are done, and not who they are. */
  atWork(id, round) {
    const over = round.state === "ended", more = round.kind === "more";
    const shut = over ? t(more ? "nomShutYetMore" : "nomShutYet") : t(more ? "nomShutTillMore" : "nomShutTill");
    const until = over || !round.until ? "" : `<small dir="auto">${esc(t("nomJudgesUntil",{at:Dating.of(lang).moment(round.until)}))}</small>`;
    const far = judge => judge.out ? `<small>${t("nomJudgeOut")}</small>` : `<bdi><b class="${judge.done ? "nm-yes" : ""}">${t("nomRatio",{a:judge.scored,b:round.of})}</b></bdi>`;
    const judges = Array.isArray(round.judges) ? round.judges.map(judge => `<span>${this.who(judge)} ${far(judge)}</span>`).join("") : "";
    const list = judges && `<span class="nm-jury">${judges}</span>`;
    return this.box(`${this.line(id)}. ${shut}`,list + until,over ? this.next(id) : this.page.admin ? this.presses(id,round) : "");
  }

  presses(id, round) {
    const mine = round.judges.some(judge => judge.own && !judge.done && judge.name === this.page.user);
    return `${mine ? this.button("seat","nomJudgesMine",id,true) : ""}${round.done ? this.button("finish","nomJudgesFinish",id) : ""}${this.button("revoke","nomJudgesRevoke",id)}`;
  }

  /** In the menu of a category whose names are open: judge everything anew, or add one more judge to those who did. */
  menu(id) {
    const { deals } = this.of(id);
    if (!deals || this.round(id)) return "";
    return `${deals.more ? this.button("addjudge","nomJudgesAdd",id) : ""}${deals.again ? this.button("rejudge","nomJudgesAnew",id) : ""}`;
  }

  /** Beside the heading of the results: the reasons and the check of the judges, which the password opens. */
  reasons(id) { return this.page.admin && this.opened(id) ? this.rows.button("names",t("nomJudgesSaid"),id,'class="nm-small"') : ""; }

  /** Under a participant: what each judge gave it, the mean over the answers here where there are several. */
  under(r, person) {
    if (r.id === "all") return "";
    const marks = this.page.data.results[person] ?? {};
    const answers = r.scored.map(id => marks[id]).filter(answer => answer?.said);
    const judges = new Map();
    for (const line of answers.flatMap(answer => answer.said).filter(line => line.counts)) {
      const key = JSON.stringify([line.agent,line.model,line.own === true]);
      judges.set(key,[...(judges.get(key) ?? []),line]);
    }
    const mean = lines => lines.reduce((sum,line) => sum + line.score,0) / lines.length;
    const lines = [...judges.values()].map(own => ({...own[0],score:mean(own)}));
    return lines.length ? this.lines(lines,answers.some(answer => answer.apart)) : "";
  }

  /** Under one mark: what each judge gave this answer. */
  scores(answer) { return answer?.said ? this.lines(answer.said,answer.apart) : ""; }

  lines(said, apart) {
    const one = line => `<span>${this.who(line)} <bdi><b>${NominationJudges.points(line.score)}</b></bdi>${line.counts ? "" : ` <small title="${esc(t("nomJudgeOutsideWhy"))}">${t("nomJudgeOutside")}</small>`}</span>`;
    return `<span class="nm-jury" data-t="nom-judges-said">${said.map(one).join("")}${apart ? `<span class="nm-warn">${t("nomJudgesApart")}</span>` : ""}</span>`;
  }
}
