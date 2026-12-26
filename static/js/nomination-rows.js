import { t } from "./i18n.js";
import { CaravanIcon } from "./caravan-icons.js";
import { escapeHtml as esc } from "./utils.js";
import { NominationCheck } from "./nomination-check.js";
import { NominationJudges } from "./nomination-judges.js";
import { NominationList } from "./nomination-list.js";
import { NominationWords } from "./nomination-words.js";

const filters = { all:"nomEveryone", plain:"nomPlain", repeat:"nomRepeated", pairs:"nomPairs" };

export class NominationRows {
  constructor(page) {
    this.page = page;
    this.data = page.data;
    this.list = new NominationList(page.data, page.mode);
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
    const scores = this.data.scores.all?.scores || Object.values(this.data.scores).flatMap(row => row.scores);
    const tried = scores.filter(r => list.ids.has(r.participant) && r.asked);
    const stale = [...new Set(tried.filter(s => s.stale).map(s => s.participant))];
    const engines = [...new Set(stale.map(id => this.words.engine(this.data.participants[id])))];
    const checked = t("nomChecked", { n:new Set(tried.map(s => s.participant)).size, total:list.people.length });
    const old = stale.length ? " · " + t("nomOld", { n: stale.length, engines:engines.join(", ") }) : "";
    const empty = !Object.keys(this.data.tasks).length && !Object.keys(this.data.participants).length;
    return `<div class="nm-flex nm-toolbar"><div class="nm-flex">${modes}</div>${this.actions()}</div>
      ${this.check.bar()}
      <p class="nm-muted" data-t="nom-summary">${esc(empty ? t("nomStart") : checked + old)}</p>${this.judges.summary()}${page.answers.refused()}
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
    if (!this.page.admin) return "";
    return `<div class="nm-flex">${this.button("ask",t("nomAsk"),r.id,empty ? 'class="nm-main"' : "")}${this.button("addTask", t(empty ? "nomEnter" : "nomAddTask"),r.id)}</div>`;
  }

  history(r) {
    const c = r.last;
    if (!c) return "";
    let summary = t("nomChanges",{a:c.added,b:c.removed});
    if (c.action === "save") summary = t("nomSaved");
    if (c.action === "judged") summary = t("nomJudgedNews",{n:c.count});
    if (c.action === "unanswered") summary = t("nomUnansweredNews",{n:c.count});
    if (c.action === "results") summary = t("nomRecorded",{name:this.data.participants[c.participant]?.name || t("nomParticipant"),n:c.count});
    let action = c, redo = false;
    for (let i = 0; action?.action === "undo" && i < this.data.changes.length; i++) {
      redo = !redo;
      action = this.data.changes.find(entry => entry.id === action.undone);
    }
    const undo = !["delete","judged","unanswered"].includes(c.action) && this.page.admin ? this.button("undo",t(redo ? "nomShow" : "nomUndo"),c.id) : "";
    return `<div class="nm-note nm-between nm-history"><span>${esc(this.words.author(c))} · ${esc(summary)}</span>${undo}</div>`;
  }

  taskAction(q) {
    if (!this.page.admin) return "";
    if (!q.removed) return this.button("remove",t("nomRemove"),q.id);
    return `<div class="nm-flex">${this.button("restore",t("nomShow"),q.id)}${this.button("forget",t("nomConfirm"),q.id)}</div>`;
  }

  row(r) {
    const open = this.page.open === r.id, pairs = this.page.mode === "pairs";
    const info = r.total || r.fresh ? t("nomTaskTotal",{n:r.total}) : t("nomNoTasks");
    const extra = r.fresh ? ` <em>${t("nomFresh",{n:r.fresh})}</em>` : "";
    const wait = this.judges.line(r.id);
    const count = wait && r.best ? `<span class="nm-warn">${esc(wait)}</span>` : wait ? "" : r.tested.length ? t("nomPassed",{a:r.passed,b:r.tested.length})
      : r.total || r.fresh ? t(r.waits ? "nomWaits" : "nomUntested") : r.external.length ? t("nomExternalRow") : "";
    return `<section class="nm-row" data-t="nom-row" data-t-id="${esc(r.id)}">
      <button type="button" class="nm-head" data-do="open" data-value="${esc(r.id)}" aria-expanded="${open}" data-t="nom-open">
      <span><b>${esc(this.words.title(r))}</b><small>${info}${extra}</small></span>
      ${pairs ? this.pairSummary(r) : this.leader(r) + `<small class="nm-end" data-t="nom-passed">${count}</small>`}
      <i class="nm-arrow" aria-hidden="true"></i></button>
      ${open ? this.detail(r) : ""}</section>`;
  }

  leader(r) {
    const { words:w, data:d } = this;
    if (r.best) {
      const s = r.best, p = d.participants[s.participant];
      const many = this.list.people.some(other => other.name === p.name && other.engine !== p.engine);
      return `<span class="nm-lead" data-t="nom-best"><span>${w.person(p, many ? w.engine(p) : "")}
        ${r.same ? `<small class="nm-more" title="${t("nomSlower")}">${t("nomMore",{n:r.same})}</small>` : ""}</span>
        <span>${w.symbol(s.state)} ${w.ratio(s)}</span>${this.strip(r,s,false)}</span>`;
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

  pairSummary(r) {
    return `<span class="nm-flex nm-deltas">${r.pairs.map(pair =>
      `<span>${esc(this.data.participants[pair.plain].name)} ${this.words.delta(pair)}</span>`).join("") || t("nomNoPairs")}</span>`;
  }

  detail(r) {
    const pairs = this.page.mode === "pairs";
    const threshold = [r.total && t("nomThreshold", { a:r.need,b:r.total }), r.check === "judges" && t("nomJudgesPass")].filter(Boolean).join(" ");
    const names = r.untested.map(s => this.data.participants[s.participant]);
    return `<div class="nm-detail" data-t="nom-detail"><div class="nm-between">
      <span>${esc(this.words.meaning(r))} <span class="nm-muted">${threshold}</span></span>${this.menu(r)}</div>${this.judges.panel(r.id)}
      ${pairs ? this.pairs(r) : this.scores(r)}
      ${!pairs && r.total + r.fresh && names.length ? `<p class="nm-muted">${t("nomUntested")} · ${names.map(p => this.words.person(p)).join("　")}</p>` : ""}
      ${this.tasks(r)}${this.site(r)}</div>`;
  }

  scores(r) {
    if (!r.tested.length) return "";
    const versions = new Map();
    const rows = r.tested.map(s => this.score(r,s,versions)).join("");
    const notes = [...versions.values()].map(({engine,now,old}) =>
      t("nomStaleNote",{engine,now,old:this.joinVersions(old)}));
    return `<div class="nm-between"><h3>${t("nomResults")}</h3>${this.judges.reasons(r.id)}</div>
      <div class="nm-score nm-label"><span>${t("nomParticipant")}</span><span>${t("nomSequence")}</span>
      <span>${t("nomSolved")}</span><span class="nm-end">${t("nomTime")}</span></div>
      ${rows}<small>${esc([...notes,t("nomAverage")].join(" "))}</small>`;
  }

  joinVersions(old) {
    const values = [...old].sort();
    return values.length < 2 ? values[0] : t("nomAnd",{first:values.slice(0,-1).join(", "),last:values.at(-1)});
  }

  stale(r,p,versions) {
    const engine = this.words.engine(p), now = p.version, marks = this.data.results[p.id];
    const old = new Set(r.scored.map(id => marks[id]).filter(m => m?.mark !== "skip" && m?.version && m.version !== now)
      .map(m => m.version));
    if (versions) {
      const key = JSON.stringify([p.engine,now]);
      if (!versions.has(key)) versions.set(key,{engine,now,old:new Set()});
      for (const version of old) versions.get(key).old.add(version);
    }
    const title = t("nomStaleTip",{engine,now,old:this.joinVersions(old)});
    return ` · <em class="nm-stale" title="${esc(title)}">${t("nomStale")}</em>`;
  }

  score(r,s,versions) {
    const w = this.words, p = this.data.participants[s.participant];
    return `<div class="nm-score" data-t="nom-score" data-t-id="${esc(p.id)}">
      ${w.person(p,w.facts(p))}${this.strip(r,s,true)}
      <span>${w.symbol(s.state)} <b>${w.ratio(s)}</b>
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
    return `<h3>${t("nomPairs")}</h3>${r.pairs.map(pair => {
      const p = this.data.participants[pair.plain];
      return `<div class="nm-pair"><div class="nm-between">${this.words.person(p,this.words.facts(p))}
        ${this.words.delta(pair)}</div>
        ${[pair.plain,pair.repeated].map(id => {
          const s = r.scores.find(one => one.participant === id);
          return `<div class="nm-duo">${this.words.badge(this.data.participants[id],true)}
            ${this.strip(r,s,true)}<span>${this.words.ratio(s)}</span></div>${this.mark(r,this.data.participants[id])}`;
        }).join("")}</div>`;
    }).join("") || t("nomNoPairs")}`;
  }

  question(q) { return q.title || [...q.text].slice(0,100).join(""); }

  tasks(r) {
    if (r.id === "all") {
      const others = Object.values(this.data.nominations).filter(n => n.id !== "all")
        .sort((a,b) => a.order-b.order).map(n => ({n,score:this.data.scores[n.id]}))
        .filter(({score}) => score.total + score.fresh)
        .map(({n,score}) => `${this.words.title(n)} ${score.total + score.fresh}`);
      return this.history(r) + (others.length ? `<p class="nm-muted">${esc(t("nomIncludes",{list:others.join(", ")}))}</p>` : "");
    }
    const all = this.list.tasks(r.id), live = all.filter(q => !q.removed), removed = all.filter(q => q.removed);
    const heading = live.length ? `<h3>${t("nomTasks")} · ${live.length}</h3>`
      : `<p>${t(r.site ? "nomOnlyExternal" : "nomEmpty")}</p>`;
    return `<div class="nm-between">${heading}${this.taskTools(r,!live.length)}</div>
      ${this.history(r)}${r.fresh ? `<p class="nm-muted">${t("nomWaiting")}</p>` : ""}
      ${live.sort((a,b) => Number(b.fresh)-Number(a.fresh)).map((q,i) => this.task(q,i)).join("")}
      ${removed.length ? `<h4>${t("nomRemoved")}</h4>${removed.map(q => `<div class="nm-between">${esc(this.question(q))}${this.taskAction(q)}</div>`).join("")}` : ""}`;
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
      <div class="nm-between"><small>${esc(this.words.author(q))}</small>${this.check.start(q.id)}${this.taskAction(q)}</div></div>` : ""}</div>`;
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
