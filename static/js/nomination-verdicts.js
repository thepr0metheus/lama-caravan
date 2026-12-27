// The names are open (#779): each answer with the judges' mean, what each of them gave and why, and what they gave the answers that were spoiled on purpose. The password opens it, and
// it goes with the window.
import { t } from "./i18n.js";
import { escapeHtml as esc } from "./utils.js";
import { NominationJudges } from "./nomination-judges.js";

export class NominationVerdicts {
  /** A mean of 10 fills the bar. */
  static PERCENT = 10;

  constructor(editor) {
    this.editor = editor;
    this.page = editor.page;
    this.id = editor.id;
    this.opened = "";
  }

  get judges() { return this.editor.rows.judges; }

  async show() {
    const told = await this.page.answers.password.open(password => this.editor.post("judges/names",{nomination:this.id,password}),"nomNamesOpens");
    if (!told) return;
    await this.page.load();
    this.told = told;
    this.draw();
  }

  /** The answers to one task, in the order the controller gives the rows over them: by the mean as it is read, and those that read alike by their time. One that lacks a judge the others had has
   *  no mean yet and stands last. */
  answers(task) {
    const { participants, results } = this.page.data;
    const mean = row => row.mean === undefined ? -1 : NominationJudges.shown(row.mean), time = row => row.seconds ?? Number.MAX_VALUE;
    const rows = Object.entries(this.told.tasks[task].answers).filter(([person]) => results[person]?.[task] && participants[person]);
    return rows.map(([person,row]) => ({...row,...results[person][task],said:row.said,key:`${task}/${person}`,name:this.editor.words.person(participants[person])}))
      .sort((a,b) => mean(b) - mean(a) || time(a) - time(b));
  }

  /** The answers spoiled on purpose, each by what was done to it as the agent that wrote it said. One nobody said it of has a number. */
  spoiled(task) {
    const name = (what,n) => what ? `<b dir="auto">${esc(what)}</b>` : `<b>${esc(t("nomSpoiledName",{n}))}</b>`;
    return this.told.tasks[task].spoiled.map((row,at) => ({...row,key:`${task}/spoiled/${at}`,name:name(row.answer?.what,at + 1)}));
  }

  draw() {
    const tasks = Object.keys(this.told.tasks).filter(task => this.answers(task).length), several = tasks.length > 1;
    const list = rows => `<div class="nm-verdicts">${rows.map(row => this.row(row)).join("")}</div>`;
    // Of a task that was taken off since nothing counts any more, and it says so.
    const heading = q => [several && this.editor.rows.question(q),q.removed && t("nomTaskGone")].filter(Boolean).join(" · ");
    const title = said => said && `<h4 dir="auto">${esc(said)}</h4>`;
    const of = (task,rows) => rows.length ? title(heading(this.page.data.tasks[task])) + list(rows) : "";
    const spoiled = tasks.map(task => of(task,this.spoiled(task))).join("");
    const broken = this.told.broken.length ? `<p class="nm-no" dir="auto">${esc(t("nomJudgeBroken",{names:this.told.broken.join(", ")}))}</p>` : "";
    this.editor.show(t("nomNamesTitle",{name:this.editor.words.title(this.page.data.nominations[this.id])}),`<p class="nm-muted" dir="auto">${this.jury(tasks)}</p>${broken}
      ${tasks.map(task => of(task,this.answers(task))).join("")}
      ${spoiled && `<h3>${esc(t("nomSpoiled"))}</h3><p class="nm-muted" dir="auto">${esc(t("nomSpoiledNote"))}</p>${spoiled}`}
      <div class="nm-flex nm-foot">${this.editor.button("close",t("nomDone"),"",'class="nm-main"')}</div>`);
  }

  /** Whose mean it is: one judge by name, several by their number. Nobody's where every model has answered again since: the scores were of the texts before. */
  jury(tasks) {
    const who = new Set(tasks.flatMap(task => this.answers(task)).flatMap(row => row.said).filter(line => line.counts).map(line => this.judges.who(line)));
    if (!who.size) return esc(t("nomNamesAnew"));
    return who.size === 1 ? `${esc(t("nomNamesOne"))} ${[...who][0]}. ${esc(t("nomNamesPass"))}` : esc(`${t("nomNamesMean",{n:who.size})} ${t("nomNamesPass")}`);
  }

  row({ key, name, mean, mark, said, apart, answer }) {
    const open = this.opened === key, { words, rows } = this.editor;
    const points = mean === undefined ? "" : NominationJudges.points(mean);
    const why = line => `<p dir="auto"><b>${this.judges.who(line)}, ${NominationJudges.points(line.score)}:</b> ${esc(line.why ?? t("nomJudgeNoWhy"))}</p>`;
    return `<div class="nm-verdict"><button type="button" data-t="nom-peek" data-do="peek" data-value="${esc(key)}" aria-expanded="${open}">
      <span>${words.symbol(mark)}</span><span>${name}</span>${mean === undefined ? `<small>${esc(t("nomWaits"))}</small>` : rows.flat(mean * NominationVerdicts.PERCENT)}<b class="nm-end">${points}</b><i class="nm-arrow" aria-hidden="true"></i>
      ${this.judges.lines(said.map(line => ({counts:true,...line})),apart)}</button>${open ? `<div class="nm-whys">${said.map(why).join("")}${answer ? this.page.answers.html(answer) : ""}</div>` : ""}</div>`;
  }

  press(action,value) {
    this.opened = this.opened === value ? "" : value;
    const { box } = this.editor, top = box.scrollTop;
    this.draw();
    box.scrollTop = top;
    [...box.querySelectorAll("[data-do=peek]")].find(one => one.dataset.value === value)?.focus({preventScroll:true});
  }
}
