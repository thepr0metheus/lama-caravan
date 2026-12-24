#!/usr/bin/env python3
"""What a machine holds a new assembly of an engine back by (issue #223): the verdict on the trial of the engine's version, as the controller
says it on each machine of the board (`engineGate`), read by engine-trial-gate.js TrialGate and never made up. A failed trial holds a catalog
engine back, an engine added by link waits for a pass, a version never tried is offered and says so, the runner a form is on stays its own.
And, read off the source by the shape of a call and never by a name a page gives its own local, that the form's runner tabs and the machine's
launch builder both ask TrialGate (issue #489: read by letters, that last check reddened a rename).

The page of the engines runs no trial and shows none since #760, so the pins of the trial's cell, of its button and of the job that ran it went
with the card they stood in.

Each rule with its negative. i18n and dialogs are stubbed: the words are English as the table says them.

Run: python3 scripts/test_js_engine_trial_gate.py
"""
import os
import re
import subprocess
import sys
from pathlib import Path
from typing import NamedTuple

sys.path.insert(0, str(Path(__file__).resolve().parent))
from _node import find_node, probe_args  # noqa: E402

ROOT = Path(__file__).resolve().parent.parent

PROBE = r'''
import './_js_globals.mjs';
import assert from 'node:assert/strict';
const {translate}=await import('../static/js/i18n-data.js');
globalThis.__stubReturns={'i18n.t':(key,vars={})=>translate('en',key,vars)};
const {TrialGate}=await import('../static/js/engine-trial-gate.js');
const say=(key,vars={})=>translate('en',key,vars);
const pass=[];
const pin=(cond,why)=>{assert.ok(cond,why);pass.push(why);};

// ── The gate of a new assembly, as the controller says it on each machine of the board.
const BASALT={id:'basalt',labelKey:'runnerBasalt'};
const LINKED={id:'linked'};
const host={id:'box',engineGate:{
  basalt:{offered:false,trial:'failed',version:'0.5.5',why:'the engine ended before it answered its health: exit code 3'},
  strata:{offered:true,trial:'untried',version:'v0.2.19'},
  moonshine:{offered:true,trial:'refused',version:'0.1.6',why:'no trial model for moonshine-lang in the library: a trial downloads none'},
  linked:{offered:false,trial:'untried',version:'v1'},
  gr00t:{offered:true,trial:'unreadable',version:'1.0',why:'a record of a later caravan'},
  vllm:{offered:true,trial:'dreamt',version:'1.0',why:'a record of a later caravan'},
  whisper:{offered:true,trial:'passed',version:'1.0'}}};
{
  const held=TrialGate.takes(host,BASALT,{ok:true});
  pin(held.ok===false&&held.reason===say('trialGateFailed',{engine:'Basalt',version:'0.5.5',why:'the engine ended before it answered its health: exit code 3'}),
    'a failed trial holds the engine back from a new assembly, in the gate\'s words');
  pin(TrialGate.takes(host,BASALT,{ok:true},true).ok===true,'the runner the form is already on stays its own: nothing running or saved is touched');
  pin(TrialGate.takes(host,{id:'strata'},{ok:true}).ok===true&&TrialGate.words(host,{id:'strata',labelKey:'runnerStrata'})
    ===say('trialGateUntried',{engine:'Strata',version:'v0.2.19'}),'a version never tried is offered, and says it has no trial run yet');
  pin(TrialGate.takes(host,{id:'moonshine'},{ok:true}).ok===true&&TrialGate.words(host,{id:'moonshine'})
    ===say('trialGateRefused',{engine:'moonshine',version:'0.1.6',why:'no trial model for moonshine-lang in the library: a trial downloads none'}),
    'a refused trial offers the engine and says why it was refused');
  pin(TrialGate.takes(host,{id:'gr00t'},{ok:true}).ok===true&&['gr00t','vllm'].every((id)=>TrialGate.words(host,{id})===say('trialGateUnreadable',{engine:id,version:'1.0',why:'a record of a later caravan'})),
    'a record that does not read, and one of a state this page does not know: offered, and said so');
  pin(TrialGate.takes(host,LINKED,{ok:true}).ok===false&&TrialGate.words(host,LINKED)===say('trialGateLinked',{engine:'linked',version:'v1',why:'—'}),
    'a package added by link that no engine ID names waits for a pass');
  pin(TrialGate.takes(host,{id:'whisper'},{ok:true}).ok===true&&TrialGate.words(host,{id:'whisper'})==='','a version that passed: offered, nothing to say');
  const own={ok:false,reasonKey:'runnerNeedsGguf'};
  pin(TrialGate.takes(host,BASALT,own)===own,'negative: a runner its own rule holds back keeps its own reason');
  pin(TrialGate.takes({id:'old'},BASALT,{ok:true}).ok===true&&TrialGate.words({id:'old'},BASALT)==='',
    'negative: a machine the controller names no gate on offers as before — nothing is held back by a guess');
  pin(TrialGate.takes(null,BASALT,{ok:true}).ok===true,'negative: a form that plans on no machine has no gate');
  const broken={id:'box',engineGateError:'the stored trials of the engines are unreadable: not a table of machines'};
  pin(TrialGate.takes(broken,BASALT,{ok:true}).ok===true&&TrialGate.words(broken,BASALT)
    ===say('trialGateUnread',{why:'the stored trials of the engines are unreadable: not a table of machines'}),
    'trials that do not read are said, and offer as before');
  pin(TrialGate.of({engineGate:{basalt:{trial:'failed'}}},'basalt')===null,'negative: a gate with no answer of offered or not is no gate');
}

for (const why of pass) console.log("  ok  " + why);
console.log(`js engine trial gate OK: ${pass.length} pins`);
'''


NAME = r"[A-Za-z_$][A-Za-z0-9_$]*"
#: Where a card says why a runner is refused: only when it is refused, in the gate's own words, and a dictionary key only where the
#: gate left the reason unworded. The three reads are one name — one verdict answers all of them — and what that verdict is called
#: is not a fact (#489: this check counted the letters `takes.reason || t(takes.reasonKey`, so renaming the local `takes` reddened
#: the main pipeline over a page that did not change).
GATE_WORDS = re.compile(rf"\b({NAME})\s*\.\s*ok\s*\?\s*(?:\"\"|'')\s*:\s*\1\s*\.\s*reason\s*\|\|\s*t\(\s*\1\s*\.\s*reasonKey")
#: The rule the board hands the launch builder, which must be the one that asks the gate: a rule the builder was never given asks
#: nothing, however correctly it is written. Since issue #720 it is the gate alone, asked of an engine's row — no file is weighed: an
#: engine ID is refused by no file's name.
BUILDERS_RULE = re.compile(rf"gate\s*:\s*\(\s*({NAME})\s*\)\s*=>\s*$")


class Ask(NamedTuple):
    """One ask of the trial gate, read off a page: where it stands, and the arguments the page gives it."""

    at: int
    args: tuple

    def weighs(self, rule):
        """Whether the answer handed to the gate was weighed for the runner the gate is asked about, by `rule`. Ask the gate about
        one engine and hand it the answer weighed for another, and it holds back an engine nobody asked about."""
        row = self.args[1].strip() if len(self.args) > 1 else ""
        given = JsSource(self.args[2]).calls(rule) if len(self.args) > 2 else []
        return bool(re.fullmatch(NAME, row)) and len(given) == 1 and bool(given[0].args) and given[0].args[0].strip() == row

    def keeps_the_tab(self):
        """Whether the page tells the gate which runner the form is already on, by its id. Without it an engine the gate holds back
        strips the tab the operator is standing on, and the form cannot show the assembly they are editing."""
        row = self.args[1].strip() if len(self.args) > 1 else ""
        kept = self.args[3].strip() if len(self.args) > 3 else ""
        return bool(re.fullmatch(NAME, row)) and re.fullmatch(
            rf"{re.escape(row)}\s*\.\s*id\s*===\s*{NAME}|{NAME}\s*===\s*{re.escape(row)}\s*\.\s*id", kept) is not None


class JsSource:
    """A page of static/js, read as code: where its calls of a named function stand, and what arguments the page gives them.

    Written because issue #489 was a check that read the source as letters: an identifier was part of the pattern, so renaming a
    local of a page — the page unchanged in every way a reader would call a change — reddened the main pipeline. Here an identifier
    stands for any identifier and what must match is the shape of a call.

    A scanner, not a parser: it knows comments, strings, template literals (whose `${…}` is code) and regular expression literals,
    which is all that is needed to say where an argument begins and ends. A real JS parse would need node, and a guard that needs
    node says nothing about the wiring when node is missing; `_code_words.ScriptWords` knows the same JS text, but only which words
    it holds, not which call they belong to.

    Why a class and not functions: the blanked mask is state the same page is asked about twice, and a module-level mask of a page
    would be state that outlives the page it was read from."""

    #: After these words a `/` begins a regular expression; after a word that is not one of them, a number, a string or a closing
    #: bracket, the same slash divides. JS itself tells them no other way.
    AFTER_REGEX = {"return", "typeof", "case", "do", "else", "in", "of", "new", "delete", "void", "throw", "instanceof", "yield", "await"}
    WORD = re.compile(NAME)
    NUMBER = re.compile(r"[0-9][0-9_]*(?:\.[0-9_]+)?(?:e[+-]?[0-9_]+)?", re.I)

    @classmethod
    def of(cls, root, name):
        """The page `static/js/<name>`, read as code."""
        return cls((root / "static" / "js" / name).read_text(encoding="utf-8"))

    def __init__(self, text):
        self.text, self.at, self.last = text, 0, ""
        #: The page with everything that is not code blanked to spaces, the same length and the same places.
        self.mask = list(text)
        self.read(False)
        self.mask = "".join(self.mask)

    def read(self, inside_template):
        """Code up to the end of the page, or, inside a template's `${`, up to the `}` that closes it."""
        text, depth = self.text, 0
        while self.at < len(text):
            letter, pair = text[self.at], text[self.at:self.at + 2]
            if letter == "\n":
                self.at += 1
            elif pair == "//":
                self.hollow(self.at, text.find("\n", self.at))
            elif pair == "/*":
                #: The `*/` that ends a block comment goes with it: leave the pair standing, and the `/` of it begins a regular
                #: expression that hollows whatever the page says next.
                stop = text.find("*/", self.at + 2)
                self.hollow(self.at, len(text) if stop < 0 else stop + 2)
            elif letter in "\"'":
                #: The quotes stay, what they held goes: a check may ask that an empty string stands here (a card of a runner the
                #: gate does not hold back says nothing), and no check may name a page by a word it only quotes.
                stop = self.quoted(letter)
                self.hollow(self.at + 1, stop, keep=1 if self.text[stop - 1] == letter else 0, value=True)
            elif letter == "`":
                self.template()
            elif letter == "/" and self.regex_may_start():
                self.hollow(self.at, self.regex(), value=True)
            elif self.NUMBER.match(text, self.at):
                #: A number is a value too, and after one a slash divides: read `1 / 2` as a regular expression, and the scanner
                #: hollows everything up to the next slash it guesses at.
                self.last, self.at = "value", self.NUMBER.match(text, self.at).end()
            elif self.WORD.match(text, self.at):
                word = self.WORD.match(text, self.at)
                self.last, self.at = "word:" + word.group(), word.end()
            elif letter == "{":
                depth, self.at, self.last = depth + 1, self.at + 1, letter
            elif letter == "}":
                if inside_template and depth == 0:
                    #: The `}` that closes a template's `${` is not code either — its `${` was blanked on the way in, and a mask
                    #: with one brace left is a mask where an argument is cut in the middle.
                    self.mask[self.at], self.at = " ", self.at + 1
                    return
                depth, self.at, self.last = depth - 1, self.at + 1, "value"
            elif letter in " \t\r":
                #: A space is not the last thing: it leaves it. Overwrite the marker with the space, and `w / (pts.length − 1)`
                #: begins a regular expression that runs to the next slash the page happens to hold.
                self.at += 1
            else:
                self.last, self.at = ("value" if letter in ")]}" else letter), self.at + 1

    def hollow(self, start, stop, keep=0, value=False):
        """What stands between here and `stop` is not code: spaces in its place, its places kept, so the line a check names is the
        line the page has. `stop` short of zero is the end of the page: an unterminated comment ends with it, not with the file.
        `keep` leaves that many last places standing, which is how the quote marks of a string survive what they held."""
        stop = len(self.text) if stop is None or stop < 0 else stop
        for at in range(start, stop - keep):
            if self.text[at] != "\n":
                self.mask[at] = " "
        self.at = stop
        self.last = "value" if value else self.last

    def quoted(self, quote):
        """The end of a string that begins here; one cut short by the end of its line ends with that line."""
        stop = self.at + 1
        while stop < len(self.text) and self.text[stop] != quote:
            if self.text[stop] == "\\" and stop + 1 < len(self.text) and self.text[stop + 1] != "\n":
                stop += 2
            elif self.text[stop] == "\n":
                return stop
            else:
                stop += 1
        return min(stop + 1, len(self.text))

    def regex(self):
        """The end of a regular expression literal beginning here, its flags with it."""
        stop, in_class = self.at + 1, False
        while stop < len(self.text) and self.text[stop] != "\n":
            if self.text[stop] == "\\":
                stop += 2
            elif self.text[stop] == "[":
                in_class, stop = True, stop + 1
            elif self.text[stop] == "]":
                in_class, stop = False, stop + 1
            elif self.text[stop] == "/" and not in_class:
                break
            else:
                stop += 1
        stop += 1
        while stop < len(self.text) and self.text[stop].isalpha():
            stop += 1
        return stop

    def template(self):
        """A template literal beginning here: its text hollowed, what its `${…}` holds read as the code it is."""
        self.mask[self.at] = " "
        self.at += 1
        text = self.text
        while self.at < len(text):
            if text[self.at] == "\\":
                self.hollow(self.at, self.at + 2)
            elif text[self.at] == "`":
                self.mask[self.at], self.at, self.last = " ", self.at + 1, "value"
                return
            elif text.startswith("${", self.at):
                self.mask[self.at] = self.mask[self.at + 1] = " "
                self.at += 2
                self.last = "("
                self.read(inside_template=True)
            else:
                if text[self.at] != "\n":
                    self.mask[self.at] = " "
                self.at += 1
        self.last = "value"

    def regex_may_start(self):
        if self.last.startswith("word:"):
            return self.last[len("word:"):] in self.AFTER_REGEX
        return self.last != "value" and self.last not in ")]}"

    def calls(self, name):
        """Every call of `name` the code makes — a comment or a string that speaks of it is not a call — each one its arguments."""
        opener = re.compile(rf"(?<![\w$.]){re.escape(name)}\s*\(")
        found = []
        for hit in opener.finditer(self.mask):
            args = self.arguments(hit.end() - 1)
            if args is not None:
                found.append(Ask(hit.start(), tuple(args)))
        return found

    def arguments(self, opener):
        """The arguments of the call whose `(` stands at `opener`, split at the commas of that call alone: what a bracket or a brace
        opens, the call closes before its next comma. None when the page ends before the call does."""
        args, depth, start = [], 0, opener + 1
        for at in range(opener + 1, len(self.mask)):
            letter = self.mask[at]
            if letter in "([{":
                depth += 1
            elif letter in ")]}":
                if depth == 0:
                    args.append(self.text[start:at].strip())
                    return [a for a in args if a]
                depth -= 1
            elif letter == "," and depth == 0:
                args.append(self.text[start:at].strip())
                start = at + 1
        return None

    def meaning(self, expression):
        """What an expression of the page is: itself, or, when it is a name, what the page set that name to. One step, which is how
        the pages hold the machine — `const host = topologyHost(formMachine(pfx));` above the tabs that ask it — and no further."""
        name = expression.strip()
        if not re.fullmatch(NAME, name):
            return name
        bound = re.search(rf"\b(?:const|let|var)\s+{re.escape(name)}\s*=\s*", self.mask)
        if not bound:
            return name
        rest = self.mask[bound.end():]
        end = rest.find(";")
        return rest if end < 0 else rest[:end]

    def asks_by_the_machine(self, ask, through=None):
        """Whether the gate is asked by a machine record: `topologyHost(…)`, in the call or in the name the call uses for it.
        `through` names which machine, as `formMachine` names the one the form plans on. This is not a wider or narrower formality:
        the gate reads `engineGate` off the machine and offers every engine for anything that is not a machine, so a wiring that
        lost `topologyHost` keeps its call and stops holding anything back (#223 is what an engine offered without a trial costs)."""
        host = JsSource(self.meaning(ask.args[0]) if ask.args else "")
        asked = host.calls("topologyHost")
        if not asked or not asked[0].args:
            return False
        return not through or any(JsSource(machine).calls(through) for one in asked for machine in one.args)

    def handed_to_the_builder(self, ask):
        """Whether this ask is what the `gate(row)` rule returns, about the row it is handed: the rule the board hands the launch
        builder, so the machine's card holds back what the form's tabs hold back. An ask the builder was never given is a rule nobody
        runs; an ask about another row than the one the builder asks of holds back an engine nobody asked about."""
        rule = BUILDERS_RULE.search(self.mask[:ask.at])
        return rule is not None and len(ask.args) > 1 and ask.args[1].strip() == rule.group(1)


class Wiring:
    """The pages a trial of an engine's version reaches, read by what they do, not by how they spell it (issue #489).

    The check used to search the pages for the letters of one call, local names and all. Renaming `r` to `row` — the same page,
    behaviour unchanged to the byte — reddened the main pipeline, and the next reader learns to keep a name that says nothing
    because a test holds it. So every identifier here stands for any identifier, and what has to match is the shape of the call.

    Each fact says what it holds and what its negative is: the check reddens when the wiring stops doing the thing, and only then."""

    def __init__(self):
        self.edit = JsSource.of(ROOT, "llama-edit.js")
        self.nodes = JsSource.of(ROOT, "machine-lane.js")
        self.build = JsSource.of(ROOT, "machine-build.js")
        #: The build window's verdict on an engine ID's card, cut out of machine-build.js in #721 (`LaunchEngineVerdict`).
        self.verdict = JsSource.of(ROOT, "launch-engine-verdict.js")

    def problems(self):
        """Every fact of the wiring the pages do not hold, in the words an operator reads on a red pipeline."""
        return [said for said in (self.form_asks_by_the_machine_it_plans_on(),
                                  self.builder_asks_by_the_machine_of_the_page(),
                                  self.card_says_the_gates_words()) if said]

    def form_asks_by_the_machine_it_plans_on(self):
        """llama-edit.js: the runner tabs ask the gate by the machine the form plans on, weigh the engine they ask about, and tell
        the gate which tab the form is already on."""
        asked = self.edit.calls("TrialGate.takes")
        if not asked or not all(self.edit.asks_by_the_machine(one, through="formMachine") and one.weighs("runnerAvailability")
                                and one.keeps_the_tab() for one in asked):
            return ("llama-edit.js: the runner tabs must ask TrialGate by the machine the form plans on "
                    "(topologyHost of formMachine), weighing the same runner, the current tab kept")
        return ""

    def builder_asks_by_the_machine_of_the_page(self):
        """machine-lane.js (the machine's page, cut out of topology-nodes.js in #687): the rule the board hands the launch builder asks the
        gate by the machine of the page, about the engine's row the builder asks of (issue #720: no file is weighed beside it)."""
        asked = self.nodes.calls("TrialGate.takes")
        if not asked or not all(self.nodes.asks_by_the_machine(one) and self.nodes.handed_to_the_builder(one) for one in asked):
            return "machine-lane.js: the launch builder's engines must ask TrialGate by the machine of the page"
        return ""

    def card_says_the_gates_words(self):
        """launch-engine-verdict.js: when a card says why a runner is refused, it says the gate's words; the key of a reason the gate
        left unworded is the fallback. One card says it, the engine ID's: since issue #720 an engine ID the gate holds back is not picked,
        so no file's card stands under it to say it again, and a second way of saying it is not expected — in the verdict, nor back in
        the window it was cut out of (machine-build.js, #721): the two are counted together."""
        said = sum(len(GATE_WORDS.findall(page.mask)) for page in (self.build, self.verdict))
        if said != 1:
            return ("launch-engine-verdict.js: a card held back by the gate must say the gate's words, not a key's "
                    "(the verdict's own `reason` before its `reasonKey`, on the engine ID's card, once with machine-build.js)")
        return ""


def main():
    problems = Wiring().problems()
    if problems:
        print("js engine trial gate FAILED (wiring):")
        for line in problems:
            print("  - " + line)
        raise SystemExit(1)
    print("  ok  the form's runner tabs and the machine's launch builder both ask TrialGate; the builder says its words")
    node = find_node()
    if not node:
        raise SystemExit("node required")
    probe = ROOT / "scripts" / ".probe_engine_trial_gate.tmp.mjs"
    probe.write_text(PROBE)
    try:
        result = subprocess.run(probe_args(node, ROOT / "scripts" / "_js_harness.mjs", probe), cwd=ROOT,
                                env={**os.environ, "JS_ROOT": str(ROOT / "static/js"), "JS_STUBS": "i18n,dialogs",
                                     "LANG": "en_US.UTF-8", "LC_ALL": "en_US.UTF-8", "TZ": "UTC"},
                                capture_output=True, text=True, timeout=60)
        print(result.stdout, end="")
        print(result.stderr, end="", file=sys.stderr)
    finally:
        probe.unlink(missing_ok=True)
    raise SystemExit(result.returncode)


if __name__ == "__main__":
    main()
