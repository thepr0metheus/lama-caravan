// The password this tab remembers, for a quarter of an hour by the clock (#778). A timer stands still while the computer sleeps, so the timer here only wakes the page: whether the
// password is remembered yet is asked of the clock each time. It is in this object alone, and no storage of the browser holds it.
export class PasswordMemory {
  static MINUTES = 15;

  /** `gone()`: its time is over. `now()`: the clock, in milliseconds. */
  constructor(gone, now = () => Date.now()) {
    Object.assign(this, { gone, now, word:"", at:0 });
  }

  /** How long it is remembered yet, in milliseconds. A clock set back says nothing of that, and the password is let go. */
  get left() {
    const past = this.now() - this.at;
    return this.word && past >= 0 ? Math.max(0, PasswordMemory.MINUTES * 60000 - past) : 0;
  }

  get password() {
    if (!this.left) this.forget();
    return this.word;
  }

  keep(word) {
    this.forget();
    this.word = word;
    this.at = this.now();
    this.wake();
  }

  wake() {
    this.timer = setTimeout(() => {
      if (this.left) return this.wake();
      this.forget();
      this.gone();
    }, this.left);
  }

  forget() {
    clearTimeout(this.timer);
    this.word = "";
  }
}
