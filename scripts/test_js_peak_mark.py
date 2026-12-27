#!/usr/bin/env python3
"""Actual peak-mark.js: the most a build's runs held of memory, as the cell window and the machine's page say it (issue #712, step 3).

The controller keeps the peak (`PeakKeep`) and says it in a block, `peak`: in the answer of /api/cell-ram-plan, in a start's answer and on each
row of /api/topology. This module reads the block and says it in words: a second mark on the scales, the line under a scale, the line of the
build on the machine's page, the button that forgets it, and the warning a start carries. It never weighs a peak itself: whether it may not
fit is `warn` and `fit` of the answer. The pins are the owner's words of 2026-12-19 («не запрещает, а просто предупреждает»), the
coordinator's example of the warning (peak 22,5, with its margin 23,7, available 23,0), and the three states the plan gives the page.

The module is loaded FOR REAL, with the words of every language; no browser.

Run: python3 scripts/test_js_peak_mark.py
"""
import os
import subprocess
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from _node import find_node, node_args  # noqa: E402

ROOT = Path(__file__).resolve().parent.parent
PROBE = r'''
import "./_js_globals.mjs";
import assert from "node:assert/strict";
import { pathToFileURL } from "node:url";
const { PeakMark } = await import(pathToFileURL(process.env.JS_ROOT + "/peak-mark.js").href);
const words = await import(pathToFileURL(process.env.JS_ROOT + "/i18n.js").href);
const pass = [];
const pin = (cond, why) => { assert.ok(cond, why); pass.push(why); };
const eq = (got, want, why) => { assert.deepEqual(got, want, why + ` (got ${JSON.stringify(got)})`); pass.push(why); };

const THEN = 1797516300;            // 17.12.2026 14:05 (TZ=UTC)
const NIGHT = 1797560100;           // 18.12.2026 02:15
const GIB = 1024;
const measured = (over = {}) => ({ state: "measured", checked: true, warn: false,
  ram: { mib: 41.2 * GIB | 0, at: THEN }, cards: [{ card: 1, mib: 22630, at: THEN }], ...over });

await words.setLang("en");

// ── the states of the block: what there is to draw ───────────────────────────────────────────────────────────────────────────────
eq(PeakMark.of(null), null, "a block the controller did not say is no mark");
eq(PeakMark.of([1]), null, "negative: a list is no block");
eq(PeakMark.of(measured()).kind, "peak", "a measured peak of these settings is drawn as a peak");
eq(PeakMark.of(measured({ state: "stale" })).kind, "stale", "a peak of settings that changed is drawn, as outdated");
eq(PeakMark.of({ state: "unmeasured", checked: true, ram: null, cards: null, warn: false }).kind, "unknown",
   "an engine with no rule of its own that never ran says its consumption is unknown");
eq(PeakMark.of({ state: "unmeasured", checked: false, ram: null, cards: null, warn: false }).kind, "",
   "negative: an engine with a rule of its own that never ran draws nothing");
eq(PeakMark.of(measured({ checked: false })).kind, "peak", "an engine with a rule of its own is shown its peak all the same");
eq(PeakMark.of({ state: "measured", checked: true, ram: null, cards: null }).kind, "",
   "negative: a measured block with no figure in it is nothing to draw, not a peak of nought");
eq(PeakMark.of({ state: "later", checked: true, ram: { mib: 5, at: 1 }, cards: null }).kind, "",
   "negative: a state the page does not know is not guessed");

// ── a figure that was not read is no figure, never a nought ─────────────────────────────────────────────────────────────────────────
{
  const noRam = PeakMark.of(measured({ ram: null }));
  const none = noRam.scaleHtml("ram", { totalGb: 60, othersGb: 6.8, calcMib: 43 * GIB });
  eq([none.tick, none.line], ["", ""], "a memory the scout did not read draws no mark and no line on the RAM scale: not a peak of 0");
  pin(noRam.scaleHtml("cards", { totalGb: 32, othersGb: 1.2, calcMib: 24.5 * GIB, cards: [1] }).line.includes("22.1"), "the card still says its own figure");
  const noCards = PeakMark.of(measured({ cards: null }));
  eq(noCards.scaleHtml("cards", { totalGb: 32, cards: [1] }), { tick: "", line: "" }, "negative: cards the scout did not read draw nothing");
  const empty = PeakMark.of(measured({ cards: [] }));
  eq(empty.figureOf("cards"), null, "negative: a run that held nothing on a card has no card figure");
  const other = PeakMark.of(measured());
  eq(other.figureOf("cards", [0]), null, "negative: a peak of card 1 is no figure of the scale drawn over card 0");
  eq(PeakMark.of(measured({ ram: { mib: null, at: THEN } })).ram, null, "negative: a figure of null is no figure");
}

// ── the scales: two marks, the line under, the date in the hover ───────────────────────────────────────────────────────────────────
{
  const mark = PeakMark.of(measured());
  const ram = mark.scaleHtml("ram", { totalGb: 60, othersGb: 6.8, calcMib: 43 * GIB });
  pin(ram.tick.includes("is-calc") && ram.tick.includes("is-peak is-peak"), "the scale has a mark for the plan and one for the peak");
  pin(ram.line.includes("calculated 43.0") && ram.line.includes("peak 41.2"), "the line under it says «calculated 43.0 · peak 41.2»");
  pin(!ram.line.includes("17.12.2026 14:05>") && ram.line.includes('title="Peak of 17.12.2026 14:05: RAM 41.2\u00a0GiB, card 1 — 22.1\u00a0GiB."'),
      "the date is in the hover, with the memory and the card");
  const left = (html, kind) => Number(new RegExp(`is-${kind}[^"]*" style="left:([0-9.]+)%`).exec(html)[1]);
  eq([left(ram.tick, "calc"), left(ram.tick, "peak")], [((6.8 * 1024 + 43 * 1024) / (60 * 1024) * 100).toFixed(1) * 1, ((6.8 * 1024 + 42188) / (60 * 1024) * 100).toFixed(1) * 1],
     "the marks stand where others' use plus the figure reaches, on the pool's own scale");
  const vram = mark.scaleHtml("cards", { totalGb: 32, othersGb: 1.2, calcMib: 24.5 * GIB, cards: [1] });
  pin(vram.line.includes("peak 22.1") && vram.line.includes('data-peak-line="vram"'), "the VRAM scale says the sum of the cards of its pool");
  const stale = PeakMark.of(measured({ state: "stale" })).scaleHtml("ram", { totalGb: 60, othersGb: 6.8, calcMib: 47.5 * GIB });
  pin(stale.line.includes("peak 41.2 · outdated") && stale.tick.includes("is-stale") && stale.line.includes('data-t-state="stale"'),
      "an outdated peak says the word and its mark is a hollow one");
  const unknown = PeakMark.of({ state: "unmeasured", checked: true, ram: null, cards: null, warn: false });
  const said = unknown.scaleHtml("ram", { totalGb: 60, othersGb: 6.8, calcMib: null });
  pin(said.tick === "" && said.line.includes("peak: consumption unknown") && !/ 0[ <]/.test(said.line), "no peak: the words «consumption unknown», no mark, no nought");
  pin(unknown.scaleHtml("cards", { totalGb: 24, calcMib: 18.6 * GIB, cards: [0] }).line.includes("calculated 18.6 · peak: consumption unknown"),
      "the card scale keeps its calculation beside the absence");
  eq(PeakMark.of({ state: "unmeasured", checked: false, ram: null, cards: null }).scaleHtml("ram", { totalGb: 60 }), { tick: "", line: "" },
     "negative: an engine with a rule draws nothing under its scale");
}

// ── Basalt: the plan is lower than the peak ───────────────────────────────────────────────────────────────────────────────────────
{
  const basalt = PeakMark.of({ state: "measured", checked: false, warn: false, ram: { mib: 47.6 * GIB | 0, at: NIGHT }, cards: [{ card: 1, mib: 27.4 * GIB | 0, at: NIGHT }] });
  const ram = basalt.scaleHtml("ram", { totalGb: 60, othersGb: 5.1, calcMib: 43.1 * GIB | 0 });
  pin(ram.tick.includes("is-below") && ram.line.includes("is-below") && ram.line.includes("The calculated RAM, 43.1\u00a0GiB, is below the peak."),
      "a plan lower than the peak: the peak's mark and the line are the red state, and the hover says by how much the plan is short");
  const cards = basalt.scaleHtml("cards", { totalGb: 32, othersGb: 0.6, calcMib: 26 * GIB, cards: [1] });
  pin(cards.line.includes("is-below"), "the card scale does the same");
  const fits = PeakMark.of(measured()).scaleHtml("ram", { totalGb: 60, calcMib: 43 * GIB });
  pin(!fits.line.includes("is-below") && !fits.tick.includes("is-below"), "negative: a plan above the peak is no red state");
  const stale = PeakMark.of({ state: "stale", checked: false, warn: false, ram: { mib: 47.6 * GIB | 0, at: NIGHT }, cards: null })
    .scaleHtml("ram", { totalGb: 60, calcMib: 43.1 * GIB | 0 });
  pin(!stale.line.includes("is-below"), "negative: an outdated peak is not weighed against the plan");
  const noPlan = basalt.scaleHtml("ram", { totalGb: 60, othersGb: 5.1, calcMib: null });
  pin(!noPlan.line.includes("is-below") && !noPlan.line.includes("calculated"), "negative: no plan figure — no «calculated», and nothing to be below");
}

// ── the warning, in every language: the figure with its margin against the room the code weighed, and the peak with its date ────────
{
  const ram = { mib: 23_040, at: THEN, needMiB: 24_192, boundMiB: 23_552, fit: "above" };
  const block = { state: "measured", checked: true, ram, cards: null, warn: true };
  const wording = {
    en: "By the peak, RAM may run short: with its margin it needs 23.7\u00a0GiB, the available ceiling is 23.0\u00a0GiB. Peak 22.5\u00a0GiB, 17.12.2026 14:05.",
    ru: "По пику памяти может не хватить ОЗУ: с запасом нужно 23,7\u00a0ГиБ, доступный предел 23,0\u00a0ГиБ. Пик 22,5\u00a0ГиБ, 17.12.2026 14:05.",
  };
  for (const [language, want] of Object.entries(wording)) {
    await words.setLang(language);
    eq(PeakMark.of(block).warnWords(), want, language + ": the coordinator's example — the need with its margin 23.7 over the available 23.0, never the bare peak against the room");
  }
  for (const language of ["en", "ru", "zh", "es", "de", "ar"]) {
    await words.setLang(language);
    const both = PeakMark.of({ ...block, cards: [{ card: 1, mib: 20_000, at: NIGHT, needMiB: 21_024, freeMiB: 20_000, fit: "above" }] });
    const said = both.warnWords();
    pin(said.includes("17.12.2026 14:05") && said.includes("18.12.2026 02:15") && said.includes("1") && !/peak[A-Z]/.test(said),
        language + ": one text names the memory and the card that may not fit, each with its peak and its date, in words and not in keys");
    const row = PeakMark.of(measured()).rowWords();
    const unknown = PeakMark.of({ state: "unmeasured", checked: true, ram: null, cards: null }).rowWords();
    pin(!/^peak[A-Z]/.test(row.text) && !/^peak[A-Z]/.test(unknown.text) && !/peak[A-Z]/.test(row.title), language + ": the row's words are words in this language");
    pin(row.text !== unknown.text, language + ": a peak and an absence are not said alike");
  }
  await words.setLang("en");
  const fine = PeakMark.of({ state: "measured", checked: true, ram: { ...ram, fit: "fits" }, cards: null, warn: false });
  eq(fine.warnWords(), "", "negative: a peak the controller says fits has no warning");
  eq(PeakMark.of({ ...block, warn: false }).warnWords(), "", "negative: the page warns by the controller's `warn`, never by its own reading of the figures");
  eq(PeakMark.of({ ...block, state: "stale" }).warnWords(), "", "negative: an outdated peak warns of nothing");
  eq(PeakMark.of({ ...block, ram: { ...ram, needMiB: null } }).warnWords(), "", "negative: a warning with no figure to say it by is not drawn");
  eq(PeakMark.of({ ...block, ram: { ...ram, fit: "machineUnsaid" } }).warnWords(), "", "negative: a machine that said no memory is no warning (fit: machineUnsaid)");
  const card = PeakMark.of({ state: "measured", checked: true, ram: null, warn: true,
    cards: [{ card: 0, mib: 19_500, at: THEN, needMiB: 20_524, freeMiB: 20_000, fit: "above" }, { card: 1, mib: 1000, at: THEN, needMiB: 2024, freeMiB: 3000, fit: "fits" }] });
  const cardWords = card.warnWords();
  pin(cardWords.includes("card 0") && !cardWords.includes("card 1") && cardWords.includes("20.1\u00a0GiB") && cardWords.includes("19.5\u00a0GiB") && !cardWords.includes("RAM"),
      "only the card that falls short is named: its need 20.1 over its free 19.5, and the memory, which fits, is not");
}

// ── «need» rounds up and «free» rounds down: where the controller says above, the screen says it too ───────────────────────────────
{
  const num = (text) => Number(text.replace(",", "."));
  let broken = 0;
  for (let free = 1000; free < 70_000; free += 37) {
    for (const over of [1, 2, 3, 5, 9, 51, 102]) {
      if (!(num(PeakMark.up(free + over)) > num(PeakMark.down(free)))) broken += 1;
    }
  }
  eq(broken, 0, "for every need above a room, the figure said for the need is above the figure said for the room, to the tenth");
  eq([PeakMark.up(24_192), PeakMark.down(23_552), PeakMark.up(23_041), PeakMark.down(23_040)], ["23.7", "23.0", "22.6", "22.5"],
     "up and down by tenths: 23 625 MiB is 23.7 up, 23 041 is 22.6 up and 23 040 is 22.5 down");
  eq(PeakMark.when(THEN), "17.12.2026 14:05", "the moment is said as day, month, year and the time");
  eq(PeakMark.when(null), "", "negative: no moment is said as none");
}

// ── the row of the machine's page ──────────────────────────────────────────────────────────────────────────────────────────────────
{
  const mark = PeakMark.of(measured());
  const row = mark.rowWords();
  eq([row.text, row.state], ["peak 22.1 + 41.2\u00a0GiB", "peak"], "the row says the cards' sum, a plus, and the memory, as its size is said");
  pin(row.title.startsWith("Peak of 17.12.2026 14:05: RAM 41.2\u00a0GiB, card 1 — 22.1\u00a0GiB."), "its hover has the date");
  const stale = PeakMark.of(measured({ state: "stale" })).rowWords();
  pin(stale.text === "peak 22.1 + 41.2\u00a0GiB · outdated" && stale.state === "stale" && stale.title.includes("not checked by this peak"),
      "an outdated peak says the word, and the hover says why it decides nothing");
  eq(mark.rowWords(40 * GIB).state, "below", "a row that knows its memory plan lower than the peak is red");
  eq(mark.rowWords(45 * GIB).state, "peak", "negative: a plan above the peak is no red state");
  const onlyRam = PeakMark.of({ state: "measured", checked: false, ram: { mib: 41_000, at: THEN }, cards: null, warn: false }).rowWords();
  eq(onlyRam.text, "peak 40.0\u00a0GiB", "a peak of the memory alone is said alone: no «0 +» in front of it");
  const unknown = PeakMark.of({ state: "unmeasured", checked: true, ram: null, cards: null }).rowWords();
  eq(unknown.text, "peak: consumption unknown", "no peak: «consumption unknown»");
  eq(PeakMark.of({ state: "unmeasured", checked: false, ram: null, cards: null }).rowWords(), null, "negative: an engine with a rule says nothing in its row");
  const html = (block) => PeakMark.rowOf(block, "c22199");
  pin(html(measured()).includes('data-machine-peak-forget="c22199"') && html(measured()).includes("Forget peak"), "a build with a peak has the «Forget peak» button in its row");
  pin(html(measured({ state: "stale" })).includes("data-machine-peak-forget"), "so does one whose peak is outdated");
  pin(!html({ state: "unmeasured", checked: true, ram: null, cards: null }).includes("data-machine-peak-forget"),
      "negative: nothing to forget, no button — the words say consumption unknown");
  pin(html(null).includes("hidden") && !html(null).includes("button"), "negative: no block — the wrapper is there for the live patch, hidden, with no words");
  pin(html(measured()).includes("data-machine-own"), "the button is the row's own action: a press on it does not choose the row");
  eq(PeakMark.of(PeakMark.forgotten(measured())).kind, "unknown", "after a press the build has no peak: an engine with no rule says consumption unknown");
  eq(PeakMark.of(PeakMark.forgotten(measured({ checked: false }))).kind, "", "negative: after a press an engine with a rule says nothing");
}

// ── the page: the row of a build, «Forget peak» and its click ──────────────────────────────────────────────────────────────────
{
  const { MachineMap } = await import(pathToFileURL(process.env.JS_ROOT + "/machine-head.js").href);
  const server = (peak) => ({ cellId: "c7001", ...(peak === undefined ? {} : { peak }) });
  const line = (peak) => MachineMap.prototype.benchLineHtml.call(
    { cells: new Map(), benchVerdict: () => ({ tone: "idle", state: "idle", words: "Stopped" }), benchSize: () => "9.0 GB" }, server(peak), { place: true });
  const drawn = line(measured({ ram: { mib: 41.2 * GIB | 0, at: THEN } }));
  pin(drawn.indexOf("machine-bench-size") < drawn.indexOf("machine-bench-fit") && drawn.indexOf("machine-bench-fit") < drawn.indexOf("data-machine-bench-peak"),
      "the peak stands last in the row's line: the size and the verdict stay together");
  pin(drawn.includes("peak 22.1 + 41.2\u00a0GiB") && drawn.includes("data-machine-peak-forget=\"c7001\""), "the row says the peak and carries the button");
  pin(line(undefined).includes("data-machine-bench-peak=\"c7001\"") && line(undefined).includes("hidden"), "a row the controller said no peak of keeps its hidden place for the live patch");

  // I3: the controller puts the plan's figure beside the memory's peak (`ram.calcMiB`, the cell window's «calculated»); a peak above it is red,
  // and the hover says by how much the plan is short. Where the figure is not said, or the peak is old, nothing is red.
  {
    const redOf = (block) => PeakMark.of(block).rowWords();
    const above = measured({ ram: { mib: Math.round(47.6 * GIB), at: NIGHT, calcMiB: Math.round(43.1 * GIB) }, cards: [{ card: 1, mib: Math.round(27.4 * GIB), at: NIGHT }] });
    const red = redOf(above);
    eq(red.state, "below", "a peak of the memory above the plan's figure is the red state");
    pin(red.text === "peak 27.4 + 47.6\u00a0GiB" && red.title.includes("Peak of 18.12.2026 02:15: RAM 47.6\u00a0GiB, card 1 — 27.4\u00a0GiB.")
        && red.title.includes("The calculated RAM, 43.1\u00a0GiB, is below the peak."), "the mockup's state 4: the words, the date, and the plan's figure in the hover");
    pin(PeakMark.rowOf(above, "c7001").includes('data-t-state="below"') && PeakMark.rowOf(above, "c7001").includes("is-below"), "the row carries the red state in its markup");
    eq(redOf(measured({ ram: { mib: 41.2 * GIB | 0, at: THEN, calcMiB: 43.1 * GIB | 0 } })).state, "peak", "negative: a peak under the plan's figure is no red");
    eq(redOf(measured({ ram: { mib: 41.2 * GIB | 0, at: THEN, calcMiB: 41.2 * GIB | 0 } })).state, "peak", "negative: a peak equal to the plan's figure is no red");
    eq(redOf(measured({ state: "stale", ram: { mib: 47.6 * GIB | 0, at: THEN, calcMiB: 40 * GIB } })).state, "stale", "negative: an old peak is dim, not red, whatever the figure");
    eq(redOf(measured({ ram: { mib: 47.6 * GIB | 0, at: THEN } })).state, "peak", "negative: no figure from the plan, no red — and no nought drawn instead");
    eq(redOf(measured({ ram: { mib: 47.6 * GIB | 0, at: THEN, calcMiB: null } })).state, "peak", "negative: a figure said null is none");
    eq(redOf(measured({ ram: { mib: 47.6 * GIB | 0, at: THEN, calcMiB: 0 } })).state, "peak", "negative: a figure of nought is none (a plan that says nothing), not a plan lower than every peak");
    eq(PeakMark.of(measured({ cards: [{ card: 0, mib: 30000, at: THEN }], ram: null })).rowWords().state, "peak", "negative: a peak of no memory has nothing above a plan");
    eq(PeakMark.keyOfBlock(above) === PeakMark.keyOfBlock(measured()), false, "the live patch writes the row again when the red comes");
    const moved = measured({ ram: { mib: Math.round(47.6 * GIB), at: NIGHT, calcMiB: Math.round(45.0 * GIB) }, cards: above.cards });
    eq(PeakMark.keyOfBlock(above) === PeakMark.keyOfBlock(moved), false, "the figure of the plan is in the key of the row: a plan that moved while red is written again, and the row does not blink while it stands");
    eq(PeakMark.keyOfBlock(above) === PeakMark.keyOfBlock(JSON.parse(JSON.stringify(above))), true, "negative: the same answer twice is the same key — no write at the next reading");
  }

  // the live patch: written again where the peak changed, left alone where it did not
  {
    const make = (block) => { const html = PeakMark.rowOf(block, "c7001"); return { dataset: { peakKey: html.match(/data-peak-key="([^"]*)"/)[1].replace(/&amp;/g, "&").replace(/&quot;/g, '"') }, outerHTML: html }; };
    const wrap = make(measured());
    const before = wrap.outerHTML;
    const rootOf = () => ({ querySelectorAll: (sel) => (sel === '[data-machine-bench-peak="c7001"]' ? [wrap] : []) });
    PeakMark.patch(rootOf(), server(measured()));
    eq(wrap.outerHTML, before, "negative: a reading that says the same peak writes nothing");
    PeakMark.patch(rootOf(), server(measured({ state: "stale" })));
    pin(wrap.outerHTML.includes("is-stale") && wrap.outerHTML.includes("outdated"), "a reading that says the peak outdated writes the row again, dim, with the word");
    PeakMark.patch(rootOf(), server(undefined));
    pin(wrap.outerHTML.includes("hidden"), "a reading that says no peak any more takes it from the row");
  }

  // the click on the button: the controller forgets, the row says so at once, a refusal is said and the row stays
  const wrapper = () => { const w = { dataset: { peakKey: "x" }, outerHTML: "OLD" }; return w; };
  const button = (id) => ({ dataset: { machinePeakForget: id }, disabled: false });
  {
    const wrap = wrapper(), asked = [], said = [];
    const btn = button("c7001");
    const ok = await PeakMark.forget(btn, { root: { querySelectorAll: (sel) => (sel === '[data-machine-bench-peak="c7001"]' ? [wrap] : []) },
      forgetPeak: async (id) => { asked.push([id, btn.disabled]); return PeakMark.forgotten(measured()); }, notify: (m) => said.push(m) });
    eq([ok, asked, said], [true, [["c7001", true]], []], "the press asks the controller for that cell, with no window before it, and the button is held while it is asked");
    pin(wrap.outerHTML.includes("data-machine-bench-peak=\"c7001\"") && !wrap.outerHTML.includes("peak 22.1"), "the peak is gone from the row at once, not at the next reading");
    pin(wrap.outerHTML.includes("unknown"), "an engine with no rule of its own says its consumption is unknown after it");
  }
  {
    const wrap = wrapper(), said = [], btn = button("c7001");
    const ok = await PeakMark.forget(btn, { root: { querySelectorAll: () => [wrap] }, forgetPeak: async () => { throw new Error("no such cell"); }, notify: (m) => said.push(m) });
    eq([ok, said, wrap.outerHTML, btn.disabled], [false, ["no such cell"], "OLD", false], "negative: a refusal is said in the controller's words, the row stays as it was and the button is free again");
  }
  eq(await PeakMark.forget({ dataset: {} }, { forgetPeak: async () => { throw new Error("must not be asked"); } }), false, "a button that names no cell asks nothing");

  const { MachineDrag } = await import(pathToFileURL(process.env.JS_ROOT + "/machine-plan.js").href);
  eq(MachineDrag.taken({ closest: (sel) => (sel === "[data-machine-own]" ? {} : sel === MachineDrag.MOVABLE ? { row: true } : null) }), null,
     "the button is in an element of the row's own: a press on it is no press on the row, which would choose the cell");
  // the click is heard on the document, once, and it chooses no row: the machine's own listener is not asked
  const heard = {};
  const doc = { addEventListener: (type, fn) => { heard[type] = fn; }, querySelectorAll: () => [] };
  const forgot = [];
  PeakMark.bind(doc, { forgetPeak: async (id) => { forgot.push(id); return null; }, notify: () => {} });
  const target = { closest: (sel) => (sel === "[data-machine-peak-forget]" ? button("c7001") : null) };
  let prevented = false;
  heard.click({ target, preventDefault: () => { prevented = true; } });
  await Promise.resolve();
  eq([forgot, prevented], [["c7001"], true], "a press on «Forget peak» forgets that cell's peak and nothing else");
  prevented = false;
  heard.click({ target: { closest: () => null }, preventDefault: () => { prevented = true; } });
  eq([forgot, prevented], [["c7001"], false], "negative: a press elsewhere is not heard, and not held back");
}

for (const why of pass) console.log("  ok  " + why);
console.log(`js peak-mark OK: ${pass.length} pins — the states, the scales, the warning, the row`);
'''


def main():
    node = find_node()
    if not node:
        raise SystemExit("node required")
    probe = ROOT / "scripts" / ".probe_peak_mark.tmp.mjs"
    probe.write_text(PROBE)
    try:
        result = subprocess.run(node_args(node, probe), cwd=ROOT,
                                env={**os.environ, "JS_ROOT": str(ROOT / "static/js"), "LANG": "en_US.UTF-8", "LC_ALL": "en_US.UTF-8", "TZ": "UTC"},
                                capture_output=True, text=True, timeout=60)
        print(result.stdout, end="")
        print(result.stderr, end="", file=sys.stderr)
    finally:
        probe.unlink(missing_ok=True)
    raise SystemExit(result.returncode)


if __name__ == "__main__":
    main()
