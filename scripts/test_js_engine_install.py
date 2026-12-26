#!/usr/bin/env python3
"""Issue #714, the owner's word of 2026-12-20: «Поставить движок» and «Принять команды» on /engines.

What is pinned:
  1. The head of the block «Айдишники движков» has «Поставить движок» left of «＋ Айдишник», for the administrator alone.
  2. A row whose agent offered commands that wait says «Агент предложил N команд» (N: the waiting offers that carry a command) and has
     «Принять команды» for the administrator; offers taken, declined or of no command alone open nothing.
  3. EngineInstallWindow: the machines whose scout runs assemblies, the link, the words and «Скопировать», nothing more. It asks the
     controller for the words (POST /api/engine-ids/install-brief) with the machine and the link; a link that names no project gets a
     hint under the field and no words; an empty link asks nothing; an older answer never overwrites a newer one.
  4. EngineOffersWindow: the offers read by POST /api/engine-ids/commands/preview ({number, rowId, from: "offers"}); a ready row has a
     box, checked; a row the ID has already, of no command or refused has none and says why. «Принять» takes the checked rows with the
     digest; a 409 reads the rows again and says the data changed, but the 409 of unread settings, which is said as it is; «Отклонить все»
     declines every waiting offer.
  5. All six dictionaries carry every new key.

Run: python3 scripts/test_js_engine_install.py
"""
import os
import subprocess
from pathlib import Path
from _node import find_node, probe_args

ROOT = Path(__file__).resolve().parent.parent


class EngineInstallPins:
    """Run the real modules against a fake window and a mock API."""

    def run(self):
        source = r'''
import './_js_globals.mjs';
import assert from 'node:assert/strict';
const ru = (await import('../static/js/i18n/ru.js')).default;
const { Counting } = await import('../static/js/i18n-data.js');
const say = (key, vars = {}) => String(Counting.written('ru', ru[key] ?? `?${key}`, vars)).replace(/\{(\w+)\}/g, (_, k) => vars[k] ?? `{${k}}`);
globalThis.__stubReturns = { 'i18n.t': say, 'i18n.lang': 'ru', 'i18n.errorWords': (e) => String(e?.message || e) };
const { EngineIds } = await import('../static/js/engine-ids.js');
const { EngineIdsView } = await import('../static/js/engine-ids-view.js');
const { EngineInstallWindow } = await import('../static/js/engine-install-window.js');
const { EngineOffersWindow } = await import('../static/js/engine-offers-window.js');

const offer = (alias, state, words = { command: { words: ['--x', '{v}'] } }) => ({ alias, state, ...words });
const LIST = [
  { number: 'E1', rowId: 'r-1', name: null, engine: 'vllm', version: { kind: 'package' }, resolvedVersion: '0.30.0', place: 1, assemblies: 1, commands: 4, missingMachines: [], commandOffers: [] },
  { number: 'E34', rowId: 'r-34', name: null, engine: 'polystrata', version: { kind: 'exact', value: 'v0.2.20' }, resolvedVersion: 'v0.2.20', place: 2,
    assemblies: 0, commands: 0, missingMachines: [], launch: { command: '{home}/run --port {port} {commands}', health: '/health' },
    commandOffers: [offer('u-1', 'waiting'), offer('u-2', 'waiting'), offer('u-3', 'waiting', { none: 'no such flag' }), offer('u-4', 'taken'), offer('u-5', 'declined')] },
  { number: 'E35', rowId: 'r-35', name: null, engine: 'polystrata', version: { kind: 'exact', value: 'v0.2.21' }, resolvedVersion: 'v0.2.21', place: 3,
    assemblies: 0, commands: 0, missingMachines: [], commandOffers: [offer('u-1', 'waiting', { none: 'no such flag' }), offer('u-2', 'taken')] },
];

const calls = [];
let replies = {};
const call = async (path, opts = {}) => {
  calls.push([path, opts.method || 'GET', opts.body]);
  if (path === '/api/engine-ids') return { ok: true, engineIds: LIST };
  const reply = replies[path];
  if (typeof reply === 'function') return reply(opts.body);
  return reply ?? { ok: true };
};
const refusal = (status, message, more = {}) => Object.assign(new Error(message), { status, data: { error: message, ...more } });

let admin = true;
const ids = new EngineIds({ call, admin: () => admin });
await ids.load();
const view = new EngineIdsView(ids);

// 1. «Поставить движок» stands left of «＋ Айдишник», for the administrator alone.
const head = view.html();
assert.ok(head.includes('data-t="engine-ids-install"'), 'the install button is in the head');
assert.ok(head.includes('Поставить движок'), 'its words');
assert.ok(head.indexOf('data-t="engine-ids-install"') < head.indexOf('data-t="engine-ids-new"'), 'it stands left of «＋ Айдишник»');
admin = false;
const readerHtml = view.html();
assert.ok(!readerHtml.includes('data-t="engine-ids-install"'), 'negative: a reader has no install button');
assert.ok(!readerHtml.includes('data-t="engine-ids-offers"'), 'negative: a reader takes no commands');
assert.ok(readerHtml.includes('Агент предложил 2 команды'), 'a reader still reads what the agent offered');
admin = true;

// 2. The row of E34 says what waits and has «Принять команды»; E1 (no offers) and E35 (one of no command, one taken) have neither.
const html = view.html();
const rowOf = (number) => html.split('<div class="engine-ids-row"').find((row) => row.includes(`data-t="engine-ids-row" data-t-id="${number}"`));
assert.ok(rowOf('E34').includes('data-t="engine-ids-offered" data-t-id="E34"'), 'the row says its offers');
assert.ok(rowOf('E34').includes('Агент предложил 2 команды'), 'two waiting offers carry a command: taken, declined and «none» are not counted');
assert.ok(rowOf('E34').includes('data-t="engine-ids-offers" data-t-id="E34"') && rowOf('E34').includes('Принять команды'), 'the row has «Принять команды»');
for (const number of ['E1', 'E35']) {
  assert.ok(!rowOf(number).includes('engine-ids-offered') && !rowOf(number).includes('data-t="engine-ids-offers"'), `negative: ${number} has nothing to take`);
}

// A window over a fake document: the body and the foot are what the window drew last.
const fakeDoc = {
  body: { appendChild(el) { this.last = el; } },
  activeElement: null,
  createElement(tag) {
    const slots = { '[data-win-body]': { innerHTML: '' }, '[data-win-foot]': { innerHTML: '' } };
    return { tag, className: '', innerHTML: '', open: false, dataset: {}, setAttribute(k, v) { this[k] = v; }, showModal() { this.open = true; },
             close() { this.open = false; }, remove() {}, addEventListener() {}, querySelector(sel) { return slots[sel] || null; } };
  },
};

// 3. «Поставить движок».
const machines = [
  { hostId: 'sierra', name: 'sierra-pc', cells: true, online: true },
  { hostId: 'mac', name: 'mike-mini', cells: false, online: true },
  { hostId: 'bravo', name: 'bravo-box', cells: true, online: false },
];
const copied = [];
let copyWorks = true;
const install = new EngineInstallWindow({ doc: fakeDoc, call, installed: { machines, state: 'read' }, copy: async (text) => { copied.push(text); return copyWorks; } });
install.open();
assert.equal(install.isOpen, true);
let body = install.bodyHtml();
assert.ok(body.includes('data-t="engine-install-machine"') && body.includes('value="sierra"') && body.includes('value="bravo"'), 'the machines that run assemblies');
assert.ok(!body.includes('value="mac"'), 'negative: a Mac whose scout reports alone is no machine to install on');
assert.ok(body.includes('data-t="engine-install-link"') && body.includes('Ссылка на проект GitHub'), 'the link field');
assert.ok(body.includes('data-t="engine-install-text"'), 'the place of the words');
assert.ok(!body.includes('data-t="engine-install-link-hint"'), 'negative: no hint before a link');
assert.ok(install.footHtml().includes('data-t="engine-install-copy"') && install.footHtml().includes('disabled'), '«Скопировать» waits for words');
assert.equal(install.hostId, 'sierra', 'the first machine is chosen');

calls.length = 0;
await install.typed({ dataset: { engineInstallField: 'link' }, value: '' });
assert.equal(calls.length, 0, 'negative: an empty link asks nothing');

replies['/api/engine-ids/install-brief'] = { ok: true, linkFits: false, text: null };
await install.typed({ dataset: { engineInstallField: 'link' }, value: 'https://github.com/simplexai-labs' });
assert.deepEqual(calls.at(-1), ['/api/engine-ids/install-brief', 'POST', { hostId: 'sierra', link: 'https://github.com/simplexai-labs' }]);
body = install.bodyHtml();
assert.ok(body.includes('data-t="engine-install-link-hint"'), 'a link of no project gets a hint under the field');
assert.ok(!body.includes('Install an engine'), 'and no words');

const words = 'Install an engine for LAMA CARAVAN…\nThe machine: bravo-box, address 10.0.0.21\n';
replies['/api/engine-ids/install-brief'] = (asked) => ({ ok: true, linkFits: true, text: asked.hostId === 'bravo' ? words : 'other' });
await install.changed({ dataset: { engineInstallField: 'machine' }, value: 'bravo' });
await install.typed({ dataset: { engineInstallField: 'link' }, value: 'https://github.com/simplexai-labs/PolyStrata' });
assert.deepEqual(calls.at(-1)[2], { hostId: 'bravo', link: 'https://github.com/simplexai-labs/PolyStrata' }, 'the machine chosen goes with the link');
body = install.bodyHtml();
assert.ok(!body.includes('data-t="engine-install-link-hint"'), 'the hint goes with a link that fits');
assert.ok(body.includes('bravo-box, address 10.0.0.21'), 'the words stand in the window');
assert.ok(!install.footHtml().includes('disabled'), '«Скопировать» can be pressed');
await install.clicked({ closest: (sel) => (sel.includes('copy') ? {} : null) });
assert.deepEqual(copied, [words], 'the words, whole, are copied');
assert.ok(install.footHtml().includes('Скопировано'), 'the button says the words were copied');
copyWorks = false;
await install.copy();
assert.ok(install.bodyHtml().includes('data-t="engine-install-copy-failed"'), 'a copy that did not land says so');

// An older answer that comes last does not take the place of the newer one.
let release;
replies['/api/engine-ids/install-brief'] = (asked) => asked.link.endsWith('Old') ? new Promise((done) => { release = () => done({ ok: true, linkFits: true, text: 'OLD WORDS' }); }) : { ok: true, linkFits: true, text: 'NEW WORDS' };
const older = install.typed({ dataset: { engineInstallField: 'link' }, value: 'https://github.com/a/Old' });
await install.typed({ dataset: { engineInstallField: 'link' }, value: 'https://github.com/a/New' });
release(); await older;
assert.ok(install.bodyHtml().includes('NEW WORDS') && !install.bodyHtml().includes('OLD WORDS'), 'the newest answer stays');

// A field changed takes the old words away at once: while the new ones are asked nothing can be copied, and «Скопировано» stands only
// at the words that were copied (review I1 of !1205: the words of one machine went to an agent with another machine in the window).
const held = () => { let done; const promise = new Promise((resolve) => { done = resolve; }); return { promise, done }; };
let pending = held();
replies['/api/engine-ids/install-brief'] = (asked) => (asked.hostId === 'bravo' ? { ok: true, linkFits: true, text: 'WORDS FOR bravo' } : pending.promise);
await install.changed({ dataset: { engineInstallField: 'machine' }, value: 'bravo' });
assert.ok(install.bodyHtml().includes('WORDS FOR bravo'), 'the words of bravo');
copied.length = 0; copyWorks = true;
const toSierra = install.changed({ dataset: { engineInstallField: 'machine' }, value: 'sierra' });
assert.ok(!install.bodyHtml().includes('WORDS FOR bravo'), 'another machine takes the old words away at once');
assert.ok(install.bodyHtml().includes('data-t-state="reading"'), 'the words are being asked');
assert.ok(install.footHtml().includes('disabled'), '«Скопировать» waits for the words of the machine chosen');
await install.copy();
assert.deepEqual(copied, [], 'negative: the words of the machine before are never copied');
pending.done({ ok: true, linkFits: true, text: 'WORDS FOR sierra' }); await toSierra;
assert.ok(install.bodyHtml().includes('WORDS FOR sierra'), 'the words of the machine chosen');
assert.ok(!install.footHtml().includes('Скопировано'), 'negative: no «Скопировано» at words nobody copied');

pending = held();
replies['/api/engine-ids/install-brief'] = (asked) => (asked.link.endsWith('/Next') ? pending.promise : { ok: true, linkFits: true, text: `WORDS FOR ${asked.link}` });
const toNext = install.typed({ dataset: { engineInstallField: 'link' }, value: 'https://github.com/a/Next' });
assert.ok(!install.bodyHtml().includes('WORDS FOR sierra'), 'another project takes the old words away at once');
assert.ok(install.footHtml().includes('disabled'), '«Скопировать» waits for the words of the project typed');
await install.copy();
assert.deepEqual(copied, [], 'negative: the words of the project before are never copied');
pending.done({ ok: true, linkFits: true, text: 'WORDS FOR Next' }); await toNext;
assert.ok(install.bodyHtml().includes('WORDS FOR Next') && !install.footHtml().includes('Скопировано'), 'the new words, not marked copied');

const landing = held();
copyWorks = landing.promise;
const copying = install.copy();
assert.deepEqual(copied, ['WORDS FOR Next'], 'a copy of the words shown starts');
await install.typed({ dataset: { engineInstallField: 'link' }, value: 'https://github.com/a/Later' });
landing.done(true); await copying;
assert.ok(install.bodyHtml().includes('WORDS FOR https://github.com/a/Later'), 'the words of the project typed meanwhile');
assert.ok(!install.footHtml().includes('Скопировано'), 'negative: a copy that lands after the fields changed marks no other words');
assert.ok(!install.bodyHtml().includes('data-t="engine-install-copy-failed"'), 'negative: nor says it failed');
copyWorks = true;
await install.copy();
assert.ok(install.footHtml().includes('Скопировано'), 'a copy of the words shown says so');

// A machine that is gone: the controller's refusal is said in the window.
replies['/api/engine-ids/install-brief'] = () => { throw refusal(404, 'no machine bravo whose scout runs assemblies'); };
await install.typed({ dataset: { engineInstallField: 'link' }, value: 'https://github.com/a/b' });
assert.ok(install.bodyHtml().includes('alias-refusal'), 'the refusal is in the window');
assert.ok(install.footHtml().includes('disabled'), 'negative: no words to copy after a refusal');
install.close();

// 4. «Принять команды».
const preview = {
  ok: true, number: 'E34', rowId: 'r-34', from: 'offers', digest: 'd-1',
  rows: [
    { alias: 'u-1', name: 'Окно контекста', source: { words: ['--max-context', '{v}'] }, none: null, target: null, status: 'ready', refusal: null, checked: true },
    { alias: 'u-2', name: 'Тип KV-кэша', source: { words: ['--kv', '{v}'], choices: ['fp16', 'q8_0'] }, none: null, target: null, status: 'ready', refusal: null, checked: true },
    { alias: 'u-6', name: 'Flash', source: { on: ['--flash'], off: [] }, none: null, target: null, status: 'ready', refusal: null, checked: true },
    { alias: 'u-3', name: 'Словарь драфта', source: null, none: 'no such flag', target: null, status: 'none', refusal: null, checked: false },
    { alias: 'u-7', name: 'Резерв VRAM', source: { words: ['--vram', '{v}'] }, none: null, target: { words: ['--vram', '{v}'] }, status: 'exists', refusal: null, checked: false },
    { alias: 'u-9', name: 'Aux file', source: { words: ['--aux', '{v}'], places: { card: ['--aux={v}', '--device-index={card}'], ram: [], ssd: [] } }, none: null, target: null, status: 'ready', refusal: null, checked: true },
    { alias: 'u-10', name: 'Aux file', source: { words: ['--aux', '{v}'] }, none: null, target: null, status: 'ready', refusal: null, checked: true },
    { alias: 'u-8', name: 'Loop', source: { words: ['--loop', '{v}'] }, none: null, target: null, status: 'refused',
      refusal: "alias u-8: E34: add {commands} to the launch line first: without it no alias's command reaches the engine", checked: false },
  ],
};
replies['/api/engine-ids/commands/preview'] = preview;
const offers = new EngineOffersWindow({ doc: fakeDoc, ids });
calls.length = 0;
await offers.open('E34');
assert.deepEqual(calls[0], ['/api/engine-ids/commands/preview', 'POST', { number: 'E34', rowId: 'r-34', from: 'offers' }], 'the offers of the row as it was shown');
body = offers.bodyHtml();
const line = (alias) => body.slice(body.indexOf(`data-t="engine-offers-row" data-t-id="${alias}"`), body.indexOf('</li>', body.indexOf(`data-t="engine-offers-row" data-t-id="${alias}"`)));
for (const alias of ['u-1', 'u-2', 'u-6']) assert.ok(/type="checkbox"[^>]*checked/.test(line(alias)), `${alias}: ready, checked`);
assert.ok(line('u-1').includes('Окно контекста') && line('u-1').includes('--max-context {v}'), 'alias → command');
assert.ok(line('u-2').includes('fp16, q8_0'), 'a list says its choices');
assert.ok(line('u-6').includes('--flash'), 'a switch says its words');
// A command's variants by place go with it: the person takes the command whole (review I3 of !1205), the variant an engine lacks too.
const command = (alias) => line(alias).slice(line(alias).indexOf('engine-offers-arrow'));
assert.ok(line('u-9').includes('--aux={v} --device-index={card}'), 'the variant for a card');
for (const place of ['GPU', 'ОЗУ', 'SSD']) assert.ok(line('u-9').includes(place), `the place ${place} is said`);
assert.equal((line('u-9').match(new RegExp(say('engineOffersPlaceNone'), 'g')) || []).length, 2, 'RAM and SSD: no command there, said so');
assert.notEqual(command('u-9'), command('u-10'), 'two commands that differ only by places look different');
assert.ok(!line('u-10').includes('engine-offers-places'), 'negative: a command with no places says none');
for (const alias of ['u-3', 'u-7', 'u-8']) assert.ok(!line(alias).includes('type="checkbox"'), `negative: ${alias} cannot be chosen`);
assert.ok(line('u-3').includes('нет команды') && line('u-3').includes('no such flag'), 'the agent says why there is none');
assert.ok(line('u-7').includes('уже есть'), 'a command the ID has is never written over');
assert.ok(line('u-8').includes('alias-refusal') && line('u-8').includes(say('engineOffersRefuseNoCommands')), 'a refused row says why, in the page\'s words');
assert.ok(offers.footHtml().includes('Принять') && offers.footHtml().includes('Отклонить все'), 'two acts');

offers.toggled({ dataset: { engineOffersAlias: 'u-2' }, checked: false });
replies['/api/engine-ids/commands/take'] = () => { throw refusal(409, 'the rows changed since they were shown: read them again'); };
calls.length = 0;
await offers.take();
assert.deepEqual(calls[0], ['/api/engine-ids/commands/take', 'POST', { number: 'E34', rowId: 'r-34', from: 'offers', aliases: ['u-1', 'u-6', 'u-9', 'u-10'], digest: 'd-1' }], 'the checked rows with the digest');
assert.equal(offers.isOpen, true, 'a 409 keeps the window');
assert.ok(calls.some(([path]) => path === '/api/engine-ids/commands/preview'), 'a 409 reads the rows again');
assert.ok(offers.bodyHtml().includes('data-t="engine-offers-changed"'), 'and says the data changed');
assert.ok(!/type="checkbox"[^>]*checked/.test(((body = offers.bodyHtml()), line('u-2'))), 'a box the person emptied stays empty after a refusal');

// The rows moved: another command is offered for one alias, a new alias is offered. Neither is what the person ticked, so both wait for a tick of theirs. A command
// somebody wrote meanwhile is not taken over it: its row has no box, and the next press does not send it.
const ready = (alias, words) => ({ alias, name: alias, source: { words }, none: null, target: null, status: 'ready', refusal: null, checked: true });
replies['/api/engine-ids/commands/preview'] = { ...preview, digest: 'd-2', rows: [...preview.rows.map((row) => ({ ...row, ...(row.alias === 'u-6' && { source: { on: ['--quick'], off: [] } }), ...(row.alias === 'u-10' && { status: 'exists', target: row.source, checked: false }) })), ready('u-11', ['--later', '{v}'])] };
await offers.take();
body = offers.bodyHtml();
assert.deepEqual(['u-1', 'u-2', 'u-6', 'u-9', 'u-10', 'u-11'].filter((alias) => /type="checkbox"[^>]*checked/.test(line(alias))), ['u-1', 'u-9'], 'after a refusal the ticks are the ones a person left, at the commands they were left at');

replies['/api/engine-ids/commands/take'] = { ok: true, engineIds: LIST };
calls.length = 0;
await offers.take();
assert.deepEqual(calls[0][2], { number: 'E34', rowId: 'r-34', from: 'offers', aliases: ['u-1', 'u-9'], digest: 'd-2' }, 'the next press takes what stands ticked, and nothing the person had emptied');
assert.equal(offers.isOpen, false, 'a take done closes the window');

// Settings that did not read refuse every change with a 409 too: it says nothing of the offers. Its words stand in the window, the rows are not read again and the
// ticks are the person's.
const unread = refusal(409, 'Караван не прочёл файл настроек admin.json', { key: 'settingsUnread', params: { file: 'admin.json', why: 'the file is empty' } });
replies['/api/engine-ids/commands/take'] = replies['/api/engine-ids/offers/decline'] = () => { throw unread; };
await offers.open('E34');
offers.toggled({ dataset: { engineOffersAlias: 'u-2' }, checked: false });
for (const act of ['take', 'decline']) {
  calls.length = 0;
  await offers[act]();
  body = offers.bodyHtml();
  assert.ok(offers.isOpen && body.includes('alias-refusal') && body.includes(unread.message), `${act}: the refusal is said in the window`);
  assert.ok(!body.includes('data-t="engine-offers-changed"'), `${act}: and the data is not said to have changed`);
  assert.ok(!calls.some(([path]) => path === '/api/engine-ids/commands/preview'), `${act}: nothing is read again`);
  assert.ok(/type="checkbox"[^>]*checked/.test(line('u-1')) && !/type="checkbox"[^>]*checked/.test(line('u-2')), `${act}: the ticks stand`);
}
offers.close();
replies['/api/engine-ids/commands/take'] = replies['/api/engine-ids/offers/decline'] = { ok: true, engineIds: LIST };

await offers.open('E34');
calls.length = 0;
await offers.decline();
assert.deepEqual(calls[0], ['/api/engine-ids/offers/decline', 'POST', { number: 'E34', rowId: 'r-34' }], 'every waiting offer declined');
assert.equal(offers.isOpen, false);

// 5. Every new key in the six dictionaries.
const keys = ['engineIdsInstall', 'engineIdsOffered', 'engineIdsOffersTake', 'engineInstallTitle', 'engineInstallMachine', 'engineInstallMachineNone',
  'engineInstallLink', 'engineInstallLinkHint', 'engineInstallText', 'engineInstallTextWaiting', 'engineInstallCopy', 'engineInstallCopied',
  'engineInstallCopyFailed', 'engineOffersTitle', 'engineOffersReading', 'engineOffersEmpty', 'engineOffersChanged', 'engineOffersNone',
  'engineOffersExists', 'engineOffersOn', 'engineOffersOff', 'engineOffersNothing', 'engineOffersTake', 'engineOffersDecline',
  'engineOffersRefuseNoCommands', 'engineOffersPlaceNone', 'engineInstallTextReading'];
for (const code of ['ru', 'en', 'de', 'es', 'zh', 'ar']) {
  const dict = (await import(`../static/js/i18n/${code}.js`)).default;
  for (const key of keys) assert.ok(dict[key], `${code}.js misses ${key}`);
}
console.log('js engine install: ok');
'''
        probe = ROOT / "scripts/.probe_engine_install.tmp.mjs"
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
                raise SystemExit(f"test_js_engine_install FAILED:\n{proc.stdout}\n{proc.stderr}")
            print(proc.stdout.strip())
        finally:
            probe.unlink(missing_ok=True)


if __name__ == "__main__":
    EngineInstallPins().run()
