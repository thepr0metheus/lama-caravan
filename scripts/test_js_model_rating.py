#!/usr/bin/env python3
"""Actual model-rating.js: the owner's like or dislike of a model, counted, as every page draws it, by value.

One mark for all a model's quants, kept by its folder (rust/crates/admin/src/models/notes.rs, ModelRatings). A mark is the presses behind it
(issue #180, the owner, 2026-11-23: «нажал 2 раза лайк = 👍2, нажал после этого 1 дизлайк = 👍1... 10 дизлайков... нажал 2 лайка = 8 дизлайков»):
one number, its sign the kind, its size the depth. What is pinned, on the real module: which of a map's values are a mark, what a press leaves,
how the number is read back as a kind and a depth, the mark as a list shows it and the two buttons that set it. A model with no mark draws
nothing, and a mark of one press draws no number: one press is what a bare glyph already says.

Run: python3 scripts/test_js_model_rating.py
"""
import os
from pathlib import Path
import subprocess
import sys
sys.path.insert(0, str(Path(__file__).resolve().parent))
from _node import find_node, probe_args
ROOT = Path(__file__).resolve().parent.parent
PROBE = r'''
globalThis.__stubReturns = { "utils.escapeHtml": (x) => String(x ?? "").replaceAll("&", "&amp;").replaceAll("<", "&lt;").replaceAll('"', "&quot;") };
import { IconSnapshot } from "./_icon_snapshot.mjs";
IconSnapshot.useNames();
const { ModelRating } = await import("../static/js/model-rating.js");
const failed = [];
let pins = 0;
const pin = (what, got, want) => {
  pins++;
  const a = JSON.stringify(got), b = JSON.stringify(want);
  console.log(a === b ? `  ok  ${what}` : ` FAIL ${what}\n       got  ${a}\n       want ${b}`);
  if (a !== b) failed.push(what);
};
const words = (key) => `<${key}>`;
// The owner's examples, pressed one after another the way the buttons are pressed.
const chain = (kinds) => kinds.reduce((presses, kind) => ModelRating.pressed(presses, kind), 0);
const R = { deep: 8, down: -3, none: 0, word: "like", text: "8", part: 1.5, obj: {}, toString: 4 };
pin("из карты читаются нажатия: число знаками, всё остальное — никаких нажатий",
  ["deep", "down", "none", "word", "text", "part", "obj", "none in map"].map((m) => ModelRating.of(R, m)), [8, -3, 0, 0, 0, 0, 0, 0]);
pin("negative: карты нет — оценки нет; унаследованное от Object оценкой не считается",
  [ModelRating.of(null, "deep"), ModelRating.of(undefined, "deep"), ModelRating.of({}, "constructor")], [0, 0, 0]);
pin("путь библиотеки находит оценку своей модели", ModelRating.ofPath(R, "deep/author/Q4/m.gguf"), 8);
pin("negative: файл прямо в библиотеке, чужой диск и путь наверх модели не называют",
  [ModelRating.ofPath({ "m.gguf": 2 }, "m.gguf"), ModelRating.ofPath(R, "/home/u/deep/a/Q4/m.gguf"), ModelRating.ofPath({ "..": 2 }, "../up/m.gguf")], [0, 0, 0]);
pin("знак числа — это вид оценки, размер — её глубина",
  [8, -3, 0, "like", undefined].map((p) => [ModelRating.kind(p), ModelRating.count(p)]),
  [["like", 8], ["dislike", 3], ["", 0], ["", 0], ["", 0]]);
pin("владелец, 2026-11-23: два лайка, потом дизлайк — оценка 1", chain(["like", "like", "dislike"]), 1);
pin("владелец, 2026-11-23: десять дизлайков — 10 дизлайков; два лайка после них — 8 дизлайков",
  [chain(Array(10).fill("dislike")), chain([...Array(10).fill("dislike"), ...Array(2).fill("like")])], [-10, -8]);
pin("нажатия уравнялись — оценки нет, и значка тоже",
  [chain(["like", "dislike"]), ModelRating.markHtml(chain(["like", "dislike"]), words)], [0, ""]);
pin("нажатие не своего вида числа не двигает", [ModelRating.pressed(3, "love"), ModelRating.pressed("like", "like")], [3, 1]);
const mark = ModelRating.markHtml(8, words);
pin("значок: знак, число нажатий, хук и слова, с экранированием", mark,
  '<span class="model-rating" data-t="model-rating" data-t-state="like" data-t-score="8" title="&lt;ratingLike> ×8" aria-label="&lt;ratingLike> ×8">⟦like⟧'
  + '<span class="model-mark-count" data-t="model-mark-count" data-t-state="like" data-t-score="8">×8</span></span>');
pin("дизлайк — своим знаком, своим числом", ModelRating.markHtml(-3, words).includes('data-t-state="dislike" data-t-score="-3" title="&lt;ratingDislike> ×3"')
  && ModelRating.markHtml(-3, words).includes(">⟦dislike⟧<"), true);
pin("одному нажатию числа не нужно: его и так говорит один знак",
  ModelRating.markHtml(1, words).includes('<span class="model-mark-count" data-t="model-mark-count" data-t-state="like" data-t-score="1" hidden>×1</span>'), true);
pin("negative: без оценки значка нет; слово старой караваны и чужое слово значком не рисуются",
  ["", 0, null, undefined, "like", "great", "constructor"].map((p) => ModelRating.markHtml(p, words)), ["", "", "", "", "", "", ""]);
const buttons = ModelRating.buttonsHtml('a"b', -8, words, { cls: "box", hook: 'data-t="here"' });
const each = [...buttons.matchAll(/<button type="button" class="model-rate-btn( is-on)?" aria-pressed="(true|false)" data-model-rate="(like|dislike)" data-model-rate-for="([^"]*)" data-t="here" data-t-id="([^"]*)" title="([^"]*)" aria-label="[^"]*">(⟦like⟧|⟦dislike⟧)<\/button>/g)].map((m) => m.slice(1));
pin("две кнопки в своей коробке и их число: нажат тот вид, что стоит; имя модели экранировано",
  [buttons.startsWith('<span class="box model-mark-box" data-model-rate-box data-t="model-rate-box" data-t-id="a&quot;b">'), each,
   buttons.endsWith('<span class="model-mark-count" data-t="model-mark-count" data-t-state="dislike" data-t-score="-8">×8</span></span>')],
  [true, [[null, "false", "like", "a&quot;b", "a&quot;b:like", "&lt;ratingLike>", "⟦like⟧"], [" is-on", "true", "dislike", "a&quot;b", "a&quot;b:dislike", "&lt;ratingDislike>", "⟦dislike⟧"]], true]);
pin("negative: без оценки ни одна кнопка не нажата и числа нет в глазах",
  [(ModelRating.buttonsHtml("m", 0, words, { cls: "b", hook: 'data-t="h"' }).match(/aria-pressed="true"/g) || []).length,
   ModelRating.buttonsHtml("m", 0, words, { cls: "b", hook: 'data-t="h"' }).includes("data-t-score=\"0\" hidden")], [0, true]);
const box = (presses) => {
  const count = { dataset: { tState: "", tScore: "0" }, hidden: true, textContent: "" };
  const b = { like: null, dislike: null };
  for (const kind of ["like", "dislike"]) {
    b[kind] = { dataset: { modelRate: kind }, attrs: {}, on: null };
    b[kind].classList = { toggle: (_, v) => { b[kind].on = v; }, contains: () => false };
    b[kind].setAttribute = (k, v) => { b[kind].attrs[k] = v; };
    b[kind].closest = (sel) => (sel === ".model-mark-box" ? boxEl : null);
  }
  const boxEl = { querySelectorAll: () => [b.like, b.dislike], querySelector: (sel) => (sel.includes("model-mark-count") ? count : null),
                   closest: (sel) => (sel === ".model-mark-box" ? boxEl : null) };
  boxEl.state = () => [b.like.on, b.like.attrs["aria-pressed"], b.dislike.on, b.dislike.attrs["aria-pressed"], count.hidden, count.textContent, count.dataset.tScore, count.dataset.tState];
  boxEl.buttons = b;
  return boxEl;
};
const inPage = box();
ModelRating.mark(inPage.buttons.like, 8);
pin("кнопка в странице следует оценке модели, и её коробка пишет число", inPage.state(), [true, "true", false, "false", false, "×8", "8", "like"]);
ModelRating.mark(inPage, -3);
pin("от другой кнопки той же коробки: вид и число меняются вместе", inPage.state(), [false, "false", true, "true", false, "×3", "-3", "dislike"]);
ModelRating.mark(inPage.buttons.dislike, 1);
pin("одно нажатие — кнопка нажата, числа нет", inPage.state(), [true, "true", false, "false", true, "×1", "1", "like"]);
ModelRating.mark(inPage.buttons.dislike, 0);
pin("negative: нажатия уравнялись — обе кнопки отжаты, числа нет", inPage.state(), [false, "false", false, "false", true, "×0", "0", ""]);
ModelRating.mark(null, 5);
if (failed.length) { console.log(`\nFAILED (${failed.length}):`); process.exit(1); }
console.log(`js model rating OK: настоящий модуль в node, ${pins} пинов значениями`);
'''
node = find_node()
if not node:
    raise SystemExit('node required')
probe = ROOT / 'scripts' / '.probe_model_rating.tmp.mjs'
probe.write_text(PROBE)
try:
    harness = ROOT / 'scripts' / '_js_harness.mjs'
    result = subprocess.run(probe_args(node, harness, probe), cwd=ROOT,
                            env={**os.environ, 'JS_ROOT': str(ROOT / 'static/js'), 'JS_STUBS': 'utils'}, capture_output=True, text=True, timeout=120)
    print(result.stdout, end='')
    print(result.stderr, end='', file=sys.stderr)
finally:
    probe.unlink(missing_ok=True)
raise SystemExit(result.returncode)
