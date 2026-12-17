#!/usr/bin/env python3
"""Real upload transport: bounded chunks, lost acknowledgements, resume identity and destination previews. Test functions only orchestrate the module."""
import os
import subprocess
from pathlib import Path
from _node import find_node, probe_args

ROOT = Path(__file__).resolve().parent.parent
PROBE = r'''
import "./_js_globals.mjs";
import assert from "node:assert/strict";
const en = (await import("../static/js/i18n/en.js")).default;
globalThis.__stubReturns = {"i18n.t": key => en[key] || key};
const { ModelUpload, ModelImportUI } = await import("../static/js/model-import.js");
const destination = {model: "Example", author: "owner", quant: "Q8"};
const bytes = Buffer.from("GGUFabcdef");
const file = {name: "model.gguf", size: bytes.length, lastModified: 42, slice: (start, end) => bytes.subarray(start, end)};
let stored = Buffer.alloc(0), calls = [], lostAck = true;
const send = async (path, options = {}) => {
  const body = options.body; calls.push({path, body});
  if (path.endsWith("/begin")) return {jobId: "job"};
  if (path.includes("/status?")) return {chunkBytes: 4, files: [{name: file.name, size: file.size, offset: stored.length}]};
  if (path.endsWith("/chunk")) {
    assert.equal(body.offset, stored.length);
    const chunk = Buffer.from(body.data, "base64"); assert.ok(chunk.length <= 4);
    stored = Buffer.concat([stored, chunk]);
    if (lostAck) { lostAck = false; throw new Error("acknowledgement lost"); }
    return {offset: stored.length};
  }
  if (path.endsWith("/finish")) return {ok: true};
  throw new Error(path);
};
const saved = [], progress = [];
const upload = new ModelUpload({send, encode: async chunk => Buffer.from(chunk).toString("base64"), save: value => saved.push(value)});
await upload.run([file], destination, {progress: value => progress.push(value)});
assert.deepEqual(stored, bytes);
assert.equal(calls.filter(row => row.path.endsWith("/begin")).length, 1);
assert.equal(calls.filter(row => row.path.endsWith("/finish")).length, 1);
assert.equal(saved.at(-1), null);
assert.equal(progress.at(-1).done, bytes.length);
assert.equal(progress.at(-1).total, bytes.length);
const receipt = {id: "job", files: ModelUpload.metadata([file]), destination};
calls = []; stored = bytes.subarray(0, 4);
await upload.run([file], destination, {receipt});
assert.deepEqual(stored, bytes);
assert.equal(calls.filter(row => row.path.endsWith("/begin")).length, 0);
assert.equal(calls.find(row => row.path.endsWith("/chunk")).body.offset, 4);
calls = [];
await assert.rejects(() => upload.run([{...file,lastModified: 43}], destination, {receipt}), /same files/);
assert.equal(calls.length, 0);
assert.deepEqual(ModelImportUI.urls("https://example.org/a%20b.basalt?download=1\n\nhttp://127.0.0.1:8000/a.gguf"), [
  {url:"https://example.org/a%20b.basalt?download=1",name:"a b.basalt"}, {url:"http://127.0.0.1:8000/a.gguf",name:"a.gguf"}]);
for (const url of ["file:///a", "https://user:password@example.org/a"]) assert.throws(() => ModelImportUI.urls(url));
console.log("model import: chunk bounds, lost acknowledgement, durable resume identity and explicit source checks passed");
'''

def main():
    node = find_node()
    if not node:
        raise SystemExit("node required")
    probe = ROOT / "scripts/.probe_model_import.tmp.mjs"
    probe.write_text(PROBE)
    try:
        result = subprocess.run(probe_args(node, ROOT / "scripts/_js_harness.mjs", probe), cwd=ROOT,
                                env={**os.environ, "JS_ROOT": str(ROOT / "static/js"), "JS_STUBS": "i18n,dialogs"},
                                capture_output=True, text=True, timeout=30)
        print(result.stdout, end="")
        print(result.stderr, end="")
        return result.returncode
    finally:
        probe.unlink(missing_ok=True)

if __name__ == "__main__":
    raise SystemExit(main())
