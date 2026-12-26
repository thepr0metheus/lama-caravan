// The owner as a judge (#779): the same answers under numbers, one at a time, and a score by one press. They are read with the password and stay in this window alone.
import { t } from "./i18n.js";
import { escapeHtml as esc } from "./utils.js";

export class NominationSeat {
  static MOST = 10;

  constructor(editor) {
    this.editor = editor;
    this.page = editor.page;
    this.id = editor.id;
  }

  button(...args) { return this.editor.button(...args); }

  async show() {
    const read = await this.page.answers.password.open(password => this.editor.post("judges/mine",{nomination:this.id,password}),"nomSeatOpens");
    if (!read) return;
    this.list = read.tasks.flatMap(({task,rule,answers}) => answers.map(answer => ({task,rule,...answer})));
    this.next();
  }

  /** The first answer without a score. */
  next() {
    this.at = Math.max(0,this.list.findIndex(one => one.score === null));
    this.draw();
  }

  draw() {
    const one = this.list[this.at];
    const points = Array.from({length:NominationSeat.MOST + 1},(_,n) => this.button("point",n,n,`class="nm-point" aria-pressed="${one.score === n}"`)).join("");
    this.editor.show(t("nomSeatTitle",{name:this.editor.words.title(this.page.data.nominations[this.id])}),`<p class="nm-muted" dir="auto" data-t="nom-seat-at">${esc(t("nomSeatAt",{a:this.at + 1,b:this.list.length}))}</p>
      <div class="nm-asked" dir="auto"><b>${esc(one.task)}</b><small>${esc(t("nomRule"))} · <bdi>${esc(one.rule)}</bdi></small></div>${this.page.answers.html(one)}
      <div class="nm-flex nm-points" role="group" aria-label="${esc(t("nomSeatScore"))}">${points}</div>
      <div class="nm-flex nm-foot">${this.at ? this.button("prev",t("nomSeatBack")) : ""}${this.button("close",t("nomSeatLater"))}</div>`);
    this.editor.box.querySelector(".nm-answer")?.focus({preventScroll:true});
  }

  async press(action,value) {
    if (action === "prev") {
      this.at -= 1;
      return this.draw();
    }
    const one = this.list[this.at], score = Number(value);
    const { left } = await this.editor.post("judges/score",{nomination:this.id,no:one.no,score});
    one.score = score;
    // The page under the window counts the owner's scores as it counts the others'.
    const told = this.page.load();
    // A second Esc shuts the window while the score is on its way: it stays shut.
    if (left && this.editor.part === this) return this.next();
    await told;
    this.editor.box.close();
  }
}
