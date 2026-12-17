#!/usr/bin/env python3
"""Snapshot of static/js/engines-incidents.js — the caravan's incidents on /engines (the owner, 2026-11-17: they moved
here from the machine page's middle column).

The block's own facts, on the real module with the real rule of the count (charts.js topologyIncidentItems over the
monitor series polling.js reads): a dash and "unknown" while the monitor has not said — an absence is not a clear day;
the count the board's rule answers, not a second rule; a redraw only when the count moves, while the board's card keeps
updating every beat; one listener that outlives the redraws; the monitor's beat the board's own period (MONITOR_BEAT_MS),
not a second one; a hidden tab does not read; "Open" calls the board's opener.

Run: python3 scripts/test_js_engines_incidents.py
"""
import os
import subprocess
from pathlib import Path
from _node import find_node, probe_args

ROOT = Path(__file__).resolve().parent.parent

STUBS = ("i18n,topology-nodes,topology-render,topology-modals,cables,routers,cloud,history,dialogs,favorites,config-locator,"
         "system-panels,onboarding,topology-dnd,canvas,usage-stats,dialog-llamas,models-page,system-page,onboarding-tours")


class EnginesIncidentsPins:
    def run(self):
        source = r'''
import './_js_globals.mjs';
import assert from 'node:assert/strict';
const en=(await import('../static/js/i18n/en.js')).default;
// The beat is the test's to fire: timers recorded, not running.
const timers=[];
globalThis.setInterval=(fn,ms)=>{timers.push({fn,ms,cleared:false});return timers.length;};
globalThis.clearInterval=(id)=>{const t=timers[id-1];if(t)t.cleared=true;};
// The wire is the test's to answer: one mutable reply, every ask recorded.
let reply=null;const asked=[];
globalThis.fetch=async(path)=>{asked.push(String(path));return new Response(JSON.stringify(reply),{status:200,headers:{'content-type':'application/json'}});};
let opened=0;
globalThis.__stubReturns={
 'i18n.t':(key,vars={})=>String(en[key]||key).replace(/\{(\w+)\}/g,(_,k)=>vars[k]??`{${k}}`),
 'topology-nodes.openIncidentsModal':()=>{opened+=1;}
};
Date.now=()=>1_700_000_100_000;
const {EnginesIncidents}=await import('../static/js/engines-incidents.js');
const {ui}=await import('../static/js/state.js');
const polling=await import('../static/js/polling.js');
const mkBox=()=>{const b={writes:0,html:'',set innerHTML(v){this.writes+=1;this.html=v;},get innerHTML(){return this.html;}};return b;};
const mkRoot=()=>{const r=mkBox();r.ls=[];r.addEventListener=(t,fn)=>r.ls.push([t,fn]);return r;};
// The timer's callback fires the beat without awaiting it (setInterval ignores a return): one macrotask tick lets the whole read settle.
// setImmediate, not setTimeout: the globals unref timers, and an empty loop would exit before an unref'd one fires.
const tick=()=>new Promise(r=>setImmediate(r));
const fire=(root,hit)=>{let prevented=0;root.ls.forEach(([t,fn])=>t==='click'&&fn({target:{closest:(sel)=>(sel==='[data-engines-incidents]'&&hit?{}:null)},preventDefault:()=>{prevented+=1;}}));return prevented;};

// The board's card, parked on this page as engines.html parks it: the beat keeps writing it, open modal or not.
const panel=mkBox(),meta={textContent:''};
globalThis.__fields={topologyIncidents:panel,topologyIncidentsMeta:meta};

const doc={hidden:false};
const root=mkRoot();
const block=new EnginesIncidents({doc,root});
const now=Date.now()/1000;
const oneIncident={kind:'failed',time:now-60,title:'route incident',summary:'slow'};

// Before the monitor has said: a dash and "unknown", the title, whose it is, the hint and the way in — not an empty box and not a zero.
assert.equal(ui.latestSystemMonitor,null);
block.paint();
assert.equal(root.writes,1);
assert.ok(root.html.includes('data-t="engines-incidents"'),'the section carries its hook');
assert.ok(root.html.includes('aria-label="Incidents · whole caravan"'),'the section says what it is and whose');
assert.ok(root.html.includes('data-t="engines-incidents-count" data-t-state="unknown">—</span>'),'not known yet — a dash, not a zero');
assert.ok(root.html.includes(en.machineIncidentsHint.replace(/'/g,'&#39;')),'the hint says what the number counts');
assert.ok(root.html.includes('data-engines-incidents data-t="engines-incidents-open">Open</button>'),'the way in, with its own attribute');
assert.ok(!root.html.includes('data-board-incidents-count'),'the block draws its own count: the board\'s live counter does not own it');

// One listener, bound once; a press opens with the board's opener, a miss does not; the listener lives on the root, so a redraw cannot deafen it.
block.bind();block.bind();
assert.equal(root.ls.length,1,'bound once');
assert.equal(fire(root,true),1,'a press prevents the default');
assert.equal(opened,1);
fire(root,false);
assert.equal(opened,1,'negative: a click elsewhere in the block does not open');

// load reads the monitor on the board's own read (polling.js) and answers with the board's own rule: one incident in the last day.
reply={incidents:[oneIncident,{kind:'fallback_active',time:now-60},{kind:'failed',time:now-2*86400}],samples:[],newestSample:now};
await block.load();
assert.deepEqual(asked,['/api/system-monitor'],'the first ask is the whole series');
assert.ok(root.html.includes('data-t="engines-incidents-count" data-t-state="some">1</span>'),'the count is the board\'s rule: the fallback and the old one do not count');
assert.equal(root.writes,3,'load draws the unknown at once, then the answer (the manual paint above was the first)');
assert.equal(meta.textContent,'1 recent','the parked card\'s meta is written too');
assert.ok(panel.html.includes('topology-incident-row'),'the parked card holds the list the modal will take');
assert.equal(timers.length,1,'one beat kept');
assert.equal(timers[0].ms,polling.MONITOR_BEAT_MS,'the beat is the board\'s monitor period, one place');
assert.equal(polling.MONITOR_BEAT_MS,1000);

// A beat with the same count: the block does not redraw, the card keeps updating; the ask tops up (?since=), not refetches.
const panelWrites=panel.writes;
reply={incidents:[oneIncident],samples:[],newestSample:now+1};
timers[0].fn();await tick();
assert.ok(asked.at(-1).startsWith('/api/system-monitor?since='),'the next ask carries the newest held');
assert.equal(root.writes,3,'the count did not move — no redraw');
assert.ok(panel.writes>panelWrites,'the card keeps updating between the block\'s redraws');

// The count moves to a known zero: "none", a said zero — and the redraw does not deafen the way in.
reply={incidents:[],samples:[],newestSample:now+2};
timers[0].fn();await tick();
assert.ok(root.html.includes('data-t="engines-incidents-count" data-t-state="none">0</span>'),'a known zero is said');
assert.equal(root.writes,4);
assert.equal(meta.textContent,'clear');
assert.ok(panel.html.includes('topology-incident-empty'),'the card says the clear day in words');
fire(root,true);
assert.equal(opened,2,'the listener outlived the redraw');

// A hidden tab does not read.
doc.hidden=true;const asks=asked.length;
timers[0].fn();
assert.equal(asked.length,asks,'negative: a hidden tab keeps its beat quiet');
doc.hidden=false;

// The monitor goes silent: unknown again, not a zero — an absence is not a clear day.
reply=null;
timers[0].fn();await tick();
assert.ok(root.html.includes('data-t-state="unknown">—</span>'),'negative: no answer — the dash back, not 0');

// stop lets the beat go; start keeps one, not two.
block.stop();
assert.equal(timers[0].cleared,true);
block.start();block.start();
assert.equal(timers.length,2,'start keeps one beat');
block.stop();

// A bare page (no box in the shell): nothing drawn, nothing thrown, nothing bound.
const bare=new EnginesIncidents({doc,root:null});
bare.paint();bare.bind();
assert.equal(opened,2,'negative: a block with no home opens nothing');

console.log('engines incidents: the count by the board\'s rule, unknown until said, redraw only on a move, one listener, the board\'s beat OK');
'''
        probe = ROOT / "scripts/.probe_engines_incidents.tmp.mjs"
        probe.write_text(source)
        try:
            result = subprocess.run(probe_args(find_node(), ROOT / "scripts/_js_harness.mjs", probe), cwd=ROOT,
                                    env={**os.environ, "JS_ROOT": str(ROOT / "static/js"), "JS_STUBS": STUBS}, capture_output=True, text=True, timeout=60)
            print(result.stdout or result.stderr)
            return result.returncode
        finally:
            probe.unlink(missing_ok=True)


if __name__ == '__main__':
    raise SystemExit(EnginesIncidentsPins().run())