// A row of /system (#768, the owner's choice «1 · Строки»): a dot, a name, its state in one line, the one thing to do with it, and what opens under it where it stands. The
// rows differ in what they know and say; how a row is drawn, opened and read by a screen reader is here, once.
import { SystemDots } from "./system-dots.js";
import { t } from "./i18n.js";
import { Reading } from "./system-reading.js";
import { escapeHtml } from "./utils.js";

/** The small parts the rows are made of. */
export class SystemParts {
  static DOTS = { good: "sysDotGood", todo: "sysDotTodo", bad: "sysDotBad", none: "sysDotNone" };

  /** A dot with its words: a colour alone says nothing to who does not see it. */
  static dot(kind) {
    const words = escapeHtml(t(SystemParts.DOTS[kind]));
    return `<span class="sys-dot is-${kind}" role="img" aria-label="${words}" title="${words}"></span>`;
  }

  /** Facts one under another: [[name, markup, hook], …]; a fact with no markup is not drawn. */
  static facts(rows) {
    const said = rows.filter(([, html]) => html);
    return `<dl class="sys-facts">${said.map(([name, html, id]) => `<div data-t="system-fact" data-t-id="${id}" data-in-place="fact:${id}"><dt>${escapeHtml(name)}</dt><dd>${html}</dd></div>`).join("")}</dl>`;
  }

  static code(words) { return `<code>${escapeHtml(words)}</code>`; }

  static soft(words) { return `<p class="sys-soft">${escapeHtml(words)}</p>`; }

  /** A sentence of the page with markup where its names stand; `parts` are escaped already. */
  static filled(key, parts, vars = {}) {
    const names = Object.keys(parts), marks = Object.fromEntries(names.map((name, at) => [name, `\ue000${at}\ue001`]));
    return escapeHtml(t(key, { ...vars, ...marks })).replace(/\ue000(\d+)\ue001/g, (_, at) => `<bdi>${parts[names[at]]}</bdi>`);
  }
}

export class SystemRow {
  /** `page`: what every row stands on — `admin()`: whether who looks may change anything; `paint()`: the rows drawn again; `say(words)`: a word in the corner;
   *  `ask(question, options)`: a yes or a no; `call(path, options)`: the controller. */
  constructor(page) {
    this.page = page;
    this.refused = "";   // why the last press did nothing: it stands in the row until the next one
  }

  /** The row's own: its id in the table of the dots and in the address, its name, what it asks the controller, what it knows for its dot. */
  get id() { throw new Error("SystemRow: a row says its id"); }
  get name() { throw new Error(`${this.id}: a row says its name`); }
  get readings() { return []; }
  facts() { return { unread: this.readings.some((one) => !one.known) }; }

  /** What stands in the line, at its end, and under it, each as markup. `state`: the case of the table of the dots. */
  line() { throw new Error(`${this.id}: a row says its state`); }
  action() { return ""; }
  body() { throw new Error(`${this.id}: a row opens`); }

  /** What the row asks by itself, past the readings of the page, whenever the page reads: what it holds for long is not waited for. `{ beat }`: by the clock, and not after a
   *  change. */
  async read() {}

  /** The row was opened by a person: what it asks only then. */
  opened() {}

  /** A press inside the row: `act`, what it is on, and the control itself; a field that changed, the same way, and one being typed in; a form that was sent, with its fields by
   *  their names. */
  pressed() {}
  changed() {}
  typed() {}
  async sent() {}

  /** Which control takes the keyboard over from one that went with its press, or with its form: by the press or the form, the hook (`data-t`) of that control. It changes nothing
   *  by a press too many. */
  static HEIRS = {};

  /** The control the keyboard goes to from `control`, which is no more; undefined where the row names none. One of many is the one that is on the same thing. */
  heir(control) {
    const of = control.getAttribute("data-sys-act") || control.closest("form")?.getAttribute("data-sys-form") || "", id = control.getAttribute("data-sys-id"), hook = this.constructor.HEIRS[of];
    return hook && [...this.page.doc.querySelectorAll(`[data-t="${hook}"]`)].find((one) => (one.getAttribute("data-sys-id") ?? id) === id);
  }

  /** A press the controller refused: the reason stands where the press was, whether the row is open or not, and waits for its reader. */
  refuse(error) { this.refused = Reading.why(error); this.page.paint(); }

  /** The rows were drawn: a row that has a window of its own draws it too, over the same readings. */
  painted() {}

  /** The first of what the row asks that was not read: why there is nothing to show. */
  get missing() { return this.readings.find((one) => one.failed) || this.readings.find((one) => !one.known) || null; }

  /** Whether a person has begun something in the opened row: what is typed or chosen in it, and not sent yet. */
  get begun() { return false; }

  /** The refusal, and that the page asks again by itself: two sentences. A reason comes with its full stop or without one, and then takes that of the sentence after it: a
   *  language has its own. */
  unread() {
    const { words, failed } = this.missing, again = t("sysUnreadAgain"), stop = /[.!?…。]$/.test(words) ? "" : again.at(-1);
    return `<p data-t="system-row-unread" data-t-id="${this.id}">${escapeHtml(failed ? `${words}${stop} ${again}` : words)}</p>`;
  }

  /** What stands under the row's line. A refusal takes what was said before it off the screen and says why there is nothing to show. Of what a person has begun it takes nothing:
   *  the row stays as the last answer has it, and the refusal stands over it. */
  under(state) {
    if (state !== "unread") return this.body(state);
    return this.unread() + (this.begun ? this.body(state) : "");
  }

  html(open) {
    const { id } = this, { state, dot } = SystemDots.of(id, this.facts()), unread = state === "unread";
    return `<section class="sys-row${open ? " is-open" : ""}" data-sys-row="${id}" data-t="system-row" data-t-id="${id}" data-t-state="${dot}" data-in-place="row:${id}">`
      + `<div class="sys-line" data-sys-line="">${SystemParts.dot(dot)}`
      + `<h2 class="sys-name"><button type="button" id="sys-name-${id}" data-sys-act="toggle" aria-expanded="${open}" aria-controls="sys-body-${id}" data-t="system-row-toggle" data-t-id="${id}">${escapeHtml(this.name)}</button></h2>`
      + `<div class="sys-state" data-t="system-row-state" data-t-id="${id}" data-sys-case="${state}">${unread ? `<span>${escapeHtml(this.missing.words)}</span>` : this.line(state)}</div>`
      + `<div class="sys-acts">${unread ? "" : this.action(state, open)}</div><span class="sys-chevron" aria-hidden="true"></span></div>`
      + `${this.refused ? `<p class="sys-refusal" role="alert" data-t="system-row-refusal" data-t-id="${id}">${escapeHtml(this.refused)}</p>` : ""}`
      + `<div class="sys-body" id="sys-body-${id}" role="region" aria-labelledby="sys-name-${id}" data-t="system-row-body" data-t-id="${id}"${open ? "" : " hidden"}>${open ? this.under(state) : ""}</div></section>`;
  }
}
