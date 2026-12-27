#!/usr/bin/env python3
"""State transitions of the launch safety controls, with real modules and no fleet or wall clock.

Issue #87 (2026-11-14) split the two switches into a decision and a drawing: launch-switch-state.js SwitchState says what each switch shows —
its state, whether it is on, how it goes, the line under it and its hover — from what the builder, the plan and the board know, and
launch-safety.js draws it. The decision is pinned here by values, case by case, each claim with a negative: the labels never change; the line
says what is happening; starting and stopping are told from running; a press is offered only where one is allowed; a stop holds "stopping…"
while the topology still says "running" (no flip back). The drawing is pinned by what it writes for each state: the owner's tile with a plate
(2026-12-27, issue #753), with none of the marks I and O, the cover, its lock and the lamp that stood in the switch of variant Г.
"""
import os
from pathlib import Path
import subprocess
import sys

from _node import find_node, probe_args

ROOT = Path(__file__).resolve().parent.parent
PROBE = r'''
import './_js_globals.mjs';
import { IconSnapshot } from "./_icon_snapshot.mjs";
IconSnapshot.useNames();
import assert from 'node:assert/strict';
const en = (await import('../static/js/i18n/en.js')).default;
globalThis.__stubReturns = {'i18n.t': (key, vars = {}) => (en[key] || key).replace(/\{(\w+)\}/g, (m, name) => vars[name] ?? m)};
const {MachineBuild} = await import('../static/js/machine-build.js');
const {LaunchAssembly,LaunchSafety,LaunchSafetyMotion} = await import('../static/js/launch-safety.js');
const {SwitchState} = await import('../static/js/launch-switch-state.js');
const {MachinePlan,MachinePlanStart} = await import('../static/js/machine-plan.js');
const {MachineMap} = await import('../static/js/machine-head.js');
const {MachineModels,MachineModelsChoice} = await import('../static/js/machine-models.js');
// The two switches as the launch path draws them (launch-path.js: LaunchSafety.html), from the builder's own states: the draft's under the
// builder's key, a saved assembly's under its cell's id (issue #104: one form of the switch, the column form of the old strip gone).
const safetyOf=(builder,o={})=>{const s=builder.switches(o);const key=o.inspection?o.inspection.id:MachineBuild.KEY;return LaunchSafety.html(s.fix,key)+LaunchSafety.html(s.power,key);};

// ── SwitchState by values (issue #87): what each switch shows, apart from any page ──
const face = (s) => ({ kind: s.kind, state: s.state, label: s.label, on: s.on, live: s.live, lamp: s.lamp, words: s.words, why: s.why, attrs: s.attrs });
const stop = 'data-node-cell-stop="box" data-cell-id="c7"', launch = 'data-node-cell-launch="box" data-cell-id="c7"', planStart = 'data-machine-plan-start="c7"';
const cell = (over) => face(SwitchState.powerOfCell({ admin: true, stop, launch, planStart, stopWhy: 'Stop server', playWhy: 'Start server', where: 'GPU 1', ...over }));
{
  // The lock of the launch being built: nothing picked, whole, locked, and while its start is made.
  assert.deepEqual(face(SwitchState.lockOfDraft({ whole: false, fixed: false })),
    { kind: 'fix', state: 'missing', label: 'Lock assembly', on: false, live: false, lamp: '', words: 'choose engine ID and quant', why: 'choose engine ID and quant', attrs: '' });
  assert.deepEqual(face(SwitchState.lockOfDraft({ whole: true, fixed: false })),
    { kind: 'fix', state: 'lockable', label: 'Lock assembly', on: false, live: true, lamp: '', words: 'ready to lock', why: 'ready to lock', attrs: 'data-build-fix' });
  assert.deepEqual(face(SwitchState.lockOfDraft({ whole: true, fixed: true })),
    { kind: 'fix', state: 'locked', label: 'Lock assembly', on: true, live: true, lamp: '', words: 'locked', why: 'locked\nRelease the assembly to edit it', attrs: 'data-build-fix' });
  const busyLock = face(SwitchState.lockOfDraft({ whole: true, fixed: true, busy: true }));
  assert.equal(busyLock.state, 'locked'); assert.equal(busyLock.live, false, 'negative: a launch whose start is being made is not released');
  assert.equal(busyLock.why, 'locked\nWait for the current action');
  // The lock of a cell: locked either way; a stopped one's releasable (issue #49), a working one's shut with where its settings are edited.
  assert.deepEqual(face(SwitchState.lockOfCell({ releasable: true })),
    { kind: 'fix', state: 'locked', label: 'Lock assembly', on: true, live: true, lamp: '', words: 'locked', why: 'locked\nRelease the assembly to edit it', attrs: 'data-build-fix' });
  assert.deepEqual(face(SwitchState.lockOfCell({ releasable: false })),
    { kind: 'fix', state: 'locked', label: 'Lock assembly', on: true, live: false, lamp: '', words: 'locked', why: 'locked\nThis assembly is saved. Edit it in Settings.', attrs: '' });
  assert.equal(SwitchState.lockOfCell({ releasable: false, busy: true }).why, 'locked\nWait for the current action');
  // A build inside an engine next to it (#772): the engine keeps its settings, and the lock sends nobody to edit them here.
  assert.equal(SwitchState.lockOfCell({ kept: true }).why, "locked\nThe engine keeps this assembly's settings. They cannot be changed here.");
  assert.equal(SwitchState.lockOfCell({ kept: true, releasable: true }).why, SwitchState.lockOfCell({ releasable: true }).why);

  // The power of the launch being built, in the order a start needs things: an administrator, the lock, a lane, room there.
  const draft = (over) => face(SwitchState.powerOfDraft({ admin: true, fixed: true, planned: true, canStart: true, start: 'data-machine-plan-start="new"', where: 'GPU 1', ...over }));
  assert.deepEqual(draft({}),
    { kind: 'power', state: 'ready', label: 'Power', on: false, live: true, lamp: '', words: 'ready to start · GPU 1', why: 'ready to start · GPU 1\nStart', attrs: 'data-machine-plan-start="new"' });
  assert.equal(draft({ where: '' }).words, 'ready to start', 'a place nobody can name is left out, not drawn as "· "');
  for (const [over, state, words] of [[{ admin: false }, 'admin', 'administrator only'], [{ fixed: false }, 'lockFirst', 'lock the assembly first'],
                                      [{ planned: false }, 'place', 'press “Put it here” or drag it'], [{ canStart: false }, 'room', 'does not fit there'],
                                      [{ trust: {} }, 'trust', "trust the model's code first"]]) {
    const f = draft(over);
    assert.deepEqual([f.state, f.words, f.why, f.live, f.attrs, f.lamp, f.on], [state, words, words, false, '', '', false],
      `${state}: the reason is the line and the hover; negative: nothing a press would do`);
  }
  assert.equal(draft({ admin: false, fixed: false }).state, 'admin', 'a viewer is told the role first: the lock is not theirs to try');
  // Issue #703: the trust in the model's own code is wanted of a placed assembly before anything else is asked about it. Another refusal, a
  // size not known and a place too small wait for their turn; the role, the lock and the place keep theirs, and a start being made is told.
  assert.deepEqual([{ group: { off: true, label: 'x' } }, { uncertainty: 'x' }, { canStart: false }, { admin: false }, { fixed: false }, { planned: false }, { busy: true }]
    .map((over) => draft({ ...over, trust: {} }).state), ['trust', 'trust', 'trust', 'admin', 'lockFirst', 'place', 'starting']);
  const making = draft({ busy: true });
  assert.deepEqual([making.state, making.on, making.lamp, making.live, making.words], ['starting', true, 'moving', false, 'starting…'],
    'its start being made: on, and on its way, "starting…"; negative: not running yet, and not pressed a second time');

  // The power of a cell: by the topology's phase, the board's word on a stop or a start asked, and the plan.
  assert.deepEqual(cell({ phase: 'running' }),
    { kind: 'power', state: 'running', label: 'Power', on: true, live: true, lamp: 'on', words: 'running', why: 'running\nStop server', attrs: stop });
  // Issue #149: a model the library lacks (machine-models.js MachineModels.lack, in its words): no start is offered — the board's, a plan's
  // where it fits, a retry of a failed one — and the line says why; a failure stays a failure. Negative: a cell that works or is on its
  // way keeps its stop; with nothing lacking, the same cells are offered their start as before.
  const lacks = 'the library has no file of this model — fetch it on /hf first';
  const shut = (f) => [f.state, f.words, f.live, f.attrs, f.lamp];
  assert.deepEqual([shut(cell({ phase: 'stopped', lacks })), shut(cell({ phase: 'stopped', planned: true, canStart: true, lacks })), shut(cell({ phase: 'error', lacks }))],
    [['standing', lacks, false, '', ''], ['standing', lacks, false, '', ''], ['failed', lacks, false, '', 'trouble']],
    'a stopped assembly, one a plan lays where it fits, a failed one: no start, and the reason is the line');
  assert.deepEqual([cell({ phase: 'running', lacks }).state, cell({ phase: 'loading', lacks }).state, cell({ phase: 'stopping', lacks }).state],
    ['running', 'starting', 'stopping'], 'negative: what works or is on its way is told by its phase, whatever the library lacks');
  assert.deepEqual([cell({ phase: 'stopped' }).state, cell({ phase: 'stopped', planned: true, canStart: true }).attrs, cell({ phase: 'error' }).attrs],
    ['ready', planStart, launch], 'negative: with nothing lacking, a stopped one is ready, a plan offers its start, a failed one its retry');
  // Issue #167: a model the engine will not load until the assembly trusts its own code (ModelCode.ofConfig, in its words) is withheld the
  // same start the library cannot feed, and the line says where the trust is; the model's own lack of a file has the first word of the two.
  const code = 'MiniCPM-o-4_5-awq loads with its own Python code, and the assembly does not trust it: turn the trust on with TRUST_REMOTE_CODE';
  assert.deepEqual([shut(cell({ phase: 'stopped', code })), shut(cell({ phase: 'error', code }))],
    [['standing', code, false, '', ''], ['failed', code, false, '', 'trouble']],
    'a stopped assembly and a failed one of a model whose own code is not trusted: no start at all, and these words are the line');
  assert.deepEqual([cell({ phase: 'stopped', lacks, code }).words, cell({ phase: 'stopped', planned: true, canStart: true, code }).state,
                    cell({ phase: 'running', code }).state],
    [lacks, 'standing', 'running'],
    'negative: both reasons at once — the file that is not there says it first; a plan that fits offers no start either; what works keeps its stop');
  // Issue #162: a cell the scout's watchdog brings back. The board cannot see a schedule, so the gap between a death and the restart the
  // scout had already scheduled read as «failed to start» with a «Start» on it, and the operator had no Stop for the attempts. The scout's
  // note (`retryTry`) is what says otherwise; the press it offers is Stop.
  const owed = { try: 2 };
  assert.deepEqual(cell({ phase: 'error', retry: owed }),
    { kind: 'power', state: 'retry', label: 'Power', on: false, live: true, lamp: 'moving',
      words: 'restarting… · try\u00a02', why: 'restarting… · try\u00a02\nStop server', attrs: stop });
  assert.deepEqual(cell({ phase: 'error', retry: owed, lacks }).state, 'retry',
    'the library is not asked to decide about a start the scout is making already');
  assert.deepEqual([cell({ phase: 'loading', retry: owed }).words, cell({ phase: 'loading', retry: owed }).why],
    ['starting…', 'starting…\nStop server\ntry\u00a02'],
    'the attempt the watchdog brought is drawn as a start, with its number where the hover has room for it');
  assert.deepEqual([cell({ phase: 'running', retry: owed }).state, cell({ phase: 'stopped', retry: owed }).state, cell({ phase: 'error' }).state,
                    SwitchState.retryOf({ crash: { count: 2, gaveUp: true } }), SwitchState.retryOf({ crash: { retryTry: 0 } }), SwitchState.retryOf({}), SwitchState.retryOf(null)],
                   ['running', 'ready', 'failed', null, null, null, null],
                   'negative: the number changes nothing else, and a cell the scout left alone or stopped owes no start');
  // Issue #787: the watchdog looks every 2 s, and names the number only then. One that fell a moment ago (`justFell`) is owed a start all the same.
  const fell = [{ justFell: true }, { justFell: true, crash: { count: 1, at: 'T1' } }, { justFell: true, crash: { count: 1, retryTry: 2 } }].map((row) => SwitchState.retryOf(row));
  assert.deepEqual(fell, [{ try: null }, { try: null }, { try: 2 }], 'no number is made up: the note of the fall before names none, and the one the scout says is taken');
  assert.deepEqual(cell({ phase: 'error', retry: fell[0] }),
    { kind: 'power', state: 'retry', label: 'Power', on: false, live: true, lamp: 'moving',
      words: 'restarting…', why: 'restarting…\nStop server', attrs: stop });
  assert.deepEqual([cell({ phase: 'loading', retry: fell[0] }).why, SwitchState.retryWords(fell[0]), SwitchState.retryWords(null)],
    ['starting…\nStop server', 'restarting…', 'restarting…'], 'and no line names a number nobody said');
  const runningNoStop = cell({ phase: 'running', stop: '' });
  assert.deepEqual([runningNoStop.live, runningNoStop.on, runningNoStop.lamp], [false, true, 'on'], 'a running cell the board gives no Stop: on, and nothing to press');
  // No flip back: a stop asked holds "stopping…" while the topology still says the cell runs.
  for (const phase of ['running', 'warming', 'broken', 'starting']) {
    const f = cell({ phase, stopping: true });
    assert.deepEqual([f.state, f.on, f.lamp, f.live, f.words], ['stopping', false, 'moving', false, 'stopping…'],
      `stop asked, the topology still says ${phase}: off, on its way, not pressed`);
  }
  assert.equal(cell({ phase: 'stopping' }).state, 'stopping', 'the scout\'s own "stopping" says it too');
  assert.equal(cell({ phase: 'stopped', stopping: false }).state, 'ready', 'negative: the topology says stopped, the word is gone — ready again');
  assert.equal(cell({ phase: 'running', stopping: false }).state, 'running', 'negative: no stop asked — a running cell is running');
  // Starting: by every phase of a start, by the board's word and by the plan's start; running is only at running.
  for (const phase of ['downloading', 'starting', 'loading', 'resolving', 'warming']) {
    const f = cell({ phase });
    assert.deepEqual([f.state, f.on, f.lamp, f.words, f.live], ['starting', true, 'moving', 'starting…', true], `${phase}: starting, on its way, its Stop still in reach`);
  }
  assert.equal(cell({ phase: 'stopped', starting: true, launch: '' }).state, 'starting', 'a start asked and not yet said by the topology');
  assert.equal(cell({ phase: 'stopped', busy: true }).state, 'starting', 'the plan\'s start of it being made');
  assert.equal(cell({ phase: 'running', busy: true }).state, 'running', 'negative: a plan busy with a cell that runs does not draw it starting');
  assert.equal(cell({ phase: 'loading', load: { pct: 44, left: '~20 s left' } }).words, 'starting… 44% · ~20 s left', 'how far, and the time left');
  assert.equal(cell({ phase: 'loading', load: { pct: null, left: '' } }).words, 'starting…', 'negative: nothing measured says nothing — never a 0 %');
  assert.equal(cell({ phase: 'loading', load: { pct: 0, left: '' } }).words, 'starting… 0%', 'a measured 0 % is said');
  assert.equal(cell({ phase: 'loading', load: null }).words, 'starting…');
  // Broken and failed: trouble, not running.
  assert.deepEqual(Object.values((({ state, on, lamp, words }) => ({ state, on, lamp, words }))(cell({ phase: 'broken' }))), ['broken', true, 'trouble', 'not answering']);
  const failed = cell({ phase: 'error' });
  assert.deepEqual([failed.state, failed.on, failed.lamp, failed.words, failed.attrs, failed.live], ['failed', false, 'trouble', 'failed to start', launch, true],
    'a failed start: trouble, off, its Start in reach again');
  // Stopped: by the plan, else in its saved place.
  assert.deepEqual([cell({ phase: 'stopped', planned: true, canStart: true }).attrs, cell({ phase: 'stopped', planned: true, canStart: true }).words], [planStart, 'ready to start · GPU 1'],
    'a plan lays it: the plan\'s start, where the plan puts it');
  assert.deepEqual([cell({ phase: 'stopped', planned: true, canStart: false }).state, cell({ phase: 'stopped', planned: true, canStart: false }).attrs], ['room', ''],
    'negative: the plan\'s place cannot hold it — no start, though the board offers one');
  assert.deepEqual([cell({ phase: 'stopped' }).attrs, cell({ phase: 'stopped' }).why], [launch, 'ready to start · GPU 1\nStart server'], 'no plan: its own Start, where it would go');
  const standing = cell({ phase: 'stopped', launch: '', playWhy: 'Not stopped' });
  assert.deepEqual([standing.state, standing.words, standing.live], ['standing', 'Not stopped', false], 'the board gives no Start: its reason');
  assert.equal(cell({ phase: 'reserved', launch: '', playWhy: '' }).words, 'cannot start now', 'negative: no reason given is said so, not left blank');
  const odd = cell({ phase: 'moonwalking' });
  assert.deepEqual([odd.state, odd.words, odd.on, odd.lamp, odd.attrs], ['unknown', 'state unknown', false, '', stop], 'a phase nobody named: unknown, with its Stop; negative: not guessed as running');
  assert.equal(new SwitchState('power', 'runing').state, 'unknown', 'negative: a state the table does not hold is never guessed from its name');
  // Issue #753, the owner's sheet of 27.12.2026: the same builds in a viewer's hands. The power is never theirs to press, and the hover says whose it is. What
  // a build does is said to them as to anybody; «administrator only» stands where an administrator would be given a start.
  const whose = 'administrator only', guest = (over) => { const f = cell({ ...over, admin: false }); return [f.state, f.words, f.lamp, f.on, f.why.split('\n').at(-1)]; };
  assert.deepEqual([{ phase: 'stopped' }, { phase: 'stopped', planned: true, canStart: true }, { phase: 'running' }, { phase: 'broken' }, { phase: 'error' },
                    { phase: 'loading', load: { pct: 44, left: '' } }, { phase: 'stopping' }, { phase: 'running', stopping: true }, { phase: 'error', retry: owed }, { phase: 'moonwalking' }].map(guest),
    [['admin', whose, '', false, whose], ['admin', whose, '', false, whose], ['running', 'running', 'on', true, whose], ['broken', 'not answering', 'trouble', true, whose],
     ['failed', 'failed to start', 'trouble', false, whose], ['starting', 'starting… 44%', 'moving', true, whose], ['stopping', 'stopping…', 'moving', false, 'stopping…'],
     ['stopping', 'stopping…', 'moving', false, 'stopping…'], ['retry', 'restarting… · try\u00a02', 'moving', false, whose], ['unknown', 'state unknown', '', false, whose]],
    'a viewer: what the build does, and whose the press is');
  // What keeps everybody from a start has the first word: a file, a code not trusted, a line of its own, no room, the board's reason. The role is no reason there.
  assert.deepEqual([{ lacks }, { code }, { line: 'its line is gone' }, { planned: true, canStart: false }, { launch: '', playWhy: 'Not stopped' }, { phase: 'reserved', launch: '', playWhy: '' }, { phase: 'error', lacks }, { phase: 'error', launch: '' }]
    .map((over) => guest({ phase: 'stopped', ...over })),
    [['standing', lacks, '', false, lacks], ['standing', code, '', false, code], ['standing', 'its line is gone', '', false, 'its line is gone'], ['room', 'does not fit there', '', false, 'does not fit there'],
     ['standing', 'Not stopped', '', false, 'Not stopped'], ['standing', 'cannot start now', '', false, 'cannot start now'], ['failed', lacks, 'trouble', false, lacks], ['failed', 'failed to start', 'trouble', false, 'failed to start']],
    'negative: where nobody is given a start, a viewer reads why, and not whose it would be');
  assert.equal(cell({ phase: 'running', stop: '', admin: false }).why, 'running', 'negative: a build the board gives no Stop is nobody\'s to stop');
  for (const phase of ['stopped', 'running', 'broken', 'error', 'loading', 'stopping', 'reserved', 'moonwalking']) for (const planned of [false, true]) for (const retry of [null, owed]) for (const admin of [false, undefined]) {
    const s = SwitchState.powerOfCell({ phase, planned, canStart: planned, retry, stop, launch, planStart, ...(admin === undefined ? {} : { admin }) });
    assert.deepEqual([s.live, s.attrs, s.starts, s.stops], [false, '', false, false], `${phase}: no press at all, of a start or of a stop; who looks not said is a viewer`);
  }
  assert.equal(SwitchState.powerOfCell({ phase: 'stopped', launch }).short, SwitchState.powerOfCell({ phase: 'stopped', launch, admin: true }).short, 'what a build does, in a word, is the same whoever looks: it stands');
  // The labels never change, whatever the state: "Locked", "Start" and "Stop" are no labels any more.
  const labels = new Set([...Object.keys(SwitchState.LOOKS).map((s) => new SwitchState('fix', s).label)]);
  assert.deepEqual([...labels], ['Lock assembly']);
  assert.deepEqual([...new Set(Object.keys(SwitchState.LOOKS).map((s) => new SwitchState('power', s).label))], ['Power']);
  // Every state's words are the switch's own, in English and in every language (scripts/test_js_launch_path.py measures them in the path).
  for (const [s, look] of Object.entries(SwitchState.LOOKS)) assert.ok(en[look.words], `${s}: its words ${look.words} are in the dictionary`);
}

// ── the builder hands the decision what it knows ──
const assembly=new LaunchAssembly();
assert.equal(assembly.fix(null),false);
const original={fields:{CTX_SIZE:'8192'},runner:'llama-server'};
assert.ok(assembly.fix(original));original.fields.CTX_SIZE='1';
const copy=assembly.read();copy.fields.CTX_SIZE='2';
assert.equal(assembly.read().fields.CTX_SIZE,'8192');
assert.equal(assembly.fix({fields:{}}),false);assembly.release();assert.equal(assembly.read(),null);
// The engine IDs the page has read (GET /api/aliases): the build window picks llama.cpp's E1 (issue #720).
const {AliasCatalogReader}=await import('../static/js/build-values.js');
AliasCatalogReader.PAGE.data={groups:[],aliases:[],roles:[],unread:0,engineIds:[{number:'E1',engine:'llama-server'}]};
const b=new MachineBuild();b.warnings={};b.plan=new MachinePlan();b.panel.deps.admin=()=>true;
// A model's line as the list hands it: its builds read by the list's rule (MachineModels.build), which the quant cards read, and its files.
const lineOf=(name,rows,launches=[])=>{const builds=rows.map(row=>MachineModels.build(row));return {name,builds,files:builds.map(b=>b.file),sizes:builds.map(b=>b.gb),launches};};
const line=lineOf('Model',[{path:'Model/owner/Q8/model.gguf',sizeGb:4}]);
const options={runners:{rows:[{id:'llama-server',labelKey:'runnerLlama'}],gate:()=>({ok:true})}};
b.html(line,'demo',options);
assert.equal(b.fix(),false);assert.equal(b.server(),null);
assert.deepEqual([b.switches().fix.state,b.switches().power.state],['missing','lockFirst']);
b.pick('engine','E1');b.pick('quant',line.files[0]);
assert.ok(b.whole());assert.ok(b.launch());assert.equal(b.server(),null);
assert.deepEqual([b.switches().fix.state,b.switches().power.state],['lockable','lockFirst']);
const selections={...b.picked},fields={...b.launch().fields};
assert.ok(b.fix());assert.ok(b.server());assert.ok(b.owns('new'));
assert.deepEqual([b.switches().fix.state,b.switches().power.state],['locked','place']);
assert.equal(b.pick('quant',line.files[0]),false);assert.equal(b.empty('engine'),false);
assert.equal(b.press('params','defaults'),false);assert.equal(b.edit('context',32),false);
assert.deepEqual(b.picked,selections);assert.deepEqual(b.launch().fields,fields);
assert.ok(!safetyOf(b,{canStart:true}).includes('data-machine-plan-start=')); // No placement is no permission.
b.plan.set('new',{how:'ram',fields:{DEVICE:'none'}});
assert.ok(safetyOf(b,{canStart:true}).includes('data-machine-plan-start="new"'));
assert.equal(b.switches({canStart:true,where:'RAM'}).power.words,'ready to start · RAM','where the plan puts it, from the map');
assert.ok(!safetyOf(b,{canStart:false}).includes('data-machine-plan-start='));
assert.equal(b.switches({canStart:false}).power.state,'room');
b.panel.deps.admin=()=>false;
assert.ok(!safetyOf(b,{canStart:true}).includes('data-machine-plan-start='));assert.equal(b.switches({canStart:true}).power.state,'admin');b.panel.deps.admin=()=>true;
b.plan.begin();assert.equal(b.fix(),false);assert.deepEqual([b.switches({canStart:true}).fix.live,b.switches({canStart:true}).power.state],[false,'starting']);b.plan.end();
assert.ok(b.fix());assert.equal(b.plan.on,false);assert.equal(b.server(),null);
assert.deepEqual(b.picked,selections);assert.deepEqual(b.launch().fields,fields);
assert.ok(b.fix());b.engineBlock('Model','llama-server',true);assert.equal(b.assembly.fixed,false);assert.equal(b.server(),null);
// Inspection uses that cell's actual action, not the draft; the board's word on a stop rides the facts (`motion`).
const cellFacts={stop:'data-node-cell-stop="demo" data-cell-id="c42"',launch:'data-node-cell-launch="demo" data-cell-id="c42"',stopTitle:'Stop server',playTitle:'Start server'};
const inspection={id:'c42',server:{cellId:'c42',phase:'running'},cell:cellFacts};
const sw=(html,kind)=>html.split(`data-t-id="c42:${kind}"`)[0].split('<div class="launch-safety-switch').pop();
let html=safetyOf(b,{inspection});
assert.ok(html.includes('data-node-cell-stop="demo" data-cell-id="c42"'));
assert.ok(sw(html,'power').startsWith(' is-power is-on is-live is-good"'),'running: on, it may be pressed, its words are good');
assert.ok(sw(html,'fix').startsWith(' is-fix is-on"'),'its lock: on, and not to be pressed while it runs; its words are never coloured (#753)');
cellFacts.motion='stop';html=safetyOf(b,{inspection});
assert.ok(sw(html,'power').startsWith(' is-power is-moving"'),'stop asked, the topology still says running: off, on its way, not live — no flip back');
assert.ok(!html.includes('data-node-cell-stop'),'negative: nothing to press while it stops');
assert.ok(html.includes('>stopping…</span>'));
cellFacts.motion='';
inspection.server.phase='stopped';html=safetyOf(b,{inspection});
assert.ok(html.includes('data-node-cell-launch="demo" data-cell-id="c42"'));
assert.ok(sw(html,'power').startsWith(' is-power is-live is-good"'),'stopped: off, a press starts it, its words are good');
assert.ok(sw(html,'fix').startsWith(' is-fix is-on is-live"'),'its lock may be released now');
b.inspected='c42';const kept={...b.picked};b.edits.marker=17;
assert.ok(!b.clicked({target:{closest:selector=>selector==='[data-build-return]'?{}:null}}));
assert.equal(b.inspected,'c42');assert.deepEqual(b.picked,kept);assert.equal(b.edits.marker,17);
const insHtml=b.html(line,'demo',{...options,inspection});
assert.ok(!insHtml.includes('machine-build-back')&&!insHtml.includes('data-build-return')); // issue #21: no "Back to assembly" button; the cell row toggles back to the assembly.
b.inspected='';
inspection.server.phase='starting';cellFacts.stop='';html=safetyOf(b,{inspection});
assert.ok(sw(html,'power').startsWith(' is-power is-on is-moving"'),'starting: on, on its way; negative: not good yet, not live without a Stop');
assert.ok(html.includes('aria-busy="true"'));
inspection.server.phase='loading';inspection.server.readBytes=2*2**30;inspection.server.modelBytes=4*2**30;inspection.server.readBytesPerSec=2**30;
assert.equal(b.switches({inspection}).power.words,'starting… 50% · ~5\u00a0s left','the load the scout measures, in the card\'s own words (ModelLoad, ModelCopy.left)');
// Issue #49: a STOPPED ready configuration's lock is releasable — releasing puts the saved assembly into the builder as a draft to
// edit; a RUNNING cell keeps its lock. The cell itself is never touched, and re-inspecting its row returns to the locked view.
{
  const fixBtn=(h)=>h.split('data-t-id="c42:fix"')[0].split('<button').pop();
  const r=new MachineBuild();r.warnings={};r.plan=new MachinePlan();r.panel.deps.admin=()=>true;
  const file='Model/owner/Q8/model.gguf';
  const server={cellId:'c42',phase:'stopped',slotConfig:{RUNNER:'llama-server',MODEL_FILE:file,CTX_SIZE:'8192',PARALLEL:'2',MODEL_NAME:'saved',PORT:'22042',MAIN_GPU:'0'}};
  const saved=JSON.stringify(server.slotConfig);
  const rline=lineOf('Model',[{path:file,sizeGb:4}],[server]);
  const insp={id:'c42',name:'Model',line:rline,server,cell:{}};
  const ropts={runners:{rows:[{id:'llama-server',labelKey:'runnerLlama'}],gate:()=>({ok:true})}};
  const choice=new MachineModelsChoice();choice.picked='Other';r.models=choice;
  // The stopped cell's lock: the toggle live, and the hover invites release — not "go to Settings".
  r.html(rline,'demo',{...ropts,inspection:insp});r.inspected='c42';
  let h=safetyOf(r,{inspection:insp});
  assert.ok(h.includes('is-fix is-on is-live'));
  assert.ok(fixBtn(h).includes('data-build-fix')&&!fixBtn(h).includes('disabled'));
  assert.ok(fixBtn(h).includes('Release the assembly to edit it')&&!fixBtn(h).includes('Settings'));
  assert.ok(r.releasable(insp));
  // Releasing: the saved assembly becomes an editable draft, the inspection lets go, and the list picks the cell's model.
  assert.ok(r.fix());
  assert.equal(r.inspected,'');assert.equal(r.model,'Model');assert.equal(choice.picked,'Model');
  // Its settings stand as they are saved, as the set from this very build (issue #752): the draft begins with the first change.
  assert.equal(r.picked.engine,'E1');assert.equal(r.picked.quant,file);assert.equal(r.picked.params,'cell:c42');
  assert.equal(r.held.params.source,'cell');assert.equal(r.held.params.fields.CTX_SIZE,'8192');assert.equal(r.held.params.fields.PARALLEL,'2');
  assert.ok(!Object.hasOwn(r.held.params.fields,'MODEL_NAME')&&!Object.hasOwn(r.held.params.fields,'PORT')&&!Object.hasOwn(r.held.params.fields,'MAIN_GPU'));
  assert.ok(r.editable());assert.ok(r.edit('context',4096));assert.equal(r.edits.context,4096);assert.equal(r.picked.params,'draft');assert.equal(r.held.params.fields.CTX_SIZE,'8192');
  const relHtml=r.html(rline,'demo',ropts);
  // Released, it is the editable block again: the path, and the stage on the settings with their cards (issue #104).
  assert.ok(relHtml.includes('data-t="machine-build-path"')&&relHtml.includes('data-t="machine-build-stage" data-t-id="params"')&&relHtml.includes('data-build-card="params"'));
  assert.ok(!relHtml.includes('data-t-state="cell"'));
  // The saved assembly is not lost: the cell's own config stands exactly as it was.
  assert.equal(JSON.stringify(server.slotConfig),saved);
  // Re-locking fixes the draft; re-inspecting the row returns to the locked cell, releasable again, config intact.
  assert.ok(r.fix());assert.ok(r.assembly.fixed);assert.ok(r.server());
  r.inspect('c42');
  const reHtml=r.html(rline,'demo',{...ropts,inspection:insp});
  assert.ok(reHtml.includes('data-t-state="cell"')&&reHtml.includes('data-t="machine-build-stage"')&&reHtml.includes('data-t="launch-safety-toggle" data-t-id="c42:fix" data-t-state="locked"'),
    'the saved assembly shown again is locked again, on its own path and stage (issue #104, stage 2)');
  assert.ok(r.releasable(insp));assert.equal(JSON.stringify(server.slotConfig),saved);
  // A RUNNING cell's lock stays shut: not releasable, and the press refuses.
  server.phase='running';
  r.html(rline,'demo',{...ropts,inspection:insp});r.inspected='c42';
  h=safetyOf(r,{inspection:insp});
  assert.ok(h.includes('class="launch-safety-switch is-fix is-on"'));
  assert.ok(fixBtn(h).includes('disabled')&&!fixBtn(h).includes('data-build-fix'));
  assert.ok(fixBtn(h).includes('Settings'));
  assert.equal(r.releasable(insp),false);assert.equal(r.fix(),false);assert.equal(r.inspected,'c42');
  // While the cell's own start is being made, the lock is not released either.
  server.phase='stopped';r.plan.set('c42',{how:'plan',fields:{DEVICE:'none'}});r.plan.begin();
  assert.equal(r.releasable(insp),false);assert.equal(r.fix(),false);
  r.plan.end();r.plan.clear();
}

// ── the drawing: what it writes for a state, and only that ──
{
  const drawn = (s) => LaunchSafety.html(s, 'k');
  const ready = drawn(SwitchState.powerOfDraft({ admin: true, fixed: true, planned: true, canStart: true, start: 'data-danger', where: 'GPU 1' }));
  assert.ok(ready.includes(' data-danger ') && !ready.includes(' disabled'), 'a state that may be pressed carries its action');
  assert.ok(ready.includes('<span class="launch-safety-label">Power</span>') && ready.includes('data-t="launch-safety-state" data-t-id="k:power">ready to start · GPU 1</span>'),
    'the constant label, the line under it');
  const shut = drawn(SwitchState.powerOfDraft({ admin: true, fixed: true, planned: false, start: 'data-danger' }));
  assert.ok(!shut.includes('data-danger') && shut.includes(' disabled'), 'negative: a state that may not be pressed carries no action');
  // The tile (issue #753, the owner on 2026-12-27): the press itself with one plate in it, for every state of both switches. Negative: none of what stood in the
  // switch of 2026-11-14 — no mark I or O, no cover with its lock, no lamp, no case around the press.
  for (const s of Object.keys(SwitchState.LOOKS)) for (const kind of ['fix', 'power']) for (const attrs of ['', 'data-x']) {
    const html = drawn(new SwitchState(kind, s, { attrs })), tile = html.match(/<button [^>]*>([\s\S]*?)<\/button>/);
    assert.deepEqual([tile?.[1], html.indexOf('<button ') === html.indexOf('>') + 1, /⟦|launch-safety-(?:case|cover|led|positions|lever)/.test(html)],
      ['<span class="launch-safety-plate" aria-hidden="true"></span>', true, false], `${kind} ${s}: the first thing of the switch is its press, and all it holds is the plate`);
  }
  assert.equal((shut.match(/title="press “Put it here” or drag it"/g) || []).length, 2, 'the reason is the hover of the switch and of the toggle a pointer rests on (issue #87: it was empty)');
  assert.ok(shut.includes('aria-label="Power: press “Put it here” or drag it"'));
  // Issue #676. A model on its way out: the press that stopped it does nothing for a moment and starts it the next one. A disabled button throws the keyboard to
  // the page; this one says it is shut and keeps it. One that is on its way in may be stopped: it is a press.
  const [leaves, comes] = [{ phase: 'running', stopping: true, stop: 'data-danger' }, { phase: 'loading', stop: 'data-danger' }].map((cell) => drawn(SwitchState.powerOfCell({ admin: true, ...cell })));
  assert.deepEqual([leaves, comes, shut].map((h) => [h.includes(' aria-disabled="true"'), / disabled[ >]/.test(h), h.includes('data-danger'), h.includes('aria-busy="true"')]),
    [[true, false, false, true], [false, false, true, true], [false, true, false, false]], 'on its way and not to be pressed: shut in words, with no action, and able to hold the keyboard');
  // What each state is drawn by, whole: where the plate stands, whether a press is allowed (`x`), and the one colour of its words. Only «ready» and «running» are good
  // (#753, the owner's picture); a state not known is not, though a press is offered over it, and no word of the lock is coloured.
  const look = Object.fromEntries(Object.keys(SwitchState.LOOKS).map((s) => [s, LaunchSafety.classesOf(new SwitchState(['missing', 'lockable', 'locked'].includes(s) ? 'fix' : 'power', s)).join(' ')]));
  assert.deepEqual(look, { missing: '', lockable: '', locked: 'is-on', lockFirst: '', place: '', trust: '', admin: '', room: '', ready: 'is-good', failed: 'is-trouble', retry: 'is-moving',
    starting: 'is-on is-moving', running: 'is-on is-good', broken: 'is-on is-trouble', stopping: 'is-moving', standing: '', unknown: '' });
  assert.deepEqual(LaunchSafety.classesOf(SwitchState.powerOfCell({ admin: true, phase: 'running', stop: 'x' })), ['is-on', 'is-live', 'is-good']);
  assert.deepEqual(LaunchSafety.classesOf(SwitchState.powerOfCell({ admin: true, phase: 'moonwalking', stop: 'x' })), ['is-live']);
  for (const s of Object.keys(SwitchState.LOOKS)) for (const kind of ['fix', 'power']) for (const attrs of ['', 'x'])
    for (const name of LaunchSafety.classesOf(new SwitchState(kind, s, { attrs }))) assert.ok(LaunchSafety.CLASSES.includes(name), `${name} is one the carry knows`);
  // No word sends a hand to a cover that is not there (#753): three hints told to lift it, and each has the switch by its name.
  const lift = { en: /\bcover/i, ru: /крышк|кожух/i, de: /Abdeckung/i, es: /\btapa\b/i, zh: /护盖|盖子/, ar: /غطاء/ };
  for (const [lang, cover] of Object.entries(lift)) {
    const words = Object.entries((await import(`../static/js/i18n/${lang}.js`)).default).filter(([, said]) => typeof said === 'string' && said.includes('{power}'));
    assert.ok(words.length > 2, `${lang}: the hints that name the power switch are read`);
    assert.deepEqual(words.filter(([, said]) => cover.test(said)).map(([key]) => key), [], `${lang}: no hint speaks of the cover`);
  }
  assert.equal(LaunchSafety.toggleOf('c"1', 'power'), '[data-t="launch-safety-toggle"][data-t-id="c\\"1:power"]', 'the selector a hand presses the toggle by, quoted');
}
// A changed placement during confirmation cannot launch the old configuration under the new plan.
const plan=new MachinePlan(),effects=[],listeners=[];
plan.set('new',{how:'ram',fields:{DEVICE:'none'}});
const start=new MachinePlanStart({save:async()=>{effects.push('save');return {cellId:'c9'}},act:async()=>{effects.push('act');return true},phase:async()=> 'running'});
start.bind({addEventListener:(type,fn)=>listeners.push(fn)},{plan,target:async()=>({config:{},makeOn:'demo',question:'Start?'}),confirm:async()=>{plan.set('new',{how:'plan',fields:{DEVICE:'CUDA1'}});return true;}});
for(const fn of listeners)await fn({target:{closest:sel=>sel==='[data-machine-plan-start]'?{}:null},preventDefault(){}});
assert.deepEqual(effects,[]);assert.equal(plan.fields.DEVICE,'CUDA1');
plan.set('new',{how:'plan',fields:{DEVICE:'CUDA0'}},{target:'0'});
const map=new MachineMap({id:'demo',servers:[]},{plan});
assert.equal(map.planWhere({cards:[],ramGb:0}),'GPU 0'); // Unknown size does not erase the explicitly chosen destination.
const savedPlan=plan.snapshot();plan.clear();plan.restore(savedPlan);assert.equal(plan.destination,'0');
// The motion carry (issue #4): a drawing writes the switches fresh, so each is carried from the state it was last seen in
// to the new one — back to the old with transitions held still, then released. Pinned by the state held at the reflow and
// the state left standing, with the negatives: first sight, an unchanged state, reduced motion, and another key.
const mkSwitch=(key,states)=>{const set=new Set(states);const held=[];return{
  classList:{add:(...n)=>n.forEach(x=>set.add(x)),remove:(...n)=>n.forEach(x=>set.delete(x)),contains:(n)=>set.has(n)},
  querySelector:(sel)=>sel==='.launch-safety-toggle'?{dataset:{tId:key}}:null,
  get offsetWidth(){held.push([...set].sort());return 0;},held,final:()=>[...set].sort()};};
const rootOf=(...els)=>({querySelectorAll:(sel)=>sel==='.launch-safety-switch'?els:[]});
const motionDoc={defaultView:{matchMedia:()=>({matches:false})}};
const stillDoc={defaultView:{matchMedia:()=>({matches:true})}};
assert.deepEqual(LaunchSafetyMotion.STATES,['is-on','is-live','is-good','is-moving','is-trouble']);
{
  const m=new LaunchSafetyMotion();
  let one=mkSwitch('new:power',['is-live']);
  m.settle(rootOf(one),motionDoc);
  assert.deepEqual(one.held,[],'first sight of a key only remembers: nothing is carried');
  assert.deepEqual(one.final(),['is-live']);assert.deepEqual(m.last.get('new:power'),['is-live']);
  one=mkSwitch('new:power',['is-live','is-on','is-moving']);
  m.settle(rootOf(one),motionDoc);
  assert.deepEqual(one.held,[['is-live','is-still']],'the old state takes hold with transitions still');
  assert.deepEqual(one.final(),['is-live','is-moving','is-on'],'the switch is released into the new state, is-still gone');
  const same=mkSwitch('new:power',['is-live','is-on','is-moving']);
  m.settle(rootOf(same),motionDoc);
  assert.deepEqual(same.held,[],'an unchanged state is not carried');
  const reduced=mkSwitch('new:power',[]);
  m.settle(rootOf(reduced),stillDoc);
  assert.deepEqual(reduced.held,[],'prefers-reduced-motion carries nothing');
  assert.deepEqual(reduced.final(),[]);
  const other=mkSwitch('c42:power',['is-on','is-good']);
  m.settle(rootOf(other),motionDoc);
  assert.deepEqual(other.held,[],'a different key (another cell) is a first sight, not a carry');
  assert.deepEqual(other.final(),['is-good','is-on']);
  assert.deepEqual(m.last.get('new:power'),[],'the reduced drawing still remembered the new state');
}
// The path is written anew while a start says how far it has come, and what blinks on it goes on with its beat (issue #753): begun again with each
// drawing, the plate jumped from its dim to its bright.
{
  const m=new LaunchSafetyMotion(),doc={...motionDoc,timeline:{currentTime:1000}};
  const blink=()=>({animationName:'launch-led-blink',startTime:null}),slide={transitionProperty:'bottom',startTime:null};
  const drawn=(...moving)=>({querySelectorAll:()=>[],getAnimations:(o)=>(o?.subtree?moving:[])});
  const plate=blink(),lamp=blink();
  m.settle(drawn(plate,slide,lamp),doc);
  assert.deepEqual([plate.startTime,lamp.startTime,slide.startTime],[1000,1000,null],'the first drawing lights the plate and the lamp of the path at once, and touches no slide');
  doc.timeline.currentTime=1730;
  const again=[blink(),blink()];
  m.settle(drawn(...again),doc);
  assert.deepEqual(again.map((one)=>one.startTime),[1000,1000],'written anew in the middle of a blink, both go on from where they were');
  m.settle(drawn(),doc);
  doc.timeline.currentTime=5200;
  const next=blink();
  m.settle(drawn(next),doc);
  assert.equal(next.startTime,5200,'negative: once nothing blinks the beat is over, and the next start begins at its brightest');
}
console.log('launch safety OK: switch states by value (labels, lines, no flip back), fixed snapshots, placement/role gates, release, real cell state, drawing, confirmations, motion carry');
'''


class LaunchSafetyTest:
    def run(self):
        node = find_node()
        if not node:
            print('launch safety: SKIPPED - node not found')
            return 0
        probe = ROOT / 'scripts' / '.probe_launch_safety.tmp.mjs'
        probe.write_text(PROBE)
        try:
            result = subprocess.run(probe_args(node, ROOT / 'scripts' / '_js_harness.mjs', probe),
                                    env={**os.environ, 'JS_ROOT': str(ROOT / 'static' / 'js'), 'JS_STUBS': 'i18n'},
                                    capture_output=True, text=True, timeout=45)
        finally:
            probe.unlink(missing_ok=True)
        print((result.stdout + result.stderr).strip())
        return result.returncode


if __name__ == '__main__':
    sys.exit(LaunchSafetyTest().run())
