// The group's row on an assembly's own page (issue #335, epic #299): over the conversation of the Summary & talk node, one line that says
// whether this assembly is in the machine's on-demand group and carries the one press that changes it — «Into the group» while it is
// out, «Out of the group» while it is in. It is the way in without a pointer: the drag of its row in the list beside the lanes does the same
// (issue #456, on-demand-drop.js).
//
// What is here is only what the row says. Whether an assembly may join is the controller's call (`POST /api/on-demand/group/add`:
// its cards, one group, one name at the entry): the page copies none of those rules and shows a refusal in the controller's own words.
// A viewer can read the row. The page's own rule of before — a stopped assembly is not offered the press, only a running one joins — went with the
// mockup of #453 (screen 2, the owner's of 2026-12-02): the controller takes a stopped one too, and it comes onto the card when a request does.
//
// An absence is said, never drawn as a normal value: no group on the machine, or no reading of the groups yet, is no row at all —
// «not in the group» would be a claim nobody made. An assembly the group names and the fleet no longer has (`gone`) is not here:
// its removal button is in the machine's group list (OnDemandList.lineHtml).
//
// The last refusal of the assembly's start (issue #360, the controller's #346) stands under the row for as long as the controller keeps it:
// `OnDemandRefusal` below reads it off the machine's own server row and the page does nothing else with it — no timer takes it off, no press
// of the page clears it. The controller erases it when the assembly begins to run, whoever started it, and the next answer then says null.
import { CellFit } from "./cell-fit.js";
import { errorWords, lang, t } from "./i18n.js";
import { hasKey } from "./i18n-data.js";
import { Button } from "./ui-parts.js";
import { escapeHtml } from "./utils.js";

/** The last refusal of an assembly's start, as the controller keeps it with the assembly (`startRefusal` of its server row in `GET /api/topology`:
 *  `{error, key, params, at}`, one per assembly). The controller decides what a refusal is and when it goes. */
export class OnDemandRefusal {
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

  /** The refusal as a paragraph of its own under a row; "" for none. `cls` is the look of the row it stands under, `hook` its place for a reader.
   *  No `role="alert"`: it is a state the controller keeps, not an event the operator has just caused. */
  static html(refusal, { cls, hook }) {
    if (!refusal) return "";
    return `<p class="${cls}" data-t="${hook}" data-t-state="${escapeHtml(refusal.key || "plain")}">${escapeHtml(refusal.words)}</p>`;
  }
}

export class OnDemandCellRow {
  /** Admission may permit a future move. This shortcut only offers a group for the observed or pinned cards. */
  static eligible(groups, id, server) {
    const cards = Object.entries(server?.gpuMem || {}).filter(([, mib]) => mib > 0).map(([card]) => Number(card));
    const pin = CellFit.pinOf(server);
    if (pin !== "") cards.push(Number(pin));
    const matches = groups.filter(group => {
      const verdict = group.admitOf(id);
      const takes = verdict?.cardFit?.takes;
      return verdict?.may === true && Array.isArray(takes) && takes.some(card => Number.isInteger(card) && card >= 0 && group.cards.includes(card))
        && cards.every(card => group.cards.includes(card) && takes.includes(card));
    });
    return matches.length === 1 ? matches[0] : null;
  }

  /** What the row says of the assembly `cellId`, read off the groups of its machine (`OnDemand.forHost`):
   *  `{group, state, join, leave}` — `state` is `in` or `out`; `join` is `open` (the press is drawn and works) or `none` (not drawn: it is in
   *  the group already, or the viewer may not change anything) — running or stopped alike, since issue #456; `leave` is `open` or `none`.
   *  null — there is no row: no group readable on the machine. The group the assembly is in comes first, else only an unambiguous
   *  match confirmed by the controller. An assembly the group names as `gone` has no row either. */
  static read({ groups, cellId, admin, server }) {
    const readable = (groups || []).filter((group) => !group.unreadable);
    const id = String(cellId || "");
    const group = readable.find((one) => one.member(id)) || OnDemandCellRow.eligible(readable, id, server);
    if (!group || !id) return null;
    // An assembly the group names and the fleet does not have is no page's: it has nothing to be pressed on (decision of issue #335, note 7385).
    if (group.member(id)?.gone) return null;
    const member = !!group.member(id);
    if (member) return { group, state: "in", join: "none", leave: admin ? "open" : "none" };
    return { group, state: "out", join: admin ? "open" : "none", leave: "none" };
  }

  /** The row: the group and its cards, where this assembly stands, the press, and under them the controller's refusal of the last press, as it
   *  came. `cards` names the group's cards. `refusal` is the last refusal of the assembly's start
   *  (`OnDemandRefusal.read`), drawn under all of it. "" for no row — and then no refusal either: it is the group's row that says it, and a
   *  machine with no group has none. */
  static html(reading, { cellId, cards = "", refused = "", refusal = null } = {}) {
    if (!reading) return "";
    const key = escapeHtml(String(cellId));
    const group = escapeHtml(reading.group.id);
    const says = t(reading.state === "in" ? "onDemandRowIn" : "onDemandRowOut");
    const press = reading.leave === "open"
      ? new Button({ kind: "quiet", text: t("onDemandRowLeave"), attrs: `data-t="on-demand-cell-leave" data-od-leave="${key}" data-od-group="${group}"` }).html()
      : reading.join === "none" ? ""
        : new Button({ kind: "main", text: t("onDemandRowJoin"), attrs: `data-t="on-demand-cell-join" data-od-join="${key}" data-od-group="${group}"` }).html();
    const enable = refusal?.key === "onDemandStartGroupOff" && reading.leave === "open" && reading.group.on === false
      ? new Button({ kind: "main", text: t("pathEnableGroup"), attrs: `data-od-enable="${key}" data-od-group="${group}"` }).html() : "";
    const note = refused ? `<p class="launch-cell-group-note is-refused" data-t="on-demand-cell-note" role="alert">${escapeHtml(refused)}</p>` : "";
    return `<div class="launch-cell-group" data-t="on-demand-cell" data-t-state="${reading.state}" data-t-id="${key}">`
      + `<span class="launch-cell-group-says"><strong>${escapeHtml(t("onDemandWinTitle", { cards }))}</strong> · ${escapeHtml(says)}</span>${press}${note}`
      + `${OnDemandRefusal.html(refusal, { cls: "launch-cell-group-note is-refused", hook: "on-demand-cell-refusal" })}${enable}</div>`;
  }

  static cardNames(node, cards) {
    return cards.map((index) => {
      const gpu = node.gpus?.find((one) => String(one?.index) === String(index));
      return gpu?.name ? `GPU ${index} · ${gpu.name}` : `GPU ${index}`;
    }).join(", ");
  }
}
