#!/usr/bin/env python3
"""Snapshot of static/js/poll-pace.js — the pace of one poll of the controller (issue #735).

On 2026-12-21 the controller on the NAS hung under the pages' polls: a page gave a reading up after 4 s and asked again a second
later. A pace holds one reading at a time, waits twice as long after each failure in a row, 30 s at the most, and is back at its
beat after an answer. And whether the controller answers a page that asks it several things, each at its own pace (issue #772).
The clock is the test's.

Run: python3 scripts/test_js_poll_pace.py
"""
import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from _js_pins import run  # noqa: E402

PREAMBLE = r"""
import "./_js_globals.mjs";
import { pathToFileURL } from "node:url";
const { ControllerSilence, PollPace } = await import(pathToFileURL(process.env.JS_ROOT + "/poll-pace.js").href);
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

    ("nobody_answers_and_since_when", "",
     r"""await (async () => { const pace = new PollPace(1000, clock), silence = new ControllerSilence([pace]), said = [], at = (moment) => { now = moment; said.push(silence.since); };
        const lost = () => pace.poll(fail).catch(() => {});
        at(500); await lost(); at(20499); await lost(); at(20499); at(40000); await lost(); at(40000); at(49000); await pace.poll(answer); at(60000);
        let release; const slow = pace.poll(() => new Promise((done) => { release = done; })); at(79999); at(80000); release("late"); await slow; at(85000);
        await lost(); pace.reset(); at(120000); return said; })()""",
     "[null,null,null,null,500,500,null,null,60000,null,null]",
     "вопрос через 20 с после первого тоже без ответа — отказан он или ещё в пути: никто не отвечает, и сказано, с какого вопроса; negative: вопрос был раньше, а с тех пор никто не "
     "спрашивал — о тишине не говорится; после ответа и после сброса её нет"),

    ("an_answer_to_one_question_is_the_controller's", "",
     r"""await (async () => { const [a, b] = [new PollPace(1000, clock), new PollPace(5000, clock)], silence = new ControllerSilence([a, b]), said = [];
        for (now = 1000; now <= 90000; now += 1000) { await a.poll(fail).catch(() => {}); if (now % 5000 === 0) await b.poll(now <= 45000 ? answer : fail).catch(() => {}); said.push([now, silence.since, a.misses]); }
        const told = said.filter(([, since]) => since !== null); return [told[0], told.at(-1), told.length]; })()""",
     "[[80000,45000,6],[90000,45000,6],11]",
     "страница спрашивает о двух вещах: одна 45 с без ответа, на вторую Караван отвечает — он не молчит, и о первой его не спрашивают чаще (#735); замолчал совсем — тишина считается "
     "с последнего ответа, а не с первого вопроса без него"),

    ("the_first_answer_after_a_silence_wakes_the_rest", "",
     r"""await (async () => { const back = async (length, answers) => { let asked = 0; const [a, b, c] = [1, 2, 3].map(() => new PollPace(1000, clock)); new ControllerSilence([a, b, c], { ask: () => { asked += 1; } });
          for (now = 1000; now <= length; now += 1000) for (const one of [a, b, c]) await one.poll(one === a && answers ? answer : fail).catch(() => {});
          a.wake(); await a.poll(answer); return [asked, b.due(), c.due(), b.misses]; };
        return [await back(25000), await back(10000), await back(9000), await back(25000, true)]; })()""",
     "[[1,true,true,4],[1,true,true,3],[0,false,false,3],[0,false,false,4]]",
     "10 с и дольше не отвечал никто — первый ответ зовёт остальных сразу, отказы их сосчитаны и дальше; negative: тишина была короче, или одно чтение отвечало всё время "
     "(#735: зависшее не спрашивают чаще) — остальные ждут свой срок"),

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
