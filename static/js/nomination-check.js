import { t } from "./i18n.js";
import { escapeHtml as esc } from "./utils.js";

const states = { scheduled:"nomScheduled", running:"nomRunning", stopping:"nomStopping", stopped:"nomStopped",
  restarted:"nomRestarted", done:"nomComplete", failed:"nomCheckFailed" };
const reasons = { group:"nomNoGroup", hidden:"nomParticipantHidden", variant:"nomNoVariant", off:"nomGroupOff", busy:"nomCardBusy",
  model:"nomModelDown", machine:"nomOffline", password:"nomNeedPassword", task:"nomTaskGone",
  full:"answersFull", write:"nomKeepFailed", unread:"nomKeepUnread", line:"nomNoVariant", passes:"nomNoVariant",
  remaining:"nomAfterFailures", hand:"nomHandStop", changed:"nomBuildChanged", over:"nomSeatLost", book:"nomBookFailed", worker:"nomWorkerFailed",
  logFile:"nomOwnLog", quietScout:"nomQuietScout",
  file:"nomNoVariant", load:"nomLoadFailed", gone:"nomNoGroup", left:"nomNoGroup", moved:"nomOutdated" };

// The toolbar and dialog use the same eligible builds and durations supplied by the controller.
export class NominationCheck {
  constructor(rows) {
    this.rows = rows;
    this.data = rows.data;
    this.status = this.data.check;
    this.offers = this.status?.offers || {};
  }

  button(...args) { return this.rows.button(...args); }
  get active() { return ["running","scheduled","stopping"].includes(this.status?.state); }

  eligible(q) { return q && !q.removed && (q.answer || q.rule); }

  start(task = "") {
    if (task && !this.eligible(this.data.tasks[task])) return "";
    if (!this.rows.page.admin || !this.status || this.active) return "";
    return this.button("check",t(task ? "nomOne" : "nomCheck"),task,task ? "" : 'class="nm-main"');
  }

  minutes(seconds) {
    const n = Math.ceil(seconds/60), h = Math.floor(n/60), m = n%60;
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

  missed() {
    return Object.values(this.data.participants).flatMap(person => this.reasonsFor(person.id)
      .map(line => "<br>"+this.rows.words.person(person)+" · "+line)).join("");
  }

  bar() {
    if (!this.status) return "";
    const {state,enabled,participant,nomination,done,total,error} = this.status;
    const p = this.data.participants[participant], n = this.data.nominations[nomination];
    const pending = Object.values(this.offers).filter(o => o.newCount && !o.reason);
    const duration = pending.reduce((sum,o) => sum+o.newCount*o.seconds,0);
    const count = pending.reduce((sum,o) => sum+o.newCount,0);
    const note = count ? t("nomDue",{n:count,k:pending.length,time:this.minutes(duration)}) : t("nomNothing");
    const admin = this.rows.page.admin;
    const toggle = admin ? `<div class="nm-between nm-night">
      ${this.button("night",t("nomNight"),"",`role="switch" aria-checked="${enabled}"`)}<small>${esc(note)}</small></div>` : "";
    if (!states[state]) return toggle;
    const caption = state === "running" && this.status.waiting ? t("nomWaitingForCard") : t(states[state]);
    const position = done + (this.status.skipped || 0);
    const more = this.active && p && n ? `${this.rows.words.person(p)} · ${esc(this.rows.words.title(n))} · ${t("nomStep",{n:position+1,total,left:total-position})}` : "";
    const summary = total && !this.active ? " · "+t("nomRatio",{a:done,b:total}) : "";
    const stop = admin && this.active && state !== "stopping" ? this.button("halt",t("nomHalt"),this.status.number) : "";
    return `${toggle}<div class="nm-between nm-progress" role="status"><span><b>${caption}${summary}</b> ${more}
      ${reasons[error] ? esc(t(reasons[error])) : ""}${this.missed()}</span>${stop}
      ${total ? `<progress max="${total}" value="${position}" aria-label="${caption}"></progress>` : ""}</div>`;
  }

  show(editor,task,previous = {}) {
    this.editor = editor;
    this.when = previous.when || "night";
    this.task = task;
    const scores = this.data.scores.all?.scores || [];
    this.people = Object.values(this.data.participants).filter(p => !p.hidden && this.offers[p.id]);
    const free = this.people.filter(p => !this.offers[p.id].reason);
    const ids = group => group.map(p => p.id);
    this.who = new Set(ids(free).filter(id => previous.participants?.includes(id)));
    this.picks = { new:ids(free.filter(p => !scores.some(s => s.participant === p.id && (s.asked || s.waiting)))),
      stale:ids(free.filter(p => scores.some(s => s.participant === p.id && s.stale))), all:ids(free) };
    const quick = [["new","nomUntested"],["stale","nomOutdated"],["all","nomEveryone"]].map(([key,label]) =>
      this.picks[key].length ? this.button("select",t(label)+" · "+this.picks[key].length,key) : "").join("");
    const people = this.people.map(p => {
      const reason = this.offers[p.id].reason;
      const label = [p.name,p.passes > 1 ? "loop × "+p.passes : "",this.rows.words.engine(p),reason ? t(reasons[reason]) : ""];
      return this.button("who",label.filter(Boolean).join(" · "),p.id,reason ? "disabled" : 'aria-pressed="false"');
    }).join("");
    this.tasks = Object.values(this.data.tasks).filter(q => this.eligible(q));
    const groups = Object.values(this.data.nominations).filter(n => n.id !== "all" && !n.hidden);
    this.what = new Set(ids(groups).filter(id => previous.nominations?.includes(id) && this.tasks.some(t => t.nomination === id)));
    const choices = groups.map(n => {
      const size = this.tasks.filter(q => q.nomination === n.id).length;
      return size ? this.button("what",this.rows.words.title(n)+" · "+size,n.id,'aria-pressed="false"') : "";
    }).join("");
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
    const time = this.minutes(offers.reduce((sum,o) => sum + o.seconds*tasks.length,0));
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
