#!/usr/bin/env python3
"""The guide of «＋ Add by link» on /engines (issue #254), by value on the real modules: where it opens — «How it works» beside
«＋ Add by link», an admin's as the button, and in the window's head —, what it says — the window's five steps in its order with what
to check on each, writing the package with an agent (issue #232), the three ways a package installs on the catalog's own packages,
the copy on the NAS, what «Remove from the caravan» keeps —, and that the steps it stands over wait where the person left them
(engine-add.js EngineAdd.guideOpen, engine-add-view.js, engine-add-guide.js EngineAddGuide, engine-list.js, engines-page.js). Then the guide's facts against their sources: the packages in
engines/<id>/engine.toml, the pictures in static/img, the words in the six tables, the stylesheet's rules the guide stands on.

Each claim has its negative: a viewer gets no guide, a shut guide draws the step and not itself, a step with no picture draws none, a step
the guide has no words for is refused, Escape shuts the guide and not the dialog while a look is on its way; a package that moved, a picture
of another size, a table that lost a hole and a hole named after a package instead of the part it plays (#387, #448) turn this red.

Run: python3 scripts/test_js_engine_add_guide.py
"""
import json
import os
import re
import subprocess
import sys
import tomllib
from pathlib import Path

from _css_rules import CssRules
from _js_pins import emit
from _node import find_node, node_search_paths, probe_args

ROOT = Path(__file__).resolve().parent.parent
LANGS = ("en", "ru", "zh", "es", "de", "ar")

PROBE = r'''
import './_js_globals.mjs';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
const LANGS=['en','ru','zh','es','de','ar'];
const tables={};
for(const code of LANGS) tables[code]=(await import(`../static/js/i18n/${code}.js`)).default;
const en=tables.en;
const rows=JSON.parse(readFileSync(new URL('../contract/controller.json',import.meta.url),'utf8')).runners;
const moonshine=rows.find((row)=>row.id==='moonshine').words.name.en;
let table=en;
const say=(words,key,vars={})=>String(words[key]||en[key]||key).replace(/\{(\w+)\}/g,(_,k)=>vars[k]??`{${k}}`);
globalThis.__stubReturns={
 'i18n.t':(key,vars={})=>say(table,key,vars),
 'i18n.errorWords':(error)=>String(error?.message??error),
 'dialogs.appConfirm':async()=>true
};
const {EngineAdd}=await import('../static/js/engine-add.js');
const {EngineAddView}=await import('../static/js/engine-add-view.js');
const {EngineAddGuide}=await import('../static/js/engine-add-guide.js');
const {EngineList}=await import('../static/js/engine-list.js');
const {EnginesPage}=await import('../static/js/engines-page.js');
const esc=(s)=>String(s).replaceAll('&','&amp;').replaceAll('<','&lt;').replaceAll('>','&gt;').replaceAll('"','&quot;').replaceAll("'",'&#39;');
const stepName=(step)=>en[EngineAddView.STEP_WORDS[step]];

// ── «How it works» beside «＋ Add by link», an admin's as the button.
let role='admin';
const catalog={admin:()=>role==='admin',rows:()=>[],rowHtml:()=>'',messageHtml:()=>'',addHtml:()=>''};
const list=new EngineList({catalog});
const head=list.html().match(/<div class="engines-add">(.*?)<\/div>/)?.[1]||'';
assert.ok(head.includes('data-t="engines-add-link"')&&head.includes('data-t="engines-add-guide"')&&head.includes(esc(en.engineAddGuideOpen)),
  'the guide\'s button stands beside «＋ Add by link», in its own words');
assert.ok(head.indexOf('data-t="engines-add-link"')<head.indexOf('data-t="engines-add-guide"'),'after it');
role='viewer';
assert.ok(!list.html().includes('data-engines-add-guide'),'negative: a viewer, who adds nothing, has no guide to the adding');
role='admin';

// ── The window: the guide in place of the step, which waits where the person left it.
const MACHINES=[{hostId:'sierra',name:'sierra',online:true,looks:true,installs:true,cells:true},
 {hostId:'proton',name:'proton',online:true,looks:true,installs:true,cells:true}];
let painted=0;
const add=new EngineAdd({call:async()=>({}),machines:()=>MACHINES,paint:()=>{painted++;}});
const view=new EngineAddView(add,()=>rows);
add.showGuide();
assert.deepEqual([add.open,add.step,add.guideOpen,add.lookHost],[true,'link',true,'sierra'],
  'asked with the window shut: the window opens at its first step, the guide over it');
assert.ok(painted>0,'and is drawn');
let html=view.html();
assert.ok(html.includes('data-t="engine-add-guide"')&&!html.includes('data-t="engine-add-body"')&&!html.includes('data-t="engine-add-steps"'),
  'the guide stands in place of the step');
assert.ok(html.includes('data-t="engine-add-guide-toggle" aria-expanded="true"'),'«How it works» in the head says it is open');
assert.ok(html.includes('data-t="engine-add-guide-close"')&&html.includes(esc(en.engineAddGuideClose)),'and the way back to the steps');
assert.ok(html.includes('data-t="engine-add-close"'),'the dialog closes from the guide too');
add.hideGuide();
html=view.html();
assert.ok(html.includes('data-t="engine-add-body" data-t-id="link"')&&!html.includes('data-t="engine-add-guide"'),'negative: shut, the guide gives the step back');
assert.ok(html.includes('data-t="engine-add-guide-toggle" aria-expanded="false"')&&html.includes(esc(en.engineAddGuideOpen)),'and «How it works» stays in the head');
// A step with the person's work in it: the guide does not touch it.
Object.assign(add,{step:'describe',toml:'format = 1\n# mine\n',check:{ok:true,engine:'x'},
 look:{found:'draft',editable:true,gaps:[],look:{url:'https://example.org/x',tag:'v1',commit:'c0ffee'}}});
add.toggleGuide();assert.equal(add.guideOpen,true,'«How it works» pressed: the guide');
add.toggleGuide();
assert.deepEqual([add.guideOpen,add.step,add.toml],[false,'describe','format = 1\n# mine\n'],'pressed again: the step the person was at, with what they wrote');
add.showGuide();add.close();assert.equal(add.guideOpen,false,'a closed dialog forgets its guide');
add.start();assert.deepEqual([add.open,add.guideOpen],[true,false],'negative: «＋ Add by link» opens the steps, not the guide');
add.showGuide();assert.equal(add.step,'link','a guide asked in an open window opens no window again');

// ── What the guide says: the window's five steps in its order, each with its number and name as the row of steps draws them.
html=view.html();
assert.deepEqual([...html.matchAll(/data-t="engine-add-guide-step" data-t-id="(\w+)"/g)].map((m)=>m[1]),EngineAdd.STEPS,'the window\'s five steps, in its order');
assert.deepEqual(Object.keys(EngineAddGuide.STEPS).sort(),[...EngineAdd.STEPS].sort(),'words for each step, and for no step the window has not');
EngineAdd.STEPS.forEach((step,at)=>assert.ok(html.includes(`<span class="engine-add-num" aria-hidden="true">${at+1}</span>${esc(stepName(step))}</h3>`),
  `${step}: its number and name as the row of steps says them`));
assert.throws(()=>view.guide.stepHtml('nope',0,(key)=>key),/no words for the step "nope"/,'negative: a step the guide has no words for is refused, not drawn blank');
assert.throws(()=>new EngineAddGuide(),/needs the words of the steps/);
// The controls named by the window's own words, with the example the pictures show: moonshine, MIT, 0.1.6.
const example={license:'MIT',version:'0.1.6'};
for(const [what,words] of [
  ['the link\'s box, the tag\'s, the machine to look on and the look',[en.engineAddUrl,en.engineAddTag,en.engineAddLookOn,en.engineAddLook]],
  ['the line a package that reads says',[say(en,'engineAddReads',{name:'moonshine',...example})]],
  ['the words for an agent and the way on',[en.engineAddAgent,en.engineAddNext]],
  ['the consent and the add',[say(en,'engineAddAgree',example),en.engineAddAdd,en.engineAddCommands,en.engineAddNeeds]],
  ['the machine to install on and the install',[en.engineAddInstallOn,en.engineAddInstall]],
  ['the line «Done»',[say(en,'engineAddInstalled',{engine:'moonshine',version:'0.1.6',machine:'sierra'})]],
  ['the card\'s tabs and the copy\'s buttons',[en.enginesTabMachines,en.enginesTabAbout,en.enginesCopySave,en.enginesCopyDelete]],
]) assert.ok(words.every((word)=>html.includes(`«${esc(word)}»`)),`${what}: named as the window and the card name them`);
assert.ok(html.includes(esc(say(en,'engineAddGuideLinkDo',{url:en.engineAddUrl,tag:en.engineAddTag,lookOn:en.engineAddLookOn,look:en.engineAddLook,
  exampleLink:'https://github.com/moonshine-ai/moonshine'}))),'step 1 with the link the picture shows');
// The pictures: the window at the steps that have one, said in words for who does not see it; none at the steps still to be taken.
const shots=[...html.matchAll(/<img class="engine-add-guide-shot" src="\/img\/([\w.-]+)" width="(\d+)" height="(\d+)" alt="([^"]*)" loading="lazy" data-t="engine-add-guide-shot" data-t-id="(\w+)">/g)]
  .map((m)=>({file:m[1],width:+m[2],height:+m[3],alt:m[4],step:m[5]}));
assert.deepEqual(shots.map((shot)=>[shot.step,shot.file]),[['link','engine-add-link.webp'],['describe','engine-add-describe.webp'],['license','engine-add-license.webp']],
  'a picture of the window at its steps 1, 2 and 3, from /img/');
shots.forEach((shot)=>{
  const at=EngineAdd.STEPS.indexOf(shot.step);
  assert.equal(shot.alt,esc(say(en,'engineAddGuideShot',{n:at+1,step:stepName(shot.step)})),`${shot.step}: the picture said in words`);
  assert.deepEqual([shot.width,shot.height],[EngineAddGuide.STEPS[shot.step].shot.width,EngineAddGuide.STEPS[shot.step].shot.height],`${shot.step}: its place kept while it loads`);
});
for(const step of ['machine','install']){
  const part=html.split(`data-t="engine-add-guide-step" data-t-id="${step}"`)[1].split('</li>')[0];
  assert.ok(!part.includes('<img')&&part.includes(esc(say(en,EngineAddGuide.STEPS[step].does,{installOn:en.engineAddInstallOn,install:en.engineAddInstall}))),
    `negative: ${step} has no picture yet, and is said in words alone`);
}
// Writing the package with an agent (#232): the part stands after the five steps and before the ways, points at the window's own button,
// and says each of its lines. Its words are the guide's, not the agent brief's: the brief the window writes is another text (engine-add.js).
const agentAt=html.indexOf('data-t="engine-add-guide-agent"');
const agent=html.slice(agentAt + 'data-t="engine-add-guide-agent"'.length).split('</section>')[0];
assert.ok(agentAt>html.lastIndexOf('data-t="engine-add-guide-step" data-t-id="install"')&&html.indexOf('data-t="engine-add-guide-ways"')>agentAt,
  'the agent part, after the steps and before the ways a package installs');
assert.ok(agent.startsWith(`><h3 class="engine-add-guide-head">${esc(en.engineAddGuideAgentTitle)}</h3>`)&&agent.includes(`«${esc(en.engineAddAgent)}»`),
  `the part is named «${en.engineAddGuideAgentTitle}» and points at the window's «${en.engineAddAgent}»`);
const settings={forkSetting:'cell.llama_config = true',startSection:'[start]',commandSetting:'cell.command_path'};
EngineAddGuide.AGENT.forEach((key)=>assert.ok(agent.includes(esc(say(en,key,settings))),`${key}: its line of the agent part`));

// The three ways a package installs, each on the catalog's packages, with the source as its engine.toml writes it.
const ways=[...html.matchAll(/data-t="engine-add-guide-way" data-t-id="(\w+)"><h4>([^<]*)<\/h4>/g)].map((m)=>[m[1],m[2]]);
assert.deepEqual(ways.map((way)=>way[0]),['archive','git','pip'],'the release archive, git by tag, pip');
assert.ok(ways[0][1].includes(en.runnerBasalt)&&ways[1][1].includes(en.runnerStrata)&&ways[1][1].includes(esc(en.runnerStrataDs))&&ways[2][1].includes(esc(moonshine)),
  'Basalt; Strata and Strata · DeepSeek; moonshine');
// The packages by the part they play, never by their id (#387): the one each way is shown on, git's second frozen at its tag, the example
// the pictures show. Each part's name follows its package's row of the catalog; its link and tag are its package's.
const NAMES={basalt:'Archive name',strata:'Git name','strata-ds':'Frozen name',moonshine:'Pip example name'};
const renamed=rows.map((row)=>NAMES[row.id] ? {...row,words:{name:{en:NAMES[row.id]}}} : row);
const guideNames=new EngineAddGuide({stepWords:EngineAddView.STEP_WORDS,rows:()=>renamed}).words();
assert.deepEqual([guideNames.archiveName,guideNames.gitName,guideNames.frozenName,guideNames.pipExample],
  ['Archive name','Git name','Frozen name','Pip example name'],'the archive\'s, git\'s, its frozen second\'s and pip\'s names follow their catalog rows');
assert.ok([guideNames.reads,guideNames.done].every((word)=>word.includes('Pip example name')),'both uses of the example\'s name follow its catalog row');
assert.deepEqual([guideNames.exampleLink,guideNames.archiveLink,guideNames.gitLink,guideNames.pipLink,guideNames.frozenTag],
  ['https://github.com/moonshine-ai/moonshine','https://github.com/jesdga95/basalt','https://github.com/Niko1221/Strata',
   'https://github.com/moonshine-ai/moonshine','v0.2.13.1'],'the example\'s link, each way\'s, and the tag git\'s second stays at');
// A way's part is the package the way is shown on (WAYS), said once: another package there, and the part's words are that package's.
const shownOn=EngineAddGuide.WAYS;
EngineAddGuide.WAYS=shownOn.map((each)=>each.way==='archive' ? {...each,package:'strata'} : each);
try{
  const moved=new EngineAddGuide({stepWords:EngineAddView.STEP_WORDS,rows:()=>renamed}).words();
  assert.deepEqual([moved.archiveName,moved.archiveLink],['Git name','https://github.com/Niko1221/Strata'],
    'negative: the archive shown on another package names that package and its link');
}finally{EngineAddGuide.WAYS=shownOn;}
assert.equal(EngineAddGuide.sourceToml('moonshine'),'[source.pip]\npackages = ["moonshine-voice==0.1.6"]','a source as its engine.toml writes it');
for(const id of ['basalt','strata','moonshine']) assert.ok(html.includes(`<pre class="engine-add-commands">${esc(EngineAddGuide.sourceToml(id))}</pre>`),`${id}: its source shown`);
for(const link of ['https://github.com/jesdga95/basalt','https://github.com/Niko1221/Strata','https://github.com/moonshine-ai/moonshine'])
  assert.ok(html.includes(`${link} `)||html.includes(`${link},`),`the link that finds the package: ${link}`);
assert.ok(html.includes(esc(say(en,'engineAddGuideGitFrozen',{frozenName:en.runnerStrataDs,frozenTag:'v0.2.13.1'}))),'Strata · DeepSeek stays at its tag');
// The copy on the NAS and the way out, under the card's own names for them.
assert.ok(html.includes('data-t="engine-add-guide-copy"')&&html.includes(`>${esc(en.enginesCopyTitle)}</h3>`),'what a copy on the NAS does');
const remove=html.split('data-t="engine-add-guide-remove"')[1]||'';
assert.ok(remove.includes(`>${esc(en.enginesRemove)}</h3>`)&&EngineAddGuide.KEEPS.every((key)=>remove.includes(esc(say(en,key,{deleteCopy:en.enginesCopyDelete})))),
  'and what «Remove from the caravan» keeps');

// ── Every language: every hole filled, the window's controls in that language's words.
for(const code of LANGS){
  table=tables[code];
  const drawn=view.html();
  assert.ok(!/\{\w+\}/.test(drawn),`${code}: every hole of the guide filled`);
  const runs=say(tables[code],'engineAddGuideAgentRuns',settings);
  assert.ok(drawn.includes(esc(runs)) && Object.values(settings).every(setting=>runs.includes(setting)),
    `${code}: the guide names the fork, start section and command switch`);
  const look=esc(tables[code].engineAddLook);
  assert.ok(drawn.includes(`«${look}»`)||drawn.includes(`「${look}」`),`${code}: «Look» named as the window names it in ${code}`);
  assert.ok(drawn.includes(esc(tables[code].engineAddGuideIntro))&&drawn.includes(esc(tables[code].engineAddGuideClose)),`${code}: the guide's own words`);
  assert.ok(drawn.includes(esc(tables[code].engineAddGuideAgentTitle)),`${code}: the agent part in this language's words`);
}
table=en;

// ── The page: the list's «How it works», the window's, Escape.
{
  const listeners={};let focused=null;
  const box={scrollTop:120,html:'',set innerHTML(v){this.html=v;},get innerHTML(){return this.html;},
    querySelector:(s)=>s==='[data-engine-add-act="guide"]'?{focus(){focused='how-it-works';}}:null};
  const overlay={hidden:true,querySelector:(s)=>s==='[data-engine-add-box]'?box:null};
  const doc={getElementById:(id)=>id==='engineAddOverlay'?overlay:null,querySelector:()=>null,querySelectorAll:()=>[],activeElement:null,
    defaultView:{location:{search:''}},addEventListener:(type,fn)=>{(listeners[type]||=[]).push(fn);}};
  const page=new EnginesPage(doc,async()=>({}));
  page.role='viewer';page.bind();
  const fire=(type,event)=>listeners[type].forEach((fn)=>fn(event));
  const press=(attr)=>({dataset:{},matches:()=>false,closest:(s)=>s===`[${attr}]`?{dataset:{engineAddAct:'guide'}}:null});
  fire('click',{target:press('data-engines-add-guide')});
  assert.equal(page.add.open,false,'negative: a viewer\'s press opens nothing');
  page.role='admin';
  fire('click',{target:press('data-engines-add-guide')});
  assert.deepEqual([page.add.open,page.add.guideOpen,page.add.step],[true,true,'link'],'the list\'s «How it works»: the window at its first step, the guide over it');
  assert.ok(!overlay.hidden&&box.html.includes('data-t="engine-add-guide"'),'drawn in the window\'s box');
  assert.deepEqual([box.scrollTop,focused],[0,'how-it-works'],'read from its top, the keyboard on «How it works» in the window, not on the page behind it');
  box.scrollTop=300;focused=null;
  fire('click',{target:press('data-engine-add-act')});
  assert.deepEqual([page.add.guideOpen,box.scrollTop,focused],[false,0,'how-it-works'],'pressed in the window: the steps again, from their top');
  assert.ok(box.html.includes('data-t="engine-add-body" data-t-id="link"'));
  page.add.step='describe';page.add.showGuide();
  fire('keydown',{key:'Escape'});
  assert.deepEqual([page.add.open,page.add.guideOpen,page.add.step],[true,false,'describe'],'Escape shuts the guide, and the step the person left stands');
  page.add.busy='look';page.add.showGuide();
  fire('keydown',{key:'Escape'});
  assert.deepEqual([page.add.open,page.add.guideOpen],[true,false],'with a look on its way, Escape still shuts the guide: it writes nothing');
  fire('keydown',{key:'Escape'});
  assert.equal(page.add.open,true,'negative: and not the dialog, while the look is on its way');
  page.add.busy='';
  fire('keydown',{key:'Enter'});assert.equal(page.add.open,true,'negative: another key does nothing');
  fire('keydown',{key:'Escape'});assert.equal(page.add.open,false,'nothing on its way: the next Escape closes the dialog');
}
''' + emit("{ packages: EngineAddGuide.PACKAGES, steps: EngineAddGuide.STEPS, ways: EngineAddGuide.WAYS, rows }")


class WebP:
    """The canvas of a WebP, read from its header: (width, height), or None for a file that is no WebP. A lossy picture says its size in
    its key frame (VP8), a lossless one in its header's 14-bit fields (VP8L), an extended one in its canvas (VP8X)."""

    @staticmethod
    def size(data):
        if len(data) < 30 or data[:4] != b"RIFF" or data[8:12] != b"WEBP":
            return None
        kind = data[12:16]
        if kind == b"VP8 " and data[23:26] == b"\x9d\x01\x2a":
            return int.from_bytes(data[26:28], "little") & 0x3FFF, int.from_bytes(data[28:30], "little") & 0x3FFF
        if kind == b"VP8L" and data[20] == 0x2F:
            bits = int.from_bytes(data[21:25], "little")
            return (bits & 0x3FFF) + 1, ((bits >> 14) & 0x3FFF) + 1
        if kind == b"VP8X":
            return int.from_bytes(data[24:27], "little") + 1, int.from_bytes(data[27:30], "little") + 1
        return None


class GuideFacts:
    """The guide's facts against their sources, as the probe hands its tables over."""

    LINE = re.compile(r'^\s*([A-Za-z0-9_]+):\s*("(?:[^"\\]|\\.)*")\s*,?\s*$', re.M)
    HOLE = re.compile(r"\{(\w+)\}")
    #: The holes of the guide before #448, each named after the package that filled it, and the package: the rule that reads the tables
    #: must catch each, or it looks at nothing. scripts/check_engine_names.py saw only the first two of them — the id as a whole word.
    NAMED_BEFORE = {"basalt": "basalt", "strata": "strata", "basaltLink": "basalt", "strataLink": "strata", "strataDs": "strata-ds",
                    "strataDsTag": "strata-ds", "moonshineLink": "moonshine"}
    #: Holes of a part, which name no package: each way's, git's frozen second's, the example's, and a hole that only begins like an id
    #: (`step` of the window's step, beside the package `step-audio2`).
    NAMED_NONE = ("archiveName", "archiveLink", "gitName", "gitLink", "frozenName", "frozenTag", "pipExample", "pipLink", "exampleLink",
                  "stepLink")
    #: The modules that ask for the guide's words.
    ASKERS = ("engine-add-guide.js", "engine-add-view.js", "engine-list.js")
    #: The heaviest a picture may be: each comes with the window's guide over the NAS and in the public copy.
    MOST_BYTES = 200 * 1024

    def __init__(self, drawn):
        self.drawn = drawn
        self.problems = []

    def check(self, ok, what):
        print(("  ok  " if ok else " FAIL ") + what)
        if not ok:
            self.problems.append(what)

    def packages(self):
        """Each package the guide shows says what its engine.toml says: a package that moves turns this red, not the guide stale."""
        shown = self.drawn["packages"]
        for engine_id, said in shown.items():
            where = f"engines/{engine_id}/engine.toml"
            toml = tomllib.loads((ROOT / where).read_text(encoding="utf-8"))
            row = next(row for row in self.drawn["rows"] if row["id"] == engine_id)
            words = toml["words"]
            self.check(row.get("words", {}).get("name") == words.get("name") and row["labelKey"] == words.get("label_key", ""),
                       f"{engine_id}: the guide's catalog data names it as {where} does")
            self.check(said["repository"] == toml["engine"]["repository"], f"{engine_id}: the link that finds it is its engine.repository")
            if "source" in said:
                table, fields = said["source"]
                kept = toml.get("source", {}).get(table.split(".", 1)[1])
                self.check(kept is not None and [[key, value] for key, value in kept.items()] == fields,
                           f"{engine_id}: [{table}] as {where} writes it, field by field and in its order")
            if "tag" in said:
                self.check(said["tag"] == toml["source"]["git"]["tag"], f"{engine_id}: the tag it stays at is its source.git.tag")
            if "frozen" in said:
                self.check(said["frozen"] == ("frozen" in toml), f"{engine_id}: frozen at it, as its [frozen] says")
            if "license" in said:
                self.check(said["license"] == toml["license"]["spdx"], f"{engine_id}: the licence of the example is its license.spdx")
            if "version" in said:
                pin = toml["source"]["pip"]["packages"][0]
                self.check(said["version"] == pin.split("==", 1)[1], f"{engine_id}: the version of the example is its first pin's ({pin})")
        self.check(shown["strata-ds"]["repository"] == shown["strata"]["repository"], "one link is two packages: Strata and Strata · DeepSeek")
        for way in self.drawn["ways"]:
            table = shown[way["package"]]["source"][0]
            self.check(table == f"source.{way['way']}", f"the way «{way['way']}» is shown on a package that installs that way ({way['package']}: [{table}])")

    def pictures(self):
        """Each picture a step names is a WebP of the size the guide keeps for it, light enough; none of the guide's lies unnamed."""
        folder = ROOT / "static" / "img"
        shots = {step: plan["shot"] for step, plan in self.drawn["steps"].items() if plan["shot"]}
        for step, shot in shots.items():
            path = folder / shot["file"]
            data = path.read_bytes() if path.is_file() else b""
            self.check(WebP.size(data) == (shot["width"], shot["height"]),
                       f"{step}: static/img/{shot['file']} is a WebP of {shot['width']}×{shot['height']}, the place the guide keeps for it")
            self.check(0 < len(data) <= self.MOST_BYTES, f"{step}: static/img/{shot['file']} weighs {len(data) // 1024} KB, at most {self.MOST_BYTES // 1024}")
        lying = sorted(path.name for path in folder.glob("engine-add-*")) if folder.is_dir() else []
        self.check(lying == sorted(shot["file"] for shot in shots.values()),
                   f"every picture of the guide in static/img is a step's ({', '.join(lying) or 'none'}): one no step names is dead weight in every release")

    def table(self, lang):
        text = (ROOT / "static" / "js" / "i18n" / f"{lang}.js").read_text(encoding="utf-8")
        return {key: json.loads(raw) for key, raw in self.LINE.findall(text)}

    def words(self):
        """Every word the guide's modules ask for is in the six tables, with the holes English has: a hole a language lost would show
        its name to the operator, one it added would never be filled."""
        keys = sorted({key for name in self.ASKERS
                       for key in re.findall(r'"(engineAddGuide\w+)"', (ROOT / "static" / "js" / name).read_text(encoding="utf-8"))})
        self.check(len(keys) >= 40, f"the guide's words are found where the modules ask for them ({len(keys)})")
        tables = {lang: self.table(lang) for lang in LANGS}
        holes = {key: sorted(set(self.HOLE.findall(tables["en"].get(key, "")))) for key in keys}
        for lang, table in tables.items():
            missing = [key for key in keys if key not in table]
            self.check(not missing, f"{lang}: every word of the guide is in its table" + (f" — missing {', '.join(missing[:4])}" if missing else ""))
            odd = [key for key in keys if key in table and sorted(set(self.HOLE.findall(table[key]))) != holes[key]]
            self.check(not odd, f"{lang}: each word has the holes English has" + (f" — not {', '.join(odd[:4])}" if odd else ""))
        ids = sorted(path.parent.name for path in (ROOT / "engines").glob("*/engine.toml"))
        caught = {hole: self.named_after(hole, ids) for hole in [*self.NAMED_BEFORE, *self.NAMED_NONE]}
        self.check(caught == {**self.NAMED_BEFORE, **dict.fromkeys(self.NAMED_NONE)},
                   f"negative: a hole named after a package is caught, a part's is not ({len(ids)} ids of engines/)")
        named = [f"{key} {{{hole}}}" for key in keys for hole in holes[key] if self.named_after(hole, ids)]
        self.check(not named, "the guide's holes name a package by the part it plays, never by its id (#387)"
                   + (f" — not {', '.join(named[:4])}" if named else ""))

    @staticmethod
    def named_after(hole, ids):
        """The package hole `hole` is named after — its id as code spells a name (`strata-ds` as `strataDs`), alone or before the next
        word of the name (`strataDsTag`); the longest such id, or None. The words of the other languages have English's holes (above)."""
        spelled = {engine_id: re.sub(r"-(\w)", lambda part: part.group(1).upper(), engine_id) for engine_id in ids}
        return next((engine_id for engine_id in sorted(ids, key=len, reverse=True)
                     if re.fullmatch(re.escape(spelled[engine_id]) + r"(?:[A-Z0-9_]\w*)?", hole)), None)

    def stylesheet(self):
        """The rules the guide stands on: a picture as wide as the window and in its proportions, sentences the dialog does not mute."""
        rules = CssRules.rules((ROOT / "static" / "css" / "engines.css").read_text(encoding="utf-8"))
        form = CssRules.rules((ROOT / "static" / "css" / "form.css").read_text(encoding="utf-8"))
        shot = {k: v for selector, said in rules if selector == ".engine-add-guide-shot" for k, v in said.items()}
        self.check(shot.get("width") == "100%" and shot.get("height") == "auto", "a picture fits the window's width and keeps its proportions")
        text = ".engine-add-guide .engine-add-guide-text"
        muted = {k: v for selector, said in form if selector == ".modal p" for k, v in said.items()}
        self.check(muted.get("color") == "var(--muted)", "form.css still mutes a dialog's paragraph: the rule the guide's sentences stand against")
        self.check(any(selector == text for selector, _ in rules) and CssRules.specificity(text) > CssRules.specificity(".modal p"),
                   "the guide's sentences outweigh it, whatever the order of the sheets")


class EngineAddGuidePins:
    def run(self):
        node = find_node()
        if not node:
            print("engine add guide: SKIPPED — node не найден: " + ", ".join(node_search_paths()))
            return 0
        probe = ROOT / "scripts/.probe_engine_add_guide.tmp.mjs"
        probe.write_text(PROBE, encoding="utf-8")
        try:
            result = subprocess.run(probe_args(node, ROOT / "scripts/_js_harness.mjs", probe), cwd=ROOT,
                                    env={**os.environ, "JS_ROOT": str(ROOT / "static/js"), "JS_STUBS": "i18n,dialogs"},
                                    capture_output=True, text=True, timeout=60)
        finally:
            probe.unlink(missing_ok=True)
        if result.returncode != 0:
            print(result.stderr or result.stdout)
            return result.returncode
        print("  ok  the guide by value on the real modules: where it opens, what it says, the steps it leaves standing, six languages")
        facts = GuideFacts(json.loads(result.stdout))
        facts.packages()
        facts.pictures()
        facts.words()
        facts.stylesheet()
        if facts.problems:
            print(f"\n{len(facts.problems)} check(s) failed")
            return 1
        print("\nengine add guide: the steps, the agent, the ways, the copy and the way out, held to the packages, the pictures and the six tables OK")
        return 0


if __name__ == "__main__":
    sys.exit(EngineAddGuidePins().run())
