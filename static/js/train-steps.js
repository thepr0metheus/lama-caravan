// «−» and «+» beside a number of the train (#750, train-view.js `amountInput`): a press changes the number by one and has the plan counted anew, as a
// number typed and left does.
//
// The answer to one press draws the button under the next one anew. Chrome gives a mouse or the space bar that was pressed on the old button and let go
// on the new one no click, so such a press is remembered from its start (`press`) and made at its end (`release`). A finger needs no help: its tap goes
// to the button drawn in the place of the old one.
export class TrainSteps {
  static BUTTON = "[data-train-adjust]";

  /** `train` — the panel's TrainInteraction: its view, its typed words and its asking. */
  constructor(train) {
    this.train = train;
    this.pressed = null;
  }

  /** The press of `button` made: the number one further, or nothing at the end of what its alias takes. A row with no number yet is typed first. While the plan
   *  of a record another hand saved is on its way (TrainCommit.again) there is nothing to count from. */
  make(button) {
    const train = this.train;
    const input = button.parentElement.querySelector("input"), id = input.dataset.trainValue;
    const view = train.view(train.draft || train.current);
    if (!view) return input.focus();
    const { next, bound } = view.stepped(view.rows.find((row) => row.key === id), Number(button.value));
    if (Number.isNaN(next) || train.saving) return input.focus();
    if (bound !== null) return;
    train.inputs[id] = String(next);
    train.draw();
    return train.recheck(id);
  }

  /** A press of a mouse or of the space bar begun on `target`; null: one that needs no help. */
  press(target) {
    this.pressed = target?.closest(TrainSteps.BUTTON) ?? null;
  }

  /** The same press let go on `target`. */
  release(target) {
    const pressed = this.pressed, now = target.closest(TrainSteps.BUTTON);
    this.pressed = null;
    if (pressed && !pressed.isConnected && now?.dataset.trainAdjust === pressed.dataset.trainAdjust) this.make(now);
  }
}
