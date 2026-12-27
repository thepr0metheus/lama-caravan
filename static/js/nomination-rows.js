import { t } from "./i18n.js";
import { CaravanIcon } from "./caravan-icons.js";
import { escapeHtml as esc } from "./utils.js";
import { NominationCheck } from "./nomination-check.js";
import { NominationEmoji } from "./nomination-emoji.js";
import { NominationJudges } from "./nomination-judges.js";
import { NominationList } from "./nomination-list.js";
import { NominationMark } from "./nomination-mark.js";
import { NominationWords } from "./nomination-words.js";

const filters = { all:"nomEveryone", plain:"nomPlain", repeat:"nomRepeated", pairs:"nomPairs" };
/** The last change of a row by its kind: the part it belongs to, none for one of the category itself, and its words as it was made, taken back, and brought back again.
 *  What nobody can take back has the first of them alone. `whose`: results say besides whose they are. */
const kinds = {
  save:{ words:["nomSaved","nomUndoneSave","nomRedoneSave"] },
  tasks:{ part:"tasks", words:["nomChanges","nomUndoneTasks","nomRedoneTasks"] },
  delete:{ part:"tasks", words:["nomChanges"] },
  results:{ part:"results", words:["nomRecorded","nomUndoneResults","nomRedoneResults"], whose:true },
  judged:{ part:"results", words:["nomJudgedNews"] },
  unanswered:{ part:"results", words:["nomUnansweredNews"] },
};
/** The change an undo speaks of is one of the last 200 no more: nobody knows what it was. */
const forgotten = { words:["","nomUndoneEarlier","nomRedoneEarlier"] };

export class NominationRows {
  constructor(page) {
    this.page = page;
    this.data = page.data;
    this.list = new NominationList(page.data, page.mode, page.part === "tasks" && page.task, page.rows?.list);
    this.words = new NominationWords(page.engines);
    this.judges = new NominationJudges(this);
    this.check = new NominationCheck(this);
  }

  button(action, label, value = "", attributes = "") {
    return `<button type="button" data-t="nom-${action}" data-do="${action}" data-value="${esc(value)}" ${attributes}>${esc(label)}</button>`;
  }

  html() {
    const { list, page } = this;
    const modes = Object.entries(filters).map(([mode, key]) =>
      this.button("filter", t(key), mode, `aria-pressed="${page.mode === mode}"`)).join("");
    const engines = [...new Set(list.stale.map(id => this.words.engine(this.data.participants[id])))];
    const checked = t("nomChecked", { n:list.tried.length, total:list.people.length });
    const old = list.stale.length ? " · " + t("nomOld", { n:list.stale.length, engines:engines.join(", ") }) : "";
    const empty = !Object.keys(this.data.tasks).length && !Object.keys(this.data.participants).length;
    return `<div class="nm-flex nm-toolbar"><div class="nm-flex">${modes}</div>${this.actions()}</div>
      ${this.check.bar()}
      <p class="nm-muted" data-t="nom-summary">${esc(empty ? t("nomStart") : checked + old)} ${this.check.again()}</p>${this.judges.summary()}${page.answers.refused()}
      ${list.rows.map(r => this.row(r)).join("")}
      ${list.omitted ? `<p class="nm-muted">${t("nomOmitted", {n:list.omitted})}</p>` : ""}
      ${this.hidden()}`;
  }

  actions() {
    return this.page.admin ? `<div class="nm-flex">${this.button("people",t("nomPeople"))}${this.button("create",t("nomCreate"))}${this.check.start()}</div>` : "";
  }

  hidden() {
    if (!this.list.hidden.length) return "";
    return `<h3>${t("nomHidden")}</h3>${this.list.hidden.map(n => `<p class="nm-flex">${esc(this.words.title(n))}
      ${this.page.admin ? this.button("show",t("nomShow"),n.id) : ""}</p>`).join("")}`;
  }

  menu(r) {
    if (!this.page.admin) return "";
    const hide = this.button("hide",t("nomHide"),r.id);
    const choices = r.id === "all" ? hide : this.button("edit",t("nomEdit"),r.id) + this.judges.menu(r.id) + hide
      + this.button("confirm",t("nomConfirm"),r.id,'class="nm-danger"');
    return `<details class="nm-menu"><summary aria-label="${t("nomMenu")}" data-t="nom-more">${CaravanIcon.html("more")}</summary>
      <div>${choices}</div></details>`;
  }

  taskTools(r,empty = false) {
    if (!this.page.admin || r.id === "all") return "";
    return `<div class="nm-flex">${this.button("ask",t("nomAsk"),r.id,empty ? 'class="nm-main"' : "")}${this.button("addTask", t(empty ? "nomEnter" : "nomAddTask"),r.id)}</div>`;
  }

  /** The change that `c` speaks of, and how it stands: 0 as it was made, 1 taken back, 2 brought back. An undo speaks of the one it took back, and an undo of an undo of
   *  what came back. `made` is none where it is forgotten by now. */
  undone(c) {
    let made = c, turn = 0;
    for (let i = 0; made?.action === "undo" && i < this.data.changes.length; i++) {
      turn = turn === 1 ? 2 : 1;
      made = this.data.changes.find(entry => entry.id === made.undone);
    }
    return { made, turn };
  }

  /** The last change of the row. `place` is where on the row it is asked for: a part, or "" over the two. It stands with what it changed, and says itself anywhere in a row
   *  that has no parts. */
  history(r, place) {
    const c = r.last;
    if (!c) return "";
    const { made, turn } = this.undone(c), { part = "", words, whose } = kinds[made?.action] ?? forgotten;
    if (place !== undefined && place !== part) return "";
    // The numbers are those of the change itself: an undo has them the other way round, and tells of no marks.
    const summary = t(words[turn],{ a:made?.added, b:made?.removed, n:made?.count }) + (whose ? " · " + this.whose(made) : "");
    const undo = words.length > 1 && this.page.admin ? this.button("undo",t(turn === 1 ? "nomShow" : "nomUndo"),c.id) : "";
    return `<div class="nm-note nm-between nm-history"><span>${this.words.signed(c)} · <bdi>${esc(summary)}</bdi></span>${undo}</div>`;
  }

  /** Whose results a change recorded: one participant's by its name, and several by their number. A check from before the caravan counted them (#779) has the number of the
   *  marks alone, which is that of neither the participants nor the tasks. */
  whose({ participant, people, tasks, count }) {
    if (participant) return t("nomOfOne",{ name:this.data.participants[participant]?.name || t("nomParticipant"), n:count });
    return people ? t("nomOfSeveral",{ p:people, n:tasks }) : t("nomOfAll",{ n:count });
  }

  /** What is done with the task itself. It is taken off in its own category: the overall row has no list of the removed to bring it back from. */
  taskAction(q) {
    if (!this.page.admin || this.page.open === "all") return "";
    if (!q.removed) return this.button("remove",t("nomRemove"),q.id);
    return `<div class="nm-flex">${this.button("restore",t("nomShow"),q.id)}${this.button("forget",t("nomConfirm"),q.id)}</div>`;
  }

  /** The head is no button: the one named by the category lies over all of it, and the number of the tasks lies over that one. */
  row(r) {
    const open = this.page.open === r.id, pairs = this.page.mode === "pairs";
    const total = [t("nomTaskTotal",{n:r.total}),r.fresh && t("nomFresh",{n:r.fresh})].filter(Boolean).join(" ");
    const wait = this.judges.line(r.id);
    const count = wait && r.best ? `<span class="nm-warn">${esc(wait)}</span>` : wait ? "" : r.tested.length ? t("nomPassed",{a:r.passed,b:r.tested.length})
      : this.hasTasks(r) ? t(r.waits ? "nomWaits" : "nomUntested") : r.external.length ? t("nomExternalRow") : "";
    return `<section class="nm-row" data-t="nom-row" data-t-id="${esc(r.id)}">
      <div class="nm-head">
      <span class="nm-name">${NominationEmoji.html(r,this.words.title(r),this.page.admin)}<span><button type="button" data-t="nom-open" data-do="open" data-value="${esc(r.id)}" aria-expanded="${open}">${esc(this.words.title(r))}</button><small>${this.hasTasks(r) ? this.button("tasks",total,r.id) : t("nomNoTasks")}</small></span></span>
      ${pairs ? this.pairSummary(r) : this.leader(r) + `<small class="nm-end" data-t="nom-passed">${count}</small>`}
      <i class="nm-arrow" aria-hidden="true"></i></div>
      ${open ? this.detail(r) : ""}</section>`;
  }

  hasTasks(r) { return r.total + r.fresh > 0; }

  leader(r) {
    const { words:w, data:d } = this;
    if (r.best) {
      const s = r.best, p = d.participants[s.participant];
      const many = this.list.people.some(other => other.name === p.name && other.engine !== p.engine);
      return `<span class="nm-lead" data-t="nom-best"><span>${w.person(p, many ? w.engine(p) : "")}
        ${r.same ? `<small class="nm-more" title="${t(s.mean === undefined ? "nomSlower" : "nomSlowerJudged")}">${t("nomMore",{n:r.same})}</small>` : ""}</span>
        <span>${w.symbol(s.state)} ${w.result(s)}</span>${this.strip(r,s,false)}</span>`;
    }
    const first = r.external[0];
    if (!r.total && !r.fresh && first) return `<span class="nm-lead"><b>${esc(d.participants[first.id].name)}</b>
      <span>${w.points(first.number)}</span>${this.flat(first.number)}</span>`;
    const wait = this.judges.line(r.id);
    if (wait) return `<span class="nm-warn" data-t="nom-waits">${esc(wait)}</span>`;
    return `<span class="nm-muted">${r.site?.loading ? t("nomLoading") : r.total || r.fresh ? "" : t(this.page.unidentified.explains(r) ? "nomMarksLater" : "nomNoData")}</span>`;
  }

  flat(number) {
    return `<span class="nm-flat"><span style="width:${Math.max(0,Math.min(number,100))}%"></span></span>`;
  }

  strip(r, s, active) {
    const marks = this.data.results[s.participant] || {};
    const pieces = r.scored.map(id => {
      const mark = marks[id]?.mark || "skip";
      if (!active) return `<i class="nm-tick nm-${mark}"></i>`;
      const title = this.question(this.data.tasks[id]) + " · " + this.judges.verdict(marks[id]);
      const key = s.participant + "/" + id;
      return this.button("mark", "", key, `aria-label="${esc(title)}" title="${esc(title)}" class="nm-tick nm-${mark}" aria-pressed="${this.page.mark === key}"`);
    }).join("");
    return active ? `<span class="nm-strip nm-active">${pieces}</span>`
      : `<span class="nm-compact" data-count="${r.total}"><span class="nm-strip">${pieces}</span>${this.flat(100 * s.solved / r.total)}</span>`;
  }

  /** What the loop changed: by the tasks solved, and where those are as many by the judges' mean over the tasks they scored both in. So the rows go too. Where both have answered
   *  and the judges have not scored it yet, there is nothing to compare so far. */
  delta(r, pair) {
    const [plain, repeated] = [pair.plain,pair.repeated].map(id => this.data.results[id] ?? {});
    if (pair.delta == null && r.scored.some(id => [plain,repeated].every(marks => (marks[id]?.mark ?? "skip") !== "skip"))) return `<small>${this.words.state("wait")}</small>`;
    const both = r.check === "judges" ? r.scored.filter(id => plain[id]?.mean !== undefined && repeated[id]?.mean !== undefined) : [];
    const mean = marks => NominationJudges.shown(both.reduce((sum,id) => sum + marks[id].mean,0) / both.length);
    return this.words.delta(pair,both.length ? NominationJudges.shown(mean(repeated) - mean(plain)) : 0);
  }

  pairSummary(r) {
    return `<span class="nm-flex nm-deltas">${r.pairs.map(pair =>
      `<span>${esc(this.data.participants[pair.plain].name)} ${this.delta(r,pair)}</span>`).join("") || t("nomNoPairs")}</span>`;
  }

  detail(r) {
    const threshold = [r.total && t("nomThreshold", { a:r.need,b:r.total }), r.check === "judges" && t("nomJudgesPass")].filter(Boolean).join(" ");
    return `<div class="nm-detail" data-t="nom-detail"><div class="nm-between">
      <span>${esc(this.words.meaning(r))} <span class="nm-muted">${threshold}</span></span><div class="nm-flex">${this.check.category(r.id)}${this.menu(r)}</div></div>
      ${this.hasTasks(r) ? this.history(r,"") + this.judges.panel(r.id) + this.parts(r) : this.judges.panel(r.id) + this.empty(r) + this.site(r)}</div>`;
  }

  /** The two parts of a row with tasks, one of them on the page: who solved what, and the tasks. Beside the two buttons stands what is done with the part that is open. */
  parts(r) {
    const { part, mode } = this.page, pairs = mode === "pairs", tasks = part === "tasks";
    const button = (key, label, n) => this.button("part",`${t(label)} · ${n}`,key,`aria-pressed="${part === key}"`);
    const tools = tasks ? this.taskTools(r) : pairs ? "" : this.judges.reasons(r.id);
    return `<div class="nm-between nm-parts"><div class="nm-flex">${pairs ? button("results","nomPairs",r.pairs.length) : button("results","nomResults",r.tested.length)}
      ${button("tasks","nomTasks",r.total + r.fresh)}</div>${tools}</div>
      ${this.history(r,part)}${tasks ? this.tasks(r) : (pairs ? this.pairs(r) : this.scores(r)) + this.site(r)}`;
  }

  scores(r) {
    const names = r.untested.map(s => this.data.participants[s.participant]);
    const untested = names.length ? `<p class="nm-muted">${t("nomUntested")} · ${names.map(p => this.check.untested(p,r.id)).join("　")}</p>` : "";
    if (!r.tested.length) return untested || `<p class="nm-muted">${t("nomNoMarks")}</p>`;
    const versions = new Map(), none = r.tested.some(s => s.place) ? NominationMark.NO_PLACE : "";
    const rows = r.tested.map(s => this.score(r,s,versions,s.place ? NominationMark.place(s.place) : none)).join("");
    const notes = [...versions.values()].map(({engine,now,old}) =>
      t("nomStaleNote",{engine,now,old:this.joinVersions(old)}));
    return `<div class="nm-score nm-label"><span>${t("nomParticipant")}</span><span>${t("nomSequence")}</span>
      <span>${t("nomSolved")}</span><span class="nm-end">${t("nomTime")}</span></div>
      ${rows}<small>${esc([...notes,t("nomAverage")].join(" "))}</small>${untested}`;
  }

  joinVersions(old) {
    const values = [...old].sort();
    return values.length < 2 ? values[0] : t("nomAnd",{first:values.slice(0,-1).join(", "),last:values.at(-1)});
  }

  stale(r,p,versions) {
    const engine = this.words.engine(p), now = p.version, marks = this.data.results[p.id];
    const old = new Set(p.kept?.old ?? r.scored.map(id => marks[id]).filter(m => m?.mark !== "skip" && m?.version && m.version !== now)
      .map(m => m.version));
    if (versions) {
      const key = JSON.stringify([p.engine,now]);
      if (!versions.has(key)) versions.set(key,{engine,now,old:new Set()});
      for (const version of old) versions.get(key).old.add(version);
    }
    const title = t("nomStaleTip",{engine,now,old:this.joinVersions(old)});
    return ` · <em class="nm-stale" title="${esc(title)}">${t("nomStale")}</em>`;
  }

  /** `place`: its place among all, as the controller gives it: a filter leaves out rows and counts nothing anew. */
  score(r,s,versions,place) {
    const w = this.words, p = this.data.participants[s.participant];
    return `<div class="nm-score" data-t="nom-score" data-t-id="${esc(p.id)}">
      ${w.person(p,w.facts(p),place)}${this.strip(r,s,true)}
      <span>${w.symbol(s.state)} <b>${w.result(s)}</b>
      <small>${w.state(s.state)}${s.stale ? this.stale(r,p,versions) : ""}</small></span>
      <span class="nm-end">${w.time(s.seconds)}</span>${this.judges.under(r,p.id)}</div>${this.mark(r,p)}`;
  }

  mark(r,p) {
    const [person, id] = this.page.mark.split("/");
    if (p.id !== person || !r.scored.includes(id)) return "";
    const answer = this.data.results[person]?.[id], pending = answer?.mark === "pending";
    const info = [this.question(this.data.tasks[id]), pending ? t("nomShutJudges") : this.judges.verdict(answer), this.words.time(answer?.seconds)].filter(Boolean);
    const text = pending ? "" : this.page.answers.one(person,id);
    return `<div class="nm-note" data-t="nom-mark-detail"><div class="nm-between"><span>${esc(info.join(" · "))}</span>
      ${this.button("dismiss","×","",`aria-label="${t("close")}"`)}</div>${this.judges.scores(answer)}${text}</div>`;
  }

  pairs(r) {
    return `${r.pairs.map(pair => {
      const p = this.data.participants[pair.plain];
      return `<div class="nm-pair"><div class="nm-between">${this.words.person(p,this.words.facts(p))}
        ${this.delta(r,pair)}</div>
        ${[pair.plain,pair.repeated].map(id => {
          const s = r.scores.find(one => one.participant === id);
          return `<div class="nm-duo">${this.words.badge(this.data.participants[id],true)}
            ${this.strip(r,s,true)}<span>${s.asked ? this.words.result(s) : this.words.state(s.state)}</span></div>${this.mark(r,this.data.participants[id])}`;
        }).join("")}</div>`;
    }).join("") || t("nomNoPairs")}`;
  }

  question(q) { return q.title || [...q.text].slice(0,100).join(""); }

  /** The tasks of the row. The overall one has none of its own, and lists every category's under its name. */
  tasks(r) {
    const list = tasks => tasks.map((q,i) => this.task(q,i)).join("");
    return `${r.fresh ? `<p class="nm-muted">${t("nomWaiting")}</p>` : ""}${r.id === "all"
      ? this.list.all().map(({n,tasks}) => `<h3>${esc(this.words.title(n))} · ${tasks.length}</h3>${list(tasks)}`).join("")
      : list(this.list.live(r.id)) + this.removed(r)}`;
  }

  /** A category with no tasks: what makes some, and what was taken off. */
  empty(r) {
    if (r.id === "all") return this.history(r);
    return `<div class="nm-between"><p>${t(r.site ? "nomOnlyExternal" : "nomEmpty")}</p>${this.taskTools(r,true)}</div>${this.history(r)}${this.removed(r)}`;
  }

  removed(r) {
    const removed = this.list.tasks(r.id).filter(q => q.removed);
    return removed.length ? `<h4>${t("nomRemoved")}</h4>${removed.map(q => `<div class="nm-between">${esc(this.question(q))}${this.taskAction(q)}</div>`).join("")}` : "";
  }

  task(q,i) {
    const easy = this.list.isEasy(q);
    const result = q.fresh ? t("nomNewTask") : [q.asked && t("nomDid",{a:q.solved,b:q.asked}), q.waiting && t("nomWaits")].filter(Boolean).join(" · ");
    const key = q.answer ? ["nomExpected",q.answer] : ["nomRule",q.rule];
    const open = this.page.task === q.id;
    const wrong = this.list.people.filter(p => ["no","timeout","format"].includes(this.data.results[p.id]?.[q.id]?.mark));
    return `<div class="nm-question"><button data-do="task" data-value="${esc(q.id)}" aria-expanded="${open}" data-t="nom-task">
      <span>${i+1}</span><span>${esc(this.question(q))}</span><small>${easy ? t("nomEasy") + " · " : ""}${result}</small>
      <i class="nm-arrow"></i></button>${open ? `<div class="nm-note"><p>${esc(q.text)}</p>
      ${key[1] ? `<p>${t(key[0])} · ${esc(key[1])}</p>` : `<p class="nm-warn">${t("nomNoKey")}</p>`}
      ${this.unsolved(q,wrong)}
      <div class="nm-between"><small>${this.words.signed(q)}</small>${this.check.start(q.id)}${this.taskAction(q)}</div></div>` : ""}</div>`;
  }

  /** Who did not solve it. An answer that is kept is shut until the password opens it, and one button opens them all: not while a round of judging holds them closed. */
  unsolved(q,people) {
    if (!people.length) return "";
    const { answers } = this.page;
    const shut = p => answers.kept(p.id,q.id) && !answers.open(p.id,q.id);
    const lines = people.map(p => {
      const text = answers.open(p.id,q.id), { mark } = this.data.results[p.id][q.id];
      return `<div class="nm-unsolved"><span>${this.words.person(p)} · <span class="nm-muted">${
        esc(mark === "no" && shut(p) && !q.rule ? t("nomShut") : this.judges.verdict(this.data.results[p.id][q.id]))}</span></span>${text ? answers.html(text) : ""}</div>`;
    });
    return `<h5>${esc(t("nomUnsolved"))}</h5>${lines.join("")}${answers.shut(q.id) || (people.some(shut) ? answers.button("nomShowAnswers",q.id) : "")}`;
  }

  site(r) {
    const w = this.words, site = r.site;
    if (!site) return "";
    const error = site.error === "missing_column" ? "nomColumn" : site.error === "missing_baseline" ? "nomBaseline" : "nomFailed";
    const label = [w.source(r),site.at && w.date(site.at),site.loading && t("nomLoading"),site.error && t(error)].filter(Boolean);
    const note = this.words.scale(r);
    return `<h3>${t("nomExternal")} <small>${esc(label.join(" · "))}</small></h3>${this.page.unidentified.html()}
      ${r.external.map(({id,number,rating}) => `<div class="nm-site" data-t="nom-site">
        <span>${esc(this.data.participants[id].name)}</span>${this.flat(number)}
        <b>${w.points(number)}${rating == null ? "" : ` (${w.points(rating)})`}</b></div>`).join("")}
      <small>${note}</small>`;
  }
}
