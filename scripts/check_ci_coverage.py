#!/usr/bin/env python3
"""Guard: every guard and snapshot in scripts/ actually runs in CI.

CI lists scripts by name, so a new file only gets in there by hand — and
across one session that got forgotten FOUR times in a row. A test that isn't
in the gate protects nothing: it's green on its author's machine and never
runs anywhere else, while looking like coverage.

Fails three ways: a file on disk isn't named in CI; CI names a file that
isn't on disk (renamed, and the gate kept calling the old one); and when the
list of what to guard has collapsed to nothing — then there's nothing to guard.

Run: python3 scripts/check_ci_coverage.py
"""
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
CI = ROOT / ".github" / "workflows" / "ci.yml"
# Not run on their own — called from inside another step.
EXEMPT = {
    "test_guards_fail.py",   # calls every guard itself
    "testability_names.py",  # called with --check from the tagging step
    "test_js_build_focus.py",  # needs Google Chrome: CI's images have none, so there it only prints SKIPPED (named in AGENTS.md)
    "test_js_machine_rack.py",  # Same local Chrome requirement as test_js_build_focus.
    "test_js_machine_edge_drawers.py",  # Same local Chrome requirement as test_js_build_focus (#702).
    "test_js_alias_notes_chrome.py",  # Same local Chrome requirement as test_js_build_focus (#692): the keys of the build form's list and the pictures.
    "test_js_hf_page_chrome.py",  # Same local Chrome requirement as test_js_build_focus (#745, #727, #787): the words of the left column of /hf and the files of a repository, measured.
    "test_js_page_chat_chrome.py",  # Same local Chrome requirement as test_js_build_focus (#746): the talk with a model of a group, seen and pressed.
    "test_js_models_heads_chrome.py",  # Same local Chrome requirement as test_js_build_focus (#725): the heads over the list of /models, measured.
    "test_js_model_card_chrome.py",  # Same local Chrome requirement as test_js_build_focus (#747): the Model step of a machine's page.
    "test_js_engine_step_chrome.py",  # Same local Chrome requirement as test_js_build_focus (#748): the «Engine ID» step of a machine's page.
    "test_js_quant_step_chrome.py",  # Same local Chrome requirement as test_js_build_focus (#749): the «Quant» step of a machine's page.
    "test_js_place_step_chrome.py",  # Same local Chrome requirement as test_js_build_focus (#753): the «Place» step of a machine's page.
    "test_js_settings_bar_chrome.py",  # Same local Chrome requirement as test_js_build_focus (#652): the bar of a build's settings, where it stands.
    "test_js_settings_step_chrome.py",  # Same local Chrome requirement as test_js_build_focus (#752): the «Settings» step of a machine's page.
    "test_js_engine_moves_chrome.py",  # Same local Chrome requirement as test_js_build_focus (#760): the strip over the engine IDs and its two windows, seen and pressed.
    "test_js_engine_rows_chrome.py",  # Same local Chrome requirement as test_js_build_focus (#760): the table of the engine IDs, its opened rows and the notes under the mouse.
    "test_js_nomination_unidentified_chrome.py",  # Same local Chrome requirement as test_js_build_focus (#783): the models nobody has identified yet.
    "test_js_nominations_chrome.py",  # A real Chrome, four widths and six languages on /benchmarks (#777).
    "test_js_nomination_parts_chrome.py",  # Same local Chrome requirement as test_js_build_focus (#784): the parts of an opened nomination, where it stands on the screen.
    "test_js_nomination_check_chrome.py",  # Same local Chrome requirement as test_js_build_focus (#784): the bar of a check of the models and its window, seen and pressed.
    "test_js_nomination_emoji_chrome.py",  # Same local Chrome requirement as test_js_build_focus (#792): the emoji of a nomination and its choice, seen and pressed.
    "test_js_build_emoji_chrome.py",  # Same local Chrome requirement as test_js_build_focus (#792): the emoji of the winners in the drawer of builds, seen and pressed.
    "test_js_nomination_judges_chrome.py",  # Same local Chrome requirement as test_js_build_focus (#779): the judges of a nomination and their windows, seen and pressed.
    "test_js_routing_chrome.py",  # Same local Chrome requirement as test_js_build_focus (#754): Routing's tiles, rows and panel, seen and pressed.
    "test_js_step_carry_chrome.py",  # Same local Chrome requirement as test_js_build_focus (#764): Routing's rows and cards carried by a quick hand.
    "test_js_system_page_chrome.py",  # Same local Chrome requirement as test_js_build_focus (#768): the seven rows of /system and its windows, seen and pressed.
    "test_js_run_strip_chrome.py",  # Same local Chrome requirement as test_js_build_focus (#737): the strip of the last day, seen and pressed.
    "test_js_board_widths_chrome.py",  # Same local Chrome requirement as test_js_build_focus (#787): the three columns of the main board at every width of the window.
    "test_js_launch_switches_chrome.py",  # Same local Chrome requirement as test_js_build_focus (#753): «Lock assembly» and «Power» of a machine's page, seen and pressed.
    "test_js_clients_chrome.py",  # Same local Chrome requirement as test_js_build_focus (#786): the clients of the main board and the window of a key, seen and pressed.
}

problems = []

if not CI.exists():
    print("ci coverage: FAILED\n  - .github/workflows/ci.yml не найден — охранять нечего")
    sys.exit(1)

ci_text = CI.read_text(encoding="utf-8")
named = set(re.findall(r"scripts/((?:test|check|testability)_[A-Za-z0-9_]+\.py)", ci_text))
on_disk = {p.name for p in ROOT.glob("scripts/*.py")
           if p.name.startswith(("test_", "check_", "testability_"))}

missing = sorted((on_disk - named) - EXEMPT)
stale = sorted(named - on_disk)

for name in missing:
    problems.append(f"scripts/{name} есть на диске, но CI его не запускает")
for name in stale:
    problems.append(f"CI зовёт scripts/{name}, которого на диске нет")
# This guard used to count ANY name mentioned in ci.yml — including one
# written into a second `run:` of the same step. YAML doesn't tolerate two
# identical keys in one mapping: the step is either invalid, or executes
# exactly one of them — while the guard kept printing green the whole time,
# because it was searching for a substring. The exact same workaround found
# twice before in other guards: satisfied by a MENTION, not by execution. So
# a step's keys are now counted.
step_re = re.compile(r"^(\s*)-\s+(\w[\w-]*):")
key_re = re.compile(r"^(\s*)([A-Za-z_][\w-]*):")
steps_with_run = 0
cur_indent = None
cur_name = ""
cur_keys = {}

def _close_step():
    global steps_with_run
    if cur_keys.get("run"):
        steps_with_run += 1
    for key, count in cur_keys.items():
        if count > 1:
            problems.append(f"ci.yml, шаг «{cur_name or '?'}»: ключ `{key}:` назван {count} раза — "
                            "YAML оставит один, второй не выполнится никогда")

for line in ci_text.splitlines():
    if not line.strip() or line.lstrip().startswith("#"):
        continue
    m = step_re.match(line)
    if m:
        if cur_indent is not None:
            _close_step()
        cur_indent = len(m.group(1)) + 2
        cur_name = line.split(":", 1)[1].strip()
        cur_keys = {m.group(2): 1}
        continue
    if cur_indent is None:
        continue
    k = key_re.match(line)
    if not k:
        continue
    indent = len(k.group(1))
    if indent < cur_indent:          # left the step — what follows isn't its keys anymore
        _close_step()
        cur_indent = None
        cur_keys = {}
        continue
    if indent == cur_indent:
        cur_keys[k.group(2)] = cur_keys.get(k.group(2), 0) + 1
if cur_indent is not None:
    _close_step()

# What's counted isn't "steps" but steps WITH `run:` — otherwise the
# staleness signal stays silent exactly where it matters: the first version
# counted any line shaped like `- word:` as a step, and renaming a step's key
# never troubled it.
if steps_with_run < 5:
    problems.append(f"в ci.yml нашлось всего {steps_with_run} шагов с `run:` — разбор шагов "
                    "сломался, дубли ключей больше не ищутся")

if len(on_disk) < 20:
    problems.append(f"найдено всего {len(on_disk)} скриптов в scripts/ — гвард смотрит не туда")
if len(named) < 20:
    problems.append(f"в ci.yml названо всего {len(named)} скриптов — разбор списка сломался")

if problems:
    print("ci coverage: FAILED")
    for p in problems:
        print("  - " + p)
    sys.exit(1)
print(f"ci coverage OK: {len(on_disk)} скриптов — все названы в CI и подхватываются глобом деплоя "
      f"({len(EXEMPT)} вызываются изнутри других)")
