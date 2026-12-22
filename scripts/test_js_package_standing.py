#!/usr/bin/env python3
"""What a machine's assemblies of a packaged engine start on, as the controller says it and as the page words it (issue #568): the page
knows exactly the controller's states — the words of `EngineUse::word` and the one `EngineChoices::standing` says itself, read from
rust/crates/admin/src/domain/engine_choices.rs, never from a list kept here —, and each state has words of its own in every place that
draws it: the sentence of /engines' block of a machine and of the chip's hover (package-standing.js PackageStanding), the board's chip of
llama.cpp (topology-nodes.js) and the foot of the card's table of versions (engine-card.js EngineCard). A state the controller learns
turns this red until the page learns it too: since #424 the controller said `none`, the page drew it as «not known» and «?».

Since #715 the page installs no version: each hint that says how a version comes names, in every language, the window an agent is asked
by («Install an engine», #714), and none of them names a button of a window that went («Update…», «Install on a machine…»).

Run: python3 scripts/test_js_package_standing.py
"""
import json
import os
import re
import subprocess
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from _node import find_node, probe_args  # noqa: E402

ROOT = Path(__file__).resolve().parent.parent
CONTROLLER = ROOT / "rust" / "crates" / "admin" / "src" / "domain" / "engine_choices.rs"
LANGS = ["en", "zh", "es", "de", "ru", "ar"]


class ControllerStates:
    """The states the controller can say, read off its source: a reading that finds nothing is a failure, never an empty list that
    matches an empty page."""

    def __init__(self, source: str):
        self.source = source

    def body(self, head: str) -> str:
        at = self.source.find(head)
        assert at >= 0, f"{CONTROLLER.name}: no `{head}`"
        end = self.source.find("\n    }\n", at)
        assert end > at, f"{CONTROLLER.name}: `{head}` does not end"
        return self.source[at:end]

    def of_use(self) -> list:
        """`EngineUse::word`: a word per arm."""
        body = self.body("pub fn word(&self) -> &'static str {")
        words = re.findall(r'=> "([a-z-]+)",', body)
        assert words and len(words) == body.count("=>"), f"EngineUse::word: an arm that says no literal word:\n{body}"
        return words

    def of_standing(self) -> list:
        """What `EngineChoices::standing` says in the place of a use it cannot read."""
        words = re.findall(r'"state": "([a-z-]+)"', self.body("pub fn standing("))
        assert words, "EngineChoices::standing says no state of its own any more: take it out of the page and of this test"
        return words


PROBE = r'''
import './_js_globals.mjs';
import { IconSnapshot } from "./_icon_snapshot.mjs";
IconSnapshot.useNames();
import assert from 'node:assert/strict';
const {translate}=await import('../static/js/i18n-data.js');
globalThis.__stubReturns={'i18n.t':(key,vars={})=>translate('en',key,vars)};
const {PackageStanding}=await import('../static/js/package-standing.js');
const {llamaBuildChipHtml}=await import('../static/js/topology-nodes.js');
const {EngineCard}=await import('../static/js/engine-card.js');
const USE=JSON.parse(process.env.USE),OWN=JSON.parse(process.env.OWN),LANGS=JSON.parse(process.env.LANGS);
const pass=[];
const pin=(cond,why)=>{assert.ok(cond,why);pass.push(why);};
const esc=(s)=>String(s).replaceAll('&','&amp;').replaceAll('<','&lt;').replaceAll('>','&gt;').replaceAll('"','&quot;').replaceAll("'",'&#39;');
const key=(k)=>k;

assert.deepEqual([...PackageStanding.STATES].sort(),[...new Set([...USE,...OWN])].sort(),
  'the page knows exactly the states the controller says (EngineUse::word, and standing\'s own)');
pass.push('the page\'s list of states is the controller\'s');

// A machine in state `state` of llama.cpp, whose package pins v1.1.0: it holds the version in use, or v1.0.0 where none is.
const SAID={chosen:{version:'v1.0.0',chosen:'v1.0.0'},pin:{version:'v1.1.0',chosen:null},missing:{version:null,chosen:'v0.9.0'},
  none:{version:null,chosen:null},unreadable:{why:'the stored versions are unreadable'}};
const held=(state)=>SAID[state]?.version||'v1.0.0';
const standing=(state)=>({versions:[held(state)],use:{state,...SAID[state]},pin:'v1.1.0'});
const node=(state)=>({id:'h1',llamaBinaryVersion:'version: 9947 (abc1234)',enginePackages:{'llama-server':standing(state)},servers:[]});
const chip=(state)=>{const m=llamaBuildChipHtml(node(state)).match(/class="llama-ver-chip([^"]*)" data-t="llama-package-chip" data-t-state="([^"]*)" title="([^"]*)">([^<]*)</);
  return m&&{outdated:m[1].includes('outdated'),state:m[2],title:m[3],label:m[4]};};
const card=(state)=>new EngineCard({catalog:{admin:()=>false,current:()=>null,count:()=>0},comments:{},fleetState:()=>'read',
  fleet:()=>[{machine:'Sierra',hostId:'sierra',said:true,versions:[{version:held(state),state:'installed',error:''}],use:{state,...SAID[state]},
              online:true,trials:{}}],versionActs:{busy:()=>false,refusal:()=>''}})
  .versionsHtml({id:'llama-server',version:'v1.1.0',added:{agreed:[]}});

const sentences=new Set();
for(const state of [...new Set([...USE,...OWN])]){
  assert.ok(SAID[state],`this test says nothing of what comes with the state «${state}»: add it to SAID`);
  const pkg=PackageStanding.read(standing(state));
  const words=pkg.words(key),shown=chip(state);
  assert.ok(pkg.state===state&&shown?.state===state,`«${state}» is drawn as itself`);
  assert.ok(state==='unreadable'?words==='enginePackageUnreadable':words!=='enginePackageUnreadable',`«${state}» has a sentence of its own, not «not known»`);
  assert.ok(state==='unreadable'?shown.label==='?':shown.label!=='?',`«${state}»: the chip writes «?» only for what is not known`);
  assert.equal(shown.outdated,!pkg.inUse,`«${state}»: the chip is drawn as a version in use only for one`);
  assert.equal(shown.title,esc(pkg.words((k,v)=>translate('en',k,v))),`«${state}»: the chip's hover is the sentence`);
  sentences.add(pkg.words((k,v)=>translate('en',k,v)));
}
assert.equal(sentences.size,new Set([...USE,...OWN]).size,'no two states say the same sentence');
pass.push('every state has a sentence of its own, a chip that says «?» only for «not known» and a version in use only for one');
for(const state of USE){
  const html=card(state);
  assert.ok(html.includes(`data-t="engines-version-in-use" data-t-state="${state}"`)||html.includes(`data-t="engines-version-note" data-t-id="sierra" data-t-state="${state}"`),
    `«${state}»: the card's table marks the version in use or says under the machine what its assemblies start on`);
}
pass.push('the card\'s table says every state of a use: the mark on a row, or a note under the machine');

// `none` (#424): versions held whole, none in use.
const none=PackageStanding.read(standing('none'));
const en=none.words((k,v)=>translate('en',k,v));
pin(!none.inUse&&en.includes('v1.1.0')&&/not installed whole/.test(en)&&/refused/.test(en)&&!/another version|is chosen/.test(en),
  '`none` says it: the package\'s version, by name, is not installed whole, a start of an ID by package is refused — and no word of a choice the machine no longer makes (#649)');
pin(en.includes('Install v1.1.0 with an agent')&&en.includes(`«${translate('en','engineIdsInstall')}» on /engines`),
  'and what to do: an agent installs that version, by «Install an engine» on /engines (#714)');
pin(chip('none').label==='⟦warn⟧ v1.1.0','the chip names the version to install, with the warning of a lost choice — never the build of before');
pin(card('none').includes(`class="engines-card-hint is-refused" data-t="engines-version-note" data-t-id="sierra" data-t-state="none">${esc(en)}</p>`),
  'the card\'s table says the same sentence, marked as a refusal');

// The words, in every language: both name the version and neither promises the install of before.
// The hints that say how a version comes to a machine: since #715 by an agent, asked through «Install an engine» (#714).
const HOW=['llamaPanelMove','enginesRuntimeMove','enginesVerMissing','enginesVerNone','vllmNotInstalled','vllmPackageMove'];
const BEFORE={en:/of before/i,zh:/以前/,es:/anterior/i,de:/früheren/i,ru:/прежн/i,ar:/السابق/};
for(const lang of LANGS){
  const dict=(await import(`../static/js/i18n/${lang}.js`)).default;
  assert.ok(dict.enginesVerNone?.includes('{version}')&&dict.enginesVerNone.includes('/engines'),`${lang}.enginesVerNone names the version and /engines`);
  for(const [key,name] of [['llamaPanelMove','llama.cpp'],['enginesRuntimeMove','{engine}']]){
    assert.ok(dict[key].includes(name) && dict[key].includes('/engines') && dict[key].includes('409'),
      `${lang}.${key}: refusal without a package and where to install it`);
  }
  for(const k of ['enginesVerNone']){
    assert.ok(dict[k]&&!BEFORE[lang].test(dict[k]),`${lang}.${k} promises no start on the install of before: ${dict[k]}`);
  }
  assert.ok(!('enginesVerBefore' in dict),`${lang}: the words of the state the controller no longer says are gone`);
  for(const k of HOW){
    assert.ok(dict[k].includes(dict.engineIdsInstall)&&dict[k].includes('/engines'),`${lang}.${k} names «${dict.engineIdsInstall}» on /engines: an agent installs the version (#714)`);
  }
  for(const k of [...HOW,'enginesOfferTags']){
    assert.ok(!/…[»」”"]/.test(dict[k]),`${lang}.${k} names no button of a window: «Update…» and «Install on a machine…» went (#715): ${dict[k]}`);
  }
}
pass.push('in every language: the words of `none` and of «Follow» onto a version not installed, and no promise of the install of before');
pass.push('in every language: each hint of how a version comes names «Install an engine» on /engines, and none names a window that went (#715)');

for(const why of pass)console.log('  ok  '+why);
console.log(`js package-standing OK: ${pass.length} pins`);
'''


def main() -> int:
    node = find_node()
    if not node:
        print("js package-standing: SKIPPED — no node")
        return 0
    states = ControllerStates(CONTROLLER.read_text(encoding="utf-8"))
    env = {**os.environ, "USE": json.dumps(states.of_use()), "OWN": json.dumps(states.of_standing()), "LANGS": json.dumps(LANGS),
           "JS_ROOT": str(ROOT / "static" / "js"), "JS_STUBS": "i18n,dialogs"}
    probe = ROOT / "scripts" / ".probe_package_standing.tmp.mjs"
    probe.write_text(PROBE, encoding="utf-8")
    try:
        run = subprocess.run(probe_args(node, ROOT / "scripts" / "_js_harness.mjs", probe), cwd=ROOT, env=env, capture_output=True, text=True, timeout=120)
    finally:
        probe.unlink(missing_ok=True)
    sys.stdout.write(run.stdout)
    sys.stderr.write(run.stderr)
    return run.returncode


if __name__ == "__main__":
    raise SystemExit(main())
