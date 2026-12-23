#!/usr/bin/env python3
"""The panels of a saved assembly (cell-details.js CellDetails), which the launch block's stage draws a node at a time since issue #104.

The cell window and its strip of tabs are gone (issue #104, stage 2): what they held is the panels the stage's nodes draw — the talk and the
log of the Power node, the settings of the Settings node — and the ⋯ at the foot of the path. What is known of it now is no panel (issue #676):
the Power node puts it over them, a row of facts (scripts/test_js_power_step.py). Pinned here, each claim with its negative: every panel by its
hook and only those; errors escaped; the ⋯'s items, a shut one with its reason, the Command showing the Settings node, the note asked for by
the note's own attributes; the command kept open; whether there is a way to talk; the name a question asks about it by, read off the block.
"""
import os
import subprocess
from pathlib import Path
from _node import find_node, probe_args

ROOT = Path(__file__).resolve().parent.parent


class CellDetailsPins:
    """Check standalone, speech and engine cells against their own offered facts."""

    def run(self):
        source = r'''
import './_js_globals.mjs';
import { IconSnapshot } from "./_icon_snapshot.mjs";
IconSnapshot.useNames();
import assert from 'node:assert/strict';
const en=(await import('../static/js/i18n/en.js')).default;
globalThis.__stubReturns={'i18n.t':(key,vars={})=>String(en[key]??`?${key}`).replace(/\{(\w+)\}/g,(m,name)=>vars[name]??m)};
const {CellDetails}=await import('../static/js/cell-details.js');
for(const input of [
 {key:'c1',name:'Language',overview:{facts:[{id:'context',word:'Context',text:'262k'}]},chat:'TEXT'},
 {key:'c2',name:'Speech',talk:'VOICE',overview:{facts:[{id:'window',word:'Audio',text:'30 s'}]}},
 {key:'c3',name:'Engine',via:'127.0.0.1:11434',overview:{notice:'BROKEN'},log:[{tone:'bad',title:'Failure',raw:'<script>'}]},
 {key:'c4',name:'Parked',overview:{empty:'Choose a model'}}
]) {
 const details=new CellDetails(input);
 const panels=CellDetails.PANELS.map((id)=>details.panel(id)).join('');
 assert.deepEqual([...panels.matchAll(/data-cell-window-panel="([a-z]+)" data-t="cell-details-panel" data-t-id="([^"]*)"/g)].map((m)=>[m[1],m[2]]),
   CellDetails.PANELS.map((id)=>[id,`${input.key}:${id}`]),'every panel under its hook, by the assembly it is of');
 assert.ok(!panels.includes('hidden')&&!panels.includes('role="tabpanel"'),'negative: a panel is no tab of a window, shown or hidden');
 assert.equal(details.talkable,!!(input.chat||input.talk),'a way to talk only where a chat or a voice is offered');
 for(const fact of input.overview.facts||[]) assert.ok(!panels.includes(fact.text),'negative: a figure of it stands in no panel');
 if(input.log) assert.ok(details.panel('log').includes('&lt;script&gt;')&&!details.panel('log').includes('<script>'));
}
const one=new CellDetails({key:'c1',name:'N'});
assert.deepEqual(['engine','description','params','comment','memory','overview','nope'].map((id)=>one.panel(id)),['','','','','','',''],
  'negative: the engine note, the model texts and what is known of it now are the stage\'s own; a panel nobody named is none');
assert.equal(typeof one.html,'undefined','negative: no window is drawn — the block draws the panels');
assert.equal(typeof one.tabs,'undefined','negative: no strip of tabs');
assert.equal(typeof CellDetails.tabStrip,'undefined','negative: no tab strip renderer');
const protectedCell=new CellDetails({key:'c1',name:'vendor/Zeta · Q4_K_M',menu:{delTitle:'Stop first',boot:{supported:false,title:'Not supported'}}});
const more=protectedCell.moreHtml();
assert.ok(more.startsWith('<button type="button" class="launch-path-tool" data-cell-window-more="c1" data-machine-own aria-haspopup="menu" aria-expanded="false" data-t="cell-details-more" data-t-id="c1"'),
  'the ⟦more⟧ is a tool of the path\'s foot, its own button, under its hook');
assert.match(more,/<div class="cwh-menu" role="menu" aria-label="[^"]*" hidden data-machine-own data-t="cell-details-menu" data-t-id="c1">/);
assert.match(more,/disabled data-t="cell-details-item" data-t-id="c1:delete" title="Stop first"/);
assert.match(more,/role="menuitemcheckbox" aria-checked="false"/);
assert.match(more,/data-build-step="params" data-cell-details-command data-t="cell-details-item" data-t-id="c1:detail"/,
  'the Command shows the Settings node of the block, with the command open');
assert.match(more,/data-cell-note="c1" data-cell-note-name="vendor\/Zeta · Q4_K_M" data-machine-own data-t="cell-details-item" data-t-id="c1:note">⟦edit⟧ Note on the assembly…<\/button>/,
  'the note is asked for by the note\'s own attributes (cell-note.js), named as the block names it');
assert.deepEqual([...more.matchAll(/data-t-id="c1:([a-z]+)"/g)].map((m)=>m[1]),['boot','detail','note','delete'],
  'its items in their order; negative: no copy where there is no address');
assert.ok(new CellDetails({key:'c1',address:'127.0.0.1:22001'}).moreHtml().includes('data-cell-window-copy="127.0.0.1:22001" data-t="cell-details-item" data-t-id="c1:copy"'));
const command=(open)=>new CellDetails({key:'c1',command:open,settings:{command:'<pre>llama-server</pre>'}}).panel('settings');
assert.ok(command(true).includes('<details class="cell-details-command" open><summary>')&&command(false).includes('<details class="cell-details-command"><summary>'),
  'the command open while the operator keeps it open, folded otherwise');
assert.ok(!new CellDetails({key:'c1'}).panel('settings').includes('cell-details-command'),'negative: no command, no fold');
// issue #195: the Settings node of the block IS the editor — the dialog opens from nowhere, so no button for it is drawn
// here in any case; an assembly whose settings may not be edited now says why, whatever its main rows show.
const leads=(o)=>[...new CellDetails({key:'c1',settings:o}).panel('settings').matchAll(/<p class="cw-(?:lead|empty)">([^<]*)<\/p>/g)].map((m)=>m[1]);
const EDITOR='<section class="cw-sec cws">the editor</section>';
const drawn=(o)=>new CellDetails({key:'c1',settings:o}).panel('settings');
assert.deepEqual(leads({}), [en.cwSettingsShut], 'settings that may not be opened now say why — a reason, not a button');
assert.deepEqual(leads({configure:'data-x',rows:[{k:'Context',v:'8192'}]}), [en.cwSettingsShut],
  'negative: main rows and leftover configure attributes draw no second way — the reason only, once');
assert.deepEqual(leads({editor:EDITOR}), [], 'negative: with the editor the panel says nothing of its own — the tab itself speaks');
assert.ok(![{}, {configure:'data-x'}, {configure:'data-x',rows:[{k:'Context',v:'8192'}]}, {editor:EDITOR,configure:'data-x'}].some((o)=>drawn(o).includes('cw-btn')),
  'negative: nowhere in the panel a button that opens the cell dialog');
assert.ok(drawn({editor:EDITOR}).includes('cw-sec cws')&&!drawn({editor:EDITOR,rows:[{k:'Context',v:'8192'}]}).includes('cw-rows'),
  'the editor stands in the panel instead of the summary rows, not beside them');
// The name a question asks about it by: the block's, when it shows this assembly.
const doc=(name, attrs='data-t="machine-build" data-t-state="cell" data-t-id="c1"')=>({querySelector:(sel)=>(sel===`[data-t="machine-build"][data-t-state="cell"][data-t-id="c1"] .cell-details-name`&&attrs.includes('data-t-state="cell"')?{textContent:` ${name} `}:null)});
assert.equal(CellDetails.titleIn(doc('vendor/Zeta · Q4_K_M'),'c1'),'vendor/Zeta · Q4_K_M');
assert.equal(CellDetails.titleIn(null,'c1'),'');
assert.equal(CellDetails.titleIn(doc('x','data-t="machine-build" data-t-id="c1"'),'c1'),'','negative: a block that shows no saved assembly names none');
console.log('cell details: the panels of a saved assembly by their hooks, absent facts named, errors escaped, the ⟦more⟧ of the path with its shut item and its note, the command kept open and the name read off the block OK');
'''
        probe = ROOT / 'scripts/.probe_cell_details.tmp.mjs'
        probe.write_text(source)
        try:
            env = {**os.environ, 'JS_ROOT': str(ROOT / 'static/js'), 'JS_STUBS': 'i18n'}
            result = subprocess.run(probe_args(find_node(), ROOT / 'scripts/_js_harness.mjs', probe), cwd=ROOT, env=env,
                                    capture_output=True, text=True, timeout=30)
            print(result.stdout or result.stderr)
            return result.returncode
        finally:
            probe.unlink(missing_ok=True)


if __name__ == '__main__':
    raise SystemExit(CellDetailsPins().run())
