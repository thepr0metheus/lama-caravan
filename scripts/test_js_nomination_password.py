#!/usr/bin/env python3
"""#794. The window of the answers' password on /benchmarks (nomination-password.js) while its request is on the way: it stands until the answer comes, whatever is pressed, and says
what came of it.

The module is loaded for real over a made-up dialog; no browser, no controller. A dialog here does what Chrome's does: a second Esc in a row shuts it with no question to the page.
How the window looks and works in a browser: `test_js_nominations_chrome.py --only password`.

Run: python3 scripts/test_js_nomination_password.py
"""
import json

from _js_pins import run

PREAMBLE = r"""
import "./_js_globals.mjs";
const { NominationPassword } = await import("../static/js/nomination-password.js");
const { setLang, t } = await import("../static/js/i18n.js");
await setLang("en");
const reset = () => {};
const turn = () => new Promise((done) => setImmediate(done));
/** Who hears what happened, by its name; the event says whether somebody forbade the browser to go on. */
class Heard {
  heard = {};
  addEventListener(name, run) { (this.heard[name] ??= []).push(run); }
  tell(name, more = {}) {
    const event = { ...more, stopped: false, preventDefault() { this.stopped = true; } };
    for (const run of this.heard[name] ?? []) run(event);
    return !event.stopped;
  }
}
/** The dialog: its fields are there while its markup has them, and `close` is heard after it is shut, as in a browser. */
class Dialog extends Heard {
  open = false; innerHTML = ""; shown = 0; parts = {};
  showModal() { this.open = true; this.shown += 1; }
  close() { if (this.open) { this.open = false; setImmediate(() => this.tell("close")); } }
  replaceChildren() { this.innerHTML = ""; this.parts = {}; }
  querySelector(key) {
    const [, name, value] = /\[?([\w-]+)=?([\w-]*)\]?$/.exec(key.split(",")[0]);
    return value && !this.innerHTML.includes(`${name}="${value}"`) ? null : (this.parts[key] ??= { value: "", textContent: "", disabled: false, focus() {}, select() {} });
  }
}
/** A window «Password of the answers» whose request `went` waits for `come` or `fail`, on a page with nothing else on it. */
const asked = async (typed = "the right words") => {
  const doc = Object.assign(new Heard(), { getElementById: () => box }), box = new Dialog(), made = { box, doc, told: undefined };
  const page = { doc, paint() {}, own: async () => true, load: async () => {}, rows: { button: (action, label) => `<button data-do="${action}">${label}</button>` }, data: { answers: { lock: "lock", texts: 0 } } };
  made.password = new NominationPassword(page);
  const answer = new Promise((come, fail) => Object.assign(made, { come, fail }));
  void made.password.ask("enter", { run: () => answer, opens: "nomPasswordOpens" }).then((said) => { made.told = said; });
  box.querySelector("[name=password]").value = typed;
  made.went = made.password.press("unlock");
  await turn();
  return made;
};
/** Esc as Chrome does it: the key first, then the question of the dialog, which a second one in a row is not asked. */
const esc = async ({ box, doc }, asks) => { if (doc.tell("keydown", { key: "Escape" }) && (!asks || box.tell("cancel"))) box.close(); await turn(); };
const said = ({ box }) => box.querySelector("[role=alert]").textContent;
"""

PINS = [
    ("escape_twice", "const made = await asked(); await esc(made, true); await esc(made, false); const waits = [made.box.open, made.box.shown, made.told ?? null]; made.come('the answer'); await made.went; await turn();",
     "[waits, made.box.open, made.told, made.password.memory.password]", '[[true, 1, null], false, "the answer", "the right words"]',
     "two Escs in a row leave the window that waits, and its answer comes to who asked"),
    ("a_browser_shuts_it", "const made = await asked(); made.box.close(); await turn(); const waits = [made.box.open, made.box.innerHTML !== '', made.told ?? null];"
     " made.fail(Object.assign(new Error('no'), { data: { key: 'answersWrong', error: 'no' } })); await made.went; await turn();",
     "[waits, made.box.open, said(made) === t('answersWrong')]", "[[true, true, null], true, true]",
     "a window the browser shut by itself, as a phone does at a second gesture back, stands again with what is in it, and says the refusal"),
    ("escape_after", "const made = await asked(); made.fail(new Error('no')); await made.went; const over = said(made); await esc(made, true);",
     "[over, made.box.open, made.box.innerHTML, made.told]", '["no", false, "", null]', "negative: with the answer there Esc shuts it as ever, at once, and nobody holds it"),
    ("other_keys", "const made = await asked(); const free = ['a', 'Tab', 'Enter'].map((key) => made.doc.tell('keydown', { key })); made.come(1); await made.went; await turn();"
     " const shut = made.doc.tell('keydown', { key: 'Escape' });",
     "[free, shut]", "[[true, true, true], true]", "negative: no other key is held, and with the window gone Esc is the page's own again"),
]

if __name__ == "__main__":
    raise SystemExit(run("js nomination-password", "_js_nomination_password_probe.mjs", PREAMBLE, [(pid, setup, expr, json.dumps(json.loads(exp), ensure_ascii=False, separators=(",", ":")), msg)
                                                                                                    for pid, setup, expr, exp, msg in PINS]))
