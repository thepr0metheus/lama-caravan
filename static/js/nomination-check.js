import { t } from "./i18n.js";
import { escapeHtml as esc, toast } from "./utils.js";

/** What a check says once it is over. */
const ends = { stopped:"nomStopped", restarted:"nomRestarted", done:"nomComplete", failed:"nomCheckFailed" };
const reasons = { group:"nomNoGroup", hidden:"nomParticipantHidden", variant:"nomNoVariant", off:"nomGroupOff", busy:"nomCardBusy",
  model:"nomModelDown", machine:"nomOffline", password:"nomNeedPassword", task:"nomTaskGone",
  full:"answersFull", write:"nomKeepFailed", unread:"nomKeepUnread", line:"nomNoVariant", passes:"nomNoVariant",
  remaining:"nomAfterFailures", hand:"nomHandStop", changed:"nomBuildChanged", over:"nomSeatLost", book:"nomBookFailed", worker:"nomWorkerFailed",
  logFile:"nomOwnLog", quietScout:"nomQuietScout",
  file:"nomNoVariant", load:"nomLoadFailed", gone:"nomNoGroup", left:"nomNoGroup", moved:"nomOutdated" };

// The bar of a check, the buttons that start one and the window they open. Whom a check may ask and how long that takes is the controller's word (`Plan::time`).
export class NominationCheck {
  constructor(rows) {
    this.rows = rows;
    this.data = rows.data;
    this.status = this.data.check;
    this.offers = this.status?.offers || {};
  }

  button(...args) { return this.rows.button(...args); }
  get active() { return ["running","scheduled","stopping"].includes(this.status?.state); }
  /** Whether the person may start a check now: one goes at a time. */
  get free() { return Boolean(this.rows.page.admin && this.status && !this.active); }

  eligible(q) { return q && !q.removed && (q.answer || q.rule); }

  /** What a check may be about: the categories on the page that have a task the caravan can give. */
  get categories() {
    const own = new Set(Object.values(this.data.tasks).filter(q => this.eligible(q)).map(q => q.nomination));
    return this.rows.list.ordered.filter(n => n.id !== "all" && !n.hidden && own.has(n.id));
  }

  /* ---- the buttons that open the window ---- */
  start(task = "") {
    if (!this.free || (task && !this.eligible(this.data.tasks[task]))) return "";
    return this.button("check",t(task ? "nomOne" : "nomCheck"),task,task ? "" : 'class="nm-main"');
  }

  /** Whether row `id` has something to ask. The overall one has every category's. */
  asks(id) { return this.free && this.categories.some(n => id === "all" || n.id === id); }

  category(id) { return this.asks(id) ? this.button("checkCategory",t("nomCheck"),id) : ""; }

  /** Participant `p`, whom nobody asked in row `id`: a button that chooses it, or its name, with the reason over it where it cannot be asked. */
  untested(p,id) {
    const name = this.rows.words.person(p);
    if (!this.asks(id)) return name;
    const {reason} = this.offers[p.id];
    if (reason) return `<span title="${esc(t(reasons[reason]))}">${name}</span>`;
    return `<button type="button" class="nm-link" data-t="nom-check-person" data-do="checkPerson" data-value="${esc(p.id)}" title="${esc(t("nomCheckThis"))}">${name}</button>`;
  }

  /** Beside the number of the outdated, where one of them can be asked. */
  again() {
    return this.free && this.rows.list.stale.some(id => !this.offers[id].reason) ? this.button("checkAgain",t("nomAgain"),"",'class="nm-link"') : "";
  }

  /* ---- the bar ---- */
  minutes(seconds) {
    const n = Math.ceil(Math.round(seconds)/60), h = Math.floor(n/60), m = n%60;
    return h ? t(m ? "runHoursMinutes" : "runHours",{h,m}) : t("nomMinutes",{n});
  }

  reasonsFor(id) {
    const offer = this.offers[id], lines = [];
    if (offer?.refused) lines.push(esc(t(reasons[offer.refused] || "nomKeepFailed")));
    for (const [reason,n] of Object.entries(offer?.missed || {})) {
      lines.push(esc(t("nomTaskTotal",{n}))+" · "+esc(t(reasons[reason] || "nomSeatLost")));
    }
    return lines;
  }

  /** What was passed over, by participant. One that has left the page is named by its build, which may stand outside its group. Of a deleted one nobody knows the name. */
  missed() {
    const {participants,builds} = this.data;
    return Object.keys(this.offers).flatMap(id => {
      const person = participants[id] ?? Object.values(builds).find(b => b.id === id);
      return this.reasonsFor(id).map(line => "<br>"+(person ? this.rows.words.person(person)+" · " : "")+line);
    }).join("");
  }

  bar() {
    if (!this.status) return "";
    const {state,number,done,skipped,total} = this.status, {admin} = this.rows.page;
    const missed = this.missed(), said = this.active ? this.goes() : this.ended(missed);
    const stop = admin && this.active && state !== "stopping" ? this.button("halt",t("nomHalt"),number) : "";
    // A check to come has gone no way yet, and one that is over goes no further.
    const strip = ["running","stopping"].includes(state) ? `<progress max="${total}" value="${done+skipped}" aria-label="${esc(t("nomRunning"))}"></progress>` : "";
    return (admin ? this.night() : "")
      + (said && `<div class="nm-between nm-progress" role="status"><span>${said}${missed}</span>${stop}${strip}</div>`);
  }

  /** The nightly switch, and what the next night has to ask. */
  night() {
    const {enabled,newCount,due} = this.status;
    const note = due.people ? t("nomDue",{n:newCount,k:due.people,time:this.minutes(due.seconds)}) : t("nomNothing");
    return `<div class="nm-between nm-night">
      ${this.button("night",t("nomNight"),"",`role="switch" aria-checked="${enabled}"`)}<small>${esc(note)}</small></div>`;
  }

  /** A check that is to come, is at work or is stopping. While it waits for the card nobody knows how long that takes. */
  goes() {
    const {state,waiting,resuming,participant,nomination,step,done,skipped,total,left} = this.status;
    if (state === "stopping") return `<b>${t("nomStopping")}</b>`;
    // A release came in the middle of it, and the new one waits for the first word of the machines.
    if (resuming) return `<b>${t("nomResuming")}</b>`;
    const time = this.minutes(left.seconds);
    // One with a queue of its own had somebody to ask. The night's own asks whatever is new by then.
    const nobody = () => t("nomScheduled")+" · "+t(participant ? "nomNobodyToAsk" : "nomNothing");
    if (state === "scheduled") return `<b>${left.people ? t("nomScheduledFor",{n:left.people,time}) : nobody()}</b>`;
    const p = this.data.participants[participant], n = this.data.nominations[nomination];
    const facts = [n && t("nomStep",{name:this.rows.words.title(n),n:step.at,total:step.of}), t("nomInAll",{n:done+skipped+(step ? 1 : 0),total}),
      !waiting && left.people && t(left.seconds < 60 ? "nomLeftMoment" : "nomLeft",{time})];
    return `<b>${t(waiting ? "nomWaitingForCard" : p ? "nomChecking" : "nomRunning")}</b> ${p ? this.rows.words.person(p) : ""}
      ${facts.filter(Boolean).map(one => `<bdi>${esc(one)}</bdi>`).join(" · ")}`;
  }

  /** What is told of a check that is over. Nothing, where it asked all it was to ask or a person stopped it: what it `missed`, an error and a restart stay until the next one. */
  ended(missed) {
    const {state,done,skipped,total,error} = this.status;
    if (!ends[state] || !(missed || skipped || error || ["restarted","failed"].includes(state))) return "";
    return `<b>${t(ends[state])}${total ? " · "+t("nomRatio",{a:done,b:total}) : ""}</b> ${reasons[error] ? esc(t(reasons[error])) : ""}`;
  }

  /* ---- the window ---- */
  /** What is chosen in the window the button `action` with `value` opens, none for a button that opens another one. Ids alone: a password may be asked for on the way, and the page be
   *  drawn anew by then. */
  choice(action,value) {
    const {page,list} = this.rows, nominations = page.open === "all" ? undefined : [page.open];
    return { check:value ? {task:value} : {}, checkCategory:{nominations}, checkPerson:{participants:[value],nominations},
      checkAgain:{participants:list.stale} }[action] ?? null;
  }

  /** The window with that choice, or with the one of a request the caravan has refused. Where no categories are named every one is chosen. Whoever is chosen as it opens stands first in the list,
   *  which is a few rows high on a phone. A press changes nobody's place. */
  show(editor,{task,participants = [],nominations,when = "night"}) {
    if (task && !this.eligible(this.data.tasks[task])) return toast(t("nomTaskGone"));
    this.editor = editor;
    this.when = when;
    this.task = task;
    const scores = this.data.scores.all?.scores || [];
    this.people = Object.values(this.data.participants).filter(p => !p.hidden && this.offers[p.id]);
    const free = this.people.filter(p => !this.offers[p.id].reason);
    const ids = group => group.map(p => p.id);
    this.who = new Set(ids(free).filter(id => participants.includes(id)));
    this.picks = { new:ids(free.filter(p => !scores.some(s => s.participant === p.id && (s.asked || s.waiting)))),
      stale:ids(free.filter(p => scores.some(s => s.participant === p.id && s.stale))), all:ids(free) };
    const quick = [["new","nomUntested"],["stale","nomOutdated"],["all","nomEveryone"]].map(([key,label]) =>
      this.picks[key].length ? this.button("select",t(label)+" · "+this.picks[key].length,key) : "").join("");
    const rank = p => this.who.has(p.id) ? -1 : this.offers[p.id].reason ? 3 : this.picks.new.includes(p.id) ? 0 : this.picks.stale.includes(p.id) ? 1 : 2;
    const people = this.people.sort((a,b) => rank(a)-rank(b)).map(p => {
      const reason = this.offers[p.id].reason;
      const label = [p.name,p.passes > 1 ? "loop × "+p.passes : "",this.rows.words.engine(p),reason ? t(reasons[reason]) : ""];
      return this.button("who",label.filter(Boolean).join(" · "),p.id,reason ? "disabled" : 'aria-pressed="false"');
    }).join("");
    this.tasks = Object.values(this.data.tasks).filter(q => this.eligible(q));
    this.what = new Set(ids(this.categories).filter(id => !nominations || nominations.includes(id)));
    const choices = this.categories.map(n =>
      this.button("what",this.rows.words.title(n)+" · "+this.tasks.filter(q => q.nomination === n.id).length,n.id,'aria-pressed="false"')).join("");
    const what = task ? "" : `<h3>${t("nomWhat")}</h3><div class="nm-flex">${choices || t("nomEmpty")}</div>`;
    editor.show(t(task ? "nomOne" : "nomTestModels"),`${task ? `<p>${esc(this.rows.question(this.data.tasks[task]))}</p>` : ""}
      <div class="nm-between"><h3>${t("nomWho")}</h3><div class="nm-flex">${quick}</div></div>
      <div class="nm-flex nm-picks">${people || t("nomNoGroup")}</div>${what}
      <h3>${t("nomWhen")}</h3><div class="nm-flex">${this.button("when",t("nomTonight"),"night")}
        ${this.button("when",t("nomRightNow"),"now")}</div><p class="nm-estimate" aria-live="polite"></p>
      <div class="nm-flex">${this.button("begin","","",'class="nm-main" disabled')}${this.button("close",t("cancel"))}</div>`);
    this.update();
  }

  selected() { return this.tasks.filter(q => this.task ? q.id === this.task : this.what.has(q.nomination)); }

  update() {
    const box = this.editor.box;
    for (const b of box.querySelectorAll("[data-do=who],[data-do=what],[data-do=when]")) {
      const {do:key,value} = b.dataset;
      b.setAttribute("aria-pressed",String(key === "when" ? this.when === value : this[key].has(value)));
    }
    const tasks = this.selected();
    const blocked = !this.status.answersReady && tasks.some(q => !q.answer);
    const offers = [...this.who].map(id => this.offers[id]);
    const cards = [...new Set(offers.flatMap(o => o.cards || []))].join(", ");
    // A build whose start nobody measured says none, and its time is told without it: as the controller counts the bar's.
    const time = this.minutes(offers.reduce((sum,o) => sum + (o.startSeconds ?? 0) + o.seconds*tasks.length,0));
    const ready = offers.length && tasks.length;
    const details = [t("nomEstimate",{n:offers.length,k:tasks.length,time}),cards ? t("nomBusy",{cards}) : t("nomUnknownCard"),
      offers.some(o => o.estimated) ? t("nomFallback") : ""];
    box.querySelector(".nm-estimate").textContent = blocked ? t("nomNeedPassword") : ready ? details.join(" ") : t("nomChoose");
    const start = box.querySelector("[data-do=begin]");
    start.disabled = !ready || blocked;
    start.textContent = t(this.when === "night" ? "nomPlan" : "nomBegin");
  }

  press(action,value) {
    if (action === "begin") {
      const target = this.task ? {task:this.task} : {nominations:[...this.what]};
      return this.editor.checkCommand({action:"start",revision:this.data.revision,participants:[...this.who],when:this.when,...target});
    }
    if (action === "select") this.who = new Set(this.picks[value]);
    if (action === "when") this.when = value;
    if (action === "who" || action === "what") {
      const ids = this[action];
      if (ids.has(value)) ids.delete(value);
      else ids.add(value);
    }
    this.update();
  }
}
