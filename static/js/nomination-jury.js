// Who judges the answers of a category (#779). The owner names the agents and starts them; the caravan makes each a text with a key of its own. A key is told once, so the window asks
// before it goes with a text nobody copied.
import { t, errorWords, lang } from "./i18n.js";
import { api, copyText, escapeHtml as esc } from "./utils.js";

export class NominationJury {
  /** What each button orders: the answers that wait, all of them anew, or one judge more for those that are scored. */
  static KINDS = { judge:"waiting", rejudge:"again", addjudge:"more" };

  constructor(editor) {
    this.editor = editor;
    this.page = editor.page;
    this.id = editor.id;
    this.kind = NominationJury.KINDS[editor.action];
    // How many judges bear a name: one agent on two models is two of them.
    this.seats = new Map();
    this.own = false;
    this.known = new Set(this.former());
    this.copied = new Set();
  }

  button(...args) { return this.editor.button(...args); }
  get name() { return this.editor.words.title(this.page.data.nominations[this.id]); }
  get agents() { return [...this.seats].flatMap(([name,count]) => Array(count).fill(name)); }

  /** The agents whose scores the page shows already. */
  former() {
    const marks = Object.values(this.page.data.results).flatMap(own => Object.values(own));
    return marks.flatMap(mark => mark.said ?? []).filter(line => !line.own).map(line => line.agent);
  }

  /* ---- who judges ---- */
  show() {
    const deal = this.page.data.judging?.of?.[this.id]?.deals?.[this.kind];
    if (!deal) throw new Error(t("judgesNothing"));
    this.all = deal.answers + deal.spoiled;
    const gets = deal.spoiled ? t("nomJudgesDeal",{all:this.all,n:deal.answers,k:deal.spoiled}) : t("nomJudgesDealBare",{n:deal.answers});
    // Judging everything anew takes the old scores away. Answers the new judges are not given get none in their place, and that is said before the press.
    const note = { again:[t("nomJudgesAnewNote"),deal.stripped && t("nomJudgesStripped",{n:deal.stripped})], more:[t("nomJudgesAddNote")] }[this.kind]?.filter(Boolean).join(" ");
    this.editor.show(t("nomJudgesTitle",{name:this.name,n:deal.answers}),`<h3>${t("nomJudges")} <small class="nm-chosen"></small></h3>
      <div class="nm-flex"><div class="nm-flex nm-seats"></div><span class="nm-flex nm-other"><input name="other" maxlength="60" placeholder="${esc(t("nomJudgeOther"))}"
      aria-label="${esc(t("nomJudgeOther"))}">${this.button("other",t("nomAdd"))}</span><small class="nm-agents" role="status" dir="auto"></small></div>
      <p class="nm-muted" dir="auto">${esc([gets,t("nomJudgesModel"),t("nomJudgesTwice")].join(" "))}</p>${note ? `<p class="nm-warn" dir="auto">${esc(note)}</p>` : ""}
      <div class="nm-flex">${this.button("deal","","",'class="nm-main"')}${this.button("close",t("cancel"))}</div>`);
    this.other = this.editor.field("other");
    this.other.addEventListener("input",() => this.refresh());
    this.other.addEventListener("keydown",event => { if (event.key === "Enter") this.editor.attempt(() => this.press("other")); });
    this.refresh();
    this.accounts();
  }

  /** The agents the caravan knows, as names to press. A list that does not come is said to have not come: no names would read as no agents. A name can be typed all the same. */
  async accounts() {
    const said = this.editor.box.querySelector(".nm-agents");
    try {
      const { accounts } = await api("/api/auth/agents");
      for (const { name } of accounts) this.known.add(name);
      if (this.other.isConnected) this.refresh();
    } catch (e) { said.textContent = errorWords(e); }
  }

  refresh() {
    const { box } = this.editor, count = this.agents.length + Number(this.own), focused = box.contains(document.activeElement) && document.activeElement.dataset.value;
    const chip = (name,on) => this.button("seat",on > 1 ? `${name} × ${on}` : name,name,`aria-pressed="${on > 0}"`);
    box.querySelector(".nm-seats").innerHTML = [...this.known].map(name => chip(name,this.seats.get(name) ?? 0)).join("")
      + this.button("own",t("nomJudgeSelf"),"",`aria-pressed="${this.own}"`);
    if (focused !== undefined && focused !== false) [...box.querySelectorAll(".nm-seats button")].find(one => one.dataset.value === focused)?.focus();
    box.querySelector(".nm-chosen").textContent = count || t("nomJudgesNone");
    const typed = this.other.value.trim(), main = box.querySelector("[data-do=deal]");
    main.disabled = !count && !typed;
    main.textContent = this.own && !this.agents.length && !typed ? t("nomJudgesStart") : t("nomJudgesMake",{n:this.agents.length + Number(Boolean(typed))});
    box.querySelector("[data-do=other]").disabled = !typed;
  }

  add() {
    const name = this.other.value.trim();
    if (!name) return;
    this.known.add(name);
    this.seats.set(name,(this.seats.get(name) ?? 0) + 1);
    this.other.value = "";
  }

  async deal() {
    this.add();
    const { password } = this.page.answers;
    if (!await password.ready()) return this.refresh();
    const order = {nomination:this.id, kind:this.kind, judges:this.agents, own:this.own, language:lang};
    let way = null;
    const give = word => (way = this.editor.post("judges/give",{...order,password:word})).catch(e => { way = null; throw e; });
    // A second Esc shuts a window whose request is on its way, the password's and this one. The keys are made then and told in that answer alone, so it is waited for and shown.
    const given = await password.open(give,"nomJudgesDealOpens") ?? await way;
    if (!given) return this.refresh();
    this.texts = given.texts;
    // More answers may have come since the window was opened.
    this.all = given.of;
    // The window takes no press until this is over, so the texts do not wait for the page under them. The owner's own seat does: it stands on what the page reads now.
    const told = this.page.load();
    if (this.texts.length) {
      this.editor.part = this;
      return this.text(0);
    }
    await told;
    if (this.editor.part === this) return this.editor.turn("seat");
  }

  /* ---- a text for each ---- */
  /** The name of a text, with its number where one agent has two. */
  label(at) {
    const { name } = this.texts[at], same = this.texts.map((text,i) => text.name === name ? i : -1).filter(i => i >= 0);
    return same.length > 1 ? `${name} · ${same.indexOf(at) + 1}` : name;
  }

  text(at) {
    this.at = at;
    const n = this.texts.length, one = n === 1;
    const line = i => `<div class="nm-between"><b>${esc(this.label(i))}</b>${this.button("copyText",t(this.copied.has(i) ? "engineInstallCopied" : "nomTextCopy"),i,this.copied.has(i) ? "" : 'class="nm-main"')}</div>`;
    this.editor.show(one ? t("nomTextTitle",{name:this.label(0)}) : t("nomTextsTitle",{n}),`<p dir="auto">${esc(`${t(one ? "nomTextPaste" : "nomTextsPaste")} ${t("nomTextsModel")}`)}</p>
      <div class="nm-texts">${this.texts.map((_,i) => line(i)).join("")}</div>
      <label>${esc(t("nomTextGets",{name:this.label(at)}))}<textarea name="judgeText" readonly rows="11">${esc(this.texts[at].text)}</textarea></label>
      <small dir="auto">${esc(t("nomTextKey",{n:this.all}))}</small><div class="nm-flex nm-foot">${this.button("close",t("nomDone"))}</div>`);
    this.editor.box.querySelector(`[data-do=copyText][data-value="${at}"]`).focus({preventScroll:true});
  }

  async copy(at) {
    const copied = await copyText(this.texts[at].text);
    if (copied) this.copied.add(at);
    this.text(at);
    if (copied) return;
    this.editor.field("judgeText").select();
    throw new Error(t("engineInstallCopyFailed"));
  }

  /** The texts nobody copied. */
  get uncopied() { return (this.texts ?? []).map((_,at) => at).filter(at => !this.copied.has(at)); }
  /** Whether something would be gone with the window for good. */
  get holds() { return !this.left && this.uncopied.length > 0; }

  /** Says which texts are not copied and asks what to do: a text goes with the window, and the key in it is told once. */
  ask() {
    const foot = this.editor.box.querySelector(".nm-foot");
    foot.innerHTML = `<span class="nm-warn" role="status" dir="auto">${esc(t("nomTextsLeft",{names:this.uncopied.map(at => this.label(at)).join(", ")}))}</span>
      ${this.button("stay",t("nomTextsStay"),"",'class="nm-main"')}${this.button("leave",t("nomTextsLeave"))}`;
    foot.querySelector("[data-do=stay]").focus();
    foot.scrollIntoView({block:"nearest"});
  }

  press(action,value) {
    if (action === "deal") return this.deal();
    if (action === "copyText") return this.copy(Number(value));
    if (action === "stay") return this.text(this.at);
    if (action === "leave") {
      this.left = true;
      return this.editor.box.close();
    }
    if (action === "seat") this.seats.set(value,this.seats.get(value) ? 0 : 1);
    if (action === "own") this.own = !this.own;
    if (action === "other") {
      this.add();
      this.other.focus();
    }
    this.refresh();
  }
}
