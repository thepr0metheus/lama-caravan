#!/usr/bin/env python3
"""Snapshot of static/js/limit-window.js — a window of a subscription's limit in the words of the page's language (issue #772).

A Russian page read «Weekly limit осталось 40% resets 29 дек. 10:00»: the controller's own English line of the window's name was drawn as it
came, and the page wrote «resets» by itself. The name is made on the page now, from the window's length and the provider's name of an
allowance; the moment stands in the language's words. An English page reads as before.

The figures of a language are its ICU's: a space in «5 ч» is a no-break one, so the pins read any space as a plain one.

Run: python3 scripts/test_js_limit_window.py
"""
import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from _js_pins import run  # noqa: E402

PREAMBLE = r"""
import "./_js_globals.mjs";
import { pathToFileURL } from "node:url";
const load = (name) => import(pathToFileURL(`${process.env.JS_ROOT}/${name}`).href);
const { CreditWindow, LimitWindow } = await load("limit-window.js");
const { setLang } = await load("i18n.js");
// The words of `say` in each language of the page.
const each = async (say) => {
  const said = {};
  for (const code of ["en", "ru", "de", "es", "ar", "zh"]) { await setLang(code); said[code] = [].concat(say()).map((one) => one.replace(/\s/g, " ")); }
  await setLang("en");
  return said;
};
// A window as the controller gives it (cloud/subscription.rs, UsageShape::limit).
const win = (windowSeconds, label, name = "") => ({ label, name, remainingPct: 40, resetsAt: "2031-03-15T10:20:00Z", windowSeconds });
const FIVE = win(18000, "5h limit"), WEEK = win(604800, "Weekly limit");
const reset = () => {};
// Noon of a day in January 2031, by the clock of the browser.
const NOON = new Date(2031, 0, 10, 12, 0, 0), at = (day, hour, minute) => new Date(2031, 0, day, hour, minute, 30).toISOString();
"""


def said(**words):
    return json.dumps(words, ensure_ascii=False)


PINS = [
    ("a_window_is_named_in_the_pages_language", "", r"""await each(() => [LimitWindow.name(WEEK), LimitWindow.name(FIVE)])""",
     said(en=["Weekly limit", "5h limit"], ru=["Недельный лимит", "Лимит на 5 ч"], de=["Wochenlimit", "Limit für 5h"],
          es=["Límite semanal", "Límite de 5h"], ar=["الحد الأسبوعي", "حد 5 س"], zh=["每周限额", "5小时限额"]),
     "окно лимита названо на языке страницы: неделя словом, остальные длиной; английская страница читается как раньше"),

    ("a_small_meter_takes_the_length_alone", "", r"""await each(() => [LimitWindow.short(FIVE), LimitWindow.short(WEEK)])""",
     said(en=["5h", "7d"], ru=["5 ч", "7 д."], de=["5h", "7 T"], es=["5h", "7d"], ar=["5 س", "7 ي"], zh=["5小时", "7天"]),
     "на маленькой шкале — одна длина окна, короткими словами языка: полное имя там обрезалось"),

    ("the_moment_is_said_in_the_pages_language", "", r"""await each(() => LimitWindow.resets(at(29, 10, 0), NOON))""",
     said(en=["resets Jan 29 10:00 AM"], ru=["обновится 29 янв. 10:00"], de=["Reset: 29. Jan. 10:00"], es=["se restablece: 29 ene 10:00"],
          ar=["يُعاد ضبطه: 29 يناير 10:00 ص"], zh=["1月29日 10:00 重置"]),
     "когда окно обновится — словами языка страницы, а не «resets»"),

    ("another_length_is_said_as_it_is", "",
     r"""await (async () => { await setLang("ru"); const said = [900, 3600, 86400, 172800, 1209600, 2592000].map((one) => LimitWindow.name(win(one, "")).replace(/\s/g, " "));
        await setLang("en"); return said; })()""",
     json.dumps(["Лимит на 15 мин", "Лимит на 1 ч", "Лимит на 24 ч", "Лимит на 2 д.", "Лимит на 14 д.", "Лимит на 30 д."], ensure_ascii=False),
     "negative: недельным назван только лимит на семь дней; минуты не читаются как «0 ч», две недели и месяц — как «недельный»"),

    ("no_length_is_a_limit_and_no_more", "",
     r"""await (async () => { await setLang("ru"); const said = [null, undefined, 0, "", "abc"].flatMap((one) => [LimitWindow.name(win(one, "Limit")), LimitWindow.short(win(one, "Limit"))]);
        await setLang("en"); return [...new Set(said), LimitWindow.name(null), LimitWindow.name(undefined)]; })()""",
     '["Лимит","Limit","Limit"]',
     "negative: длины окна не дали — просто «Лимит», без догадки о длине"),

    ("an_allowance_goes_by_the_providers_name", "",
     r"""await (async () => { await setLang("ru"); const reserve = win(604800, "gpt-reserve · Weekly limit", "gpt-reserve"); const said = [LimitWindow.name(reserve), LimitWindow.short(reserve)];
        await setLang("en"); return [...said.map((one) => one.replace(/\s/g, " ")), LimitWindow.name(reserve)]; })()""",
     '["gpt-reserve · Недельный лимит","gpt-reserve · 7 д.","gpt-reserve · Weekly limit"]',
     "отдельный запас назван так, как его зовёт провайдер, а окно — на языке страницы"),

    ("today_is_a_time_and_another_day_has_its_day", "",
     r"""[LimitWindow.resets(at(10, 23, 30), NOON), LimitWindow.resets(at(11, 0, 0), new Date(2031, 0, 10, 23, 59, 30)), LimitWindow.moment(at(29, 10, 0), NOON)].map((one) => one.replace(/\s/g, " "))""",
     '["resets 11:30 PM","resets Jan 11 12:00 AM","Jan 29 10:00 AM"]',
     "сегодня — только время; negative: через минуту, но уже за полночью — с датой"),

    ("what_is_no_moment_stands_as_it_came", "", r"""["nonsense", ""].flatMap((one) => [LimitWindow.resets(one), LimitWindow.moment(one)])""", '["nonsense","nonsense","",""]',
     "negative: нечитаемый момент стоит как пришёл — без слова «обновится» и без выдуманной даты"),

    ("the_cabinets_windows_are_credits", "",
     r"""await each(() => [CreditWindow.name({ label: "Monthly credits", remainingPct: 99 }), CreditWindow.name({ label: "5h credits", windowSeconds: 18000 }), CreditWindow.short({ label: "Monthly credits" })])""",
     said(en=["Monthly credits", "5h credits", "Monthly credits"], ru=["Кредиты на месяц", "Кредиты на 5 ч", "Кредиты на месяц"],
          de=["Monatsguthaben", "Guthaben für 5h", "Monatsguthaben"], es=["Créditos mensuales", "Créditos de 5h", "Créditos mensuales"],
          ar=["أرصدة الشهر", "أرصدة 5 س", "أرصدة الشهر"], zh=["每月额度", "5小时额度", "每月额度"]),
     "окна кабинета — кредиты: за месяц, у которого длины нет, и за пять часов; тоже на языке страницы"),
]


if __name__ == "__main__":
    sys.exit(run("limit window", "_js_limit_window_probe.mjs", PREAMBLE, PINS))
