// The password of the models' answers: the windows that ask for it, and this tab's memory of it (#778). It goes to the controller in the body of a request and nowhere else: not into
// the browser's storage, not into an address. A window shut takes what was typed in it along.
import { AccountRules } from "./account-rules.js";
import { t, errorWords } from "./i18n.js";
import { PasswordMemory } from "./password-memory.js";
import { api, escapeHtml as esc, toast } from "./utils.js";

export class NominationPassword {
  constructor(page) {
    this.page = page;
    this.memory = new PasswordMemory(() => page.paint());
    this.box = page.doc.getElementById("nomPassword");
    this.box.addEventListener("close", () => this.closed());
    this.box.addEventListener("cancel", event => { if (this.job.busy) event.preventDefault(); });
    // A second Esc in a row shuts a window without asking the page. So the key itself is caught, wherever in the page it is pressed.
    page.doc.addEventListener("keydown", event => { if (event.key === "Escape" && this.box.open && this.job.busy) event.preventDefault(); });
    this.box.addEventListener("input", () => this.check());
    this.box.addEventListener("keydown", event => {
      if (event.key === "Enter" && !event.repeat && event.target.matches("input")) this.main.click();
    });
    this.box.addEventListener("click", event => {
      const button = event.target.closest("[data-do]");
      if (button) this.press(button.dataset.do);
    });
  }

  /** Whether the answers have a password. Where there is none yet the page asks to make one up. False: the person did not, or the file of the answers does not read. */
  async ready() {
    const { lock, refused } = this.page.data.answers;
    if (refused) toast(errorWords(refused));
    return Boolean(lock) || (!refused && await this.ask("make") === true);
  }

  /** What `run(password)` answers, with the password the tab remembers or with the one the person types. The window stays until the controller takes the password, and `null` says it
   *  was shut without one, or that the page is being loaded anew for another account. `opens`: the sentence that says what it opens. */
  async open(run, opens = "nomPasswordOpens") {
    if (this.memory.password && !await this.page.own()) return null;
    const known = this.memory.password;
    if (known) {
      try {
        return await run(known);
      } catch (error) {
        // Another window has changed it since.
        if (error.data?.key !== "answersWrong") throw error;
        this.memory.forget();
      }
    }
    return this.ask("enter", { run, opens });
  }

  /** The window `kind`, and what it came to. A job is one window's: the page may shut one that waits for its answer, and another may stand here when the answer comes. */
  ask(kind, job = {}) {
    return new Promise(done => {
      this.job = { ...job, done, result:null, busy:false };
      this[kind]();
    });
  }

  closed() {
    if (this.box.open) return;
    // A browser may shut a window with no question, as a phone does at a second gesture back. The answer is told here and nowhere else, so the window stands until it comes (issue #794).
    if (this.job.busy) return void this.box.showModal();
    this.box.replaceChildren();
    this.job.done(this.job.result);
  }

  leave(job, result) {
    if (job !== this.job) return;
    job.result = result;
    this.box.close();
  }

  /* ---- the windows ---- */
  button(...args) { return this.page.rows.button(...args); }

  /** The browser is not to keep it: this password is nobody's account at this address. Chrome offers to save what is typed into a password field, `autocomplete="off"` or not,
   *  and does not for a one-time code (measured on Chrome 159 by its own password-manager log). There is no `form` either. */
  secret(name, label) {
    return `<input name="${name}" type="password" autocomplete="one-time-code" spellcheck="false" placeholder="${esc(label)}" aria-label="${esc(label)}">`;
  }

  show(title, body, main, label, kind = "nm-main") {
    this.box.innerHTML = `<div class="nm-between"><h2 id="nomPasswordTitle">${esc(t(title))}</h2>
      ${this.button("close","×","",`aria-label="${esc(t("close"))}"`)}</div>${body(
        this.button(main,t(label),"",`class="${kind}"`) + this.button("close",t("cancel")))}<p role="alert"></p>`;
    this.main = this.box.querySelector(`[data-do=${main}]`);
    if (!this.box.open) this.box.showModal();
    this.first.focus();
    this.check();
  }

  /** Where the keyboard begins: the first field, and «Cancel» in a question that has none. */
  get first() { return this.box.querySelector("input, .nm-flex [data-do=close]"); }

  pair(label) {
    return `<div class="nm-two nm-even"><label>${esc(t(label))}${this.secret("one",t("nomPasswordMake"))}</label>
      <label>${esc(t("nomPasswordAgain"))}${this.secret("two",t("nomPasswordRepeat"))}</label></div>
      <p class="nm-warn">${esc(t("nomPasswordLoss"))}</p>`;
  }

  make() {
    this.show("nomPassword",buttons => `<p>${esc(t("nomPasswordWhy"))}</p>${this.pair("nomPasswordOne")}
      <div class="nm-flex">${buttons}<small data-t="nom-password-hint"></small></div>`,"save","nomPasswordSave");
  }

  enter() {
    this.show("nomPasswordEnter",buttons => `<p>${esc(t(this.job.opens,{n:PasswordMemory.MINUTES}))}</p>
      <div class="nm-flex nm-secret">${this.secret("password",t("nomPassword"))}${buttons}</div>
      <div class="nm-flex">${this.button("change",t("nomPasswordChange"),"",'class="nm-link"')}
      ${this.button("forgot",t("nomPasswordForgot"),"",'class="nm-link"')}</div>`,"unlock","nomPasswordOpen");
  }

  change() {
    this.show("nomPasswordChanging",buttons => `<label>${esc(t("nomPasswordOld"))}${this.secret("password",t("nomPassword"))}</label>
      ${this.pair("nomPasswordNew")}<div class="nm-flex">${buttons}<small data-t="nom-password-hint"></small></div>`,"renew","nomPasswordChanging");
  }

  forgot() {
    const lost = [t("nomPasswordForgetLoss",{n:this.page.data.answers.texts}),...this.page.rows.judges.lost()].join(" ");
    this.show("nomPasswordForget",buttons => `<p dir="auto">${esc(lost)}</p><div class="nm-flex">${buttons}</div>`,
      "erase","nomPasswordForgetDo","nm-danger");
  }

  /* ---- what is typed and pressed ---- */
  /** The same letters typed on another keyboard may come as other signs: the controller gets one spelling of them. */
  value(name) { return this.box.querySelector(`[name=${name}]`)?.value.normalize("NFC"); }

  /** The main button is there to press once what is typed can be sent, and the hint says what is missing. */
  check() {
    const [password, one, two] = ["password","one","two"].map(name => this.value(name));
    const short = one === undefined ? "" : AccountRules.password(one);
    this.main.disabled = this.job.busy || password === "" || Boolean(short) || one !== two;
    const hint = this.box.querySelector("[data-t=nom-password-hint]");
    if (hint) hint.textContent = one && short ? short : two && one !== two ? t("nomPasswordDiffer") : "";
  }

  post(op, body) { return api("/api/nominations/answers/" + op, { method:"POST", body }); }

  async press(action) {
    const { job } = this;
    if (job.busy) return;
    if (action === "close") return this.box.close();
    if (action === "change" || action === "forgot") return this[action]();
    job.busy = true;
    this.check();
    const said = this.box.querySelector("[role=alert]");
    said.textContent = "";
    try {
      this.leave(job, await this[action](job));
    } catch (error) {
      said.textContent = errorWords(error);
      // The lock is another one by now, or none: the page learns of it, and the window says why nothing came of the press.
      if (["answersMade","answersNoPassword"].includes(error.data?.key)) await this.page.load();
    } finally {
      job.busy = false;
    }
    if (job !== this.job || !this.box.open) return;
    this.check();
    this.first.focus();
    this.first.select?.();
  }

  /** The controller took the password. A window shut before that takes it along: the tab remembers what was typed into the window it still shows. */
  taken(job, password) {
    if (job === this.job && this.box.open) this.memory.keep(password);
  }

  /* What the main buttons do, and what their windows come to. */
  async save(job) {
    const password = this.value("one");
    await this.post("make",{password});
    this.taken(job,password);
    await this.page.load();
    return true;
  }

  async unlock(job) {
    const password = this.value("password");
    const answer = await job.run(password);
    this.taken(job,password);
    return answer;
  }

  async renew(job) {
    const next = this.value("one");
    await this.post("change",{password:this.value("password"),next});
    this.taken(job,next);
    // The password is another one whatever comes of this: a refusal here is not the window's to say.
    return job.run(next).catch(error => { toast(errorWords(error)); return null; });
  }

  async erase() {
    await this.post("forget",{lock:this.page.data.answers.lock});
    this.memory.forget();
    await this.page.load();
    return null;
  }
}
