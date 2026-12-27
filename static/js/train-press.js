// A press belongs to the plan under the finger, even when the panel changes before release.
export class TrainPress {
  /** Keep the native range control through its final change event, which may follow pointerup. */
  static ratio(editor, { target, pointerId }) {
    editor.press?.abort();
    const doc = target.ownerDocument;
    const press = editor.press = new AbortController();
    const { signal } = press;
    editor.holdRatio = () => target.isConnected;
    signal.addEventListener("abort", () => { editor.holdRatio = null; }, { once: true });
    const release = () => setTimeout(() => {
      if (signal.aborted) return;
      press.abort();
      editor.draw();
    }, 0);
    const end = event => { if (event.pointerId === pointerId) release(); };
    doc.addEventListener("pointerup", end, { capture: true, signal });
    doc.addEventListener("pointercancel", end, { capture: true, signal });
    doc.defaultView?.addEventListener("blur", release, { signal });
  }

  // A redraw can lose a mouse click but Chrome retargets a tap to the new button.
  // Validate the release at the finger and the subsequent click against the original choice.
  static remember(editor, event) {
    if (event.button || !event.isPrimary) return;
    if (event.target.hasAttribute?.("data-train-ratio")) return this.ratio(editor, event);
    const touch = event.pointerType === "touch";
    const button = event.target.closest(touch ? "[data-train-action]" : ".train-commit button");
    editor.tap = null;
    const wagon = editor.wagonOf(event.target);
    if (!wagon && (button?.ariaDisabled === "true" || !button?.dataset.trainAction || (!touch && button.dataset.trainAction === "retry"))) return;
    editor.press?.abort();
    const press = editor.press = new AbortController();
    const options = { capture: true, signal: press.signal };
    const doc = (wagon || button).ownerDocument;
    const { pointerId } = event;
    const { address, revision } = editor;
    doc.addEventListener("pointercancel", cancel => {
      if (cancel.pointerId !== pointerId) return;
      press.abort();
      if (wagon) editor.draw();
    }, options);
    if (wagon) {
      const plan = editor.wagonPlan();
      const matches = target => target === wagon && editor.address === address && editor.wagonPlan() === plan;
      // A catalog may add another file wagon. Paint it after the native click, or on cancellation.
      editor.holdWagon = () => wagon.isConnected && matches(wagon);
      press.signal.addEventListener("abort", () => { editor.holdWagon = null; }, { once: true });
      doc.addEventListener("pointerup", up => {
        if (up.pointerId !== pointerId) return;
        press.abort();
        const target = doc.elementFromPoint(up.clientX, up.clientY)?.closest("[data-machine-part]");
        if (matches(target)) {
          editor.tap = { pointerId, matches };
          return;
        }
        if (target?.dataset.wagon === wagon.dataset.wagon && editor.wagonPlan() !== plan) editor.pickAgain = true;
        editor.draw();
      }, options);
      return;
    }
    const action = button.dataset.trainAction;
    const value = button.value;
    const matches = target => target?.dataset.trainAction === action && target.value === value
      && editor.address === address && (action === "cancel" || editor.revision === revision) && editor.panel?.contains(target);
    doc.addEventListener("pointerup", up => {
      if (up.pointerId !== pointerId) return;
      press.abort();
      const target = doc.elementFromPoint(up.clientX, up.clientY)?.closest("[data-train-action]");
      if (!matches(target)) return;
      if (touch) editor.tap = { pointerId, matches };
      else if (!button.isConnected) editor.act(action, value);
    }, options);
  }
}
