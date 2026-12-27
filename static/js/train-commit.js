// #704. The panel under the map, written by its parts, and what stands at its right: nothing until a person changes something, then what the
// change will do and its two buttons. A part whose words did not change keeps its elements: the field under the caret, the button under the
// finger, the paragraph a screen reader listens to.
import { BuildEdit } from "./build-edit.js";
import { InPlace } from "./in-place.js";
import { RackFace } from "./rack-face.js";
import { RackPosition } from "./rack-gauge.js";
import { TrainChange } from "./train-change.js";
import { TrainView } from "./train-view.js";
import { t } from "./i18n.js";
import { escapeHtml as esc } from "./utils.js";

export class TrainCommit {
  static places = { body: ".train-body", note: ".train-note", reason: ".train-reason", line: ".train-line", acts: ".train-acts" };

  static whole({ body, note, reason, line, acts }) {
    return `<div class="train-body">${body}</div><div class="train-commit"><span class="train-note" aria-live="polite">${note}</span>`
      + `<div><div class="train-said"><p class="train-reason" aria-live="polite">${reason}</p><p class="train-line" aria-live="polite">${line}</p></div>`
      + `<div class="train-acts">${acts}</div></div></div>`;
  }

  constructor(editor, view = editor.view()) {
    Object.assign(this, { editor, view });
    // A wagon in hand decides nothing yet: the lane under it says what it meets there.
    this.over = !!editor.laneId && !editor.dropped;
    this.replaying = !!editor.mine && (!!editor.mine.proposal || editor.mine.asked || editor.dirty.size > 0);
    this.edited = this.replaying || (!!view && (!!editor.draft || editor.asked || editor.dirty.size > 0));
    // The controller has the plan of the whole change.
    this.weighed = !!editor.draft && !editor.asked && !editor.dirty.size;
    this.reason = (this.edited || (editor.stale && editor.refreshing)) && !this.over ? this.blocked() : null;
  }

  /** Why the change cannot be applied yet: its state and its words. Null: it can. */
  blocked() {
    const { saving, failure, pending, dirty } = this.editor;
    if (saving) return ["saving", t("trainSaving")];
    if (this.editor.refreshing) return ["weighing", t("trainWeighing")];
    if (failure) return ["refused", failure];
    if (pending || this.replaying) return ["weighing", t("trainWeighing")];
    if (!dirty.size) return null;
    return [...dirty].some((id) => this.editor.checkedIn(id)) ? ["unchecked", t("trainUnchecked")] : ["unplaced", t("trainUnplaced")];
  }

  parts() {
    const { editor, view } = this;
    if (!editor.key) return { body: RackFace.empty(), note: "", reason: "", line: "", acts: "" };
    return { body: TrainView.panel(editor, view), note: this.note(), reason: this.reasonHtml(), line: this.line(), acts: this.acts() };
  }

  /** At the left: what moves, and what the controller says of it while the right side has nothing to say. */
  note() {
    const { editor, view } = this;
    const { local, failure, pending, pickAgain, changed } = editor;
    const aside = !this.edited || this.over;
    const said = aside && failure && !editor.refreshing ? `<span role="alert">${esc(failure)}</span>` : aside && pending ? esc(t("loading"))
      : pickAgain ? esc(t("rackPickAgain")) : changed ? esc(t("rackChanged")) : "";
    if (!view) return local && editor.initial && !pending ? said : "";
    const moved = (view.train.changes || []).map((change) => view.rows.find((row) => row.key === (change.aliasId || change.kind))?.words).filter(Boolean);
    const moving = (editor.draft || editor.hover) && moved.length
      ? [t("trainMoved", { size: TrainView.size(view.train.changedBytes) }), moved.join(" + ")].join(" · ") : "";
    const help = local && view.rows.length === 1 ? "trainModelOnly" : local && !local.planned ? "trainProposal" : "rackHelp";
    return [esc(moving), said || (moving ? "" : esc(t(help)))].filter(Boolean).join(" ");
  }

  reasonHtml() {
    if (!this.reason) return "";
    const [state, words] = this.reason;
    return `<span data-t="machine-train-reason" data-t-state="${state}"${state === "refused" ? ' role="alert"' : ""}>${esc(words)}</span>`;
  }

  /** The line that stands: what the change waits for, or what was saved. A refusal has the room alone. */
  line() {
    const { run, draft } = this.editor;
    const refused = this.reason?.[0] === "refused";
    const editor = this.editor;
    const dismiss = () => { if (editor.run === run) editor.draw(); };
    const key = !this.edited ? run?.line("train", dismiss) : refused ? "" : run?.ahead("train", this.weighed ? TrainView.launch(draft) : null);
    return key ? `<span data-t="machine-train-line" data-t-state="${key}">${esc(t(key))}</span>` : "";
  }

  acts() {
    const { failure, pending, saving, stale, unsupported, revision } = this.editor;
    const button = (hook, action, words, on = true) => {
      // A memory poll must not take the keyboard away from Apply. Keep its focus key but refuse every press.
      const waits = action === "save" && this.editor.refreshing && this.weighed;
      const key = on || waits ? ` data-train-action="${action}"` : "";
      const off = waits ? ' aria-disabled="true"' : on ? "" : " disabled";
      return `<button type="button" data-machine-own ${hook}${key}${off}>${esc(t(words))}</button>`;
    };
    const retry = button('data-t="machine-train-retry"', "retry", "trainRetry", !this.editor.refreshing);
    if (!this.edited) return !unsupported && (stale || (failure && !this.over) || (!this.view && !pending)) ? retry : "";
    const ready = this.weighed && !this.reason;
    // Another plan is another button: a press that began on the plan before it applies nothing (TrainPress.remember).
    return button('data-t="machine-train-discard"', "cancel", "cwDirtyDiscard", !saving)
      + ((stale || (this.replaying && failure)) && !this.editor.refreshing ? retry : button(`data-t="machine-train-apply" data-train-plan="${revision}"`, "save", "cwDirtyApply", ready));
  }

  /** «Apply»: a saved assembly is saved with the change. A new one is saved nowhere yet, and the change goes into its launch. */
  async apply() {
    const { editor } = this;
    const { draft, local } = editor;
    if (local) {
      if (!local.active) return;
      this.settle(draft);
      editor.own = true;
      local.apply(draft.train);
      editor.own = false;
      return;
    }
    const change = new TrainChange(this);
    // A pending save outlives this panel. Let the browser ask before it abandons the request.
    const pending = new AbortController();
    globalThis.addEventListener?.("beforeunload", event => event.preventDefault(), { signal: pending.signal });
    try {
      if (await change.fresh()) await this.write(change, draft, pending);
    } finally {
      pending.abort();
    }
  }

  async write(change, draft, pending) {
    const { editor } = this;
    const { run } = change;
    const stamp = change.here ? ++editor.serial : null;
    if (change.here) this.beginSave();
    try {
      const result = await editor.write("/api/topology/server-cell/save-config", change.body);
      if (result?.ok === false) throw result;
      BuildEdit.saySaved(result);
      // The person may look at another assembly by now. The save is remembered all the same.
      pending.abort();
      run.save("train", result?.restartPending);
      run.note("train", TrainView.launch(draft));
      if (stamp !== editor.serial) return;
      // Another hand may have saved right after this save: the first record read now is mine only if it is the one the controller kept of it (#793).
      editor.own = { record: result?.saved || null };
      this.settle(draft);
      // Until the board reads the save back, a plan asked anew is of what was saved.
      editor.initial = editor.request(draft);
      editor.draw();
      // A board that cannot be read refuses nothing: its next reading brings the record.
      await Promise.resolve(editor.saved()).catch(() => {});
    } catch (failure) {
      const late = (failure?.data || failure)?.key === "buildChangedMeanwhile", error = late ? t("rackChanged") : failure;
      if (stamp === editor.serial) {
        editor.failure = error;
        editor.own = false;
        // Another hand's save came after `fresh` had read the board (#787): their record is read, and the change is laid over it (`again`).
        if (late) await Promise.resolve(editor.saved()).catch(() => {});
      } else change.refused(error);
    }
    if (stamp !== editor.serial) return;
    editor.saving = false;
    const id = editor.checkAfter;
    editor.checkAfter = null;
    if (id) editor.recheck(id);
    editor.draw();
    editor.refresh();
  }

  beginSave() {
    const { editor } = this;
    editor.changed = false;
    editor.saving = editor.own = true;
    // Invalidate the owner of every earlier TrainCarry before releasing a held pointer.
    editor.address = { ...editor.address };
    editor.release?.();
    editor.release = editor.holding = null;
    editor.selected = "";
    editor.draw();
  }

  /** The plan of a record another hand saved, and over it the change made here and not applied (#750): the plan that change began with, its last question, the
   *  numbers typed, and whether one of them was asked about. The change is asked about anew over what is saved now. */
  async again({ current, proposal, inputs, asked }) {
    // An object of its own: the editor holds another one once one more record comes, and none once the person lets the change go.
    const { editor } = this, mine = { current, proposal, inputs, asked };
    Object.assign(editor, { mine, inputs });
    await editor.preview();
    if (editor.mine !== mine || !editor.current) return;
    // A different engine may have no command for a number typed here or carried by the previous proposal.
    const changed = proposal ? BuildEdit.changed(current.train.values, proposal.values) : [];
    const touched = new Set([...editor.dirty, ...changed, proposal?.placement.aliasId]);
    const missing = editor.view().rows.find(row => touched.has(row.key) && row.part.missingCommand);
    if (missing) {
      editor.mine = null;
      editor.asked = true;
      return editor.reject(missing.part.stillWords());
    }
    if (proposal) {
      const { initial } = editor, was = current.train;
      const over = (saved, from, to) => BuildEdit.laid(saved, BuildEdit.changed(from, to), to);
      const config = over(initial.config, was.config, proposal.config);
      // The places of the parts are one field: of it too only what was moved here.
      if (config.trainLayout) config.trainLayout = over(initial.config.trainLayout, was.config.trainLayout, proposal.config.trainLayout);
      await editor.preview(proposal.placement, "", { ...initial, config, ...(proposal.values ? { values: over(initial.values, was.values, proposal.values) } : {}) });
    }
    if (editor.mine !== mine) return;
    if (mine.asked && !editor.failure) for (const id of editor.dirty) await editor.recheck(id);
    if (editor.mine !== mine) return;
    editor.mine = null;
    if (editor.draft) editor.changed = true;
    editor.draw();
  }

  /** The person's change is what stands now. A number typed meanwhile stays theirs. */
  settle(answer) {
    const { editor } = this;
    editor.current = answer;
    editor.draft = editor.proposal = null;
    editor.laneId = editor.selected = "";
    editor.cardsOpen = editor.changed = false;
    for (const id of Object.keys(editor.inputs)) if (!editor.dirty.has(id)) delete editor.inputs[id];
  }

  /** The field already says what was typed: its element is not touched. */
  typed() {
    const { editor, view } = this;
    editor.panel.trainParts = { ...editor.panel.trainParts, body: TrainView.panel(editor, view) };
    this.paint();
  }

  paint() {
    const { panel, pending, hover, holdWagon, mine } = this.editor;
    const was = panel.trainParts;
    const now = this.parts();
    // A press lies on a wagon: its element lives until the click.
    if (was && (this.editor.holdRatio?.() || (!pending && !hover && holdWagon?.()))) now.body = was.body;
    // The plan of a record another hand saved is on its way: the wagons stand as they were, and with them the field that has the keyboard.
    if (mine && pending && !this.view && was?.body.includes("train-wagons")) now.body = was.body;
    const changed = Object.keys(now).filter((part) => now[part] !== was?.[part]);
    if (!changed.length) return;
    const position = panel.ownerDocument && new RackPosition(panel);
    const places = changed.map((part) => was && panel.querySelector?.(TrainCommit.places[part]));
    if (places.every(Boolean)) places.forEach((place, i) => {
      const part = changed[i];
      // A poll changes the state of the lone Retry, never the button under the pointer.
      if (part === "acts" && !this.edited && this.editor.stale && place.ownerDocument) {
        InPlace.write(place, `<div class="train-acts">${now.acts}</div>`);
      } else place.innerHTML = now[part];
    });
    else panel.innerHTML = TrainCommit.whole(now);
    panel.trainParts = now;
    position?.restore(panel);
  }
}
