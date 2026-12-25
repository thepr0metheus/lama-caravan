#!/usr/bin/env python3
"""Snapshot of static/js/poll-pace.js — the pace of one poll of the controller (issue #735).

On 2026-12-21 the controller on the NAS hung under the pages' polls: a page gave a reading up after 4 s and asked again a second
later. A pace holds one reading at a time, waits twice as long after each failure in a row, 30 s at the most, and is back at its
beat after an answer. The clock is the test's.

Run: python3 scripts/test_js_poll_pace.py
"""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from _js_pins import run  # noqa: E402

PREAMBLE = r"""
import "./_js_globals.mjs";
import { pathToFileURL } from "node:url";
const { PollPace } = await import(pathToFileURL(process.env.JS_ROOT + "/poll-pace.js").href);
let now = 0;
const clock = { now: () => now };
const fail = async () => { throw new Error("busy"); };
const answer = async () => "answer";
const reset = () => { now = 0; };
// A pace's failures in a row, each one once its wait is over; the waits after them.
const waits = async (pace, count) => {
  const seen = [];
  for (let i = 0; i < count; i++) {
    now = pace.resumeAt;
    await pace.poll(fail).catch(() => {});
    seen.push(pace.delay());
  }
  return seen;
};
"""

PINS = [
    ("the_wait_doubles_to_thirty_seconds", "",
     r"""await waits(new PollPace(1000, clock), 7)""",
     "[2000,4000,8000,16000,30000,30000,30000]",
     "после отказов подряд ожидание 1 → 2 → 4 → 8 → 16 → 30 с и дальше не растёт"),

    ("an_answer_brings_the_beat_back", "",
     r"""await (async () => { const pace = new PollPace(1500, clock); const failed = await waits(pace, 3); now = pace.resumeAt;
        const got = await pace.poll(answer); return [failed, got, pace.delay(), pace.misses, pace.due()]; })()""",
     '[[3000,6000,12000],"answer",1500,0,true]',
     "ответ возвращает свой такт (1,5 с) и сразу разрешает следующее чтение; чтение отдаёт ответ"),

    ("no_reading_before_the_wait_is_over", "",
     r"""await (async () => { const pace = new PollPace(1000, clock); let reads = 0; const read = async () => { reads++; throw new Error("busy"); };
        await pace.poll(read).catch(() => {}); now += 1999; const early = await pace.poll(read); now += 1; await pace.poll(read).catch(() => {});
        return [reads, early === PollPace.SKIPPED]; })()""",
     "[2,true]",
     "negative: до конца ожидания чтения нет (SKIPPED), после — есть"),

    ("one_reading_on_its_way", "",
     r"""await (async () => { const pace = new PollPace(1000, clock); let release; let reads = 0;
        const slow = () => { reads++; return new Promise((done) => { release = done; }); };
        const first = pace.poll(slow); const second = await pace.poll(slow); const busy = pace.due(); release("late"); const got = await first;
        return [reads, second === PollPace.SKIPPED, busy, got, pace.due()]; })()""",
     '[1,true,false,"late",true]',
     "negative: пока чтение в пути, второе не выходит; после ответа можно снова"),

    ("a_failure_is_thrown_on_and_frees_the_reading", "",
     r"""await (async () => { const pace = new PollPace(1000, clock); let said = ""; try { await pace.poll(fail); } catch (err) { said = err.message; }
        return [said, pace.inflight, pace.misses]; })()""",
     '["busy",false,1]',
     "отказ уходит к вызывающему (он говорит о нём на странице), чтение не остаётся занятым, отказ сосчитан"),

    ("a_long_beat_is_its_own_most", "",
     r"""await waits(new PollPace(60000, clock), 2)""",
     "[60000,60000]",
     "такт длиннее 30 с не укорачивается: потолок — сам такт"),

    ("reset_is_the_start", "",
     r"""await (async () => { const pace = new PollPace(1000, clock); await waits(pace, 3); pace.reset(); return [pace.misses, pace.delay(), pace.due()]; })()""",
     "[0,1000,true]",
     "сброс — как при открытии страницы: такт и никакой паузы"),

    ("reset_keeps_the_reading_on_its_way", "",
     r"""await (async () => { const pace = new PollPace(1000, clock); let land; const first = pace.poll(() => new Promise((done) => { land = done; }));
        await waits(new PollPace(1000, clock), 1); pace.reset(); const second = await pace.poll(answer); const busy = pace.due(); land("late"); return [second === PollPace.SKIPPED, busy, await first, pace.due()]; })()""",
     '[true,false,"late",true]',
     "negative: сброс не забывает чтение, которое ещё в пути: второе рядом с ним не выходит, пока первое не кончилось (#772)"),
]


if __name__ == "__main__":
    sys.exit(run("js poll-pace", ".probe_js_poll_pace.tmp.mjs", PREAMBLE, PINS))
