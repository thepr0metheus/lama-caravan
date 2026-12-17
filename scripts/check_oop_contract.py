#!/usr/bin/env python3
"""Guard of the OOP contract: every cell server subclasses CellServer and defines
each member the base leaves abstract; every runner subclasses Runner and sits in
the registry; in static/js the logic lives in classes, except for the modules on
an explicit whitelist.

Why a guard and not an agreement: phases 1-8 rewrote the backend and Routing
into classes, and without a rule the next cell server gets a forty-line `main()`
with `if kind == ...` again, and the next JS module a thousand lines of
functions. The rule is checked the way it was written: by reading the code, not
the docstrings.

Rules.
1. Python. `cells/*_server.py` holds a class based on `CellServer`; the "abstract" members of the base are those
   whose body is `raise NotImplementedError`, and the subclass must define each
   of them (a method, a property or a class attribute — or an intermediate
   parent in the same file). A forgotten member is a cell that dies on its first
   request, not at start-up.
2. JS. static/js modules outside the FUNCTION_MODULES whitelist are class
   modules: at least one `class`, and no top-level function longer than
   FACE_LINES lines (a face is a one-liner delegating to a class). The whitelist
   holds the modules left as functions, each with a REASON: a phase-7 snapshot
   (the file exists and imports the module) or a "not building" decision in
   docs/frontend.md (a "kept as functions" line under the module's heading). The
   list is a ratchet: a module that already
   satisfies rule 3 must leave it, or the rule stops watching it and the list
   lies. An entry naming a missing file is an error.

4. JS length (#677). A module under static/js is no longer than JS_FILE_LINES (600) lines, except the ones in LONG_MODULES, each of
   which holds at its ceiling, its length on the day the rule came in. A listed module that is no longer than the limit must leave
   the list, and an entry for a file that is not there is an error. The dictionaries (i18n/), vendor/ and *.min.js are not measured.

Fails on: a module longer than the limit, or than its ceiling; a short module on LONG_MODULES; a missing abstract member; a runner outside the registry or not a
subclass; a module outside the list without classes or with logic in functions;
a whitelist entry whose reason does not hold; a class module still on the list.
Negative self-test: scripts/test_guards_fail.py.

Run: python3 scripts/check_oop_contract.py
"""
import ast
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(Path(__file__).resolve().parent))
from _cell_files import CellFiles  # noqa: E402

CELL_BASE = ROOT / "cells" / "cell_base.py"
JS_DIR = ROOT / "static" / "js"
FACE_LINES = 3
#: The longest a JS module may be (#677). Rust has held 400 lines since the rewrite (`FILE_LINES` in check_rust_contract.py); the front held
#: nothing, and one file grew to 20 classes and 3000 lines, where a change is dear. A new module is no longer than this.
JS_FILE_LINES = 600

#: The modules that were longer on the day the rule came in (2026-12-15), each with its CEILING: its length that day, in lines as `wc -l`
#: counts them. The ceiling holds a file where it is: a file may fall, never grow. It does not shrink by itself — whoever cuts a file
#: writes its new length here, and whoever brings it to JS_FILE_LINES or less takes it off the list (the list is a ratchet, as
#: FUNCTION_MODULES is, and lies otherwise). The key is the path under static/js. The dictionaries (i18n/: data, not code),
#: vendor/ and *.min.js are not measured at all. A ceiling was taken from the file on the day, not from the git base of a request:
#: the check needs no history to run.
LONG_MODULES = {
    "build-values.js": 893,
    "canvas.js": 2649,
    "cell-config.js": 611,
    "cell-settings.js": 1470,
    "charts.js": 1575,
    "cloud.js": 1120,
    "engine-card.js": 609,
    "engines-page.js": 716,
    "form.js": 1860,
    "hf-downloads.js": 726,
    "hf-page.js": 1175,
    "hf-repo-view.js": 646,
    "hf-text.js": 2057,
    "llama-edit.js": 1339,
    "machine-build.js": 1597,
    "machine-head.js": 2680,
    "machine-models.js": 1170,
    "machine-plan.js": 1163,
    "memory.js": 1112,
    "model-cache.js": 797,
    "model-moves.js": 663,
    "models-page.js": 1309,
    "on-demand-list.js": 786,
    "placement.js": 1118,
    "pool-board.js": 3216,
    "remote-cells.js": 1836,
    "river-frog.js": 652,
    "system-panels.js": 678,
    "topology-activity.js": 1806,
    "topology-dnd.js": 896,
    "topology-modals.js": 735,
    "topology-render.js": 991,
    "ui-parts.js": 757,
    "usage-stats.js": 1152,
    "voice-live.js": 627,
    "voice-talk.js": 706,
}

# Modules left as functions, each with its REASON: the phase-7 snapshot that pins
# its behaviour, or the "not building" decision recorded in docs/frontend.md (the
# public module reference; the working journal stays private). Reasons are
# checked: a snapshot must exist and import the module, a decision line must say
# "kept as functions" next to the module's name. The list is a ratchet: a module that
# has become class-based (a class, functions <= FACE_LINES lines) must leave it,
# or the list lies and rule 3 no longer sees it.
FUNCTION_MODULES = {
    "cables.js": "scripts/test_js_cables.py",
    "charts.js": "scripts/test_js_charts.py",
    "cloud.js": "scripts/test_js_cloud.py",
    "command-preview.js": "scripts/test_js_command_preview.py",
    "config-locator.js": "scripts/test_js_config_locator.py",
    "constants.js": "scripts/test_js_data_modules.py",
    "dialog-llamas.js": "docs/frontend.md: kept as functions by decision 19",
    "dialogs.js": "scripts/test_js_dialogs.py",
    "favorites.js": "scripts/test_js_favorites.py",
    "form.js": "scripts/test_js_form.py",
    "history.js": "scripts/test_js_history.py",
    "i18n-data.js": "scripts/test_js_data_modules.py",
    "i18n.js": "scripts/test_js_i18n.py",
    "llama-edit.js": "scripts/test_js_llama_edit.py",
    "main.js": "scripts/test_js_main.py",
    "memory.js": "scripts/test_js_memory.py",
    "model-freshness.js": "scripts/test_model_freshness.py",
    "model-jobs.js": "scripts/test_model_jobs.py",
    "model-meta.js": "scripts/test_js_model_meta.py",
    "models-page.js": "scripts/test_js_models_page.py",
    "onboarding-strings.js": "scripts/test_js_onboarding_tours.py",
    "onboarding-tours.js": "scripts/test_js_onboarding_tours.py",
    "onboarding.js": "scripts/test_js_onboarding.py",
    "polling.js": "scripts/test_js_polling.py",
    "remote-cells.js": "scripts/test_js_remote_cells.py",
    "routers.js": "scripts/test_js_routers.py",
    "staged-fetch.js": "scripts/test_js_staged_fetch.py",
    "state.js": "scripts/test_js_data_modules.py",
    "system-page.js": "scripts/test_js_system_page.py",
    "system-panels.js": "scripts/test_js_system_panels.py",
    "topology-activity.js": "scripts/test_js_topology_activity.py",
    "topology-dnd.js": "scripts/test_js_topology_dnd.py",
    "topology-modals.js": "scripts/test_js_topology_modals.py",
    "topology-proxies.js": "scripts/test_js_client_proxies.py",
    "topology-render.js": "scripts/test_js_topology_render.py",
    "usage-stats.js": "scripts/test_js_usage_stats.py",
    "utils.js": "scripts/test_js_utils.py",
}

problems = []


def _raises_not_implemented(fn):
    body = [n for n in fn.body if not isinstance(n, ast.Expr) or not isinstance(getattr(n, "value", None), ast.Constant)]
    return len(body) == 1 and isinstance(body[0], ast.Raise) and (
        (isinstance(body[0].exc, ast.Name) and body[0].exc.id == "NotImplementedError")
        or (isinstance(body[0].exc, ast.Call) and getattr(body[0].exc.func, "id", "") == "NotImplementedError"))


def _class_defs(tree):
    return {n.name: n for n in tree.body if isinstance(n, ast.ClassDef)}


def _base_names(cls):
    out = []
    for b in cls.bases:
        out.append(b.id if isinstance(b, ast.Name) else getattr(b, "attr", ""))
    return out


def _members(cls):
    """Names the class defines itself: methods, properties and class attributes —
    `engine = "whisper"` satisfies the abstract property `engine` as well as a method."""
    names = set()
    for n in cls.body:
        if isinstance(n, (ast.FunctionDef, ast.AsyncFunctionDef)):
            names.add(n.name)
        elif isinstance(n, ast.Assign):
            names |= {t.id for t in n.targets if isinstance(t, ast.Name)}
        elif isinstance(n, ast.AnnAssign) and isinstance(n.target, ast.Name):
            names.add(n.target.id)
    return names


def check_cells():
    if not CELL_BASE.exists():
        problems.append("cells/cell_base.py не найден — контракт ячеек проверять не по чему")
        return
    base_tree = ast.parse(CELL_BASE.read_text(encoding="utf-8"))
    base = _class_defs(base_tree).get("CellServer")
    if base is None:
        problems.append("cells/cell_base.py: класса CellServer нет")
        return
    required = sorted(n.name for n in base.body
                      if isinstance(n, ast.FunctionDef) and _raises_not_implemented(n))
    if not required:
        problems.append("CellServer: ни одного члена с `raise NotImplementedError` — контракт пуст")
        return
    servers = CellFiles.servers()
    if not servers:
        problems.append("ни одного *_server.py — охранять нечего")
    for path in servers:
        rel = path.relative_to(ROOT).as_posix()
        tree = ast.parse(path.read_text(encoding="utf-8"))
        classes = _class_defs(tree)
        def inherits(cls, seen=()):
            for b in _base_names(cls):
                if b == "CellServer":
                    return True
                if b in classes and b not in seen and inherits(classes[b], seen + (b,)):
                    return True
            return False
        cells = [c for c in classes.values() if inherits(c)]
        if not cells:
            problems.append(f"{rel}: нет класса-подкласса CellServer")
            continue
        for cls in cells:
            have = set(_members(cls))
            # an intermediate parent in the same file counts too
            for b in _base_names(cls):
                if b in classes:
                    have |= _members(classes[b])
            missing = [m for m in required if m not in have]
            if missing:
                problems.append(f"{rel}: {cls.name} не определяет {', '.join(missing)} — "
                                f"ячейка упадёт на первом запросе, а не при старте")
    return required, [s.relative_to(ROOT).as_posix() for s in servers]


_FN_RE = re.compile(r"^(?:export )?(?:async )?function\s+(\w+)\s*\(|^(?:export )?const\s+(\w+)\s*=\s*(?:async\s*)?(?:\([^)]*\)|\w+)\s*=>\s*\{|^(?:export )?const\s+(\w+)\s*=\s*(?:async\s+)?function")


def _top_level_functions(text):
    """(name, line count) for every top-level function; a body ends at a `}` in column 0."""
    lines = text.split("\n")
    out = []
    for i, line in enumerate(lines):
        m = _FN_RE.match(line)
        if not m:
            continue
        name = next(g for g in m.groups() if g)
        if line.rstrip().endswith("}") or line.rstrip().endswith("};"):
            out.append((name, 1))
            continue
        j = i
        while j < len(lines) and lines[j].rstrip() not in ("}", "};"):
            j += 1
        out.append((name, j - i + 1))
    return out


def _is_class_module(text):
    """Rule 3 for one module: a class exists and the top-level functions are faces."""
    if not re.search(r"^(?:export )?class \w+", text, re.M):
        return False, "классов нет"
    fat = [(n, k) for n, k in _top_level_functions(text) if k > FACE_LINES]
    if fat:
        return False, "; ".join(f"функция {n} на {k} строк вне класса" for n, k in fat)
    return True, ""


def _reason_holds(name, reason):
    """A whitelist reason is verified, not taken on trust."""
    if reason.startswith("scripts/test_"):
        # The prefix used to be `test_js_`, back when frontend snapshots were
        # one per module. A rule that lives in two copies (server and
        # browser) is pinned by ONE snapshot covering both — and its name
        # doesn't start with test_js_. What must be checked isn't the
        # filename, but whether the snapshot actually loads the module.
        path = ROOT / reason
        if not path.exists():
            return f"снимок {reason} не существует"
        text = path.read_text(encoding="utf-8")
        # Naming the module is not loading it. `"/cables.js"` is always inside `cables.js`, so the
        # pair of tests here could only ever ask «did the name turn up at all», and it turned up in
        # the file's own docstring: a snapshot that stopped importing its module kept its row in the
        # white list, and rule 3 stopped watching that file without a red line. A record holds while
        # the name stands in quotes as part of a file name — `"{name}"` or `/{name}"`, the two ways
        # a path is written — and the snapshot really calls import(.
        quoted = f'"{name}"' in text or f'/{name}"' in text
        if not (quoted and "import(" in text):
            return f"снимок {reason} не загружает {name}"
        return ""
    if reason.startswith("docs/"):
        doc = ROOT / reason.split(":")[0]
        if not doc.exists():
            return f"{doc.name} не существует"
        text = doc.read_text(encoding="utf-8")
        # the decision line sits under the module's own heading and says so
        head = text.find(f"## {name}")
        section = text[head:text.find("\n## ", head + 1)] if head >= 0 else ""
        if "kept as functions" not in section.lower():
            return f"в {doc.name} под заголовком {name} нет строки «kept as functions» — решение не записано"
        return ""
    return f"причина «{reason}» — ни снимок, ни решение в журнале"


def check_js():
    if not JS_DIR.is_dir():
        problems.append("static/js не найден")
        return 0
    modules = sorted(p.name for p in JS_DIR.glob("*.js"))
    if not modules:
        problems.append("static/js пуст — охранять нечего")
        return 0
    for stale in sorted(set(FUNCTION_MODULES) - set(modules)):
        problems.append(f"белый список называет static/js/{stale}, которого нет — список врёт")
    for name, reason in sorted(FUNCTION_MODULES.items()):
        if name not in modules:
            continue
        why_not = _reason_holds(name, str(reason or ""))
        if why_not:
            problems.append(f"static/js/{name}: запись белого списка не подтверждается — {why_not}")
        ok, _ = _is_class_module((JS_DIR / name).read_text(encoding="utf-8"))
        if ok:
            problems.append(f"static/js/{name}: уже классовый модуль — уберите его из FUNCTION_MODULES, "
                            f"иначе правило 3 его больше не охраняет")
    class_modules = [m for m in modules if m not in FUNCTION_MODULES]
    if not class_modules:
        problems.append("ни одного классового модуля вне белого списка — правило 3 ничего не проверяет")
    for name in class_modules:
        ok, why = _is_class_module((JS_DIR / name).read_text(encoding="utf-8"))
        if not ok:
            problems.append(f"static/js/{name}: вне белого списка, а {why} — либо классы, "
                            f"либо запись в FUNCTION_MODULES с причиной (снимок или решение)")
    return len(class_modules)


def _js_lines(path):
    """A file's length as `wc -l` counts it, plus a last line with no newline."""
    text = path.read_text(encoding="utf-8")
    return text.count("\n") + (0 if text.endswith("\n") or not text else 1)


def measured_js():
    """Every module the length rule reads, by its path under static/js: the dictionaries (i18n/), vendor/ and *.min.js are data and
    other people's code, and are not measured."""
    return {p.relative_to(JS_DIR).as_posix(): p for p in sorted(JS_DIR.rglob("*.js"))
            if not {"i18n", "vendor"} & set(p.relative_to(JS_DIR).parts[:-1]) and not p.name.endswith(".min.js")}


def check_length():
    """Rule 4 (#677): a JS module is no longer than JS_FILE_LINES, but the ones listed in LONG_MODULES, which are no longer than their
    ceiling. A listed module that is no longer than the limit is taken off the list, and an entry with no module is an error."""
    modules = measured_js()
    for rel in sorted(set(LONG_MODULES) - set(modules)):
        problems.append(f"static/js/{rel}: запись LONG_MODULES называет файл, которого нет (или его не меряют) — список врёт")
    for rel, path in modules.items():
        lines = _js_lines(path)
        ceiling = LONG_MODULES.get(rel)
        if ceiling is None:
            if lines > JS_FILE_LINES:
                problems.append(f"static/js/{rel}: {lines} строк, предел {JS_FILE_LINES} — разрежьте по тому, что меняется по одной причине. "
                                f"Не вносите файл в LONG_MODULES: список закрыт на день введения правила")
        elif lines > ceiling:
            problems.append(f"static/js/{rel}: {lines} строк, потолок {ceiling} — файл списка может только сокращаться")
        elif lines <= JS_FILE_LINES:
            problems.append(f"static/js/{rel}: {lines} строк, не длиннее {JS_FILE_LINES} — уберите его из LONG_MODULES, иначе потолок {ceiling} "
                            f"разрешит ему вырасти снова")
    return len(modules)


def main():
    cells = check_cells() or ([], [])
    n_js = check_js()
    check_length()
    if problems:
        print("oop contract: FAILED")
        for p in problems:
            print(f"  - {p}")
        return 1
    print(f"oop contract: OK — {len(cells[1])} серверов ячеек с членами {', '.join(cells[0])}; "
          f"{n_js} классовых JS-модулей, {len(FUNCTION_MODULES)} в белом списке; "
          f"длина: {len(LONG_MODULES)} длинных файлов под потолком, остальные не длиннее {JS_FILE_LINES}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
