#!/usr/bin/env python3
"""Issue #719 Variant A frontend tests: custom launch rows, expandable details, Launch window, new custom engine ID, and 6-language i18n.

What is pinned:
  1. Catalog/code engine rows (`!row.launch`) render identically without any launch button, badge, or detail row.
  2. Custom-launch rows render clickable status badges in «Version» (ready `adapter vN`, amber `adapter not ready`, `custom launch`),
     collapsed by default, with «Launch…» left of «Name…», «Reassign…», «Delete» for admin only.
  3. Expanding a row shows the command with highlighted `.eid-slot` placeholders, readiness path, first-start memory note, adapter file chips,
     `Reviewed {date}` WITHOUT any agent name in the table, amber warning band when unready, and previous revisions with revert buttons.
  4. `EngineIdLaunchWindow` loads file contents on click, edits command/health/files, saves via `put` + `adapter/save`, reviews via
     `adapter/review`, reverts via `adapter/revert`, clears adapter via `adapter: null`, and shows refusals inside the window.
  5. `EngineIdWindows` «New Engine ID» supports creating a brand-new engine by version folder (`__custom__`) sending `launch`.
  6. `AgentAccessPanel` maps `engine_ids.write` and `engine_ids.review`, and all 6 dictionaries (`ru`, `en`, `de`, `es`, `zh`, `ar`)
     define every new key.

Run: python3 scripts/test_js_engine_ids_launch.py
"""
import os
import subprocess
from pathlib import Path
from _node import find_node, probe_args

ROOT = Path(__file__).resolve().parent.parent


class EngineIdsLaunchPins:
    """Run the real frontend modules against a disposable fake DOM and mock API."""

    def run(self):
        source = r'''
import './_js_globals.mjs';
import assert from 'node:assert/strict';
import fs from 'node:fs';
const ru = (await import('../static/js/i18n/ru.js')).default;
const say = (key, vars = {}) => String(ru[key] ?? key).replace(/\{(\w+)\}/g, (_, k) => vars[k] ?? `{${k}}`);
globalThis.__stubReturns = { 'i18n.t': say, 'i18n.lang': 'ru', 'i18n.errorWords': (e) => String(e?.message || e) };
const { CaravanIcon } = await import('../static/js/caravan-icons.js');
const { EngineIds } = await import('../static/js/engine-ids.js');
const { EngineIdsView } = await import('../static/js/engine-ids-view.js');
const { EngineIdChoices, EngineIdForm } = await import('../static/js/engine-id-form.js');
const { EngineIdWindows } = await import('../static/js/engine-id-windows.js');
const { EngineIdLaunchWindow } = await import('../static/js/engine-id-launch-window.js');
const { AgentAccessPanel } = await import('../static/js/agent-access-panel.js');

const LIST = [
  { number: 'E1', name: null, engine: 'vllm', version: { kind: 'package' }, resolvedVersion: '0.30.0', place: 1, assemblies: 11, commands: 12, missingMachines: [] },
  {
    number: 'E34', name: 'polystrata-15', engine: 'PolyStrata', version: { kind: 'exact', value: 'v0.2.20-poly.15' },
    resolvedVersion: 'v0.2.20-poly.15', place: 2, assemblies: 0, commands: 8, missingMachines: [],
    weightFormats: ['strata'],
    launch: {
      command: '{adapter}/run_polystrata.sh --home {home} --model {model} --host {host} --port {port} {commands}',
      health: '/health',
      adapter: {
        current: 2, ready: true, reviewedAt: 1734549000,
        files: [
          { name: 'run_polystrata.sh', sha256: 'a'.repeat(64), size: 1126, executable: true },
          { name: 'polystrata_launch.py', sha256: 'b'.repeat(64), size: 16179, executable: false },
        ],
        revisions: [
          { rev: 1, createdAt: 1734462000, reviewed: true, reviewedAt: 1734463000, files: [{ name: 'run_polystrata.sh', sha256: 'c'.repeat(64), size: 900, executable: true }] },
          { rev: 2, createdAt: 1734548000, reviewed: true, reviewedAt: 1734549000, files: [{ name: 'run_polystrata.sh', sha256: 'a'.repeat(64), size: 1126, executable: true }, { name: 'polystrata_launch.py', sha256: 'b'.repeat(64), size: 16179, executable: false }] },
        ],
      },
    },
  },
  {
    number: 'E35', rowId: 'r-e35', name: 'kt-test', engine: 'KTransformers', version: { kind: 'exact', value: '0.3.2' },
    resolvedVersion: '0.3.2', place: 3, assemblies: 0, commands: 0, missingMachines: [],
    launch: {
      command: '{adapter}/run_kt.sh --model {model} --port {port}',
      health: '/v1/models',
      adapter: {
        current: 1, ready: false, reviewedAt: null,
        files: [{ name: 'run_kt.sh', sha256: 'd'.repeat(64), size: 819, executable: true }],
        revisions: [{ rev: 1, createdAt: 1734550000, reviewed: false, reviewedAt: null, files: [{ name: 'run_kt.sh', sha256: 'd'.repeat(64), size: 819, executable: true }] }],
      },
    },
  },
  {
    number: 'E36', name: null, engine: 'FastInfer', version: { kind: 'exact', value: '0.4.1' },
    resolvedVersion: '0.4.1', place: 4, assemblies: 0, commands: 3, missingMachines: [],
    launch: { command: '{home}/bin/fast-infer --model {model} --port {port}', health: '/readyz' },
  },
];

const calls = [];
let failNext = null;
let putResponse = null;
const call = async (path, opts = {}) => {
  calls.push([path, opts.method || 'GET', opts.body]);
  if (failNext && path === failNext[0]) {
    const err = Object.assign(new Error(failNext[1]), { status: 400, data: { error: failNext[1] } });
    failNext = null;
    throw err;
  }
  if (path === '/api/engine-ids') return { ok: true, engineIds: LIST };
  if (path.startsWith('/api/engine-ids/adapter/file')) return { ok: true, number: 'E34', rev: 2, name: 'run_polystrata.sh', executable: true, content: '#!/bin/sh\necho v2\n' };
  if (path === '/api/engine-ids/preview') return { ok: true, number: null, engine: opts.body.engine, version: opts.body.version, resolvedVersion: opts.body.version?.value || null, assemblies: [], commands: [], missingMachines: [] };
  if (path === '/api/engine-ids/put' && putResponse) {
    const out = putResponse;
    putResponse = null;
    return out;
  }
  return { ok: true };
};

let admin = true;
const ids = new EngineIds({ call, admin: () => admin });
await ids.load();
const view = new EngineIdsView(ids, { engineName: (id) => id === 'vllm' ? 'vLLM' : id });

// 1. Default render: collapsed, catalog row untouched, custom rows show clickable badges and Launch… button left of Name…
const html = view.html();
assert.ok(!html.includes('eid-detail-row'), 'all launch rows collapsed by default');
const e1Row = html.slice(html.indexOf('data-t-id="E1"'), html.indexOf('data-t-id="E34"'));
assert.ok(!e1Row.includes('engine-ids-launch'), 'catalog engine row has no Launch… button or badge');
const rightIcon = CaravanIcon.html('right');
const downIcon = CaravanIcon.html('down');
assert.ok(html.includes('data-t="engine-ids-launch-badge" data-t-id="E34" data-t-state="ready"'), 'E34 ready badge');
assert.ok(html.includes(`${rightIcon} переходник v2`), 'E34 collapsed ready badge text');
assert.ok(html.includes('data-t="engine-ids-launch-badge" data-t-id="E35" data-t-state="unready"'), 'E35 unready amber badge');
assert.ok(html.includes(`${rightIcon} переходник не готов`), 'E35 unready text');
assert.ok(html.includes('data-t="engine-ids-launch-badge" data-t-id="E36" data-t-state="own"'), 'E36 own launch badge');
assert.ok(html.includes(`${rightIcon} свой запуск`), 'E36 own launch text');
const e34Acts = html.slice(html.indexOf('data-t="engine-ids-launch" data-t-id="E34"'));
assert.ok(e34Acts.indexOf('Запуск…') < e34Acts.indexOf('Имя…'), 'Launch… button sits left of Name…');

// 2. Expand E34, E35, E36 -> verify details, highlighted slots, no agent names in table, amber band, previous revisions
ids.toggleExpand('E34');
ids.toggleExpand('E35');
ids.toggleExpand('E36');
const openHtml = view.html();
assert.ok(openHtml.includes(`${downIcon} переходник v2`), 'E34 expanded ready badge icon');
assert.ok(openHtml.includes('<span class="eid-slot">{adapter}</span>'), 'highlighted {adapter} slot');
assert.ok(openHtml.includes('<span class="eid-slot">{home}</span>'), 'highlighted {home} slot');
assert.ok(openHtml.includes('<span class="eid-slot">{commands}</span>'), 'highlighted {commands} slot');
assert.ok(openHtml.includes('Первый старт без замера памяти'), 'first-start memory note');
assert.ok(openHtml.includes('run_polystrata.sh'), 'E34 adapter file chip');
assert.ok(openHtml.includes('Проверен '), 'E34 reviewed date badge');
assert.ok(!openHtml.includes('AgentA') && !openHtml.includes('AgentB') && !openHtml.includes('createdBy') && !openHtml.includes('reviewedBy'), 'no agent names leaked in table');
assert.ok(openHtml.includes('Вернуть v1'), 'previous revision revert button');
assert.ok(openHtml.includes('eid-warn-band') && openHtml.includes('Переходник не готов:'), 'E35 amber warning band');
assert.ok(openHtml.includes('переходник не нужен'), 'E36 no adapter note');
assert.ok(openHtml.includes('data-t="engine-ids-weight-formats" data-t-id="E34"') && openHtml.includes('Форматы весов') && openHtml.includes('.strata'), 'E34 detail card shows declared weightFormats');
assert.ok(!openHtml.includes('data-t="engine-ids-weight-formats" data-t-id="E36"'), 'negative: E36 without weightFormats does not draw an extra weight formats row');

// 3. Viewer sees no Launch… or Revert buttons
admin = false;
const viewerHtml = view.html();
assert.ok(!viewerHtml.includes('data-t="engine-ids-launch"'), 'viewer has no Launch… button');
assert.ok(!viewerHtml.includes('data-t="engine-ids-adapter-revert"'), 'viewer has no revert button');
admin = true;

// 4. EngineIdLaunchWindow: open, lazy-load file, edit, save, review, revert, error stays open
const fakeDoc = {
  body: { appendChild(el) { this.last = el; } },
  activeElement: null,
  createElement(tag) {
    const slots = { '[data-win-body]': { innerHTML: '' }, '[data-win-foot]': { innerHTML: '' } };
    const el = {
      tag, className: '', innerHTML: '', open: false, dataset: {},
      setAttribute(k, v) { this[k] = v; },
      showModal() { this.open = true; },
      close() { this.open = false; },
      remove() {},
      addEventListener() {},
      querySelector(sel) { return slots[sel] || null; },
    };
    return el;
  },
};
const win = new EngineIdLaunchWindow({ doc: fakeDoc, ids });
win.open('E34');
assert.equal(win.isOpen, true);
assert.equal(win.mode, 'files');
assert.equal(win.files.length, 2);
assert.equal(win.weightFormatsText, '.strata', 'prefills weightFormats from row');
assert.ok(win.bodyHtml().includes('data-t="engine-id-launch-weight-formats"') && win.bodyHtml().includes('Форматы весов') && win.bodyHtml().includes('во всех библиотеках всех машин'), 'Launch window renders weightFormats field and fleet-wide scope hint');
assert.ok(!win.bodyHtml().includes('data-t="engine-id-launch-weight-warns"'), 'no warning block before save');
calls.length = 0;
await win.pickFile(0);
assert.ok(calls.some(([p]) => p === '/api/engine-ids/adapter/file?number=E34&name=run_polystrata.sh&rev=2'), 'lazy-loaded file content pinned to opened rev');
assert.equal(win.files[0].content, '#!/bin/sh\necho v2\n');

// Saving edited file and weightFormats calls put (with parsed weightFormats) + adapter/save (loading remaining files first)
win.typed({ dataset: { eidLaunchField: 'weightFormats' }, value: ' .strata, ninfer  .myext ' });
win.typed({ dataset: { eidLaunchField: 'file-content' }, value: '#!/bin/sh\necho v3\n' });
calls.length = 0;
await win.save();
const putCall = calls.find(([p, m]) => p === '/api/engine-ids/put' && m === 'POST');
assert.ok(putCall, 'saved launch command/health');
assert.deepEqual(putCall[2].weightFormats, ['.strata', 'ninfer', '.myext'], 'parsed space/comma-separated weightFormats sent on put');
const saveCall = calls.find(([p, m]) => p === '/api/engine-ids/adapter/save' && m === 'POST');
assert.ok(saveCall, 'saved new adapter revision');
assert.equal(saveCall[2].files.length, 2);
assert.equal(saveCall[2].files[0].content, '#!/bin/sh\necho v3\n');
assert.equal(win.isOpen, false, 'window closes after clean save');

// Opening on an engine ID without custom launch saves weightFormats without inventing a launch block
win.open('E1');
assert.equal(win.hasLaunch, false);
assert.equal(win.weightFormatsText, '');
win.typed({ dataset: { eidLaunchField: 'weightFormats' }, value: '.custom' });
calls.length = 0;
await win.save();
const plainPut = calls.find(([p, m]) => p === '/api/engine-ids/put' && m === 'POST');
assert.deepEqual(plainPut?.[2], { number: 'E1', weightFormats: ['.custom'] }, 'ID without launch saves weightFormats without adding launch');

// Saving weightFormats that return warnings keeps window open, refreshes table, renders weightEndingsWarn* and says fallback
win.open('E1');
win.typed({ dataset: { eidLaunchField: 'weightFormats' }, value: '.json, .gguf, .mystery' });
putResponse = {
  ok: true,
  engineIds: LIST,
  engineId: { ...LIST[0], weightFormats: ['json', 'gguf', 'mystery'] },
  warnings: [
    { word: 'json', code: 'beside', says: 'config beside weights' },
    { word: 'gguf', code: 'own', says: 'already counted' },
    { word: 'mystery', code: 'future_code', says: 'custom server fallback text' },
  ],
};
calls.length = 0;
await win.save();
assert.equal(win.isOpen, true, 'window stays open when save returns weightFormats warnings');
assert.ok(calls.some(([p, m]) => p === '/api/engine-ids' && m === 'GET'), 'table under window is reloaded after save with warnings');
const warnHtml = win.bodyHtml();
assert.ok(warnHtml.includes('data-t="engine-id-launch-weight-warns"'), 'warning box rendered under weightFormats field');
assert.ok(warnHtml.includes('data-t="engine-id-launch-weight-warn" data-t-state="beside"') && warnHtml.includes(say('weightEndingsWarnBeside', { ending: '.json' })), 'beside warning uses weightEndingsWarnBeside');
assert.ok(warnHtml.includes('data-t="engine-id-launch-weight-warn" data-t-state="own"') && warnHtml.includes(say('weightEndingsWarnOwn', { ending: '.gguf' })), 'own warning uses weightEndingsWarnOwn');
assert.ok(warnHtml.includes('data-t="engine-id-launch-weight-warn" data-t-state="future_code"') && warnHtml.includes('custom server fallback text'), 'unknown code falls back to server says');
assert.ok(warnHtml.includes(ru.weightEndingsWarnUndo), 'warning box shows undo note');
// Replacing warned formats with a clean word closes the window
win.typed({ dataset: { eidLaunchField: 'weightFormats' }, value: '.myext' });
calls.length = 0;
await win.save();
assert.equal(win.isOpen, false, 'clean follow-up save without warnings closes window');

// Refusal keeps window open and shows error
win.open('E35');
failNext = ['/api/engine-ids/put', 'launch.command has unknown placeholder {bad}'];
await win.save();
assert.equal(win.isOpen, true, 'refusal keeps window open');
assert.ok(win.bodyHtml().includes('unknown placeholder'), 'refusal shown inside window');

// Review & revert calls: review sends the mark the controller takes (#714): the row's key, the opened revision and exactly its files
const shownFiles = [{ name: 'run_kt.sh', sha256: 'd'.repeat(64) }];
calls.length = 0;
await win.review();
const review = calls.find(([p, m]) => p === '/api/engine-ids/adapter/review' && m === 'POST');
assert.deepEqual(review?.[2], { number: 'E35', rowId: 'r-e35', rev: 1, files: shownFiles }, 'review sends {number, rowId, rev, files} of the shown revision');

// Stale-rev race in UI: window opened on v1; background list moves E35 to v2; clicking review still sends rev: 1
win.open('E35');
const e35 = ids.row('E35');
const origAdapter = structuredClone(e35.launch.adapter);
e35.launch.adapter.current = 2;
e35.launch.adapter.revisions.push({ rev: 2, createdAt: 1734551000, reviewed: false, reviewedAt: null, files: origAdapter.files });
calls.length = 0;
await win.review();
const staleReview = calls.find(([p, m]) => p === '/api/engine-ids/adapter/review' && m === 'POST');
assert.deepEqual(staleReview?.[2], { number: 'E35', rowId: 'r-e35', rev: 1, files: shownFiles }, 'review pins the revision opened in the window and its files even after background update');
e35.launch.adapter = origAdapter;

win.open('E34');
calls.length = 0;
await win.revert(1);
assert.ok(calls.some(([p, m, b]) => p === '/api/engine-ids/adapter/revert' && m === 'POST' && b.number === 'E34' && b.rev === 1));

// 5. New custom engine ID form (__custom__)
const choices = new EngineIdChoices({ engines: () => [{ id: 'vllm', registered: true, added: { from: 'catalog' }, version: '0.30.0', name: 'vLLM' }], fleet: () => [] });
const form = EngineIdForm.fresh(choices);
form.pick(choices, EngineIdForm.CUSTOM);
assert.equal(form.ready, false, 'empty custom form is not ready');
form.customEngine = 'PolyStrata';
form.exact = 'v0.2.20-poly.15';
form.launchCommand = '{home}/run.sh --port {port}';
form.launchHealth = '/readyz';
assert.equal(form.ready, true);
assert.deepEqual(form.body({ withName: true }), {
  engine: 'PolyStrata',
  version: { kind: 'exact', value: 'v0.2.20-poly.15' },
  launch: { command: '{home}/run.sh --port {port}', health: '/readyz' },
  name: null,
});

// 6. AgentAccessPanel labels + all 6 dictionaries have every new key
assert.equal(AgentAccessPanel.actionLabel('engine_ids.write'), ru.agentActEngineIdsWrite);
assert.equal(AgentAccessPanel.actionLabel('engine_ids.review'), ru.agentActEngineIdsReview);
const requiredKeys = [
  'agentActEngineIdsWrite', 'agentActEngineIdsReview', 'engineIdsLaunchBtn', 'engineIdsLaunchOwn',
  'engineIdsLaunchAdapterRev', 'engineIdsLaunchAdapterUnready', 'engineIdsLaunchCommand', 'engineIdsLaunchHealth',
  'engineIdsWeightFormats', 'engineIdsWeightFormatsHint',
  'engineIdsFirstStartMem', 'engineIdsAdapterReviewedDate', 'engineIdsAdapterAwaiting', 'engineIdsSaveLaunch',
  'engineIdsNewCustomEngine', 'engineIdsCustomEngineFolder', 'engineIdsCustomVersionFolder',
];
const expectedHintFragments = {
  ru: 'во всех библиотеках всех машин',
  en: 'in every library on every machine',
  de: 'in allen Bibliotheken aller Maschinen',
  es: 'en todas las bibliotecas de todas las máquinas',
  ar: 'في جميع مكتبات جميع الأجهزة',
  zh: '所有机器的所有模型库',
};
assert.equal(
  ru.engineIdsWeightFormatsHint,
  'Расширения файлов весов, которые читает этот движок, через пробел или запятую, например .wts. Караван считает такие файлы моделями во всех библиотеках всех машин. Пусто — только форматы Каравана.',
  'exact Russian hint text for engineIdsWeightFormatsHint',
);
for (const code of ['ru', 'en', 'de', 'es', 'zh', 'ar']) {
  const dict = (await import(`../static/js/i18n/${code}.js`)).default;
  for (const key of requiredKeys) assert.ok(dict[key], `${code}.js missing ${key}`);
  assert.ok(dict.engineIdsWeightFormatsHint.includes('.wts'), `${code}.js engineIdsWeightFormatsHint keeps neutral .wts example`);
  assert.ok(dict.engineIdsWeightFormatsHint.includes(expectedHintFragments[code]), `${code}.js engineIdsWeightFormatsHint states fleet-wide library scope`);
  assert.ok(!/айдишника|engine ID|Engine-ID|ID de motor|للمعرّف|لهذا المعرّف|引擎 ID/i.test(dict.engineIdsWeightFormatsHint), `${code}.js engineIdsWeightFormatsHint does not scope to engine ID`);
}
console.log('js engine ids launch: ok');
'''
        probe = ROOT / "scripts/.probe_engine_ids_launch.tmp.mjs"
        probe.write_text(source, encoding="utf-8")
        try:
            node = find_node()
            if node is None:
                raise SystemExit("node not found")
            proc = subprocess.run(
                probe_args(node, ROOT / "scripts/_js_harness.mjs", probe),
                cwd=ROOT,
                env={**os.environ, "JS_ROOT": str(ROOT / "static/js"), "JS_STUBS": "i18n,dialogs"},
                capture_output=True,
                text=True,
                timeout=60,
            )
            if proc.returncode != 0:
                raise SystemExit(f"test_js_engine_ids_launch FAILED:\n{proc.stdout}\n{proc.stderr}")
            print(proc.stdout.strip())
        finally:
            probe.unlink(missing_ok=True)


if __name__ == "__main__":
    EngineIdsLaunchPins().run()
