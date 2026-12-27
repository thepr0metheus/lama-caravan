import { t, errorWords, lang } from "./i18n.js";
import { Dating } from "./i18n-data.js";
import { api, escapeHtml as esc, toast } from "./utils.js";
import { NominationEdit } from "./nomination-edit.js";
import { NominationBrief } from "./nomination-brief.js";
import { NominationJury } from "./nomination-jury.js";
import { NominationPeople } from "./nomination-people.js";
import { NominationSeat } from "./nomination-seat.js";
import { NominationVerdicts } from "./nomination-verdicts.js";

/** What draws a window of its own, by the button that opens it. */
const parts = { people:NominationPeople, judge:NominationJury, rejudge:NominationJury, addjudge:NominationJury, seat:NominationSeat, names:NominationVerdicts };

export class NominationWindow {
  constructor(page) {
    this.page = page;
    this.box = page.doc.getElementById("nomWindow");
    this.box.addEventListener("close", () => {
      if (this.box.open) return;
      // A browser may shut a window with no question, as a phone does at a second gesture back: what nobody gets a second time is shown again.
      if (this.holds) {
        this.box.showModal();
        return void this.leaves();
      }
      this.part = null;
      this.box.replaceChildren();
      this.page.focus(this.action,this.id);
    });
    this.box.addEventListener("cancel", e => { if (this.busy || !this.leaves()) e.preventDefault(); });
    // A second Esc in a row shuts a window without asking the page. So the key itself is caught, wherever in the page it is pressed.
    page.doc.addEventListener("keydown", e => { if (e.key === "Escape" && this.box.open && !this.leaves()) e.preventDefault(); });
    page.doc.defaultView.addEventListener("beforeunload", e => { if (this.holds) e.preventDefault(); });
    this.box.addEventListener("click", e => {
      const button = e.target.closest("[data-do]");
      if (button && !this.busy) this.attempt(() => this.press(button.dataset.do, button.dataset.value));
    });
  }

  get rows() { return this.page.rows; }
  get words() { return this.rows.words; }
  field(name) { return this.box.querySelector(`[name="${name}"]`); }
  button(...args) { return this.rows.button(...args); }
  post(op,body) { return api("/api/nominations/" + op,{method:"POST",body}); }
  /** Whether the window has something nobody gets a second time, as a part of it may. */
  get holds() { return this.part?.holds ?? false; }
  /** Whether the window may go. Where it holds something the part asks the person first. */
  leaves() {
    if (this.holds) this.part.ask();
    return !this.holds;
  }

  async attempt(run) {
    if (this.busy) return;
    this.busy = true;
    try {
      await run();
    } catch (e) {
      const { changes } = this.page.data;
      let message = errorWords(e);
      if (e.data?.key === "nominationConflict") {
        const {who,at} = e.data.params;
        message = t("nominationConflict",{who,at:Dating.of(lang).dateTime(at)});
      } else if (["judgesWorking","judgesDone"].includes(e.data?.key)) {
        // An undo may wait for the judges of another category than the one on the screen: a check writes one row for all of its.
        message = t(e.data.key,{name:this.words.title(this.page.data.nominations[e.data.params.nomination])});
      } else if (e.status === 409 && e.data?.key === "nominationStale" && changes.length) {
        message = t("nomChanged",{who:this.words.author(changes.at(-1))});
      }
      if (e.status === 409 && ["confirm","forget"].includes(this.action)) {
        const {tasks,nominations} = this.page.data;
        const task = this.action === "forget" ? tasks[this.id] : null;
        if (this.action === "forget" ? task?.removed : nominations[this.id]) this.confirm(task);
        else this.box.close();
      }
      if (e.status === 409 && ["finish","revoke"].includes(this.action)) {
        // One more judge may have been done meanwhile: the owner is asked anew. Of a round that is no more there is nothing to ask.
        if (await this.page.load() === undefined || this.ended() || !this.sure()) this.box.close();
      }
      if (this.edit.saved) message = t("nomPartial") + " " + message;
      const area = this.box.querySelector("[role=alert]");
      if (this.box.open && area) {
        area.textContent = message;
        area.scrollIntoView({block:"nearest"});
      } else toast(message);
    } finally {
      this.busy = false;
    }
  }

  /** The window of the button `action` with `id`. `choice` is what is chosen in the one that starts a check (`NominationCheck.choice`), none for any other. */
  open(action,id,choice = null) {
    if (this.busy) return;
    this.action = action;
    this.id = id;
    const data = this.page.data;
    const n = data.nominations[id];
    const original = n ? {id, name:this.words.title(n), meaning:this.words.meaning(n) || null, threshold:n.threshold, check:n.check ?? "answer"} : {check:"answer"};
    this.edit = new NominationEdit(data.revision,original,(op,b) => this.post(op,b),() => this.page.load());
    this.brief = ["create","ask"].includes(action) ? new NominationBrief(this,n) : null;
    this.part = null;
    if (["night","halt"].includes(action)) {
      const body = action === "night" ? {action,enabled:!data.check.enabled} : {action:"stop",number:Number(id)};
      return this.attempt(() => this.checkCommand(body));
    }
    if (choice) {
      this.part = this.rows.check;
      return this.part.show(this,choice);
    }
    // The participants are drawn at once, of what the page has already. The parts of the judges ask for something first.
    if (action === "people") return this.turn(action);
    if (action in parts) return this.attempt(() => this.turn(action));
    if (action === "ask") return this.attempt(() => this.ask(n));
    if (["finish","revoke"].includes(action)) return this.attempt(() => this.over());
    if (["confirm","forget"].includes(action)) return this.confirm(action === "forget" ? data.tasks[id] : null);
    if (["edit","addTask","create"].includes(action)) return this.form(n);
    this.attempt(() => this.write(action,id));
  }

  /** The part `action` in the place of whatever stood here. */
  turn(action) {
    this.action = action;
    this.part = new parts[action](this);
    return this.part.show();
  }

  /** Ends the round by what the caravan says at this minute: the page may be older. Where scores go with it, the owner is asked about them first. The round is the one that stood on the screen
   *  as the button was pressed, and is named by the moment its keys end (`until`): another window may have given a new one. */
  async over() {
    this.until = this.rows.judges.round(this.id)?.until;
    if (await this.page.load() === undefined) return;
    const ended = this.ended();
    if (ended) return toast(t(ended));
    if (!this.sure()) return this.write(this.action,this.id);
  }

  /** Why that round is not to be ended any more, by the key of the words that say it: another one stands in its place, or nobody judges here now. Empty while its judges are at work. */
  ended() {
    // A viewer is not told when the keys end: an account that became one is refused by the caravan.
    const { state, until = this.until } = this.rows.judges.round(this.id) ?? {};
    if (until !== this.until) return "judgesAnew";
    return state === "on" ? "" : "judgesSeat";
  }

  /** The owner has agreed. The question may have stood open for hours, so the round is looked at once more. Where the caravan does not say how it stands, its refusal tells why. */
  async agreed() {
    const ended = await this.page.load() !== undefined && this.ended();
    if (!ended) return this.write(this.action,this.id);
    this.box.close();
    toast(t(ended));
  }

  async checkCommand(body) {
    try {
      await this.post("check",body);
      this.box.close();
    } catch (e) {
      await this.page.load();
      if (e.status === 409) {
        const state = this.page.data.check?.state;
        if (body.action === "stop" && ["done","failed","stopped","restarted"].includes(state)) return;
        if (body.action === "start") {
          this.part = this.rows.check;
          if (this.part.active || (body.task && !this.part.eligible(this.page.data.tasks[body.task]))) this.box.close();
          else this.part.show(this,body);
        }
      }
      throw e;
    }
    await this.page.load();
  }

  async write(action,id) {
    if (["hide","show"].includes(action)) await this.edit.send("save",{id,hidden:action === "hide"});
    if (action === "erase") await this.edit.send("delete",this.action === "forget" ? {task:id} : {nomination:id});
    if (action === "remove" || action === "restore") {
      await this.edit.send("tasks",{nomination:this.page.data.tasks[id].nomination,[action]:[id]});
    }
    if (action === "undo") await this.edit.send("undo",{change:Number(id)});
    if (["finish","revoke"].includes(action)) await this.post("judges/" + action,{nomination:id,done:this.told,until:this.until});
    if (action === "show" && this.page.open !== id) this.page.unfold(id);
    if (["erase","hide"].includes(action) && this.page.open === id) this.page.open = "";
    await this.page.load();
    if (action === "show") this.arrive();
    this.box.close();
  }

  /** The row that was just opened here comes on the screen and has the keyboard: at once, or as soon as the window is gone from over it. One this view leaves out, or the page could not
   *  read, is not looked for. */
  arrive() {
    const row = { do:"open", value:this.page.open };
    if (!this.page.control(row)) return;
    [this.action,this.id] = [row.do,row.value];
    this.page.reveal();
    this.page.focus(this.action,this.id);
  }

  show(title,body) {
    this.box.innerHTML = `<div class="nm-between"><h2 id="nomTitle">${esc(title)}</h2>
      ${this.button("close","×","",`aria-label="${t("close")}"`)}</div>${body}<p role="alert"></p>`;
    if (!this.box.open) this.box.showModal();
    this.box.scrollTop = 0;
  }

  /** Judges are shown an answer spoiled on purpose besides, and it is shut with the password: without one there is nothing to ask an agent for. */
  async ask(n) {
    if (n.check === "judges" && !await this.page.answers.password.ready()) return;
    this.show(t("nomAskTitle",{name:this.words.title(n)}),this.brief.body());
    this.brief.bind();
  }

  /** Asks about the scores that go: with the keys those of whoever is done, and without the rest those of whoever is not. The request says how many judges were done when the owner was asked
   *  (`told`): with more of them by then the caravan does nothing, and the question is asked anew. False where no score goes: there is nothing to ask. */
  sure() {
    const { judges } = this.rows, finish = this.action === "finish", late = finish ? judges.late(this.id) : [];
    this.told = judges.done(this.id);
    if (!this.told || finish && !late.length) return false;
    const [title, loss, label] = finish ? ["nomFinishSure",t("nomFinishLoss",{n:late.length}),"nomJudgesFinish"] : ["nomRevokeSure",t("nomRevokeLoss",{n:this.told}),"nomJudgesRevoke"];
    const list = late.map(judge => `<span>${judges.who(judge)} <bdi>${esc(t("nomScoreCount",{n:judge.scored}))}</bdi></span>`).join("");
    this.show(t(title),`<p dir="auto">${esc(loss)}</p>${list && `<p class="nm-jury" data-t="nom-late">${list}</p>`}<div class="nm-flex">
      ${this.button(this.action,t(label),this.id,'class="nm-danger"')}${this.button("close",t("cancel"))}</div>`);
    return true;
  }

  confirm(task) {
    const id = this.id;
    const name = task ? this.rows.question(task) : this.words.title(this.page.data.nominations[id]);
    const tasks = task ? [task] : this.rows.list.tasks(id);
    // Those of a hidden participant go too, and it says itself which tasks they are to (#793).
    const { participants, results } = this.page.data, kept = Object.values(participants).filter(p => tasks.some(q => p.kept?.tasks.includes(q.id)));
    const count = kept.length + Object.values(results).filter(m => tasks.some(q => m[q.id] && m[q.id].mark !== "skip")).length;
    const loss = tasks.length ? t("nomLoss",{n:tasks.length,k:count})
      : this.page.data.nominations[id].source ? t("nomLoseExternal") : "";
    const texts = this.page.answers.any(tasks) ? t("nomLossTexts") : "";
    this.show(t("nomSure",{name}),`<p>${loss} ${texts} ${task ? "" : t("nomInstead")}</p>
      <div class="nm-flex">${task ? "" : this.button("hide",t("nomHide"),id,'class="nm-main"')}
      ${this.button("erase",t("nomErase"),id,'class="nm-danger"')}${this.button("close",t("cancel"))}</div>`);
  }

  ready() {
    const used = new Set(Object.values(this.page.data.nominations).map(n => this.words.title(n)));
    const choices = ["russian","tools","long","images","translation"].filter(id => !used.has(this.words.title({id})));
    return choices.length ? `<p class="nm-flex">${t("nomReady")} ${choices.map(id =>
      this.button("ready",this.words.title({id}),id,'aria-pressed="false"')).join("")}</p>` : "";
  }

  form(n) {
    const {name,meaning,threshold} = this.edit.original;
    this.check = n?.check ?? "answer";
    this.tasks = n ? this.rows.list.tasks(n.id).filter(q => !q.removed) : [];
    this.removed = new Set();
    this.added = [];
    this.show(n ? name + " · " + t("nomEdit") : t("nomNew"),`${n ? "" : this.ready()}
      <div class="nm-two"><label>${t("nomName")}<input name="name" value="${esc(name || "")}" required maxlength="120"></label>
      <label>${t("nomAbout")}<input name="meaning" value="${esc(meaning || "")}" maxlength="2000"></label></div>
      ${n?.id === "all" ? "" : this.checks()}${this.brief?.body() || ""}<div class="nm-manual">
      ${n?.id === "all" ? "" : `<h3>${t("nomTasks")}</h3><div class="nm-queue"></div>
      <div class="nm-inputs"><textarea name="text" rows="2" maxlength="8000" placeholder="${t("nomText")}" aria-label="${t("nomText")}"></textarea>
      <input name="answer" maxlength="2000">
      ${this.button("queue",t("nomAdd"))}</div>`}
      <label class="nm-flex">${t("nomNeed")}<input name="threshold" type="number" min="1" max="2000" placeholder="80 %" value="${threshold ?? ""}"></label>
      <div class="nm-flex">${this.button("save",t("save"),"",'class="nm-main"')}${this.button("close",t("cancel"))}</div></div>`);
    this.brief?.bind();
    if (!n) this.field("name").addEventListener("input", event => {
      for (const chip of this.box.querySelectorAll("[data-do=ready]")) {
        chip.setAttribute("aria-pressed",String(chip.textContent === event.target.value.trim()));
      }
    });
    this.queue();
    this.checked();
    this.field(this.action === "addTask" ? "text" : "name").focus();
  }

  /* ---- who checks the answers ---- */
  checks() {
    return `<div class="nm-options">${t("nomCheckBy")}<div><div class="nm-flex">${[["answer","nomCheckAnswer"],["judges","nomCheckJudges"]].map(([check,label]) =>
      this.button("check",t(label),check)).join("")}</div><small class="nm-why"></small></div></div>`;
  }

  /** What goes with a task: the answer the caravan compares with, or the rule the judges score by. */
  get key() { return this.check === "judges" ? "rule" : "answer"; }

  checked() {
    const input = this.field("answer"), judged = this.check === "judges";
    if (!input) return;
    for (const chip of this.box.querySelectorAll("[data-do=check]")) chip.setAttribute("aria-pressed",String(chip.dataset.value === this.check));
    this.box.querySelector(".nm-why").textContent = t(judged ? "nomCheckJudgesWhy" : "nomCheckAnswerWhy");
    input.placeholder = t(judged ? "nomRule" : "nomExpected");
    input.setAttribute("aria-label",input.placeholder);
    this.brief?.refresh();
  }

  /** The answers judges score are kept, and so shut with a password: a category of theirs needs one from the start. */
  async choose(check) {
    if (check === "judges" && !await this.page.answers.password.ready()) return;
    this.check = check;
    this.checked();
  }

  queue() {
    const list = this.box.querySelector(".nm-queue");
    if (!list) return;
    const tasks = this.tasks.filter(q => !this.removed.has(q.id)).concat(this.added);
    list.innerHTML = tasks.map((q,i) => `<div class="nm-between"><span>${i+1}. ${esc(this.rows.question(q))}
      <small>${esc(q.answer || q.rule || "")}</small></span>${this.button("drop",t("nomRemove"),q.id || this.added.indexOf(q))}</div>`).join("");
  }

  require(input) {
    input.required = true;
    if (!input.value.trim()) input.value = "";
    return input.reportValidity();
  }

  add() {
    const text = this.field("text"), answer = this.field("answer");
    if (!this.require(text) || !this.require(answer)) return false;
    this.added.push({text:text.value.trim(),[this.key]:answer.value.trim()});
    text.value = answer.value = "";
    this.queue();
    text.focus();
    return true;
  }

  async save() {
    if (!this.require(this.field("name")) || !this.field("threshold").reportValidity()) return;
    if ((this.field("text")?.value || this.field("answer")?.value) && !this.add()) return;
    const values = {name:this.field("name").value.trim(), meaning:this.field("meaning").value.trim() || null,
      threshold:Number(this.field("threshold").value) || null};
    if (this.id !== "all") values.check = this.check;
    const tasks = {};
    if (this.added.length) tasks.add = this.added;
    if (this.removed.size) tasks.remove = [...this.removed];
    this.page.open = await this.edit.save(values,tasks);
    // Nobody has solved a category that was just made: its row opens on the tasks.
    if (this.action === "create") Object.assign(this.page,{mode:"all",part:"tasks"});
    await this.page.load();
    if (this.action === "create") this.arrive();
    this.box.close();
  }

  press(action,value) {
    if (action === "close") return this.leaves() && this.box.close();
    if (this.part) return this.part.press(action,value);
    if (action === "check") return this.choose(value);
    if (["purpose","count","author","copy"].includes(action)) return this.brief.press(action,value);
    if (action === "ready") {
      this.field("name").value = this.words.title({id:value});
      this.field("meaning").value = this.words.meaning({id:value});
      this.field("name").dispatchEvent(new Event("input",{bubbles:true}));
    }
    if (action === "drop") {
      if (this.tasks.some(q => q.id === value)) this.removed.add(value);
      else this.added.splice(Number(value),1);
      this.queue();
    }
    if (action === "queue") this.add();
    if (action === "save") return this.save();
    if (["erase","hide"].includes(action)) return this.write(action,value);
    if (["finish","revoke"].includes(action)) return this.agreed();
  }
}
