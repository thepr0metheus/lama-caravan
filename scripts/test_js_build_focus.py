#!/usr/bin/env python3
"""The keyboard stays in a launch builder's value field while the page is drawn again (issue #682; #33 was the same loss once).

Every key typed into a value of the builder's settings panel (static/js/launch-settings.js) goes `edit → changed → redraw`, and the page
redraws its machine lane whole (`MachinePanes.replace`, static/js/machine-head.js). The panel's root stands in the room the lane reserves
(`[data-launch-workspace-params]`); the new lane brings an empty room, and the root is carried into it only by `MACHINE_BUILD.mounted`. The
field must take the keyboard back where the old one left it. It did not: `resume` looked for the field before the root was carried in, so
three keys gave one figure, «3», and the focus stayed on BODY.

A document made up by a test cannot see this: nothing in it throws a focused node out when its parent is replaced. So this test runs in a
real Chrome (headless, its own temporary profile), over the real modules of static/js served from this tree, and presses real keys
(Input.dispatchKeyEvent). The page's own `renderTopology` pulls the whole application, so the stand-in page here draws the one lane the way it
does — `MachinePanes.replace(lane, html)` and then `MACHINE_BUILD.mounted(document)` — and everything else on the route is the page's own code.

Pinned, each by the value read from the browser:
  * click in the field, keys 3, 4, 5: the field holds «345» and is the active element after each key; Backspace: «34», still active;
  * a redraw that is no key's — the board's poll — while the keyboard is in the field: the field is active again, with its caret where it was,
    and the next key lands there;
  * the press «Trust model code» in the warning beside a placed card (issue #703): Tab reaches it from the path, a poll's redraw leaves the
    keyboard on it, and pressed — it is gone with its warning — it leaves the keyboard on the path's node the stage shows, through the next redraw too.

Needs Google Chrome (or Chromium): without one it prints «SKIPPED: Chrome not found» and ends with 0. CI's images have none, so it is not
named in .github/workflows/ci.yml (scripts/check_ci_coverage.py EXEMPT); it runs where Chrome stands, and AGENTS.md names it.

Run: python3 scripts/test_js_build_focus.py
"""
import http.server
import json
import os
import shutil
import subprocess
import sys
import tempfile
import threading
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent

#: The page: the page's own builder (MACHINE_BUILD, the one `MachinePanes.resume` asks) over made-up data, the lane drawn as the board draws it. No network: the contract files come from this tree.
HARNESS = r"""<!doctype html><html><body><div id="topologyLlamaServers"></div>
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
let asked = 0;
// What renderTopology does with the lane (static/js/topology-render.js): the lane drawn whole, then the builder told the page is drawn.
let drawn = 0;
const draw = () => { drawn += 1; MachinePanes.replace(lane, `<div class="machine">${b.html(line, BOARD_VIEW.machine, ctx)}</div>`); b.mounted(document); };
b.bind(document, { redraw: draw, config: async () => { asked += 1; return null; }, aliases: async () => null,
  preview: async () => null });
b.html(line, BOARD_VIEW.machine, ctx);
// The engine step picks an engine ID (issue #720): E1, llama-server's in the contract's engine IDs.
b.pick("engine", "E1"); b.pick("quant", line.files[0]); b.pick("params", "set:s-test");
b.step = "params";
draw();
const field = () => document.querySelector('[data-launch-value="context"]');
window.__poll = draw;
window.__counts = () => ({ asked, drawn });
window.__state = () => {
  const a = document.activeElement, f = field();
  return { active: a === f && !!f, tag: a?.tagName, value: f?.value, start: f?.selectionStart, end: f?.selectionEnd };
};
window.__focus = () => { const f = field(); f.focus(); f.select(); };
window.__caret = (n) => { field().setSelectionRange(n, n); };
// Issue #703: a model that brings its own Python code, locked, its card on GPU 0, its trust missing. What holds the keyboard is said by the hook
// of a press or by the node's step.
window.__untrusted = () => {
  line = lineOf("Coder", { path: "Coder/a/AWQ", customCode: true });
  b.html(line, BOARD_VIEW.machine, ctx);
  b.pick("engine", "E2"); b.pick("quant", line.files[0]); b.fix();
  b.plan.set("new", { how: "card", fields: { ENV: "CUDA_VISIBLE_DEVICES=0" } }, { target: "0" });
  draw();
  document.querySelector('[data-build-step="place"]').focus();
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

    def key(self, key, code=0):
        """A real key: down with its text, then up (Backspace has no text)."""
        down = {"type": "keyDown", "key": key, "windowsVirtualKeyCode": code}
        if len(key) == 1:
            down.update(text=key, unmodifiedText=key)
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
        typed = ""
        for key in "345":
            before = c.eval("window.__counts()")
            c.key(key, ord(key))
            typed += key
            got = self.state()
            after = c.eval("window.__counts()")
            # The carry into the new lane is asked for once more by the field's search (`mounted`); nothing it does may be done twice: the page is
            # drawn once and the controller is asked for the command twice (the page's redraw, then the edit's own), as with the one key that worked.
            self.expect(f"key {key}: the page is drawn once", after["drawn"] - before["drawn"], 1)
            self.expect(f"key {key}: the controller is asked for the command twice, no more", after["asked"] - before["asked"], 2)
            self.expect(f"after key {key}: the field is the active element (it was {got['tag']})", got["active"], True)
            self.expect(f"after key {key}: the field holds what was typed", got["value"], typed)
        c.key("Backspace", 8)
        got = self.state()
        self.expect("after Backspace: the field is the active element", got["active"], True)
        self.expect("after Backspace: the field holds «34»", got["value"], "34")
        # The board's poll draws the page again while the keyboard stands in the field, its caret between the two figures.
        c.eval("window.__caret(1)")
        before = c.eval("window.__counts()")
        c.eval("window.__poll()")
        got = self.state()
        self.expect("a poll's redraw asks the controller for nothing: the launch did not change", c.eval("window.__counts()")["asked"] - before["asked"], 0)
        self.expect("a poll's redraw: the field is the active element", got["active"], True)
        self.expect("a poll's redraw: the caret stands where it stood", [got["start"], got["end"]], [1, 1])
        c.key("9", ord("9"))
        got = self.state()
        self.expect("after a poll's redraw the next key lands in the field", [got["active"], got["value"]], [True, "394"])
        clear = '[data-build-empty="params"]'
        self.expect("#694: clear is in the settings header", c.eval(f"!!document.querySelector('.launch-stage-head {clear}')"), True)
        c.eval(f"document.querySelector('{clear}').focus()")
        c.key(" ", 32)
        self.expect("clearing keeps the keyboard on a settings card", c.eval("document.activeElement.dataset.buildCard"), "params")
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
        harness.write_text(HARNESS, encoding="utf-8")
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
        print("build focus OK: keys 3, 4, 5 give «345» and Backspace «34» with the keyboard in the field; a poll's redraw keeps the "
              "keyboard and the caret there; «Trust model code» is reached by Tab and pressed, and the keyboard is never lost with it")
        return 0


if __name__ == "__main__":
    sys.exit(Runner().run())
