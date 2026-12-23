// The mark of what a local model does, one for the whole page of Routing (issue #754): on a card's tile, in a pool's row, in «Напрямую», in the
// count under a machine's name and in the panel below. Its looks differ in shape and not only in colour (static/css/pool-tiles.css), and each says
// itself in words: the state, and what comes of a request. Which look a model has is decided by ModelState (model-state.js) and nowhere else.
import { lang, t } from "./i18n.js";
import { escapeHtml } from "./utils.js";

export class ModelMark {
  /** A look → the keys of its two words: the state, and what comes of a request. */
  static WORDS = {
    live: ["pbMarkLive", "pbMarkLiveNext"],
    held: ["pbMarkHeld", "pbMarkHeldNext"],
    ask: ["pbMarkAsk", "pbMarkAskNext"],
    up: ["pbMarkUp", "pbMarkUpNext"],
    down: ["pbMarkDown", "pbMarkDownNext"],
    // Its group was switched off while it stood on a card: it ends its answers and stops.
    ending: ["pbMarkEnding", "pbMarkEndingNext"],
    // An assembly outside the group that stands on a card of a switched-on group.
    bar: ["pbMarkBar", "pbMarkBarNext"],
    // Four of one word, for what comes next is not one: refused for a while, tried again by the next request, never by itself, not known — the groups
    // did not read.
    bad: ["pbMarkBad", "pbMarkBadNext"],
    again: ["pbMarkBad", "pbMarkAgainNext"],
    dead: ["pbMarkBad", "pbMarkDeadNext"],
    unsure: ["pbMarkBad", "pbMarkIdleNext"],
    goff: ["pbMarkGroupOff", "pbMarkGroupOffNext"],
    off: ["pbMarkOff", "pbMarkOffNext"],
    // It is stopped, and the groups did not read: nobody can say whether a request brings it up.
    idle: ["pbMarkIdle", "pbMarkIdleNext"],
    // Not known, for two reasons: its machine is silent; its machine speaks and says nothing of it.
    lost: ["pbMarkLost", "pbMarkLostNext"],
    untold: ["pbMarkLost", "pbMarkUntoldNext"],
    gone: ["pbMarkGone", "pbMarkGoneNext"],
  };

  static word(look) { return t(ModelMark.WORDS[look][0]); }
  static next(look) { return t(ModelMark.WORDS[look][1]); }

  /** Both together, «живая: отвечает сразу». `grouped` — it is an assembly of a group, whose request waits for it while it comes up; outside a group
   *  nobody promises that, for its engine may refuse requests until the model is loaded. */
  static both(look, grouped = true) {
    const state = ModelMark.word(look);
    return look === "up" && !grouped ? state : t("pbMarkBoth", { state, next: ModelMark.next(look) });
  }

  /** The same as a sentence of its own, for the panel below. */
  static say(look, grouped = true) { return ModelMark.sentence(ModelMark.both(look, grouped)); }

  static sentence(words) { return words.charAt(0).toLocaleUpperCase(lang) + words.slice(1); }

  /** `beside` — the state's own word stands beside the mark: a screen reader is told it once. */
  static html(look, { beside = false, grouped = true } = {}) {
    const said = beside ? 'aria-hidden="true"' : `role="img" aria-label="${escapeHtml(ModelMark.word(look))}"`;
    return `<i class="pb-mark" data-look="${look}" ${said} title="${escapeHtml(ModelMark.both(look, grouped))}"></i>`;
  }
}
