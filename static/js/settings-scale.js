// The numbers of the "Settings" step (issue #752): how one is written, and the slider that walks the ones a setting takes. Nothing here draws and
// nothing here keeps: the row draws them (settings-row.js), the host of the table keeps the value.

/** A number as the step writes it. */
export class SettingNumber {
  static WHOLE = /^[+-]?\d{5,}$/;
  static APART = /^[+-]?\d{1,3}(?:[ \u00a0\u202f]\d{3})+$/;

  /** `word` with a space between its thousands: «262 144». Four digits stand together, and so does a word that is no whole number. */
  static spaced(word) {
    const said = String(word ?? "");
    return SettingNumber.WHOLE.test(said) ? said.replace(/\B(?=(\d{3})+$)/g, " ") : said;
  }

  /** What was typed or pasted, as the controller takes it: a number written with its thousands apart is the same number. */
  static bare(typed) {
    const said = String(typed ?? "").trim();
    return SettingNumber.APART.test(said) ? said.replace(/[ \u00a0\u202f]/g, "") : said;
  }
}

/** The slider of the context window: 4096 and on by twice, up to the window the model was trained with, which ends it whatever number it is. A place
 *  on it is how many times 4096 was doubled, so a number between two points stands between them. */
export class WindowScale {
  static FIRST = 4096;

  /** The scale up to `trained`; null where the window of the model is not known, or leaves nothing to choose between. */
  static of(trained) {
    return Number(trained) >= 2 * WindowScale.FIRST ? new WindowScale(Number(trained)) : null;
  }

  constructor(trained) {
    this.points = [];
    for (let n = WindowScale.FIRST; n < trained; n *= 2) this.points.push(n);
    this.points.push(trained);
    this.min = 0;
    this.max = Math.log2(trained / WindowScale.FIRST);
  }

  get name() { return `window:${this.points.at(-1)}`; }

  /** The place of `word`; the nearest end for a number outside the scale, the first for no number. */
  at(word) {
    const n = Number(word);
    return n > 0 ? Math.min(this.max, Math.max(this.min, Math.log2(n / WindowScale.FIRST))) : this.min;
  }

  /** The word of the point nearest to `place`. */
  word(place) {
    const far = (n) => Math.abs(this.at(n) - Number(place));
    return String(this.points.reduce((near, n) => (far(n) < far(near) ? n : near)));
  }

  /** The word one press of a key away from `word`: the next point up (`by` 1) or down (-1); the end it stands at stays. */
  next(word, by) {
    const n = Number(word) || 0;
    const over = by > 0 ? this.points.find((one) => one > n) : this.points.findLast((one) => one < n);
    return String(over ?? (by > 0 ? this.points.at(-1) : this.points[0]));
  }

  end(by) { return String(by > 0 ? this.points.at(-1) : this.points[0]); }
}

/** The slider of a share or of a temperature: a number whose template bounds it from both sides, the upper one no more than 2. A number with no such
 *  bound has none: a slider from 1 to 999 999 points at nothing. */
export class ShareScale {
  static MOST = 2;

  static of(template) {
    const { type, min, max, integer } = template || {};
    return type === "number" && !integer && Number.isFinite(min) && Number.isFinite(max) && max > min && max <= ShareScale.MOST ? new ShareScale(min, max) : null;
  }

  constructor(min, max) {
    this.min = min;
    this.max = max;
    this.step = max > 1 ? .1 : .01;
  }

  get name() { return `share:${this.min}:${this.max}`; }

  /** The place of `word`: the nearest end for a number outside the scale; no value stands at 0, as near as the scale goes to it. */
  at(word) {
    const n = Number(word);
    return Number.isFinite(n) ? Math.min(this.max, Math.max(this.min, n)) : this.min;
  }

  /** The word at `place`: a whole number of steps from the lower bound, without the tail a sum of tenths grows. */
  word(place) {
    const steps = Math.round((Number(place) - this.min) / this.step);
    return String(Number(Math.min(this.max, this.min + steps * this.step).toFixed(2)));
  }

  next(word, by) {
    const place = this.at(word) + by * this.step;
    return this.word(Math.min(this.max, Math.max(this.min, place)));
  }

  end(by) { return this.word(by > 0 ? this.max : this.min); }
}

/** The two sliders by the name each writes on itself: the hand that moves one has nothing but the page (settings-hands.js). */
export class SettingScale {
  static of(name) {
    const [kind, ...ends] = String(name || "").split(":");
    return kind === "window" ? new WindowScale(Number(ends[0])) : new ShareScale(Number(ends[0]), Number(ends[1]));
  }
}
