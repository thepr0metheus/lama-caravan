import { t, errorWords, lang } from "./i18n.js";
import { Dating } from "./i18n-data.js";
import { api, escapeHtml as esc, toast } from "./utils.js";
import { NominationEdit } from "./nomination-edit.js";
import { NominationBrief } from "./nomination-brief.js";
import { NominationPeople } from "./nomination-people.js";

export class NominationWindow {
  constructor(page) {
    this.page = page;
    this.box = page.doc.getElementById("nomWindow");
    this.box.addEventListener("close", () => {
      if (this.box.open) return;
      this.box.replaceChildren();
      this.page.focus(this.action,this.id);
    });
    this.box.addEventListener("cancel", e => { if (this.busy) e.preventDefault(); });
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
      } else if (e.status === 409 && changes.length) {
        message = t("nomChanged",{who:this.words.author(changes.at(-1))});
      }
      if (e.status === 409 && ["confirm","forget"].includes(this.action)) {
        const {tasks,nominations} = this.page.data;
        const task = this.action === "forget" ? tasks[this.id] : null;
        if (this.action === "forget" ? task?.removed : nominations[this.id]) this.confirm(task);
        else this.box.close();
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

  open(action,id) {
    if (this.busy) return;
    this.action = action;
    this.id = id;
    const data = this.page.data;
    const n = data.nominations[id];
    const original = n ? {id, name:this.words.title(n), meaning:this.words.meaning(n) || null, threshold:n.threshold} : {};
    this.edit = new NominationEdit(data.revision,original,(op,b) => this.post(op,b),() => this.page.load());
    this.brief = ["create","ask"].includes(action) ? new NominationBrief(this,n) : null;
    if (action === "night" || action === "halt") {
      const body = action === "night" ? {action,enabled:!data.check.enabled} : {action:"stop",number:Number(id)};
      return this.attempt(() => this.checkCommand(body));
    }
    if (action === "check") {
      this.check = this.rows.check;
      return this.check.show(this,id);
    }
    if (action === "ask") {
      this.show(t("nomAskTitle",{name:this.words.title(n)}),this.brief.body());
      this.brief.bind();
      return;
    }
    if (action === "people") {
      this.people = new NominationPeople(this);
      return this.people.show();
    }
    if (["confirm","forget"].includes(action)) return this.confirm(action === "forget" ? data.tasks[id] : null);
    if (["edit","addTask","create"].includes(action)) return this.form(n);
    this.attempt(() => this.write(action,id));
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
          this.check = this.rows.check;
          if (this.check.active || (this.id && !this.check.eligible(this.page.data.tasks[this.id]))) this.box.close();
          else this.check.show(this,this.id,body);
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
    if (action === "show") this.page.open = id;
    if (["erase","hide"].includes(action) && this.page.open === id) this.page.open = "";
    await this.page.load();
    this.box.close();
  }

  show(title,body) {
    this.box.innerHTML = `<div class="nm-between"><h2 id="nomTitle">${esc(title)}</h2>
      ${this.button("close","×","",`aria-label="${t("close")}"`)}</div>${body}<p role="alert"></p>`;
    if (!this.box.open) this.box.showModal();
    this.box.scrollTop = 0;
  }

  confirm(task) {
    const id = this.id;
    const name = task ? this.rows.question(task) : this.words.title(this.page.data.nominations[id]);
    const tasks = task ? [task] : this.rows.list.tasks(id);
    const count = Object.values(this.page.data.results).filter(m => tasks.some(q => m[q.id] && m[q.id].mark !== "skip")).length;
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
    this.tasks = n ? this.rows.list.tasks(n.id).filter(q => !q.removed) : [];
    this.removed = new Set();
    this.added = [];
    this.show(n ? name + " · " + t("nomEdit") : t("nomNew"),`${n ? "" : this.ready()}
      <div class="nm-two"><label>${t("nomName")}<input name="name" value="${esc(name || "")}" required maxlength="120"></label>
      <label>${t("nomAbout")}<input name="meaning" value="${esc(meaning || "")}" maxlength="2000"></label></div>
      ${this.brief?.body() || ""}<div class="nm-manual">
      ${n?.id === "all" ? "" : `<h3>${t("nomTasks")}</h3><div class="nm-queue"></div>
      <div class="nm-inputs"><textarea name="text" rows="2" maxlength="8000" placeholder="${t("nomText")}" aria-label="${t("nomText")}"></textarea>
      <input name="answer" maxlength="2000" placeholder="${t("nomExpected")}" aria-label="${t("nomExpected")}">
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
    this.field(this.action === "addTask" ? "text" : "name").focus();
  }

  queue() {
    const list = this.box.querySelector(".nm-queue");
    if (!list) return;
    const tasks = this.tasks.filter(q => !this.removed.has(q.id)).concat(this.added);
    list.innerHTML = tasks.map((q,i) => `<div class="nm-between"><span>${i+1}. ${esc(this.rows.question(q))}
      <small>${esc(q.answer || "")}</small></span>${this.button("drop",t("nomRemove"),q.id || this.added.indexOf(q))}</div>`).join("");
  }

  require(input) {
    input.required = true;
    if (!input.value.trim()) input.value = "";
    return input.reportValidity();
  }

  add() {
    const text = this.field("text"), answer = this.field("answer");
    if (!this.require(text) || !this.require(answer)) return false;
    this.added.push({text:text.value.trim(),answer:answer.value.trim()});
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
    const tasks = {};
    if (this.added.length) tasks.add = this.added;
    if (this.removed.size) tasks.remove = [...this.removed];
    this.page.open = await this.edit.save(values,tasks);
    if (this.action === "create") this.page.mode = "all";
    await this.page.load();
    this.box.close();
  }

  press(action,value) {
    if (action === "close") return this.box.close();
    if (this.action === "check") return this.check.press(action,value);
    if (this.action === "people") return this.people.press(action,value);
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
    if (action === "erase" || action === "hide") return this.write(action,value);
  }
}
