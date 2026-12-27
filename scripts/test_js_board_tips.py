#!/usr/bin/env python3
"""static/js/board-tips.js — the «?» beside the heads of the main board: every place the board has for one, and which help stands there.

A place of the page the table does not name stays empty, and a key with no words is drawn as the key itself: neither throws, so both are looked at here."""
import json
import re
import sys
from pathlib import Path

from _js_pins import run

ROOT = Path(__file__).resolve().parent.parent
#: The places the board has: an empty element whose id ends with «Tip».
PLACES = re.findall(r'<span id="(\w+Tip)"[^>]*></span>', (ROOT / "static/index.html").read_text(encoding="utf-8"))
#: What is said at each of them, by its beginning.
SAID = {
    "topologyClientsTip": "Программы, которые вызывают модели через Караван",
    "topologyMachinesTip": "Каждая машина со скаутом одним взглядом",
    "nvidiaMonitorTip": "Raw nvidia-smi snapshot",
    "nvidiaIntervalTip": "Интервал обновления сырого вывода nvidia-smi",
}


def said(value):
    return json.dumps(value, ensure_ascii=False)


PREAMBLE = r"""
import "./_js_globals.mjs";
import { pathToFileURL } from "node:url";
const at = (name) => pathToFileURL(process.env.JS_ROOT + name).href;
const { setLang } = await import(at("/i18n.js"));
const { BoardTips } = await import(at("/board-tips.js"));
await setLang("ru");
const places = (...ids) => { globalThis.__fields = Object.fromEntries(ids.map((id) => [id, { innerHTML: "" }])); return globalThis.__fields; };
const reset = () => { globalThis.__fields = {}; };
"""

PINS = [
    ("told", f"const on = places(...{json.dumps(PLACES)}); BoardTips.show();",
     f"Object.fromEntries(Object.entries({said(SAID)}).map(([id, words]) => [id, /role=\"tooltip\">([^<]*)</.exec(on[id]?.innerHTML)?.[1].startsWith(words)]))", said(dict.fromkeys(SAID, True)), "в каждом месте доски стоит своя подсказка"),
    ("places", "", f"[Object.keys(BoardTips.HELP).sort(), {json.dumps(sorted(PLACES))}]", said([sorted(SAID)] * 2), "места в таблице и на странице доски — одни и те же"),
    ("machine-page", "const on = places('nvidiaMonitorTip'); BoardTips.show();", "[Object.keys(on), on.nvidiaMonitorTip.innerHTML !== '']", said([["nvidiaMonitorTip"], True]), "на странице без этих заголовков ничего не ломается"),
]

if __name__ == "__main__":
    sys.exit(run("js board-tips", ".probe_js_board_tips.tmp.mjs", PREAMBLE, PINS))
