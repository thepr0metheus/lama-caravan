#!/usr/bin/env python3
"""#794. Signing out (static/js/sign-out.js): the sign-in page comes once the caravan has heard the request, and a page it did not hear stays and says so. Every page that has the
button goes this one way.

The module is loaded for real, the network is made up; no browser, no controller.

Run: python3 scripts/test_js_sign_out.py
"""
import json
import re
from pathlib import Path

from _js_pins import run

STATIC = Path(__file__).resolve().parent.parent / "static"

PREAMBLE = r"""
import "./_js_globals.mjs";
const { SignOut } = await import("../static/js/sign-out.js");
const { setLang } = await import("../static/js/i18n.js");
await setLang("en");
const WAY = "/api/auth/logout", heard = globalThis.fetch;
const toast = { textContent: "", classList: { add() {}, remove() {} } };
document.getElementById = (id) => (id === "toast" ? toast : null);
const reset = () => { globalThis.fetch = heard; globalThis.__fetchCalls.length = 0; globalThis.__fetchReply = {}; toast.textContent = ""; };
/** Where the page is after who sits at it pressed «Log out», and what it says. */
const pressed = async (...stays) => { const view = { location: { href: "/models" } }; await new SignOut(view, ...stays).ask(); return [view.location.href, toast.textContent]; };
"""

PINS = [
    ("heard", "", "[await pressed(), globalThis.__fetchCalls.map((one) => [one.path, one.method])]", '[["/login", ""], [["/api/auth/logout", "POST"]]]', "the caravan heard it: the sign-in page, and not a word more"),
    ("silent", "globalThis.fetch = async () => { throw new TypeError('Failed to fetch'); };", "await pressed()", '["/models", "You are still signed in. The caravan did not answer"]',
     "nobody answered: the page stays and says who is signed in and why"),
    ("refused", "globalThis.__fetchReply[WAY] = { __status: 503, error: 'the accounts are not read' };", "await pressed()", '["/models", "You are still signed in. the accounts are not read"]',
     "a refusal is no way out either, and its own words are said"),
    ("ended", "globalThis.__fetchReply[WAY] = { __status: 401, error: 'authentication required' };", "await pressed()", '["/login", ""]', "a session that has ended by itself: the sign-in page"),
    ("own_words", "globalThis.fetch = async () => { throw new TypeError('Failed to fetch'); }; const said = [];", "[await pressed((why) => said.push(why)), said]",
     '[["/models", ""], ["The caravan did not answer"]]', "a page with a table of words of its own says it itself"),
]


def pages():
    """What is wrong with the pages: each that has the button calls the one function, and nobody else asks the caravan to end a session."""
    modules = {path.name: path.read_text(encoding="utf-8") for path in (STATIC / "js").glob("*.js")}
    wrong = [f"{name}: asks to end the session by itself" for name, text in modules.items() if "/api/auth/logout" in text and name != "sign-out.js"]
    pressed = {name for name, text in modules.items() if "userMenuLogout" in text}
    wrong += [f"{name}: its button goes another way" for name in sorted(pressed) if not re.search(r"userMenuLogout[^\n]*\n?(?:[^\n]*\n){0,6}?[^\n]*new SignOut\(", modules[name])]
    if len(pressed) < 9:
        wrong.append(f"only {len(pressed)} pages have the button")
    return wrong


if __name__ == "__main__":
    code = run("js sign-out", "_js_sign_out_probe.mjs", PREAMBLE, [(pid, setup, expr, json.dumps(json.loads(exp), ensure_ascii=False, separators=(",", ":")), msg) for pid, setup, expr, exp, msg in PINS])
    found = pages()
    print("the pages' buttons: FAILED" if found else "the pages' buttons OK: every one goes the one way", *found, sep="\n  - ")
    raise SystemExit(code or bool(found))
