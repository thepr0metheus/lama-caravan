#!/usr/bin/env python3
"""Read the rendered machine page and the board monitor as element trees (#491)."""
import json
import os
import re
import subprocess
import sys
from pathlib import Path

from _js_pins import emit
from _node import find_node, node_search_paths, probe_args
from test_js_onboarding_tours import Markup

ROOT = Path(__file__).resolve().parent.parent
# A flat rule of a stylesheet: its selector and the declarations inside, innermost braces only.
RULES = re.compile(r"([^{}]+)\{([^{}]*)\}")
# The tab's box and the panel's anchor: what only `form.css` may set (#491).
LABEL_BOX = re.compile(r"^\s*(?:width|min-width|max-width|padding|padding-inline|padding-left|padding-right)\s*:", re.M)
PANEL_RIGHT = re.compile(r"^\s*right\s*:", re.M)
PROBE = r'''
import "./_js_globals.mjs";
const en = (await import("../static/js/i18n/en.js")).default;
globalThis.__stubReturns = { "i18n.t": (key) => en[key] ?? key };
const { MachineHead, MachineSide, MachineHeadLive } = await import("../static/js/machine-head.js");
const state = await import("../static/js/state.js");
state.setState({ models: [] });
const side = new MachineSide({ disk: '<button data-disk-fixture>Inspect</button>' }).html();
const machine = new MachineHead({ id: "test-machine", gpus: [], servers: [
  { cellId: "fixture-cell", phase: "running", ramBytes: 2 ** 30 },
] }, {
  side, runners: { rows: [], takes: () => ({ ok: false }) },
});
const dot = { getAttribute() { return this.label; }, setAttribute(key, value) { this.label = value; } };
const root = { querySelector: (sel) => sel === ".machine-running" ? dot : null };
const live = new MachineHeadLive();
const hidden = ["running", "stopped", "starting", "running"].map((phase) => {
  machine.node.servers[0].phase = phase;
  live.patch(root, machine);
  return dot.hidden;
});
const html = machine.html();
// Drive the same delegated listeners as main.js. Minimal DOM doubles record what a keyboard or pointer user can observe.
const changes = [], restored = [], dialog = [], crossed = [];
if (html.includes("machine-edge-builds")) {
  const { MachineDrawer } = await import("../static/js/machine-drawer.js");
  const events = {};
  const tabs = ["models", "disk", "builds"].map((id) => {
    const tab = { dataset: { tId: id }, parentElement: { querySelectorAll: () => tabs }, contains: () => false };
    const label = { setAttribute(key, v) { if (key === "aria-expanded") tab.expanded = v; },
      closest: (q) => q === MachineDrawer.TAB ? tab : q === ".edge-label" ? label : null,
      matches: (q) => q === ".edge-label", focus: () => { doc.activeElement = label; } };
    tab.querySelector = () => label;
    return tab;
  });
  const doc = { documentElement: { classList: { contains: () => false } },
    addEventListener: (name, cb) => { events[name] = cb; },
    querySelector: () => tabs.find((tab) => tab.expanded === "true") };
  MachineDrawer.bind(doc, () => false);
  const press = (target, type = "click") => {
    events[type]({ target, pointerType: "mouse", key: "Escape", preventDefault() {}, stopImmediatePropagation() {} });
    changes.push(tabs.filter((tab) => tab.expanded === "true").map((tab) => tab.dataset.tId));
  };
  const builds = tabs[2].querySelector();
  press(builds, "pointerover");
  press(builds, "pointerout");
  press(builds);
  press(builds, "pointerout");
  press(tabs[1].querySelector());
  press(builds);
  press(builds);
  press(builds);
  press(builds, "keydown");
  changes.push(doc.activeElement === builds);
  press(builds);
  // The target listener has already hidden the dialog when the click reaches the drawer.
  for (const id of ["confirmCancel", "confirmDelete"]) {
    events.click({ target: { id, closest: (q) => q === "#confirmOverlay" ? { hidden: true } : null } });
    dialog.push(tabs[2].expanded);
  }
  press({ closest: () => null });

  // A press meets two parts of a tab when the panel slides over its label, or the hand moves on: the browser says such a click of the tab itself, as it
  // says the one on the shade of a pinned panel. Where the press began tells them apart (#750).
  const shade = tabs[0], label = shade.querySelector(), inside = { closest: (q) => q === MachineDrawer.TAB ? shade : null };
  shade.closest = (q) => q === MachineDrawer.TAB ? shade : null;
  const stroke = (from, to) => { events.pointerdown?.({ target: from }); press(to); crossed.push(changes.pop()); };
  press(label, "pointerover"); changes.pop();
  for (const [from, to] of [[label, shade], [inside, shade], [shade, shade], [label, label]]) stroke(from, to);

  // A live relist and a full redraw use the same focus record. Try another group, command and candidate before the right one.
  const tab = tabs[2];
  const root = { contains: () => true, querySelectorAll: () => tabs };
  const item = (action, cell, name) => ({
    dataset: { odListPress: action, odListCell: cell, odListGroup: "group" },
    matches: () => false, closest: (q) => q === ".ui-menu" ? menu : q === MachineDrawer.TAB ? tab : null, focus: () => restored.push(name),
  });
  const toggle = { focus: () => restored.push("toggle") };
  const command = item("choose-in", undefined, "command");
  const chosen = item("move-in", "b", "candidate");
  const items = [item("choose-out", undefined, "wrong"), command, item("move-in", "a", "wrong"), chosen];
  const menu = { dataset: { tId: "group" }, querySelector: () => toggle, querySelectorAll: () => items };
  tab.querySelectorAll = (q) => q === ".ui-menu" ? [{ dataset: { tId: "other" } }, menu] : [];
  const restore = (old) => MachineDrawer.resume(root, MachineDrawer.focused(root, old));
  restore(item("choose-in"));
  restore(item("move-in", "b"));
  chosen.disabled = true;
  restore(item("move-in", "b"));
  items.pop();
  restore(item("move-in", "b"));
  const number = { ...item(), dataset: { odListFigure: "group" }, name: "sliceMinutes", value: "24", focus: () => restored.push("original") };
  const fresh = { ...number, replaceWith() {}, focus: () => restored.push("new") };
  tab.querySelectorAll = () => [fresh];
  restore(number);
}
''' + emit("{ html, hidden, changes, dialog, restored, crossed }")


class MachineEdgeTabs:
    """Checks containment and focus hooks in the markup the application produces."""

    def __init__(self):
        self.failures = []

    def check(self, condition, description):
        print(f"{'PASS' if condition else 'FAIL'} {description}")
        if not condition:
            self.failures.append(description)

    def machine(self, html):
        page = Markup(html)
        drawers = page.select("aside.edge-drawer")
        tabs = [child for drawer in drawers for child in drawer.children
                if page.fits(child, 'section.edge-tab')]
        self.check(len(drawers) == 1 and len(tabs) == 3 and len(page.select(".edge-tab button.edge-label")) == 3,
                   "/machine has one edge drawer with three keyboard-focusable tabs")
        self.check(len(page.select(".machine-grid .machine-models, .machine-grid .machine-side")) == 0,
                   "The page grid contains neither the model list nor the disk sidebar")
        self.check(len(page.select(".edge-drawer .edge-panel.wide section.machine-models")) == 1
                   and len(page.select(".edge-drawer .edge-panel.wide [data-machine-models-find]")) == 1,
                   "The wide panel contains the model list and its search input")
        self.check(len(page.select(".edge-drawer .edge-panel aside.machine-side [data-disk-fixture]")) == 1,
                   "The disk panel contains the original sidebar and its controls")
        self.check([tab.attrs.get("data-t-id") for tab in tabs] == ["models", "disk", "builds"],
                   "Assemblies follows Models and Disk")
        self.check(len(page.select('.edge-panel[data-t-id="builds"] .machine-rack-list [data-machine-legend]')) == 1
                   and len(page.select("[data-machine-legend]")) == 1,
                   "Only the Assemblies panel contains the original assembly list")
        self.check(len(page.select('.edge-label[aria-expanded="false"]')) == 3
                   and len(page.select(".edge-panel [data-drawer-close]")) == 3,
                   "Each panel starts closed and has its own close button")
        self.check(len(page.select('#machine-edge-builds .machine-running')) == 1
                   and not page.select('#machine-edge-builds .machine-running[hidden]'),
                   "A running assembly marks the tab")
        top = page.select(".machine-grid .machine-top")
        self.check(len(top) == 1 and len(top[0].children) == 2
                   and all(page.fits(child, selector) for child, selector in
                           zip(top[0].children, (".machine-map", ".machine-build"))),
                   "Only the memory map and builder share the top grid, in their original order")

    def tab_geometry(self):
        """The owner chose the board's look for these tabs (2026-12-05, pointing at the board's `nvidia-smi` tab: «сделай как на нём»).

        The page may place the drawer — where it starts, how tall its panel gets — but not resize the tab: the label is the board's
        34 × 116 px box and the panel stands at the board's `right: 34px`. A narrower tab here is the same fact in two places.
        """
        css = (ROOT / "static" / "css" / "machine.css").read_text(encoding="utf-8")
        resized, moved = [], []
        for sel, body in ((s.strip(), b) for s, b in RULES.findall(css)):
            if sel.endswith(".edge-label"):
                resized += [d for d in LABEL_BOX.findall(body)]
            if sel.endswith(".edge-panel"):
                moved += [d for d in PANEL_RIGHT.findall(body)]
        self.check(not resized,
                   "The machine page keeps the board's tab box: it overrides no width or padding of `.edge-label`")
        # #750. The panel slides out for 150 ms from 18 px to the right, over the left half of its 34 px tab: a press there met the panel.
        above = [s for s, b in RULES.findall(css) if s.strip().splitlines()[-1] == ".machine-drawer .edge-label" and re.search(r"(^|;)\s*z-index\s*:\s*1\s*(;|$)", b)]
        self.check(len(above) == 1, "A tab lies over the panel that slides out from under it: a press on any part of it is its own")
        self.check(not moved,
                   "The machine page keeps the board's panel anchor: it overrides no `right` of `.edge-panel`")
        # #702, the owner on 2026-12-16: «Хочу, чтобы работало по старому». A panel opened under «Где что лежит» stood far from its tab,
        # the pointer left the tab on its way and the panel closed under it. Only a drag carries Assemblies below the map (#671).
        lowered = [s.strip() for s, b in RULES.findall(css)
                   if s.strip().endswith(".edge-panel") and ".machine-dragging" not in s and re.search(r"(^|;)\s*top\s*:", b)]
        self.check(not lowered, f"Every panel opens at the top of its drawer, beside its tab: no `top` moves it ({lowered})")
        drawer = (ROOT / "static" / "js" / "machine-drawer.js").read_text(encoding="utf-8")
        self.check(not re.search(r"""addEventListener\??\.?\(\s*["'](scroll|resize)["']""", drawer),
                   "An open panel stays where it opened: the drawer follows no scroll or resize of the page")

    def board(self):
        board = Markup((ROOT / "static" / "index.html").read_text(encoding="utf-8"))
        tabs = board.select('aside.edge-drawer.monitor-drawer section.edge-tab.monitor-tab[data-monitor-kind="nvidia-smi"][tabindex="0"]')
        panel = board.select(".monitor-tab .edge-panel.monitor-panel #monitorNvidia")
        interval = board.select(".monitor-tab .edge-panel.monitor-panel #monitorIntervalNvidia")
        self.check(len(tabs) == len(panel) == len(interval) == 1,
                   "The board GPU monitor retains its focusable tab, output and interval control")

    def run(self):
        node = find_node()
        if not node:
            print("machine edge tabs: SKIPPED — node not found: " + ", ".join(node_search_paths()))
            return 0
        path = ROOT / "scripts" / ".probe_machine_edge_tabs.tmp.mjs"
        path.write_text(PROBE, encoding="utf-8")
        try:
            env = {**os.environ, "JS_ROOT": str(ROOT / "static" / "js"), "JS_STUBS": "i18n"}
            probe = subprocess.run(probe_args(node, ROOT / "scripts" / "_js_harness.mjs", path),
                                   capture_output=True, text=True, check=True, env=env, timeout=90)
        finally:
            path.unlink(missing_ok=True)
        result = json.loads(probe.stdout)
        self.machine(result["html"])
        self.check(result["hidden"] == [False, True, True, False],
                   "Live updates show the dot only while an assembly runs")
        self.check(result["changes"] == [["builds"], [], ["builds"], ["builds"], ["disk"], ["builds"], [],
                                         ["builds"], [], True, ["builds"], []],
                   "Hover previews, a press pins, switches or closes, Escape restores focus, outside dismisses")
        self.check(result["crossed"] == [["models"], ["models"], [], ["models"]],
                   f"A press begun on a tab pins its panel wherever it ends, one begun in the panel leaves it, one on the shade closes it: {result['crossed']}")
        self.check(result["dialog"] == ["true", "true"],
                   "Cancel and confirm leave Assemblies pinned after the dialog hides")
        self.check(result["restored"][:4] == ["command", "candidate", "toggle", "toggle"],
                   "The exact transfer command or candidate regains focus, the toggle only if unavailable")
        self.check(result["restored"][4:] == ["original"],
                   "A redraw keeps the active numeric field itself to retain the caret")
        self.tab_geometry()
        self.board()
        print(f"Machine edge tabs: {len(self.failures)} failed")
        return int(bool(self.failures))


if __name__ == "__main__":
    sys.exit(MachineEdgeTabs().run())
