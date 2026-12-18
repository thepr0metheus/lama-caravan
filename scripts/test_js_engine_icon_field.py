#!/usr/bin/env python3
"""The «Icon» field of an engine (issue #723, step 3), on the real modules: what the field offers, what it
sends, and where a picture by address is offered at all.

What is pinned:
  1. the ways of the field — keep the icon, an emoji, a file, the package's own icon of a row whose icon was
     changed, and the address of a picture only where the one who draws the field asked for it: the engine's
     editor does, «＋ Add by link» does not, for the controller refuses `{url: …}` of an engine being added —
     and nothing among the boxes the field draws is a box the browser checks by itself, for such a box stops the
     page's save in silence while its label hides it, in the system's language, not the caravan's;
  2. what the field sends — nothing to keep the icon, `null` for the package's, the emoji, `{data: …}` of a
     file, `{url: …}` of an address; a way the person walked away from asks nothing of what is sent; and the two
     ceilings the field holds before anything goes over the wire:
     a file over 64 KiB, and an address that is not http or https in any case, are refused here, not after a wait;
  3. the words under the two boxes — the file's own ceiling of 64 KiB, and the address's 2 MiB with what the
     caravan makes of a picture it downloads (its central square, 128 × 128) — in all six languages;
  4. the two places that draw the field — the editor of an engine on /engines has the address, the window
     «＋ Add by link» draws the field without it, and a viewer has no icon field at all.

Run: python3 scripts/test_js_engine_icon_field.py
"""
import os
import subprocess
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from _node import find_node, probe_args

ROOT = Path(__file__).resolve().parent.parent

PROBE = r'''
import './_js_globals.mjs';
import assert from 'node:assert/strict';
const en = (await import('../static/js/i18n/en.js')).default;
const say = (key, vars = {}) => String(en[key] ?? key).replace(/\{(\w+)\}/g, (_, k) => vars[k] ?? `{${k}}`);
globalThis.__stubReturns = { 'i18n.t': say, 'i18n.errorWords': (error) => String(error?.message ?? error) };
const { EngineIconField } = await import('../static/js/engine-icon-field.js');
const { EngineCatalogPage } = await import('../static/js/engine-catalog-page.js');
const { EngineAdd } = await import('../static/js/engine-add.js');
const { EngineAddView } = await import('../static/js/engine-add-view.js');

// ═══ 1. the ways the field offers, and the address among them
const field = new EngineIconField();
const modes = (f, row, drawn) => [...f.html(row, drawn).matchAll(/<option value="([^"]+)"/g)].map((m) => m[1]);
const boxes = (html) => [...html.matchAll(/data-engine-icon="(\w+)"/g)].map((m) => m[1]).filter((name) => name !== 'mode');
const GROUP = { id: 'my-engine', registered: false };
const OVERRIDDEN = { id: 'llama', registered: true, iconOverride: true };
assert.deepEqual(modes(field, GROUP), ['keep', 'emoji', 'image'], 'a group of parameters: keep the icon, an emoji, a file');
assert.deepEqual(modes(field, OVERRIDDEN), ['keep', 'emoji', 'image', 'package'], 'and «the package\'s own» of a row whose icon the owner changed');
assert.deepEqual(boxes(field.html(GROUP)), ['emoji', 'file'], 'and the field draws their boxes');
assert.deepEqual(modes(field, GROUP, {}), ['keep', 'emoji', 'image'], 'negative: a field drawn without a word about addresses offers none');
assert.deepEqual(boxes(field.html(GROUP, {})), ['emoji', 'file'], 'negative: and draws no address box, not a hidden one');
assert.deepEqual(modes(field, GROUP, { address: true }), ['keep', 'emoji', 'image', 'address'], 'the engine\'s editor asks: the address is a way');
assert.deepEqual(modes(field, OVERRIDDEN, { address: true }), ['keep', 'emoji', 'image', 'address', 'package'], 'the address comes among the ways, the package keeps its place');
assert.deepEqual(boxes(field.html(GROUP, { address: true })), ['emoji', 'file', 'address'], 'and its box is drawn');
assert.ok(field.html(GROUP, { address: true }).includes('<input type="text" inputmode="url" data-engine-icon="address"'),
  'the address box is a text box with the address keyboard, not a url box the browser checks (the rule below)');
assert.ok(field.html(GROUP, { address: true }).includes('<label hidden>'), 'but hidden while the person stands on another way');
assert.ok(field.html(GROUP, { address: true, disabled: true }).includes('data-engine-icon-editor disabled'), 'a write on its way holds the whole field');

// What the browser checks by itself — a `url`, an `email`, a number or a date's format, a box marked `required`,
// a `pattern` — it checks even while a label hides the box, and it stops the page's save with a word of its own, in
// the system's language. Every one of them in this field would be a save that refuses a person and says nothing
// (#723, a reader): the field's own rule answers in the caravan's words, so nothing here may ask the browser.
// The rule watches every control the field draws, not only inputs: a `required` select would stop the save the same way.
const NATIVE_CHECK = /(?:^|\s)(?:required|pattern|minlength|max|min)(?==|\s|>)|(?:^|\s)type="(url|email|number|date|time|datetime-local|month|week)"/;
const nativeChecked = (html) => [...html.matchAll(/<(?:input|select|textarea)\b[^>]*>/g)].map((m) => m[0]).filter((tag) => NATIVE_CHECK.test(tag));
const EVERY_FIELD = [
  ['the field as the engine\'s editor draws it', field.html(GROUP, { address: true })],
  ['the field of a row whose icon was changed', field.html(OVERRIDDEN, { address: true })],
  ['the field as «＋ Add by link» draws it', field.html(GROUP)],
  ['the field held during a write', field.html(GROUP, { address: true, disabled: true })],
];
for (const [where, drawn] of EVERY_FIELD) {
  assert.deepEqual(nativeChecked(drawn), [], `negative: ${where} draws no box the browser checks by itself`);
}

// ═══ 2. what the field sends, and what it refuses before anything is asked of the controller
const made = (mode, value) => { const f = new EngineIconField(); f.mode = mode; if (value !== undefined) f[mode === 'image' ? 'file' : mode] = value; return f.payload(); };
const refused = async (mode, value) => { try { await made(mode, value); return 'sent'; } catch (error) { return error.message; } };
assert.deepEqual(await made('keep'), {}, 'keep: the body carries no icon at all, so a rename cannot erase a picture');
assert.deepEqual(await made('package'), { icon: null }, 'the package\'s own icon is null');
assert.deepEqual(await made('emoji', ' 🦙 '), { icon: '🦙' }, 'an emoji, trimmed');
assert.equal(await refused('emoji', '   '), say('engineIconInvalid'), 'negative: the emoji way with no emoji is refused here');
assert.deepEqual(await made('address', '  https://example.org/logo.png  '), { icon: { url: 'https://example.org/logo.png' } },
  'the address way sends the contract\'s `{url: …}`, trimmed');
assert.deepEqual(await made('address', 'HTTPS://EXAMPLE.ORG/Logo.PNG'), { icon: { url: 'HTTPS://EXAMPLE.ORG/Logo.PNG' } },
  'a scheme in any case is a scheme: the rest of the rule is the controller\'s, and the field does not guess it');
for (const bad of ['', '   ', 'ftp://example.org/logo.png', 'example.org/logo.png', 'https:/example.org/a.png', '//example.org/a.png']) {
  assert.equal(await refused('address', bad), say('engineIconUrlHttp'),
    `negative: «${bad || '(nothing)'}» never goes over the wire, said by the controller's own key of the same refusal`);
}
// A way the person walked away from asks nothing of the save: what the field sends is the way it stands on now,
// and the box left behind holds its text without the save asking for it (#723).
const away = new EngineIconField();
away.mode = 'address'; away.address = 'example.org/no-scheme.png';
away.mode = 'emoji'; away.emoji = ' 🦙 ';
assert.deepEqual(await away.payload(), { icon: '🦙' }, 'the emoji way does not look at an address typed before it');
away.mode = 'keep';
assert.deepEqual(await away.payload(), {}, 'the keep way does not look at it either: the body carries no icon');
assert.equal(await refused('image', { size: 64 * 1024 + 1, name: 'big.png' }), say('engineIconInvalid'), 'negative: a file over the ceiling of a file is refused here');
assert.equal(await refused('image', { size: 0, name: 'empty.png' }), say('engineIconInvalid'), 'negative: and a way of a file with no file');
// The reader of the file answers at once, as the neighbouring snapshot of the chat's attachments does: no timer waits.
globalThis.FileReader = class { readAsDataURL() { this.result = 'data:image/png;base64,YQ=='; this.onload(); } };
assert.deepEqual(await made('image', { size: 1024, name: 'a.png' }), { icon: { data: 'YQ==' } }, 'a file under its ceiling still goes as `{data: …}`, as before');

// ═══ 3. what the two boxes promise, in every language
const langs = {};
for (const l of ['en', 'ru', 'de', 'es', 'zh', 'ar']) langs[l] = (await import(`../static/js/i18n/${l}.js`)).default;
// The two boxes promise different things: a file the person picks arrives by itself, a picture at an address the
// caravan fetches. The words of fetching are named per language, so the file's hint cannot borrow the address's.
const UNITS = { en: ['KiB', 'MiB'], ru: ['КиБ', 'МиБ'], de: ['KiB', 'MiB'], es: ['KiB', 'MiB'], zh: ['KiB', 'MiB'], ar: ['كيبيبايت', 'ميبيبايت'] };
const FETCH = { en: 'download', ru: 'скач', de: 'lädt', es: 'descarg', zh: '下载', ar: 'تُنزّل' };
for (const [l, [kib, mib]] of Object.entries(UNITS)) {
  const file = langs[l].engineIconHint, address = langs[l].engineIconAddressHint;
  assert.ok(file.includes(`64 ${kib}`) && !file.includes(mib) && !file.includes(`2 ${mib}`), `${l}: the file box says its own ceiling, 64 ${kib}, and no other`);
  assert.ok(!file.includes(FETCH[l]), `${l}: the file box does not promise a download — nobody fetches what the person picked`);
  assert.ok(address.includes(`2 ${mib}`) && address.includes(FETCH[l]) && address.includes('128 × 128') && !address.includes(`64 ${kib}`),
    `${l}: the address box says the ceiling of a download, 2 ${mib}, that the caravan fetches the picture, and what it makes of it`);
  assert.ok(langs[l].engineIconAddress && langs[l].engineIconUrlHttp, `${l}: the way and its refusal have words`);
}

// ═══ 4. the two places that draw the field
const ENGINE = { id: 'vortex', registered: true, name: 'Vortex', iconOverride: true };
const page = (admin) => new EngineCatalogPage({ doc: {}, rows: () => [ENGINE], admin: () => admin, write: async () => {}, reload: async () => {}, paint: () => {}, parameters: () => {} });
assert.ok(boxes(page(true).editor(ENGINE)).includes('address'), 'the editor of an engine offers the address');
assert.ok(!page(false).editor(ENGINE).includes('data-engine-icon-editor'), 'negative: a viewer has no icon field at all');
const LOOK = { ok: true, found: 'repository', editable: true, toml: 'format = 1\n', look: { url: 'https://example.org/fast', tag: 'v2', commit: '0123456789abcdef' } };
const add = new EngineAdd({ call: async () => ({ ok: true }), machines: () => [], needs: () => null, paint: () => {} });
Object.assign(add, { open: true, step: 'describe', look: LOOK, check: { ok: true, engine: 'fast', license: 'MIT', version: 'v2', commands: [] } });
const dialog = new EngineAddView(add).html();
assert.ok(dialog.includes('data-engine-icon-editor'), 'the window «＋ Add by link» does draw the icon field');
assert.ok(!dialog.includes('<option value="address">') && !boxes(dialog).includes('address'),
  'negative: and it draws no way of an address — the controller refuses `{url: …}` of an engine being added');

// The page's own way of the address: it goes out in the body, and a refusal — the field's or the controller's — leaves it typed.
const editor = (address) => {
  const sent = [];
  const where = new EngineCatalogPage({ doc: {}, rows: () => [ENGINE], admin: () => true, paint: () => {}, reload: async () => {}, parameters: () => {},
    write: async (path, body) => { sent.push(body); if (address.startsWith('https://bad')) throw Object.assign(new Error('the controller said no'), { status: 400 }); } });
  where.selected = ENGINE.id;
  where.icon.mode = 'address';
  where.icon.address = address;
  const field = (name) => ({ value: { name: 'Vortex', id: 'vortex', note: '' }[name] });
  return { where, sent, save: () => where.save({ reportValidity: () => true, querySelector: (sel) => field(/\[name="(\w+)"\]/.exec(sel)[1]) }) };
};
const good = editor('https://example.org/logo.png');
await good.save();
assert.deepEqual(good.sent.at(-1).icon, { url: 'https://example.org/logo.png' }, 'the page sends the address in the body of the write');
const kept = editor('https://bad.example.org/logo.png');
await kept.save();
assert.equal(kept.sent.length, 1, 'the address reached the controller once');
assert.equal(kept.where.message, 'the controller said no', 'and its refusal is said in the page\'s words');
assert.equal(kept.where.icon.address, 'https://bad.example.org/logo.png', 'a refusal does not erase what the person typed');
assert.ok(kept.where.editor(ENGINE).includes('value="https://bad.example.org/logo.png"'), 'and the box of the re-drawn editor shows it still');
const notSent = editor('ftp://example.org/logo.png');
await notSent.save();
assert.deepEqual(notSent.sent, [], 'negative: an address the field refuses never reaches the controller');
assert.equal(notSent.where.message, say('engineIconUrlHttp'), 'and the person reads the field\'s own refusal under the editor');
assert.equal(notSent.where.icon.address, 'ftp://example.org/logo.png', 'the typed address stays to be fixed');
const leftBehind = editor('example.org/no-scheme.png');
leftBehind.where.icon.mode = 'keep'; // the person typed an address, then chose «keep the icon» instead
await leftBehind.save();
assert.ok(!('icon' in leftBehind.sent.at(-1)), 'the page saves the way the person stands on: a left-behind address asks nothing of the body');
const done = editor('https://example.org/logo.png');
await done.save();
assert.equal(done.where.icon.address, '', 'a saved icon clears the field: the next editor starts empty');

// ═══ 5. the boxes follow the way the person stands on; a box that was never drawn asks nothing of anybody
const drawn = (html) => {
  const labels = new Map(boxes(html).map((name) => [name, { hidden: null }]));
  const editor = { querySelector: (sel) => { const box = labels.get(/\[data-engine-icon="([^"]+)"/.exec(sel)?.[1]); return box ? { closest: () => box } : null; } };
  return { editor, states: () => Object.fromEntries([...labels].map(([name, box]) => [name, box.hidden])) };
};
const step = (f, where, mode) => f.input({ dataset: { engineIcon: 'mode' }, value: mode, closest: () => where.editor });
const withAddress = new EngineIconField();
const here = drawn(field.html(GROUP, { address: true }));
step(withAddress, here, 'address');
assert.deepEqual(here.states(), { emoji: true, file: true, address: false }, 'the address way opens its box and closes the others');
step(withAddress, here, 'image');
assert.deepEqual(here.states(), { emoji: true, file: false, address: true }, 'the way of a file does the same');
const there = drawn(field.html(GROUP));
step(withAddress, there, 'emoji');
assert.deepEqual(there.states(), { emoji: false, file: true }, 'a field drawn without an address hides the boxes it has and asks nothing of the one it has not');
const typed = new EngineIconField();
step(typed, here, 'address');
typed.input({ dataset: { engineIcon: 'address' }, value: 'https://example.org/a.png', closest: () => here.editor });
assert.equal(typed.address, 'https://example.org/a.png', 'what is typed into the address box is the field\'s');
assert.deepEqual(await typed.payload(), { icon: { url: 'https://example.org/a.png' } }, 'and that is what the field sends');
assert.ok(typed.html(GROUP, { address: true }).includes('value="https://example.org/a.png"'), 'the address the person typed stands in the box when the page is drawn anew');
assert.ok(new EngineIconField().html(GROUP, { address: true }).includes('value=""'), 'negative: a field that was given nothing shows an empty box, no one else\'s address');
console.log('js engine icon field: the ways, no box the browser checks itself, what is sent and refused, the two ceilings in six languages, the two places that draw it OK');
'''


def run() -> int:
    node = find_node()
    if not node:
        raise SystemExit('node required')
    probe = ROOT / 'scripts/.probe_engine_icon_field.tmp.mjs'
    probe.write_text(PROBE)
    try:
        result = subprocess.run(probe_args(node, ROOT / 'scripts/_js_harness.mjs', probe), cwd=ROOT,
                                env={**os.environ, 'JS_ROOT': str(ROOT / 'static/js'), 'JS_STUBS': 'i18n,dialogs'},
                                capture_output=True, text=True, timeout=120)
        print(result.stdout, end='')
        print(result.stderr, end='', file=sys.stderr)
    finally:
        probe.unlink(missing_ok=True)
    return result.returncode


if __name__ == '__main__':
    raise SystemExit(run())
