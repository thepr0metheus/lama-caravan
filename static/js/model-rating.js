import { CaravanIcon } from "./caravan-icons.js";
// The owner's like or dislike of a model (rust/crates/admin/src/models/notes.rs, ModelRatings; the owner, 2026-10-31: "likes or dislikes on the
// models at /machine, so that later, where we choose them and in the store of saved models, these marks are seen"). One mark for all its
// quants, kept by the model's folder as its description is. One rule for what a mark is called and drawn, on every page that shows one:
// /hf says its words from a table of its own, so a page hands in its own words. A model with no mark draws nothing: no mark is no opinion.
//
// A mark is COUNTED (issue #180, the owner, 2026-11-23: «можно ставить несколько лайков и дизлайков и чтобы было бы видно «×2»... нажал
// 2 раза лайк = 👍2, нажал после этого 1 дизлайк = 👍1. Если нажал 10 дизлайков = 10 дизлайков. Нажал после этого 2 лайка = 8 дизлайков»):
// a model carries ONE number, how many more times its like was pressed than its dislike, so the two kinds are not two tallies that have to
// be reconciled but one mark that moves. Its sign says which kind stands on the model, its size how deep. The CONTROLLER counts the presses
// (`ModelRatings::press`): two pages of one model that each press once after reading the same map are two presses, and a page answering with
// a sum of its own view would lose one — what is counted here is only the look shown before the answer comes back, with the same two steps.
import { LibraryPath } from "./library-path.js";
import { escapeHtml } from "./utils.js";

export class ModelRating {
  static GLYPHS = { like: CaravanIcon.html("like"), dislike: CaravanIcon.html("dislike") };
  static WORDS = { like: "ratingLike", dislike: "ratingDislike" };
  /** What one press of each kind does to the model's number: the same two steps the controller counts with (`ModelRatings::PRESSES`),
   *  so the look a press shows at once and the number the answer brings back are never two different sums. */
  static STEPS = { like: 1, dislike: -1 };

  /** What a map holds for a model as a number of presses; anything else it holds — a word an older caravan left, a text, nothing — is
   *  no presses, which is how an absence is told from a mark without a third state between them. */
  static number(presses) {
    return Number.isInteger(presses) ? presses : 0;
  }

  /** Which kind a number of presses is the mark of; "" for a model nobody pressed, and for one whose presses are not a number. */
  static kind(presses) {
    const count = ModelRating.number(presses);
    return count > 0 ? "like" : count < 0 ? "dislike" : "";
  }

  /** The mark on a model's folder in the controller's map: how many more times its like was pressed than its dislike, 0 for a model
   *  with no mark. */
  static of(ratings, model) {
    const said = model && Object.prototype.hasOwnProperty.call(ratings || {}, model) ? ratings[model] : 0;
    return ModelRating.number(said);
  }

  /** The mark of the model a path of the library lies in. */
  static ofPath(ratings, path) {
    return ModelRating.of(ratings, new LibraryPath(path).model());
  }

  /** How deep a mark is: the presses behind it, whichever way they point. */
  static count(presses) {
    return Math.abs(ModelRating.number(presses));
  }

  /** What a press of `kind` leaves on a model whose mark is `presses` (issue #180): the number moves, it never takes the mark away —
   *  2 presses of the like then 1 of the dislike is 1, and 10 of the dislike then 2 of the like are 8 dislikes. The controller counts
   *  the same two steps and answers with what it kept; its number is the one that stays. */
  static pressed(presses, kind) {
    return ModelRating.number(presses) + (ModelRating.STEPS[kind] || 0);
  }

  /** A mark's number, drawn: `×8` for eight likes and for eight dislikes alike, the glyph beside it says which (issue #180, the owner:
   *  «показывать счётчик, например как 👍 2»). Drawn by both readings of a mark — the read-only `markHtml` and the box of buttons
   *  `buttonsHtml` draws — so a list never says the number one way and a card another. A mark of ONE press is kept in the drawing with
   *  nothing to say (`hidden`) rather than left out: one press is what a bare glyph already says, and a press writes the number that
   *  stands in place instead of adding a node the row was not measured with. */
  static countHtml(presses) {
    const count = ModelRating.count(presses);
    return `<span class="model-mark-count" data-t="model-mark-count" data-t-state="${ModelRating.kind(presses)}" data-t-score="${ModelRating.number(presses)}"`
      + `${count > 1 ? "" : " hidden"}>×${count}</span>`;
  }

  /** The mark as a list shows it: its glyph and, once it counts more than one press, its number. */
  static markHtml(presses, words) {
    const kind = ModelRating.kind(presses);
    if (!kind) return "";
    const said = escapeHtml(`${words(ModelRating.WORDS[kind])} ×${ModelRating.count(presses)}`);
    return `<span class="model-rating" data-t="model-rating" data-t-state="${kind}" data-t-score="${ModelRating.number(presses)}"`
      + ` title="${said}" aria-label="${said}">${ModelRating.GLYPHS[kind]}${ModelRating.countHtml(presses)}</span>`;
  }

  /** The two buttons that set it, and the number of presses they are presses of after them: `hook` the attribute a test finds the buttons
   *  by, spelled whole where it is given (scripts/testability_names.py reads it there), `cls` the box's class where a page places it.
   *  The BOX is what a press writes (`mark`), which is why it carries `model-mark-box` beside the page's own class: the number belongs to
   *  the pair of buttons, not to one of them. */
  static buttonsHtml(model, presses, words, { cls = "", hook = "" } = {}) {
    const name = escapeHtml(String(model));
    const kind = ModelRating.kind(presses);
    const one = (key) => {
      const said = escapeHtml(words(ModelRating.WORDS[key]));
      const on = kind === key;
      return `<button type="button" class="model-rate-btn${on ? " is-on" : ""}" aria-pressed="${on}" data-model-rate="${key}" data-model-rate-for="${name}"`
        + ` ${hook} data-t-id="${name}:${key}" title="${said}" aria-label="${said}">${ModelRating.GLYPHS[key]}</button>`;
    };
    return `<span class="${[escapeHtml(cls), "model-mark-box"].filter(Boolean).join(" ")}" data-model-rate-box data-t="model-rate-box" data-t-id="${name}"`
      + `>${one("like")}${one("dislike")}${ModelRating.countHtml(presses)}</span>`;
  }

  /** What the box of buttons says when the model's presses become `presses`, written in place by the rule its drawing uses
   *  (`buttonsHtml`). Given one of its buttons or the box itself, the box is written: the number is the pair's, and a press on either
   *  button moves it. Nothing happens to a button drawn outside a box — the number it would write is not there to write. */
  static mark(el, presses) {
    const box = el?.closest?.(".model-mark-box");
    if (!box) return;
    const kind = ModelRating.kind(presses);
    for (const button of box.querySelectorAll?.("[data-model-rate]") || []) {
      const on = button.dataset.modelRate === kind;
      button.classList?.toggle?.("is-on", on);
      button.setAttribute?.("aria-pressed", String(on));
    }
    const count = box.querySelector?.("[data-t='model-mark-count']");
    if (!count) return;
    count.dataset.tState = kind;
    count.dataset.tScore = String(ModelRating.number(presses));
    count.hidden = ModelRating.count(presses) < 2;
    count.textContent = `×${ModelRating.count(presses)}`;
  }
}
