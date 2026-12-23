// What an assembly's own page says of its start, between its summary and its conversation (the Summary & talk node, launch-cell-stage.js):
// why its last start was refused, and — for an assembly of a switched-off on-demand group — that the group is off, with the press that
// switches it on.
//
// Until issue #746 a row of the group stood here (issue #335): which group of the machine the assembly is in, «Into the group», «Out of the
// group». The owner took it off on 2026-12-22 (#737, remark 8): an assembly is carried into its group and out of it in the list beside the
// lanes (on-demand-drop.js), and in the group a person just writes to it (on-demand-talk.js). What the row said of a start stays, and needs no
// group to be said: a refusal is the assembly's, whatever the machine's groups.
import { errorWords, lang, t } from "./i18n.js";
import { hasKey } from "./i18n-data.js";
import { Button } from "./ui-parts.js";
import { escapeHtml } from "./utils.js";

/** The last refusal of an assembly's start, as the controller keeps it with the assembly (`startRefusal` of its server row in `GET /api/topology`:
 *  `{error, key, params, at}`, one per assembly). The controller decides what a refusal is and when it goes: it erases it when the assembly
 *  begins to run, whoever started it, and the next answer then says null — no timer and no press of the page takes it off. */
export class OnDemandRefusal {
  /** The start of a member of a switched-off group (`StartRule`, rust/crates/admin/src/fleet/on_demand/switching.rs). */
  static GROUP_OFF = "onDemandStartGroupOff";

  /** What the machine `node` says of the last refused start of the assembly `cellId`: `{words, key}`, or null where there is nothing to say.
   *  Three absences, each a null and none a guess: the field is `null` — no refusal; the field is not there — a controller of before #346, which
   *  does not keep one; and a record that says neither a key the page has words for nor an English sentence — a refusal with no reason has no
   *  words, and the page makes none up. The words are the page's language where the controller keyed the refusal, else the sentence as it came. */
  static read(node, cellId) {
    const id = String(cellId || "");
    const server = id ? (node?.servers || []).find((one) => String(one?.cellId) === id) : null;
    const record = server?.startRefusal;
    if (!record || typeof record !== "object") return null;
    const key = String(record.key || "");
    const keyed = key !== "" && hasKey(lang, key);
    if (!keyed && !String(record.error || "").trim()) return null;
    return { words: errorWords(record), key: keyed ? key : "" };
  }
}

export class OnDemandStart {
  /** @param refusal the last refusal of the start (OnDemandRefusal.read), null for none; @param off the switched-off group the assembly is in,
   *  for an account that may switch it on, null otherwise; @param refused the words of the last refusal of that switch. */
  constructor({ cellId, refusal = null, off = null, refused = "" }) {
    Object.assign(this, { cellId, refusal, off, refused });
  }

  /** "" — nothing of the start is to be said. The refusal has no `role="alert"`: it is a state the controller keeps; the switch's own is an answer
   *  to the press just made. The group that is off is said once: by the refusal where the start was refused for it, else by a line. */
  html() {
    const { refusal, off } = this;
    if (!refusal && !off) return "";
    const why = refusal ? `<p class="launch-cell-start-words is-refused" data-t="on-demand-cell-refusal" data-t-state="${escapeHtml(refusal.key || "plain")}">${escapeHtml(refusal.words)}</p>` : "";
    return `<div class="launch-cell-start" data-t="on-demand-cell-start" data-t-id="${escapeHtml(this.cellId)}">${why}${off ? this.offHtml() : ""}</div>`;
  }

  offHtml() {
    const says = this.refusal?.key === OnDemandRefusal.GROUP_OFF ? "" : `<p class="launch-cell-start-words">${escapeHtml(t("onDemandTalkOff"))}</p>`;
    const press = new Button({ kind: "main", text: t("pathEnableGroup"),
      attrs: `data-t="on-demand-cell-enable" data-od-enable="${escapeHtml(this.cellId)}" data-od-group="${escapeHtml(this.off.id)}"` }).html();
    return says + press
      + (this.refused ? `<p class="launch-cell-start-words is-refused" data-t="on-demand-cell-note" role="alert">${escapeHtml(this.refused)}</p>` : "");
  }

  /** The cards of a group by the names their machine gives them. */
  static cardNames(node, cards) {
    return cards.map((index) => {
      const gpu = node.gpus?.find((one) => String(one?.index) === String(index));
      return gpu?.name ? `GPU ${index} · ${gpu.name}` : `GPU ${index}`;
    }).join(", ");
  }
}
