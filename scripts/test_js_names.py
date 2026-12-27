#!/usr/bin/env python3
"""The guard of the pages' names tells a name that is there from one that is not (scripts/check_js_names.py, issue #787).

Pinned on made-up modules, each a few lines long:
  * whose name a name is: a block's, a function's with its parameters and patterns, a class's, a catch's, a loop's — a declaration in
    another function is none, one below the reading is; a property, a label and a `typeof` are no reading;
  * an import that leads nowhere: no such name in the module, no such module;
  * a name given that no page reads: an export, one that is imported and used in no line, a static member read through its class, through `this`,
    through a class it extends or one that extends it, and one read by a name computed;
  * nothing to look at is said, and never passed over: no node, no modules, a module that does not parse.

Run: python3 scripts/test_js_names.py
"""
import sys
import tempfile
from pathlib import Path

from check_js_names import JsNames

_fail = []


def check(got, want, msg):
    print(("  ok  " if got == want else " FAIL ") + msg + ("" if got == want else f"\n        got  {got}\n        want {want}"))
    if got != want:
        _fail.append(msg)


#: What it is about, the module, the names nothing in it declares with the first line of each.
SCOPES = [
    ("an empty module", "", {}),
    ("a name nobody declares, by the first line that reads it", "\nlost();\nlost();", {"lost": 2}),
    ("a name written to and never declared", "lost = 1;", {"lost": 1}),
    ("a name taken under another one is there by that one alone", "import { a as b } from './x.js';\nb();\na();", {"a": 3}),
    ("a declaration in another function is none", "function one() { const lost = 1; return lost; }\nexport const two = () => lost + one();", {"lost": 2}),
    ("a declaration below the reading is one", "export const one = () => kept;\nconst kept = 1;", {}),
    ("a block's `let` ends with it", "{ let lost = 1; lost; }\nlost;", {"lost": 2}),
    ("a block's `var` is its function's, and ends with that", "function one() { { var kept = 1; } return kept; }\none(kept);", {"kept": 2}),
    ("parameters, patterns, defaults and rests", "export const f = ({ a, b: { c }, ...d }, [e, , g = lost] = [], ...h) => [a, b, c, d, e, g, h];", {"lost": 1, "b": 1}),
    ("a property is no reading, a short one is", "export const f = (o) => ({ no: o.no, 'neither': o['neither'], short });", {"short": 1}),
    ("a computed key is a reading", "export const f = (o) => ({ [made]: o[asked] });\nconst { [taken]: it } = {};\nit;", {"asked": 1, "made": 1, "taken": 2}),
    ("a function's and a class's own name stand inside them", "export const f = function own() { return own; };\nexport const g = class Own { a() { return Own; } };\nown;\nOwn;",
     {"own": 3, "Own": 4}),
    ("a catch's name ends with it", "try { it(); } catch (error) { error; }\nerror;", {"it": 1, "error": 2}),
    ("a loop's name ends with it", "for (const one of []) one;\nfor (let i = 0; i < 1; i++) i;\none;\ni;", {"one": 3, "i": 4}),
    ("a name of one case stands in the next", "switch (1) { case 0: let kept; break; default: kept; }\nkept;", {"kept": 2}),
    ("a label, new.target, import.meta and typeof are no readings", "out: for (;;) break out;\nexport function F() { return [new.target, import.meta.url, typeof maybe]; }", {}),
    ("`arguments` are a function's and no arrow's", "export function f() { return arguments; }\nexport const g = () => arguments;", {"arguments": 2}),
    ("a class: what it extends, its fields, private names, accessors and static block",
     "class A extends Base { static s = first; #p = this.#q(); #q() { return A; } get x() { return second; } static { third; } [fourth]() {} }\nA;",
     {"Base": 1, "first": 1, "second": 1, "third": 1, "fourth": 1}),
    ("a template, a tag and an optional chain", "export const f = () => tag`${lost}` + gone?.x?.();", {"tag": 1, "lost": 1, "gone": 1}),
]

#: A page of two modules and a dictionary: `en.js` is there because the guard looks into both folders.
EN = {"i18n/en.js": "export default {};"}


class Tree:
    """Made-up modules in a folder of their own, and what the guard says of them."""

    def __init__(self, modules, unread=None):
        self.modules, self.names = modules, unread or {}

    def __enter__(self):
        self.folder = tempfile.TemporaryDirectory()
        for path, text in self.modules.items():
            file = Path(self.folder.name) / "static/js" / path
            file.parent.mkdir(parents=True, exist_ok=True)
            file.write_text(text, encoding="utf-8")
        guard = type("Guard", (JsNames,), {"UNREAD": self.names})
        return guard(Path(self.folder.name))

    def __exit__(self, *_):
        self.folder.cleanup()

    @staticmethod
    def said(modules, unread=None):
        with Tree({**EN, **modules}, unread) as names:
            try:
                return names.wrong()
            except SystemExit as why:
                return str(why)


def test_scopes():
    with Tree({**EN, **{f"case{at:02}.js": text for at, (_, text, _) in enumerate(SCOPES)}}) as names:
        for at, (label, _, want) in enumerate(SCOPES):
            check(names.facts[f"static/js/case{at:02}.js"]["free"], want, label)


def test_forgotten_import():
    lamp = "export class Lamp { light() {} }\nnew Lamp();"
    check(Tree.said({"page.js": 'import { Lamp } from "./lamp.js";\nnew Lamp();', "lamp.js": lamp}), [], "a name taken from its module is there")
    check(Tree.said({"page.js": "\nnew Lamp();", "lamp.js": lamp}),
          ["static/js/page.js:2 — имя `Lamp` нигде не объявлено и не подключено; его отдаёт static/js/lamp.js"],
          "a forgotten import: the module, the line, the name and the module that gives it")
    check(Tree.said({"page.js": "// Lamp of lamp.js\nconst how = (Lamp) => Lamp;\nhow(Lamp);", "lamp.js": lamp}),
          ["static/js/page.js:3 — имя `Lamp` нигде не объявлено и не подключено; его отдаёт static/js/lamp.js"],
          "a comment and another function's parameter of that name declare nothing")
    check(Tree.said({"page.js": "lost();"}), ["static/js/page.js:1 — имя `lost` нигде не объявлено и не подключено; ни один модуль его не отдаёт"],
          "a name no module gives is said to be one")
    check(Tree.said({"page.js": "document.title = String(fetch);"}), [], "what a browser gives is there")
    check(Tree.said({"page.js": "status = name;"}), [f"static/js/page.js:1 — имя `{name}` нигде не объявлено и не подключено; ни один модуль его не отдаёт"
                                                     for name in ("status", "name")], "a window's name that reads like ours is no excuse")


def test_import_that_leads_nowhere():
    check(Tree.said({"page.js": 'import { Lamp, Shade } from "./lamp.js";\nLamp;\nShade;', "lamp.js": "export const Lamp = 1;"}),
          ["static/js/page.js:1 — подключено имя `Shade`, а static/js/lamp.js его не отдаёт"], "a name its module does not give")
    check(Tree.said({"page.js": 'import { Lamp } from "../lamp.js";\nLamp;'}),
          ["static/js/page.js:1 — подключено имя `Lamp`, а static/lamp.js его не отдаёт"], "a module that is not there")


#: What it is about, the modules, the names no page reads.
UNREAD = [
    ("an export another module takes, and one its own module reads", {"a.js": "export const taken = 1;\nexport const own = 2;\nown;",
                                                                     "b.js": 'import { taken } from "./a.js";\ntaken;'}, []),
    ("an export nobody takes, the second of a module", {"a.js": "export const own = 1;\nexport function lost() {}\nown;"}, ["a.js:2 lost"]),
    ("an import and no line that uses it is no reading, under the name it is given there too",
     {"a.js": "export const lost = 1;\nexport const gone = 2;\nexport const kept = 3;",
      "b.js": 'import { lost, gone as one, kept as two } from "./a.js";\ntwo;\nconst f = (lost) => lost;\nf({ one: 1 });'}, ["a.js:1 lost", "a.js:2 gone"]),
    ("a module taken whole by a name nobody uses", {"a.js": "export const lost = 1;", "b.js": 'import * as all from "./a.js";'}, ["a.js:1 lost"]),
    ("a module taken whole by a name that is used", {"a.js": "export const kept = 1;", "b.js": 'import * as all from "./a.js";\nall.kept;'}, []),
    ("a name a module gives on, and a page reads there", {"a.js": "export const kept = 1;", "b.js": 'export { kept } from "./a.js";',
                                                          "c.js": 'import { kept } from "./b.js";\nkept;'}, []),
    ("a module taken whole while the page runs", {"a.js": "export const taken = 1;", "b.js": 'const load = () => import("./a.js");\nload();'}, []),
    ("a static read through its class, under another name too", {"a.js": "export class A { static x = 1; static y = 2; }",
                                                                "b.js": 'import { A as Other } from "./a.js";\nOther.x;\nconst { y } = Other;\ny;'}, []),
    ("a static read through `this` of a static method, and through `this.constructor`",
     {"a.js": "class A { static x = 1; static y = 2; static go() { return this.x; } it() { return this.constructor.y; } }\nA.go();\nnew A();"}, []),
    ("a static read through the class of an object nobody names", {"a.js": "class A { static x = 1; }\nexport const f = (one) => one.constructor.x;\nf(new A());"}, []),
    ("a static read through a class that extends it, and by one it extends",
     {"a.js": "class A { static x = 1; static go() { return this.y; } }\nclass B extends A { static y = 2; }\nB.go();\nB.x;"}, []),
    ("a static read by a name computed", {"a.js": "class A { static x = 1; }\nexport const f = (key) => A[key];\nf();"}, []),
    ("a static nobody reads, though another object has a member of that name",
     {"a.js": "class A { static own = 1; static reading = 2; }\nA.own;\ndocument.reading;"}, ["a.js:1 A.reading"]),
]


def test_nobody_reads():
    for label, modules, want in UNREAD:
        with Tree({**EN, **modules}) as names:
            check([f"{path.removeprefix('static/js/')}:{line} {name}" for path, line, name in names.unread()], want, label)
    dead = {"a.js": "export const lost = 1;"}
    check(Tree.said(dead), ["static/js/a.js:1 — `lost` не читает ни одна страница: его зовут только тесты или никто; уберите его вместе с его тестом"],
          "a new one is told, with what to do")
    check(Tree.said(dead, {"a.js": "lost"}), [], "one of the list is not")
    listed = "стоит в списке UNREAD, а его уже читают или его больше нет: уберите из списка"
    check(Tree.said({"a.js": "export const lost = 1;\nlost;"}, {"a.js": "gone lost"}), [f"static/js/a.js — `gone` {listed}", f"static/js/a.js — `lost` {listed}"],
          "one of the list that is gone, or has a reader, leaves it")


def test_nothing_to_look_at():
    check(Tree.said({"page.js": "const = 1;"}), "node не разобрал модули — Error: static/js/page.js: Unexpected token (1:6)", "a module that does not parse, by its name")
    with Tree({"page.js": ""}) as names:
        try:
            said = names.wrong()
        except SystemExit as why:
            said = str(why)
    check(said, "в static/js/i18n нет ни одного модуля — проверка смотрит не туда", "a folder with no module in it")
    with Tree(EN) as names:
        names.node = None
        try:
            said = names.wrong()
        except SystemExit as why:
            said = str(why)
    check(said, "node не найден — разобрать модули нечем, а «не проверено» не то же самое, что «в порядке»", "no node")


def main():
    for test in (test_scopes, test_forgotten_import, test_import_that_leads_nowhere, test_nobody_reads, test_nothing_to_look_at):
        test()
    print(f"js names test: {'FAILED, ' + str(len(_fail)) if _fail else 'OK'}")
    return 1 if _fail else 0


if __name__ == "__main__":
    sys.exit(main())
