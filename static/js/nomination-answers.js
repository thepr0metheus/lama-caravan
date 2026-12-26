// The models' answers on the page: which are kept, and which are open now (#778). An open one leaves the page with the password that opened it.
import { t, errorWords } from "./i18n.js";
import { api, escapeHtml as esc, toast } from "./utils.js";
import { NominationPassword } from "./nomination-password.js";

export class NominationAnswers {
  constructor(page) {
    this.page = page;
    this.password = new NominationPassword(page);
    this.opened = new Map();
  }

  /** Edits and a new lock close the answers, and so does a round of judging over their task. Another task finishing leaves this one open. */
  read(data) {
    const { revision, answers, results } = data;
    const book = JSON.stringify([revision, answers?.lock]);
    if (book !== this.book) this.opened.clear();
    this.book = book;
    for (const key of this.opened.keys()) {
      const [person,task] = key.split("/");
      const mark = results?.[person]?.[task];
      if (!answers?.kept?.[person]?.includes(task) || mark?.mark === "pending" || this.closed(task,data) ||
          JSON.stringify(mark) !== JSON.stringify(this.results?.[person]?.[task])) this.opened.delete(key);
    }
    this.results = results;
  }

  /** Whether the text of `person`'s answer to `task` is kept. A viewer is told of none, and sees no button. */
  kept(person, task) { return Boolean(this.page.data.answers?.kept[person]?.includes(task)); }

  /** Whether a round of judging holds the texts of `task` closed, whatever the marks are. */
  closed(task, { judging } = this.page.data) { return Boolean(judging?.closed?.includes(task)); }

  /** Whether a text of an answer to one of `tasks` is kept. */
  any(tasks) { return Object.values(this.page.data.answers?.kept ?? {}).flat().some(id => tasks.some(task => task.id === id)); }

  /** The open answer, none while it is shut. */
  open(person, task) {
    if (!this.password.memory.password) this.opened.clear();
    return this.opened.get(person + "/" + task);
  }

  /** Every answer shut, and the password asked for again. */
  forget() {
    this.password.memory.forget();
    this.opened.clear();
  }

  /** What `value` names, one answer (`participant/task`) or every answer to a task, opened with the password. */
  async show(value) {
    const [task, participant] = value.split("/").reverse();
    try {
      const said = await this.password.open(password =>
        api("/api/nominations/answers/open",{method:"POST",body:{password,task,participant}}));
      if (!said) return;
      // Its task was deleted in another window: the page reads what there is now.
      if (!Object.keys(said.answers).length) return this.page.load();
      for (const [person, answer] of Object.entries(said.answers)) this.opened.set(person + "/" + task,answer);
      this.page.paint();
      this.page.root.querySelector(".nm-answer")?.focus({preventScroll:true});
    } catch (error) {
      toast(errorWords(error));
    }
  }

  /* ---- how it looks ---- */
  button(label, value) {
    return this.page.rows.button(value.includes("/") ? "answer" : "answers",t(label),value,'class="nm-small"');
  }

  /** What stands in the place of the texts of `task` and of their buttons while a round holds them closed. It is the same for every participant: whose answers the judges have is
   *  told by nothing here. */
  shut(task) { return this.closed(task) ? this.html({pending:true}) : ""; }

  /** Under one mark: the button, or the text once it is open. */
  one(person, task) {
    const answer = this.open(person,task);
    return this.shut(task) || (answer ? this.html(answer) : this.kept(person,task) ? this.button("nomShowAnswer",person + "/" + task) : "");
  }

  html({ text, tail, cut, broken, pending, remarked }) {
    const words = key => `<small>${esc(t(key))}</small>`;
    if (pending) return words("nomShutJudges");
    if (broken) return words("nomAnswerBroken");
    if (!text) return words("nomAnswerEmpty");
    const rest = tail === undefined ? "" : `<small>${esc(t("nomAnswerCut",{n:cut}))}</small>${esc(tail)}`;
    return `${remarked ? words("nomRemarked") : ""}<div class="nm-answer" dir="auto" tabindex="0" data-t="nom-answer-text">${esc(text)}${rest}</div>`;
  }

  /** A file that does not read holds answers nobody sees: the page says so, and not that there are none. */
  refused() {
    const { refused } = this.page.data.answers ?? {};
    return refused ? `<p class="nm-no" data-t="nom-answers-refused">${esc(errorWords(refused))}</p>` : "";
  }
}
