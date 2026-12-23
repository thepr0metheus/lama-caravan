// The table of the «Settings» step as a person reads it (issue #752), for the two tests that press it: the step of a saved build (test_js_cell_settings.py)
// and of a new one (test_js_launch_settings_step.py). The table is one, and so is its reading. `at`: the page, or a part of it (_js_dom.mjs).
import { seen } from "./_js_dom.mjs";

/** A setting as a person reads it: what its field says — in brackets what an empty one offers —, what stands beside the field, its words in the command, and the
 *  state the tests of the page find it by. */
export const read = (at, id) => {
  const row = at.querySelector(`[data-setting-row="${id}"]`);
  if (!row) return null;
  const said = row.querySelector(".sf-said"), box = row.querySelector(".sf-box input") || row.querySelector(".vc-input");
  return [said ? seen(said) : box ? box.value || `(${box.placeholder})` : seen(row.querySelector('.sr-field [aria-pressed="true"]')), seen(row.querySelector(".sr-note")), seen(row.querySelector(".sr-line")), row.dataset.tState];
};
const inSight = (one) => !one.closest(".is-away");
/** The groups that stand, by their heads: each with the settings in it. */
export const groups = (at) => at.querySelectorAll(".setting-group").filter(inSight).map((one) => [seen(one.querySelector(".setting-group-head")), one.querySelectorAll("[data-setting-row]").filter(inSight).map((row) => row.dataset.settingRow)])
  .filter(([, rows]) => rows.length);
export const ids = (at) => groups(at).flatMap(([, rows]) => rows);
export const facts = (at) => at.querySelectorAll('[data-t="machine-build-fact"]').map((one) => seen(one));
/** The lines about the whole step, each with its hook's state and its press. */
export const says = (at) => at.querySelectorAll(".setting-say").map((one) => ({ words: seen(one), tone: one.classes.find((name) => name.startsWith("is-")) ?? "", state: one.dataset.tState ?? "", press: one.querySelector("button") ? seen(one.querySelector("button")) : "" }));
export const acts = (at) => at.querySelectorAll(".setting-act").map((one) => seen(one));
/** The launch command as it stands: its state, its words with what each is of, and what is said in its place. */
export const command = (at) => {
  const one = at.querySelector(".setting-command");
  return { state: one.dataset.tState, words: one.querySelector(".setting-command-words")?.querySelectorAll("span").map((run) => `${run.classes[0].slice(7)}: ${seen(run)}`) ?? [], gap: seen(one.querySelector(".setting-command-gap")) };
};
/** The bar under the settings: its words and its buttons. */
export const bar = (desk) => ({ words: seen(desk.foot.querySelector(".cw-dirty-text")), presses: desk.foot.querySelectorAll("button").map((one) => `${seen(one)}${one.disabled ? " (shut)" : ""}`) });
