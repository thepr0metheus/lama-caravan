#!/usr/bin/env python3
"""The keyboard stays in the settings of a new build while the page is written under it (issues #682, #752; #33 was the same loss once).

Every key typed into a setting of a new build (static/js/launch-settings.js) goes `edit → changed → patch`: what the launch says is written in place
(static/js/machine-models.js `patchBuild`), and the answer of the controller, which comes a moment later, writes the step once more
(`LaunchSettingsPanel.paint`). The board's own reading draws the machine's lane whole (`MachinePanes.replace`, static/js/machine-head.js). None of them
may take the field, its caret or the figure just typed from under the hand: in #682 three keys gave one figure, «3», and the focus stayed on BODY.

A document made up by a test cannot see this: nothing in it throws a focused node out when its parent is replaced. So this test runs in a
real Chrome (headless, its own temporary profile), over the real modules and stylesheets of this tree, and presses real keys
(Input.dispatchKeyEvent). The page's own `renderTopology` pulls the whole application, so the stand-in page here draws the one lane the way it
does — `MachinePanes.replace(lane, html)` and then `MACHINE_BUILD.mounted(document)` — and everything else on the route is the page's own code.

Pinned, each by the value read from the browser:
  * click in the field, keys 3, 4, 5: the field holds «345» and is the active element after each key; Backspace: «34», still active; the page is not drawn
    whole for any of them, and the very same field stands on it all the while;
  * the controller is asked for the command once, a moment after the last key; its answer is written under the caret, which stays where it was;
  * a drawing that is no key's — the board's poll — while the keyboard is in the field: the field is active again, with its caret where it was,
    the controller is asked for nothing, and the next key lands there;
  * «Clear the pick» (issue #694) pressed by a key: the set is let go, the press is shut, and the keyboard stays with the settings;
  * the press «Trust model code» in the warning beside a placed card (issue #703): Tab reaches it from the path, a poll's redraw leaves the
    keyboard on it, and pressed — it is gone with its warning — it leaves the keyboard on the path's node the stage shows, through the next redraw too.

Needs Google Chrome (or Chromium): without one it prints «SKIPPED: Chrome not found» and ends with 0. CI's images have none, so it is not
named in .github/workflows/ci.yml (scripts/check_ci_coverage.py EXEMPT); it runs where Chrome stands, and AGENTS.md names it.

Run: python3 scripts/test_js_build_focus.py
"""
import http.server
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import threading
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent

#: The page: the page's own builder (MACHINE_BUILD, the one `MachinePanes.resume` asks) over made-up data, the lane drawn as the board draws it. No network: the contract files come from this tree.
HARNESS = r"""<!doctype html><html data-theme="dark"><head><meta charset="utf-8">%LINKS%</head><body><div id="topologyLlamaServers"></div>
<script type="module">
const R = "/static/js/";
const { BOARD_VIEW } = await import(R + "board-view.js");
BOARD_VIEW.mark();
const { MACHINE_BUILD: b } = await import(R + "machine-build.js");
const { MachinePanes } = await import(R + "machine-head.js");
const { MachineModels } = await import(R + "machine-models.js");
const bvm = await import(R + "build-values.js");
const BV = await (await fetch("/contract/build_values.json")).json();
const CTL = await (await fetch("/contract/controller.json")).json();
bvm.AliasCatalogReader.PAGE.data = { groups: BV.groups, aliases: BV.aliases, unread: 0,
  roles: BV.aliases.filter(a => a.role).map(a => ({ id: a.role, holder: a.id })),
  engineIds: BV.engineIds.map(r => ({ ...r, fromCommands: ["E1", "E2"].includes(r.number) })) };
const fieldsOf = (id) => CTL.runners.find(r => r.id === id).roleFields;
const rows = [{ id: "llama-server", llamaConfig: true, roleFields: fieldsOf("llama-server") }, { id: "vllm", roleFields: fieldsOf("vllm") }, { id: "strata" }];
b.read = "read"; b.warnings = {};
b.sets = [{ id: "s-test", name: "Portable", source: "owner", values: { context: 8192, temperature: .6 } }];
b.notes = () => ({ texts: { Model: "x" }, unread: false });
const lineOf = (name, row) => {
  const built = [MachineModels.build({ ...row, sizeGb: 8 })];
  return { name, builds: built, files: built.map(x => x.file), sizes: built.map(x => x.gb), launches: [], window: { hi: 131072 } };
};
let line = lineOf("Model", { path: "Model/a/Q4/model.gguf" });
const ctx = { runners: { rows, gate: () => ({ ok: true }) }, canStart: true, where: "GPU 0" };
const lane = document.getElementById("topologyLlamaServers");
// What the controller is asked for: the command of the window typed so far. Its answer is a moment on its way.
const asked = [];
const command = (config, values) => new Promise((said) => { asked.push(values.context); const words = ["--ctx-size", String(values.context)];
  setTimeout(() => said({ ok: true, basis: "values", tokens: ["llama-server", ...words], sources: ["service", "alias", "alias"], aliases: [null, "context", "context"], command: ["llama-server", ...words].join(" ") }), 60); });
// What renderTopology does with the lane (static/js/topology-render.js): the lane drawn whole, then the builder told the page is drawn.
let drawn = 0, patched = 0;
const block = () => b.html(line, BOARD_VIEW.machine, ctx);
const draw = () => { drawn += 1; MachinePanes.replace(lane, `<div class="machine">${block()}</div>`); b.mounted(document); };
// And what the page's patch does with the block (machine-head.js, `patchMachinePage`): the parts that changed are written where they stand.
const patch = () => { patched += 1; MachineModels.prototype.patchBuild.call({ build: b, map: { plan: null }, buildRailHtml: block }, lane, () => {}); };
b.bind(document, { redraw: draw, patch, config: async (launch) => ({ config: { ...launch.config }, values: { ...launch.values }, unplaced: [] }), aliases: async () => null, preview: command });
block();
// The engine step picks an engine ID (issue #720): E1, llama-server's in the contract's engine IDs.
b.pick("engine", "E1"); b.pick("quant", line.files[0]); b.pick("params", "set:s-test");
b.step = "params";
draw();
const field = () => document.querySelector('[data-launch-value="context"]');
window.__poll = draw;
window.__counts = () => ({ asked: asked.length, last: String(asked.at(-1) ?? ""), drawn, patched });
let first = null;
window.__state = () => {
  const a = document.activeElement, f = field();
  return { active: a === f && !!f, same: !!first && f === first, tag: a?.tagName, value: f?.value, start: f?.selectionStart, end: f?.selectionEnd };
};
window.__line = () => document.querySelector('[data-launch-field="context"] .sr-line')?.textContent.trim();
window.__press = () => { const a = document.activeElement; return [a?.dataset?.t || a?.tagName, !!a?.closest?.("[data-launch-settings]"), b.picked.params]; };
window.__focus = () => { first = field(); first.focus(); first.select(); };
window.__caret = (n) => { field().setSelectionRange(n, n); };
// Issue #703: a model that brings its own Python code, locked, its card on GPU 0, its trust missing. What holds the keyboard is said by the hook
// of a press or by the node's step.
window.__untrusted = () => {
  line = lineOf("Coder", { path: "Coder/a/AWQ", customCode: true });
  b.html(line, BOARD_VIEW.machine, ctx);
  b.pick("engine", "E2"); b.pick("quant", line.files[0]); b.fix();
  b.plan.set("new", { how: "card", fields: { ENV: "CUDA_VISIBLE_DEVICES=0" } }, { target: "0" });
  draw();
  document.querySelector('[data-build-nodes] [data-build-step="place"]').focus();
};
window.__trust = () => {
  const a = document.activeElement;
  return { held: a?.dataset?.buildStep || a?.dataset?.t || a?.tagName, offered: document.querySelectorAll("[data-build-trust]").length,
           on: b.launch()?.values?.["trust-model-code"] === true, fixed: b.assembly.fixed, on_card: b.plan.destination };
};
window.__ready = true;
</script></body></html>
"""


class Quiet(http.server.SimpleHTTPRequestHandler):
    """Serves this tree and the page above; nothing else of the machine, and no log."""

    ROUTES = ("/__harness__.html",)

    def translate_path(self, path):
        name = path.split("?")[0]
        if name in self.ROUTES:
            return str(self.server.harness)
        target = (ROOT / name.lstrip("/")).resolve()
        return str(target) if ROOT in target.parents else str(ROOT / "__missing__")

    def log_message(self, *args):
        pass


class BoardPage(Quiet):
    """BoardView reads the route once, when the first module imports it (#706)."""

    MACHINE = "/machine"
    ROUTES = ("/", MACHINE)

    @staticmethod
    def links():
        """The stylesheets of the page, as static/index.html links them."""
        return "".join(re.findall(r'<link rel="stylesheet"[^>]*>', (ROOT / "static/index.html").read_text(encoding="utf-8"))).replace('href="/css/', 'href="/static/css/')

    @classmethod
    def machine_url(cls, server):
        return f"http://127.0.0.1:{server.server_port}{cls.MACHINE}?host=box"


class Chrome:
    """One headless Chrome with its own temporary profile, spoken to over the DevTools pipe (no package, no port)."""

    PLACES = ("/Applications/Google Chrome.app/Contents/MacOS/Google Chrome", "/Applications/Chromium.app/Contents/MacOS/Chromium")
    NAMES = ("google-chrome", "google-chrome-stable", "chromium", "chromium-browser", "chrome")

    @classmethod
    def find(cls):
        said = os.environ.get("CHROME")
        if said and Path(said).exists():
            return said
        return next((p for p in cls.PLACES if Path(p).exists()), None) or next(filter(None, map(shutil.which, cls.NAMES)), None)

    def __init__(self, binary):
        self.profile = tempfile.mkdtemp(prefix="caravan-focus-profile-")
        to_chrome, self.commands = os.pipe()
        self.answers, from_chrome = os.pipe()

        def hand_over():
            os.dup2(to_chrome, 3)
            os.dup2(from_chrome, 4)
            # A pipe that has its number already is not copied, and Python shuts what it opened in the program it starts.
            os.set_inheritable(3, True)
            os.set_inheritable(4, True)
        self.process = subprocess.Popen(
            [binary, "--headless=new", "--remote-debugging-pipe", f"--user-data-dir={self.profile}", "--no-first-run", "--disable-gpu",
             "--no-default-browser-check", "about:blank"],
            preexec_fn=hand_over, close_fds=False, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        os.close(to_chrome)
        os.close(from_chrome)
        self.reader = os.fdopen(self.answers, "rb", buffering=0)
        self.writer = os.fdopen(self.commands, "wb", buffering=0)
        self.buffer = b""
        self.last = 0
        self.session = None

    def call(self, method, params=None, session=True):
        self.last += 1
        message = {"id": self.last, "method": method, "params": params or {}}
        if session and self.session:
            message["sessionId"] = self.session
        self.writer.write(json.dumps(message).encode() + b"\0")
        while True:
            while b"\0" in self.buffer:
                raw, self.buffer = self.buffer.split(b"\0", 1)
                answer = json.loads(raw)
                if answer.get("id") == self.last:
                    if "error" in answer:
                        raise RuntimeError(f"{method}: {answer['error']}")
                    return answer.get("result")
            chunk = self.reader.read(65536)
            if not chunk:
                raise RuntimeError("Chrome closed the pipe")
            self.buffer += chunk

    def open(self, url):
        target = self.call("Target.createTarget", {"url": "about:blank"}, session=False)["targetId"]
        self.session = self.call("Target.attachToTarget", {"targetId": target, "flatten": True}, session=False)["sessionId"]
        self.call("Page.enable")
        self.call("Runtime.enable")
        self.call("Page.navigate", {"url": url})

    def eval(self, expression):
        answer = self.call("Runtime.evaluate", {"expression": expression, "returnByValue": True, "awaitPromise": True})
        if "exceptionDetails" in answer:
            raise RuntimeError(answer["exceptionDetails"].get("exception", {}).get("description", "script error"))
        return answer["result"].get("value")

    def key(self, key, code=0, text=None):
        """A real key: down with its text, then up (Backspace has no text). A key whose character the page lives by — Enter's carriage return
        sends a form — is told that character here: without it the browser hears a key and no character, and its own answer to the key never
        happens."""
        down = {"type": "keyDown", "key": key, "windowsVirtualKeyCode": code}
        said = text if text is not None else (key if len(key) == 1 else None)
        if said:
            down.update(text=said, unmodifiedText=said)
        self.call("Input.dispatchKeyEvent", down)
        self.call("Input.dispatchKeyEvent", {"type": "keyUp", "key": key, "windowsVirtualKeyCode": code})

    def click(self, selector):
        box = self.eval(f"(() => {{ const r = document.querySelector('{selector}').getBoundingClientRect(); return [r.left + r.width / 2, r.top + r.height / 2]; }})()")
        for kind in ("mousePressed", "mouseReleased"):
            self.call("Input.dispatchMouseEvent", {"type": kind, "x": box[0], "y": box[1], "button": "left", "clickCount": 1})

    def close(self):
        self.process.kill()
        self.process.wait()
        shutil.rmtree(self.profile, ignore_errors=True)


class BuildFocusTest:
    FIELD = '[data-launch-value="context"]'

    def __init__(self, chrome):
        self.chrome = chrome
        self.problems = []

    def state(self):
        return self.chrome.eval("window.__state()")

    def expect(self, what, got, want):
        if got != want:
            self.problems.append(f"{what}: {got!r}, expected {want!r}")

    def run(self):
        c = self.chrome
        for _ in range(150):
            if c.eval("window.__ready === true"):
                break
            time.sleep(.2)
        else:
            raise RuntimeError("the test page did not come up")
        self.expect("the builder opens on a machine", c.eval("document.documentElement.dataset.boardView"), "machine")
        c.click(self.FIELD)
        c.eval("window.__focus()")
        self.expect("the click gives the field the keyboard", self.state()["active"], True)
        typed, still = "", c.eval("window.__counts()")
        for key in "345":
            c.key(key, ord(key))
            typed += key
            got = self.state()
            self.expect(f"after key {key}: the field is the active element (it was {got['tag']})", got["active"], True)
            self.expect(f"after key {key}: the field holds what was typed", got["value"], typed)
        c.key("Backspace", 8)
        got, after = self.state(), c.eval("window.__counts()")
        self.expect("after Backspace: the field is the active element", got["active"], True)
        self.expect("after Backspace: the field holds «34»", got["value"], "34")
        self.expect("four keys: the page is never drawn whole, and what says the launch is written once a key", [after["drawn"] - still["drawn"], after["patched"] - still["patched"]], [0, 4])
        # The controller is asked a moment after the last key, once; its answer is written under the caret, which stands between the two figures.
        c.eval("window.__caret(1)")
        for _ in range(100):
            if (c.eval("window.__line()") or "").endswith("34"):
                break
            time.sleep(.05)
        got, after = self.state(), c.eval("window.__counts()")
        self.expect("the controller is asked for the command once, of the last figure", [after["asked"] - still["asked"], after["last"]], [1, "34"])
        self.expect("its words stand in the row", c.eval("window.__line()"), "--ctx-size 34")
        self.expect("the answer is written under the hand: the very same field, its figure and its caret", [got["active"], got["same"], got["value"], got["start"], got["end"]], [True, True, "34", 1, 1])
        # The board's poll draws the page again while the keyboard stands in the field, its caret between the two figures.
        c.eval("window.__poll()")
        got = self.state()
        time.sleep(.5)
        self.expect("a poll's redraw asks the controller for nothing: the launch did not change", c.eval("window.__counts()")["asked"] - after["asked"], 0)
        self.expect("a poll's redraw: the field is the active element", got["active"], True)
        self.expect("a poll's redraw: the caret stands where it stood", [got["start"], got["end"]], [1, 1])
        c.key("9", ord("9"))
        got = self.state()
        self.expect("after a poll's redraw the next key lands in the field", [got["active"], got["value"]], [True, "394"])
        clear = '[data-build-empty="params"]'
        self.expect("#694: the press that clears the pick stands with the settings", c.eval(f"!!document.querySelector('[data-launch-settings] {clear}')"), True)
        c.eval(f"document.querySelector('{clear}').focus()")
        c.key(" ", 32)
        self.expect("clearing lets the set go; the press is shut now, and the keyboard goes to the first press of the settings", c.eval("window.__press()"), ["machine-build-settings-tab", True, ""])
        self.trust()
        return self.problems

    def trust(self):
        """The one press of the warning (issue #703), by the keyboard alone."""
        c = self.chrome
        press, waits = "machine-build-trust-now", {"offered": 1, "on": False, "fixed": True, "on_card": "0"}
        c.eval("window.__untrusted()")
        self.expect("#703: a placed launch that needs the trust offers the press once", c.eval("window.__trust()"), {"held": "place", **waits})
        for _ in range(12):
            c.key("Tab", 9)
            if c.eval("window.__trust()")["held"] == press:
                break
        self.expect("#703: Tab reaches the press from the path", c.eval("window.__trust()"), {"held": press, **waits})
        c.eval("window.__poll()")
        self.expect("#703: a poll's redraw leaves the keyboard on the press", c.eval("window.__trust()"), {"held": press, **waits})
        c.key(" ", 32)
        done = {"held": "place", "offered": 0, "on": True, "fixed": True, "on_card": "0"}
        self.expect("#703: pressed, the trust is on, the place is kept and the keyboard stands on the node shown", c.eval("window.__trust()"), done)
        c.eval("window.__poll()")
        self.expect("#703: and the next redraw leaves it there", c.eval("window.__trust()"), done)


class Runner:
    def run(self):
        binary = Chrome.find()
        if not binary:
            print("SKIPPED: Chrome not found")
            return 0
        harness = Path(tempfile.mkdtemp(prefix="caravan-focus-page-")) / "page.html"
        harness.write_text(HARNESS.replace("%LINKS%", BoardPage.links()), encoding="utf-8")
        http.server.ThreadingHTTPServer.request_queue_size = 512
        server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), BoardPage)
        server.daemon_threads = True
        server.harness = harness
        threading.Thread(target=server.serve_forever, daemon=True).start()
        chrome = Chrome(binary)
        try:
            chrome.open(BoardPage.machine_url(server))
            problems = BuildFocusTest(chrome).run()
        except RuntimeError as error:
            problems = [str(error)]
        finally:
            chrome.close()
            server.shutdown()
            shutil.rmtree(harness.parent, ignore_errors=True)
        if problems:
            print("build focus FAILED:\n  - " + "\n  - ".join(problems))
            return 1
        print("build focus OK: keys 3, 4, 5 give «345» and Backspace «34» with the keyboard in the field; the controller's answer and a poll's redraw keep the "
              "keyboard and the caret there; «Trust model code» is reached by Tab and pressed, and the keyboard is never lost with it")
        return 0


if __name__ == "__main__":
    sys.exit(Runner().run())
