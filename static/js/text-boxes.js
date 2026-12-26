// The boxes a page's texts are typed in, a machine's page and /models (issue #772). One is open at a time, and a text opened over another one threw away what
// was typed there. Now the box that was left waits with its words, until a Save or a Cancel of its own. What a box opens over and where its words go is the
// page's to say (machine-models.js `openText`, `saveText`; models-page.js `openNote`, `saveNote`).

/** A box over the text `field` of `model` — an engine's note is asked for by the engine's Permanent ID —: what is typed in it (`draft`), and whether a save of
 *  it is on its way (`saving`). `kept` is the text the caravan keeps, as the page knew it when the box opened. */
export class TextBox {
  #kept;

  constructor(model, field, kept) {
    Object.assign(this, { model, field, draft: kept, saving: false });
    this.#kept = kept;
  }

  /** Whether the box may not go by itself: it holds words the caravan does not have, or their save is on its way. */
  get owes() { return this.saving || this.draft !== this.#kept; }

  /** The save of `sent` was answered: `kept` is what the caravan keeps now, null where it refused. Whether the box is over: words refused stay in it,
   *  and so does what was typed after they were sent. */
  answered(sent, kept) {
    this.saving = false;
    if (kept === null) return false;
    this.#kept = kept;
    return this.draft === sent;
  }
}

/** The boxes that were left with words in them. */
export class TextBoxes {
  constructor() { this.left = []; }

  /** The box over `field` of `model`, opened in the place of `open` (null for none): the one left there, with its words, else a new one over `kept`. */
  turn(open, model, field, kept) {
    if (open?.owes) this.left.push(open);
    const box = this.left.find((one) => one.model === model && one.field === field) || new TextBox(model, field, kept);
    this.over(box);
    return box;
  }

  /** `box` waits no more: it is open again, or its words are kept. */
  over(box) { this.left = this.left.filter((one) => one !== box); }
}
