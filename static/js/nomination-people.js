import { t } from "./i18n.js";
import { escapeHtml as esc } from "./utils.js";

export class NominationPeople {
  constructor(editor) {
    this.editor = editor;
    this.w = editor.words;
  }

  button(...args) { return this.editor.button(...args); }
  get data() { return this.editor.page.data; }
  get people() { return Object.values(this.data.participants); }
  get builds() { return Object.values(this.data.builds); }

  groups() {
    const folders = new Map();
    for (const p of this.people) {
      const name = this.data.builds[p.cell]?.name || p.name;
      if (!folders.has(name)) folders.set(name,[]);
      folders.get(name).push(p);
    }
    const groups = new Map();
    this.headings = new Map();
    for (const [folder, members] of folders) {
      const name = members.every(p => p.name === members[0].name) ? members[0].name : folder;
      this.headings.set(folder,name);
      if (!groups.has(name)) groups.set(name,[]);
      groups.get(name).push(...members);
    }
    return groups;
  }

  show() {
    const groups = this.groups();
    const options = this.editor.rows.list.available();
    const select = options.length ? `<select name="model" aria-label="${t("nomModel")}"><option value="">${t("nomModel")}</option>
      ${options.map(b => `<option value="${esc(b.cell)}">${esc(b.name + " · " + this.w.facts(b))}</option>`).join("")}</select>` : "";
    this.editor.show(t("nomPeople"),`<p class="nm-muted">${t("nomGroupHint")}</p>
      <div class="nm-people">${[...groups].map(([name,list]) => this.group(name,list)).join("")}</div>
      <div class="nm-flex">${select}${this.button("close",t("nomDone"),"",'class="nm-main"')}</div>`);
    this.editor.field("model")?.addEventListener("change", event => {
      const cell = event.target.value;
      if (cell) this.editor.attempt(() => this.update({cell}));
    });
  }

  group(name,list) {
    const first = list.find(p => !p.buildGone);
    const plus = first ? this.button("variant",t("nomVariant"),first.id) : "";
    return `<section>${list.length > 1 ? `<div class="nm-between"><b>${esc(name)}</b>${plus}</div>` : ""}
      ${list.map(p => this.line(p,list.length === 1 ? plus : "",list.length > 1 ? name : null)).join("")}</section>`;
  }

  line(p,plus,heading) {
    // A hidden one has no row among the scores, and says itself what it keeps (#793).
    const overall = this.data.scores.all, s = p.kept ?? overall?.scores.find(s => s.participant === p.id);
    const result = s?.asked ? this.w.ratio(s) + (s.stale ? this.editor.rows.stale(overall,p) : "") : t(s?.waiting ? "nomWaits" : "nomUntested");
    const reasons = this.editor.rows.check.reasonsFor(p.id).map(line => "<br>"+line).join("");
    const badge = this.w.badge(p,true);
    const name = heading === p.name ? "" : `<b>${esc(p.name)}</b>`;
    const label = esc(t("nomShortName")+" · "+p.name);
    return `<div class="nm-human" data-person="${esc(p.id)}">
      ${this.button("toggle","",p.id,`role="switch" aria-checked="${!p.hidden}" aria-label="${esc(t(p.hidden ? "nomShow":"nomHide")+" "+p.name)}"`)}
      <button type="button" data-t="nom-rename" data-do="rename" data-value="${esc(p.id)}" title="${label}" aria-label="${label}">${name}${heading ? badge : ""}</button>${heading ? "" : badge}
      <small>${esc(this.w.facts(p))}${reasons}</small><small>${result}</small>${plus}</div>`;
  }

  same(p,b) { return p.engine === b.engine && p.file === b.file && p.thinking === b.thinking; }

  chips(action,label,items,current) {
    return `<div class="nm-options"><span>${label}</span><div class="nm-flex">${items.map(([key,text]) =>
      this.button(action,text,key,`aria-pressed="${key === current}"`)).join("")}</div></div>`;
  }

  variant() {
    const {cell,reasoning,passes} = this;
    const b = this.data.builds[cell];
    const heading = build => this.headings.get(build.name) ?? build.name;
    const ways = this.builds.filter(x => heading(x) === heading(b)).filter((x,i,a) => i === a.findIndex(y => this.same(x,y)));
    const choices = [...new Set([...(b.passChoices || []), ...(b.passes > 1 ? [b.passes] : [])])];
    const options = [[0,t("nomNone")], ...choices.map(n => [n,"× "+n])];
    const reasons = [["",t("nomNow")],["short",t("nomShort")],["long",t("nomLong")]];
    const twin = this.people.some(p => this.same(p,b) && p.passes === passes && (p.reasoning || "") === reasoning);
    this.panel.innerHTML = `${this.chips("way",t("nomWay"),ways.map(x => [x.cell,this.w.facts(x)+" · "+x.file]),cell)}
      ${this.chips("passes","Loop",options,passes)}
      ${choices.length ? "" : `<small>${t("nomNoLoop")}</small>`}
      ${this.chips("reason",t("nomReason"),reasons,reasoning)}
      <p>${this.w.person({...b,passes,reasoning},this.w.facts({...b,reasoning}))}</p>
      <div class="nm-flex">${this.button("join",t("nomAdd"),"",`class="nm-main" ${twin ? "disabled" : ""}`)}
      ${this.button("back",t("cancel"))}${twin ? `<small>${t("nomTwin")}</small>` : ""}</div>`;
  }

  async update(body) {
    const result = await this.editor.edit.send("participants",body);
    await this.editor.page.load();
    this.show();
    const line = [...this.editor.box.querySelectorAll("[data-person]")].find(row => row.dataset.person === result.participant);
    line?.querySelector("button")?.focus();
  }

  press(action,value) {
    const p = this.data.participants[value];
    if (action === "toggle") return this.update({participant:value,hidden:!p.hidden});
    if (action === "join") return this.update({cell:this.cell,passes:this.passes,reasoning:this.reasoning || null});
    if (action === "reset" || action === "name") {
      const name = this.editor.field("shortName");
      if (action === "name" && !this.editor.require(name)) return;
      return this.update({participant:value,name:action === "reset" ? null : name.value.trim()});
    }
    if (action === "back") return this.panel.remove();
    if (action === "variant" || action === "rename") {
      this.panel?.remove();
      const line = [...this.editor.box.querySelectorAll("[data-person]")].find(row => row.dataset.person === value);
      this.panel = line.ownerDocument.createElement("div");
      this.panel.className = "nm-note";
      line.after(this.panel);
      if (action === "rename") {
        this.panel.innerHTML = `<label>${t("nomShortName")}<input name="shortName" maxlength="120" value="${esc(p.name)}"></label>
          <div class="nm-flex">${this.button("name",t("save"),value)}${this.button("reset",t("nomReset"),value)}${this.button("back",t("cancel"))}</div>`;
        return this.editor.field("shortName").focus();
      }
      this.cell = p.cell;
      this.reasoning = "";
      this.passes = 0;
    }
    if (action === "way") { this.cell = value; this.passes = 0; }
    if (action === "passes") this.passes = Number(value);
    if (action === "reason") this.reasoning = value;
    this.variant();
    this.panel.querySelector(`[data-do="${action}"][aria-pressed=true]`)?.focus({preventScroll:true});
    this.panel.scrollIntoView({block:"nearest"});
  }
}
