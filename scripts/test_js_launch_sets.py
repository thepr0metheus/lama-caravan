#!/usr/bin/env python3
"""A set on the engine ID of a launch (by alias ID, #651 step 5.4c), its negative cases, and the unchanged defaults of a fresh cell."""
import json
import subprocess
from pathlib import Path
from _node import find_node, node_args

ROOT = Path(__file__).resolve().parent.parent


class LaunchSetPins:
    """The fixture is the one set of cases for putting a set's values onto an engine ID."""

    def run(self):
        source = r'''
import './scripts/_js_globals.mjs';
import { readFileSync } from 'node:fs';
import assert from 'node:assert/strict';
const { SetOnEngine } = await import('./static/js/launch-sets.js');
const { LaunchValues } = await import('./static/js/launch-config.js');
const { NewCellDefaults } = await import('./static/js/cell-defaults.js');
const { AliasCatalog } = await import('./static/js/alias-catalog.js');
const { BuildAliasValues } = await import('./static/js/build-values.js');
// #651 step 5.4c, the remainder's R0 and R1: a set goes onto the engine's first ID by alias ID, and only where that ID starts from its
// aliases' commands. One table of cases (scripts/fixtures/set-on-alias-cases.json); also read by the agent draft tests.
const data = JSON.parse(readFileSync('./scripts/fixtures/set-on-alias-cases.json', 'utf8'));
const catalog = new AliasCatalog(data.catalog);
const empty = [];
assert.equal(data.cases.length, 21);
assert.equal(new Set(data.cases.map(row => row.why)).size, data.cases.length);
for (const row of data.cases) {
  const set = structuredClone(row.set);
  const aliases = row.unread ? null : new BuildAliasValues(catalog, catalog.buildId('', row.runner));
  const notFor = new Set(row.notForModel || []);
  const result = SetOnEngine.apply(set, row.runner, aliases, (id) => !notFor.has(id));
  assert.deepEqual(result.values, row.values, row.why);
  assert.deepEqual(result.skipped.map(({ id, why }) => [id, why]), row.skipped, row.why);
  assert.deepEqual(result.skipped.map(({ id, value }) => [id, value]), row.skipped.map(([id]) => [id, row.set.values[id]]), `${row.why}: a skipped value is named with what the set says`);
  assert.deepEqual(result.applied.map((one) => [one.id, one.alias?.id, !!one.command]), Object.keys(row.values).map((id) => [id, id, true]), `${row.why}: each value applied names its alias and its command`);
  // The form holds a cleared field. The request leaves it out, even over a nonempty default.
  const cleared = Object.keys(set.values).filter(id => set.values[id] === "" || set.values[id] === null).sort();
  if (cleared.length) {
    empty.push(cleared.join(","));
    const final = (values, under = {}) => LaunchValues.of({ values, under }, aliases,
      () => ({ roles: {}, advised: {}, unplaced: [] })).values;
    assert.deepEqual(final(result.values), {}, row.why);
    if (cleared.includes("context")) {
      const defaults = {context:4096, "kv-cache":"q8_0", "u-prompt-cache":true, "u-temperature":0.5};
      assert.deepEqual(final({...result.values, "u-loop":true}, defaults), {"u-loop":true}, row.why);
    } else {
      assert.deepEqual(final({...result.values, "u-temperature":0.75}), {"u-temperature":"0.75"}, row.why);
    }
  }
  assert.deepEqual(set, row.set, 'applying never mutates the stored set');
}
assert.deepEqual(empty.sort(), ["context,kv-cache,u-prompt-cache,u-temperature", "u-loop", "u-vllm-only"]);
assert.deepEqual(NewCellDefaults.form({CTX_SIZE:'0', ENABLE_JINJA:'0', MODEL_FILE:'m.gguf'}), {
 MODEL_FILE:'m.gguf', MMPROJ_FILE:'', CTX_SIZE:'0', N_GPU_LAYERS:'999', CACHE_TYPE_K:'q8_0', CACHE_TYPE_V:'q8_0',
 ENABLE_FLASH_ATTN:'1', ENABLE_CONT_BATCHING:'', OFFLOAD_MMPROJ:'', ENABLE_JINJA:'0',
 CHAT_TEMPLATE_FILE:'', PARALLEL:'1', BATCH_SIZE:'1024', UBATCH_SIZE:'1024', ENABLE_WEBUI:'1', LLAMA_MODELS_DIR:''
});
// Issue #127: no threads among a new cell's defaults — the "1" they held was a model on the cards, where it lies, and the place says it now
// (PLACE_THREADS); as a default it was a setting under every launch, and won over a part in RAM's cores at the start.
assert.deepEqual(['THREADS', 'THREADS_BATCH', 'PLACE_THREADS'].filter((field) => field in NewCellDefaults.fields() || field in NewCellDefaults.form({ THREADS: '' })), [],
  'negative: a new cell states no threads, of its own or of a place');
assert.equal(NewCellDefaults.fields().ENABLE_METRICS, '1');
assert.equal(NewCellDefaults.form().CTX_SIZE, '');
// Issue #122: the fields a set carries of its own — an assembly's, or a draft made of one, for the engine it was taken from — make it exact.
const own = { CTX_SIZE: '5000', CACHE_PROMPT: '' };
assert.deepEqual(SetOnEngine.own({ source: 'cell', runner: 'llama-server', fields: own }, 'llama-server'), own, "an assembly's set carries its fields");
assert.deepEqual(SetOnEngine.own({ source: 'draft', runner: 'llama-server', fields: own }, 'llama-server'), own, 'and a draft made of one');
assert.deepEqual(SetOnEngine.own({ source: 'cell', runner: 'llama-server', fields: own }, 'vllm'), {}, 'negative: none for another engine');
assert.deepEqual(SetOnEngine.own({ source: 'owner', runner: 'llama-server', fields: own, values: { context: 5000 } }, 'llama-server'), {},
  'negative: a saved set of values carries no fields of its own');
assert.deepEqual(SetOnEngine.own(null, 'llama-server'), {}, 'negative: no set, no fields');
// An assembly's own card is exact for its engine — its values and its fields, nothing under them —, a card of values alone never is.
assert.deepEqual([
  SetOnEngine.exact({ source: 'cell', runner: 'llama-server', values: { context: 8192 }, fields: {} }, 'llama-server'),
  SetOnEngine.exact({ source: 'draft', runner: 'llama-server', values: {}, fields: own }, 'llama-server'),
  SetOnEngine.exact({ source: 'cell', runner: 'llama-server', values: {} }, 'vllm'),
  SetOnEngine.exact({ source: 'owner', runner: 'llama-server', values: { context: 8192 } }, 'llama-server'),
  SetOnEngine.exact({ source: 'draft', runner: 'llama-server', values: { context: 8192 } }, 'llama-server'),
], [true, true, false, false, false], 'an assembly\'s card, or a draft made of one, is exact on its engine; negative: a set of values, a draft of values, another engine');
console.log(`launch sets OK: ${data.cases.length} cases of a set on an engine ID, source values unchanged, fresh-cell defaults pinned, an assembly's own card told apart`);
'''
        node = find_node()
        if node is None:
            raise SystemExit('node is required for launch-set pins')
        result = subprocess.run(node_args(node, '--input-type=module'), cwd=ROOT, input=source, text=True, capture_output=True, timeout=30)
        print(result.stdout or result.stderr)
        return result.returncode


if __name__ == '__main__':
    raise SystemExit(LaunchSetPins().run())
