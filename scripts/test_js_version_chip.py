#!/usr/bin/env python3
"""static/js/version-chip.js — the chip beside the caravan's name in the bar of a page: the version whole, and the build in its hover (issue #89)."""
import json
import sys

from _js_pins import run


def said(value):
    return json.dumps(value, ensure_ascii=False)


PREAMBLE = r"""
import "./_js_globals.mjs";
import { pathToFileURL } from "node:url";
const at = (name) => pathToFileURL(process.env.JS_ROOT + name).href;
const st = await import(at("/state.js"));
const { VersionChip } = await import(at("/version-chip.js"));
const { t } = await import(at("/i18n.js"));
const { Page } = await import("./_js_dom.mjs");
const drawn = (over) => {
  const el = new Page('<span id="projectGitBranch" class="project-git-branch">branch n/a</span>').getElementById("projectGitBranch");
  st.setState({ ...st.state, appVersion: "", projectGit: null, ...over });
  VersionChip.show(el);
  return [el.textContent, el.title, el.classList.contains("dirty"), el.dataset.fromState];
};
const reset = () => {};
"""

PINS = [
    ("image", "", "(() => { const [text, title, dirty, from] = drawn({ appVersion: '1.3.458', projectGit: { branch: '', baked: true, head: '018d9695', dirtyCount: 3, ok: true } });"
     " return [text, title === 'v1.3.458 · 018d9695\\n' + t('gitBakedTitle', { head: '018d9695' }), dirty, from]; })()",
     said(["v1.3.458", True, False, "1"]), "образ: в чипе версия целиком, а коммит (тот, что в /healthz) в подсказке вместе с объяснением; у образа нет изменённых файлов"),
    ("checkout", "", "drawn({ appVersion: '1.3.200', projectGit: { branch: 'main', head: 'abc', dirtyCount: 2 } })",
     said(["v1.3.200", "v1.3.200 · git: main +2\nProject branch main @ abc, 2 dirty files", True, "1"]), "копия git: ветка и счётчик изменённых файлов — в подсказке, чип помечен"),
    ("one-file", "", "drawn({ appVersion: '1.3.200', projectGit: { branch: 'main', dirtyCount: 1 } })[1].endsWith('main, 1 dirty file')", said(True), "один изменённый файл назван одним"),
    ("no-version", "", "drawn({ projectGit: { ok: false, error: 'no git' } })", said(["git: n/a", "Project git branch unavailable: no git", False, "1"]), "версии нет: чип говорит сборку, причина в подсказке"),
    ("no-state", "", "drawn({})", said(["git: n/a", "Project branch n/a", False, "1"]), "о сборке не сказано ничего"),
    ("no-chip", "", "VersionChip.show(null) === undefined", said(True), "у страницы нет чипа: ничего не рисуется"),
]

if __name__ == "__main__":
    sys.exit(run("js version-chip", ".probe_js_version_chip.tmp.mjs", PREAMBLE, PINS))
