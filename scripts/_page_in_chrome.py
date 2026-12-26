"""A page of static/ in a real headless Chrome over made-up answers of the controller: what the tests that measure a page share (#745, #725, #754).

What fits where only a browser knows: the width of a word is its font's. The page is the real one, its modules and its stylesheets from this
tree; only the controller's answers are the test's.
"""
import contextlib
import http.server
import json
import threading
import time
from pathlib import Path
from urllib.parse import parse_qs, urlsplit

STATIC = Path(__file__).resolve().parent.parent / "static"
#: The six languages of the pages, the owner's first.
LANGUAGES = ("ru", "en", "de", "es", "zh", "ar")
KINDS = {".html": "text/html; charset=utf-8", ".js": "text/javascript; charset=utf-8", ".css": "text/css; charset=utf-8", ".svg": "image/svg+xml"}


class PageController(http.server.ThreadingHTTPServer):
    """The controller one page asks: the page's files, and its answers from `said` (path → answer, or what makes it of the query; «POST path» → what makes
    of a press's body the code and the answer). What `said` has no word for is refused, as a controller without that way would. `asked` — every
    question of the page in their order: when, its kind and its path. `addresses` — every address whole, with what stands after its `?`. `file` — the
    page's file where it is not named as its address: a machine's page is index.html."""

    daemon_threads = True

    def __init__(self, page, said, port=0, file=None):
        self.page = page
        self.file = file or f"{page}.html"
        self.said = {"/health": {"ok": True, "version": "0"}, "/api/auth/me": {"enabled": False}, **said}
        self.asked = []
        self.addresses = []
        super().__init__(("127.0.0.1", port), PageAnswer)
        threading.Thread(target=self.serve_forever, daemon=True).start()

    @property
    def url(self):
        return f"http://127.0.0.1:{self.server_port}/{self.page}"

    def answer(self, path, query):
        said = self.said.get(path)
        return said(query) if callable(said) else said

    def leave(self):
        """Nobody answers at its address any more. Another one can be started there, at its `server_port`."""
        self.shutdown()
        self.server_close()


class PageAnswer(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        self.server.addresses.append(self.path)
        asked = urlsplit(self.path)
        if asked.path.startswith("/api/") or asked.path == "/health":
            self.server.asked.append((time.monotonic(), "GET", asked.path))
            answer = self.server.answer(asked.path, {key: values[0] for key, values in parse_qs(asked.query).items()})
            return self.give(200 if answer else 404, "application/json", json.dumps(answer or {"ok": False}).encode())
        name = asked.path.lstrip("/")
        file = (STATIC / (self.server.file if name == self.server.page else name)).resolve()
        if STATIC not in file.parents or not file.is_file():
            return self.give(404, "text/plain", b"")
        return self.give(200, KINDS.get(file.suffix, "application/octet-stream"), file.read_bytes())

    def do_POST(self):
        self.server.addresses.append(self.path)
        path, body = urlsplit(self.path).path, self.rfile.read(int(self.headers.get("Content-Length") or 0))
        self.server.asked.append((time.monotonic(), "POST", path))
        door = self.server.said.get(f"POST {path}")
        code, answer = door(json.loads(body or b"{}")) if door else (404, {"ok": False, "error": "no such door"})
        return self.give(code, "application/json", json.dumps(answer).encode())

    def give(self, code, kind, body):
        self.send_response(code)
        self.send_header("Content-Type", kind)
        self.send_header("Content-Length", str(len(body)))
        with contextlib.suppress(BrokenPipeError, ConnectionResetError):  # the page was left while its answer was held
            self.end_headers()
            self.wfile.write(body)

    def log_message(self, *args):
        pass


class PageInChrome:
    """The page of `controller` in the open Chrome, one language after another. `drawn`: what is true of it once its words are said."""

    def __init__(self, chrome, controller, drawn):
        self.chrome = chrome
        self.controller = controller
        self.drawn = drawn
        self.visits = 0
        self.language = None
        chrome.open("about:blank")

    def window(self, width, height=900):
        self.chrome.call("Emulation.setDeviceMetricsOverride", {"width": width, "height": height, "deviceScaleFactor": 1, "mobile": False})

    def open(self, language, asks="", hash_=""):
        """The page anew in `language`, its tour behind it, its words said. `asks`: what else its address asks, after an `&`; `hash_`: what stands after its `#`."""
        c = self.chrome
        if self.language:
            c.call("Page.removeScriptToEvaluateOnNewDocument", {"identifier": self.language})
        source = f'localStorage.setItem("llamacppAdminLang", "{language}"); localStorage.setItem("caravanTourSeen:{self.controller.page}", "1");'
        self.language = c.call("Page.addScriptToEvaluateOnNewDocument", {"source": source})["identifier"]
        self.visits += 1
        c.call("Page.navigate", {"url": f"{self.controller.url}?visit={self.visits}{asks}" + (f"#{hash_}" if hash_ else "")})
        self.wait(f"location.search === '?visit={self.visits}{asks}' && document.documentElement?.lang === '{language}' && ({self.drawn})")

    def wait(self, what):
        for _ in range(500):
            if self.chrome.eval(f"!!({what})"):
                return
            time.sleep(.02)
        raise RuntimeError(f"the page never came to: {what}")
