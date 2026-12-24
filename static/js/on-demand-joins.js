// Those that wait to join an on-demand group, in the group's section of the list, under its head (issue #763).
//
// To find room for the files of an assembly its machine may have to compare old copies with the library, minutes of it. Nobody waits for that at a
// press: the controller keeps the wait with the group (`joining` of its answer), asks the machine until it answers, and the assembly joins by itself.
// One the group did not take stands here with the refusal until somebody has closed it.
import { errorWords, t } from "./i18n.js";
import { OnDemandTalk } from "./on-demand-talk.js";
import { Button } from "./ui-parts.js";
import { escapeHtml } from "./utils.js";

export class OnDemandJoin {
  /** `row` — one of the group's `joining`: `{cellId, name, state, switchOn, checking, why, refused}`; `name` — the assembly as the page names it,
   *  "" for the name the controller gave. */
  constructor(row, name = "") {
    Object.assign(this, row, { id: String(row.cellId) });
    this.name = name || row.name || this.id;
  }

  /** What is waited for and what comes of it, or why the group did not take the assembly. A look for room and a comparison are one wait in the same
   *  words: the machine goes from copy to copy, and the lines would jump with it. */
  get words() {
    if (this.refused) return t("onDemandJoinRefused", { error: errorWords(this.refused) });
    const waits = t({ silent: "onDemandJoinSilent", coming: "onDemandJoinComing" }[this.state] || "onDemandJoinChecking");
    return this.switchOn ? `${waits} ${t("onDemandJoinThenOn")}` : waits;
  }

  /** The copy the machine compares now, and how much of it is read; "" between two copies. */
  get copyHtml() {
    if (!this.checking) return "";
    const { file, doneBytes, bytes } = this.checking, size = (n) => OnDemandTalk.gib(n / 2 ** 20);
    return `<bdi dir="ltr" title="${escapeHtml(file)}">${escapeHtml(file)}</bdi><bdi>${escapeHtml(t("pbFactOf", { size: size(doneBytes), total: size(bytes) }))}</bdi>`;
  }

  /** Its items of the list. What moves with every reading is an item of its own: the press beside the name stays the same element, under a pointer and
   *  with the keyboard on it. `press` — the marks of the button in the group `groupId`; "" for an account that may not press. */
  items(groupId, press) {
    const id = escapeHtml(this.id), key = `${groupId}:${this.id}`;
    const state = this.refused ? "refused" : this.state === "silent" ? "silent" : "waits";
    const text = t(this.refused ? "close" : "cancel");
    const button = press === null ? "" : new Button({ kind: "quiet", text, label: `${text} · ${this.name}`, disabled: press.disabled,
      attrs: `data-od-list-press="end-join" data-od-list-group="${escapeHtml(groupId)}" data-od-list-cell="${id}" data-t="on-demand-join-end" data-t-id="${id}"` }).html();
    const html = `<div class="on-demand-join" data-t="on-demand-join" data-t-id="${id}" data-t-state="${state}"><b dir="auto">${escapeHtml(this.name)}</b>${button}`
      + `<p dir="auto">${escapeHtml(this.words)}</p></div>`;
    if (this.refused) return [{ key: `od-join:${key}`, html }];
    const copy = `<div class="on-demand-join-copy" data-t="on-demand-join-copy" data-t-id="${id}" data-t-state="${escapeHtml(this.state)}">${this.copyHtml}</div>`;
    return [{ key: `od-join:${key}`, html }, { key: `od-join-copy:${key}`, html: copy }];
  }
}
