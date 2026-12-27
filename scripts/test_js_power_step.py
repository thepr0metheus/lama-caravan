#!/usr/bin/env python3
"""The Power step of a saved assembly, as a person sees it on its machine's page (issue #676).

One step holds what were two, «Питание» and «Сводка и разговор»: a row of facts over it, what is to be known of the assembly under the facts,
and one card with the tabs «Разговор» and «Журнал». The pins draw the real page of a machine (static/js/topology-nodes.js `nodesLaneHtml`) in
the small page of scripts/_js_dom.mjs, press what it draws and read what is seen and what a reader of the screen is told: every state an assembly
can be in, what each tab holds, which tab stands open after a drawing, another step and another assembly, what is asked of the machine and when.
The parts the step is drawn of have snapshots of their own (test_js_stage_parts.py, test_js_cell_speed.py, test_js_cell_memory.py); a real
browser is scripts/test_js_page_chat_chrome.py.

Run: python3 scripts/test_js_power_step.py
"""
import json
import sys

from _js_pins import run as js_run
from test_js_topology_nodes import PREAMBLE as BOARD, STUBS, _RAN_SETUP

PREAMBLE = BOARD + r"""
import { Page, seen } from "./_js_dom.mjs";
const j = (p) => import(pathToFileURL(process.env.JS_ROOT + "/" + p).href);
const I = await j("i18n.js");
const { CELL_CHAT } = await j("cell-chat.js");
const { CELL_LOG } = await j("cell-log.js");
const { CELL_DETAILS } = await j("cell-details-control.js");
(await j("board-view.js")).BOARD_VIEW.machine = "h1";   // the page of one machine: its sizes are in GiB (machine-size.js)
const settle = async (times = 6) => { for (let i = 0; i < times; i += 1) await new Promise((done) => setImmediate(done)); };

// ─────────────── the page: one document, the page's own listeners on it once, as main.js puts them
const DOC = new Page("<main></main>"); DOC.defaultView = { innerHeight: 900, matchMedia: () => ({ matches: false }) };
const draw = () => { DOC.querySelector("main").innerHTML = m.nodesLaneHtml("h1"); mb.MACHINE_BUILD.mounted(DOC); };
CELL_LOG.bind(DOC); CELL_DETAILS.bind(DOC);
CELL_CHAT.bind(DOC, { format: (n) => n.toFixed(1), talk: (id) => od.ON_DEMAND.talk(id), refresh: async () => {} });
od.ON_DEMAND.node = () => st.topology.nodes[0];
mb.MACHINE_BUILD.bind(DOC, { redraw: draw, startWords: (id) => od.ON_DEMAND.startHtml(id), admin: () => ui.accountRole === "admin" });

const LLAMA = { id: "llama-server", icon: "🦙", llamaConfig: true, tokenContext: true, talk: { modes: ["text-chat"], turns: 8 } };
const ENGINES = [LLAMA, { id: "whisper", icon: "🎙️", words: { name: { en: "whisper" } }, gpuOnly: true },
  { id: "ollama", engineCell: true, labelKey: "engineOllama", icon: "🟠", talk: { modes: ["text-chat"], turns: 8 } }];
const GIB = 1024 ** 3;
/** An assembly that answers: what its card, its machine's memory and its server say of it. */
const UP = { phase: "running", pid: 7, startedAt: 1_700_000_000, genTps: 555.13, promptTps: 5786.4, requestsProcessing: 0, ctxServed: 262144, ctxMax: 262144, ctxTrained: 1048576,
  gpuIndexes: [0], gpuMem: { 0: 24166 }, ramBytes: 23.4 * GIB, memory: { chargeBytes: 23.4 * GIB, highBytes: 44 * GIB, maxBytes: 46 * GIB, limitGb: 44, highEvents: 0, stallMicros: 0 } };
const DOWN = { phase: "stopped", pid: null };
const FAILED = { phase: "error", pid: null, lastError: "CUDA error: out of memory" };
const BROKEN = { ...UP, phase: "broken", status: { error: "HTTP 500: engine is dead" } };
/** A group of the machine with the assembly in it, as the controller says it: off, or on with its card free. */
const group = (on) => ({ groups: [{ id: "g1", hostId: "h1", on, cards: [0], sliceMinutes: 2, waitSeconds: 10, heldBy: [],
  cells: [{ cellId: "c22001", output: "mm:c22001", name: "a.gguf", mark: "held", lastRun: { state: "measured", at: 700, healthSeconds: 25, vramMiB: [{ card: 0, mib: 24166 }], ramMiB: 4096 },
            queue: { waiting: 0, waitingSince: null, running: 0, lastDoneAt: null }, waits: null, goes: { card: 0, reason: "free" }, cardFit: { takes: [0], refused: [] } }],
  switch: { state: "steady", holders: [], next: null, since: null, lanes: [{ card: 0, state: "steady", holders: [], next: null, since: null }], history: [] } }] });
/** The proxy's word on the assembly's queue: 2 slots, and the programs whose requests stand in them. */
const SLOTS = (...running) => ({ latest: { agentProxies: { slotTotals: { "mm:c22001": 2 },
  agents: Object.fromEntries(running.map((name, i) => [`k${i}`, { label: name, active: [{ phase: "running", upstream: "mm:c22001", elapsedMs: 9000 }] }])) } } });
/** The model the assembly answers as in the library's list, and its queue: what the caravan joins a program's request to the assembly by. */
const OUTPUTS = [{ outputs: [{ upstreamType: "machine", hostId: "h1", upstreamModel: "a", slotGroup: "mm:c22001" }] }];

/** The page with the assembly `c22001` opened: `row` — what its machine says of it; `more` — the assemblies beside it; `host` — what else the machine says. */
const open = (row = UP, { step = "power", tab = "", engine = {}, more = [], said = null, admin = true, online = true, host = {}, slots = SLOTS(), note = "", refusal = null } = {}) => {
  st.setState({ ...st.state, runners: ENGINES.map(withPackage) });
  ui.accountRole = admin ? "admin" : "viewer"; ui.latestSystemMonitor = slots; ui.latestOnDemand = said && { answer: said };
  st.setTopology({ ...st.topology, routers: OUTPUTS, cellNotes: note ? { c22001: note } : {}, nodes: [{ ...node, online, ...host, cpu: { ram: { totalGb: 64, usedGb: 28 } }, entryModels: [{ id: "a", copies: [{ id: "c22001" }] }],
    servers: [mk({ ...row, startRefusal: refusal, slotConfig: { RUNNER: "llama-server", MODEL_FILE: "a.gguf", CTX_SIZE: "262144", PARALLEL: "2", ...engine } }), ...more.map(mk)] }] });
  draw();                                           // the board's word on each cell first, then the assembly opened by it
  mb.MACHINE_BUILD.inspect("c22001", step, undefined, tab); draw();
  return page();
};
/** The slots with nobody in them: they stay on the page, for the tick to write a program's name into, and the page's styles hide them (`slots_idle`). */
const idle = (el) => el.matches("[data-topology-runtime-panel]") && el.querySelectorAll(".slot-chip").every((chip) => chip.classes.includes("idle"));
const hook = (name, id) => DOC.querySelector(`[data-t="${name}"]` + (id === undefined ? "" : `[data-t-id="${id}"]`));
/** What the step says: the facts, each its caption → its value and what is said to a reader after it; what stands between them and the card; the tabs,
 *  the open one marked; the words of the open one. */
const page = () => {
  const stage = hook("machine-build-stage"), list = stage?.querySelector("[data-stage-list]"), card = list?.querySelector(".stage-card");
  const facts = stage ? stage.querySelectorAll('[data-t="machine-build-fact"]').filter((el) => !el.hasAttribute("hidden")) : [];
  return { facts: Object.fromEntries(facts.map((el) => [seen(el.querySelector("dt")), seen(el.querySelector("dd"))])),
    says: Object.fromEntries(facts.map((el) => [seen(el.querySelector("dt")), (el.querySelector(".sr-only")?.textContent || "").replace(/^, /, "")]).filter(([, words]) => words)),
    under: list ? list.children.filter((el) => el !== card && !idle(el)).map(seen) : [], tabs: DOC.querySelectorAll('[role="tab"]').map((el) => (el.getAttribute("aria-selected") === "true" ? "● " : "") + seen(el)),
    panel: seen(hook("machine-build-tab-panel")) };
};
/** The step the stage shows. */
const shown = () => hook("machine-build-stage")?.getAttribute("data-t-id") ?? null;
const talkState = () => hook("machine-build-talk")?.getAttribute("data-t-state") ?? null;
/** The button «Start» in the conversation: whether it may be pressed and what a press of it asks of the machine. */
const start = () => { const el = hook("machine-build-talk-start"); return el && { words: seen(el), shut: el.disabled, starts: el.hasAttribute("data-node-cell-launch"), stops: el.hasAttribute("data-node-cell-stop") }; };
const field = () => { const el = hook("cell-chat-draft"); return el && { shut: el.disabled, words: el.value }; };
/** One state of the assembly, whole: what the step shows of it, what the conversation is, its press and its field. */
const state = (...opened) => ({ ...open(...opened), talk: talkState(), start: start(), field: field() });
const ru = (say) => (async () => { try { await I.setLang("ru"); return await say(); } finally { await I.setLang("en"); } })();
const press = (name, id) => { DOC.press(`[data-t="${name}"][data-t-id="${id}"]`); return page(); };
/** What was asked of the machine about a log since the last look: which run of which assembly. */
let known = 0, clock = 1_800_000_000_000;
CELL_LOG.now = () => clock;
const asked = () => { const all = globalThis.__fetchCalls.filter(({ path }) => path.startsWith("/api/cell-log")).map(({ path }) => { const q = new URLSearchParams(path.split("?")[1]); return [q.get("cell"), q.get("run")].filter(Boolean).join(" "); });
  const fresh = all.slice(known); known = all.length; return fresh; };
/** The machine's answer: the log of the assembly's present run and the names of its runs. */
const RUN = "llama-server.c22001.log", BEFORE = "llama-server.c22001.20261221-204735.log";
const LOG = (...lines) => ({ ok: true, run: RUN, runs: [{ name: RUN, bytes: 40, modifiedAt: 1_700_000_300 }, { name: BEFORE, bytes: 90, modifiedAt: 1_700_000_200 }], lines });
/** The board's own beat while a person looks: a second each, the page's figures written in place and the open log followed (topology-render.js). */
const beats = async (seconds) => { for (let i = 0; i < seconds; i += 1) { clock += 1000; CELL_LOG.follow(DOC); await settle(3); } };
const both = (say) => (async () => { const words = {}; try { for (const code of ["ru", "en"]) { await I.setLang(code); words[code] = await say(); } } finally { await I.setLang("en"); } return words; })();
const boardReset = reset;
reset = () => { boardReset(); mb.MACHINE_BUILD.inspected = ""; mb.MACHINE_BUILD.nodes.clear(); mb.MACHINE_BUILD.tabs.clear(); CELL_CHAT.cells.clear(); CELL_LOG.cells.clear(); CELL_LOG.places.clear(); CELL_LOG.on = ""; known = 0;
  globalThis.__fetchCalls = []; globalThis.__fetchReply = {}; ui.latestOnDemand = null; ui.accountRole = "admin"; };
"""

#: The board's harness declares `reset` for good, here it is one that also forgets what this page keeps between two pins; and it declares the place
#: of the answers, which the runner of the pins does itself.
for said, here in (("\nconst reset = () => {", "\nlet reset = () => {"), ("\nconst out = {};", "")):
    assert PREAMBLE.count(said) == 1, said
    PREAMBLE = PREAMBLE.replace(said, here)


def _j(value):
    return json.dumps(value, ensure_ascii=False)


#: What stands in every state's place: the talk's one line, its field with what is under it, and why there is no field.
LEAD = "Прямо в сборку, мимо пулов и их маршрутов · на вход: текст, картинки? · на выход: текст"
FIELD = "Приложить картинку Сообщений, которые видит модель: 8. Отправить"
OFF = "Сборка не работает: разговор идёт прямо со сборкой."
LATER, COMES = "Запустите сборку, чтобы с ней поговорить.", "Поговорить можно, когда сборка заработает."
NO_WAY = "С этой сборкой нельзя поговорить: её движок не отвечает ни в чате, ни голосом."
NO_VRAM = "Недостаточно VRAM Попробуйте меньшую квантизацию, уменьшите CTX_SIZE или включите CPU offload. CUDA error: out of memory"
GROUP_OFF = "Группа по запросу выключена. Включите её, и Караван сам поставит модель на карту, когда ей напишут. Включить группу"
QUIET_LOG = "Записей нет: сборка не сообщала ни о сбоях, ни об ошибках."
RUN = "llama-server.c22001.log"
WINDOW = "Контекст на запрос: 262\u00a0144 токена — так говорит сервер · модель обучена на 1\u00a0048\u00a0576"
HOLDS, UNDER = "держит сейчас", "держит сейчас · под её потолком 44.0 ГиБ"
#: The facts of `UP`, with their explanations, and an assembly's that says its state alone.
FACTS = {"Состояние": "работает", "Скорость": "555 ток/с", "Чтение запроса": "5786 ток/с", "Контекст": "262k из 1049k", "Видеопамять": "23.6 ГиБ", "RAM": "23.4 из 44 ГиБ", "Слоты": "2"}
SAID = {"Скорость": "последн. 555.1\u00a0ток/с", "Контекст": WINDOW, "Видеопамять": HOLDS, "RAM": UNDER}
TABS = ["● Разговор", "Журнал"]
START = {"words": "Старт", "shut": False, "starts": True, "stops": False}


def state(facts, panel, said=None, under=(), talk="now", start=None, field=None, tabs=TABS):
    """What a pin of one state expects, by what a person sees of it (`page`)."""
    return {"facts": facts if isinstance(facts, dict) else {"Состояние": facts}, "says": said or {}, "under": list(under), "tabs": tabs, "panel": panel, "talk": talk, "start": start, "field": field}


def less(facts, *gone, **changed):
    """The facts without those that are not there, and with those that say another thing."""
    return {word: changed.get(word, text) for word, text in facts.items() if word not in gone}


OPEN = {"shut": False, "words": ""}
SPEEDS = [["555 ток/с", SAID["Скорость"]], ["5786 ток/с", None]]
ANSWERS = ["Слоты 2 последн. 555.1 ток/с Hermes running 9 с moshi running 9 с", "Для этого запроса нет данных о параметрах размышлений."]

PINS = [
    # ─────────────────────────────── requirements 2–5, 8: one screen, a row of facts, one card, the conversation first
    ("runs", "", "await both(() => state())",
     _j({"ru": state(FACTS, f"{LEAD} {FIELD}", SAID, field=OPEN),
         "en": {"facts": {"State": "running", "Speed": "555 t/s", "Prompt reading": "5786 t/s", "Context": "262k of 1049k", "Video memory": "23.6 GiB", "RAM": "23.4 of 44 GiB", "Slots": "2"},
                "says": {"Speed": "last 555.1\u00a0t/s", "Context": "Context per request: 262,144 tokens, as its server says · the model is trained for 1,048,576", "Video memory": "held now",
                         "RAM": "held now · under its 44.0 GiB ceiling"},
                "under": [], "tabs": ["● Talk", "Log"], "panel": "Straight to the assembly, past the pools and their routes · in: text, pictures? · out: text Attach a picture Messages the model sees: 8. Send",
                "talk": "now", "start": None, "field": OPEN}}),
     "работает: семь фактов в одной строке, под ними сразу карточка с вкладками, открыта «Разговор», поле открыто. Имени модели, движка и кванта справа нет: они стоят слева."
     " Что это прошлый ответ, что память держит сейчас и чей предел — слышит чтец экрана"),

    ("answers", "", """await ru(() => { const seen = state({ ...UP, requestsProcessing: 1 }, { slots: SLOTS("Hermes", "moshi") }); return [seen, press("machine-build-tab", "log").under]; })""",
     _j([state(FACTS, f"{LEAD} {FIELD}", {word: words for word, words in SAID.items() if word != "Скорость"}, ANSWERS, field=OPEN), ANSWERS]),
     "отвечает: скорость — этого мига, слова «последн.» нет; плашки слотов с именами программ стоят под фактами и видны при обеих вкладках"),

    ("figures_nobody_has", "", """await ru(() => { const of = (over) => { reset(); const { facts, says } = open({ ...UP, ...over }); return ["Скорость", "Чтение запроса", "RAM"].map((word) => [facts[word] ?? null, says[word] ?? null]); };
        return { unmeasured: of({ genTps: null, promptTps: null }), noCeiling: of({ memory: { ...UP.memory, highBytes: null, maxBytes: null, limitGb: null } }), ceilingUnsaid: of({ memory: null }), memoryUnsaid: of({ ramBytes: null, memory: null }),
          squeezed: of({ memory: { ...UP.memory, chargeBytes: 46 * GIB, highSaid: "operator" } }) }; })""",
     _j({"unmeasured": [["не измерена", "ни один запрос ещё не измерен"], [None, None], ["23.4 из 44 ГиБ", UNDER]],
         "noCeiling": [*SPEEDS, ["23.4 ГиБ", "держит сейчас · своего предела памяти у неё нет"]],
         "ceilingUnsaid": [*SPEEDS, ["23.4 ГиБ", "держит сейчас · Предел памяти этой сборки не известен."]],
         "memoryUnsaid": [*SPEEDS, ["не сообщено", "Предел памяти этой сборки не известен."]],
         "squeezed": [*SPEEDS, ["23.4 из 44 ГиБ", "держит сейчас · выше потолка 44.0 ГиБ, который вы записали"]]}),
     "чего не сказали, то названо словами, и причина слышна: скорость не измерена, предела нет, предел не известен, память не сообщена. Чтение запроса без числа подписи не имеет. Потолок записал человек — так и сказано"),

    ("arabic", "", """await (async () => { await I.setLang("ar"); try { const { facts } = open(); return ["cwTileContext", "cwTileRam"].map((key) => facts[I.t(key)]); } finally { await I.setLang("en"); } })()""",
     _j(["\u2067262k من 1049k\u2069", "\u206723.4 من 44 GiB\u2069"]),
     "по-арабски «N из M» — свой отрезок письма справа налево. Без него браузер ставил второе число перед словом «из»: «23.4 44 من»"),

    ("each_kind_of_assembly_has_its_own_facts", "", """await ru(() => { const of = (row, opened) => { reset(); const { facts, tabs, panel } = open({ ...UP, genTps: null, promptTps: null, ...row }, opened); return [facts, tabs, panel]; };
        const engine = (model) => ({ engine: { RUNNER: "ollama", ENGINE_MODEL: "qwen3:8b", ENGINE_PORT: "11434" }, host: { engines: [ENG({ models: [MDL(model)] })] } });
        return { embeds: of({ cellMeta: { kinds: ["embed"] } }), hears: of({ cellMeta: { kinds: ["asr"], maxAudioMs: 30000 }, ctxServed: null, ctxMax: null, ctxTrained: null }, { engine: { RUNNER: "whisper", CTX_SIZE: "" } }),
          inAnEngine: of({ genTps: 30 }, engine({ loaded: true, memBytes: 6 * GIB, vramBytes: 5 * GIB })), notInItsMemory: of({}, engine({ loaded: false })), itsLog: (() => { of({}, engine({ loaded: true })); return press("machine-build-tab", "log").panel; })() }; })""",
     _j({"embeds": [less(FACTS, "Скорость", "Чтение запроса"), TABS, NO_WAY],
         "hears": [{"Состояние": "работает", "Окно звука": "30 с", "Видеопамять": "23.6 ГиБ", "RAM": "23.4 из 44 ГиБ", "Слоты": "2"}, TABS, NO_WAY],
         "inAnEngine": [{"Состояние": "работает", "Скорость": "30 ток/с", "Видеопамять": "5.0 ГиБ", "RAM": "1.0 ГиБ", "Слоты": "2"}, TABS, NO_WAY],
         "notInItsMemory": [{"Состояние": "работает", "Слоты": "2"}, TABS, NO_WAY], "itsLog": QUIET_LOG}),
     "у эмбеддингов нет скорости, у речи вместо контекста — длина звука, у сборки внутри движка — память по словам движка, а своего журнала нет. Пустых подписей нет ни у кого."
     " Говорить не с чем — вкладка «Разговор» остаётся первой и говорит это словами"),

    # ─────────────────────────────── clarifications 6 and 7: it does not run
    ("on_its_way", "", """await ru(() => { const seen = {}; for (const [name, row] of [["starts", { phase: "starting", pid: 7 }], ["warms", { ...UP, phase: "warming" }], ["stops", { phase: "stopping", pid: 7 }],
          ["retries", { ...FAILED, crash: { retryTry: 1 } }]]) { reset(); seen[name] = state(row); } return seen; })""",
     _j({**{name: state(words, f"{COMES} {LEAD} {OFF}", talk="comes") for name, words in (("starts", "запуск…"), ("warms", "запуск…"), ("stops", "остановка…"))},
         "retries": state("перезапуск…", f"{COMES} {LEAD} {OFF}", under=[NO_VRAM], talk="comes")}),
     "запускается, прогревается, останавливается, ждёт повтора сторожа: из фактов — одно «Состояние», кнопки «Старт» нет: этот старт уже идёт, и нажатие на неё его остановило бы"),

    ("stands", "", """await ru(() => { const seen = {}; for (const [name, said] of [["outside", null], ["inAGroup", group(true)], ["groupOff", group(false)]]) { reset(); seen[name] = [state(DOWN, { said }), press("machine-build-tab", "log").under]; } return seen; })""",
     _j({"outside": [state("стоит", f"{LATER} Старт {LEAD} {OFF}", talk="later", start=START), []],
         "inAGroup": [state("стоит", f"Модель стоит. Напишите ей, и Караван сам поставит её на GPU 0. Карта свободна. Старт ≈25 с. {LEAD} {FIELD}", talk="write", field=OPEN), []],
         "groupOff": [state("стоит", f"{LATER} Старт {LEAD} {OFF}", under=[GROUP_OFF], talk="later", start=START), [GROUP_OFF]]}),
     "стоит: показателей нет. Вне группы — слова и «Старт»; в группе «По запросу» — поле и слова над ним, как в #746; группа выключена — «Включить группу» под фактами, при любой вкладке"),

    ("went_wrong", "", """await ru(() => { const seen = {}; for (const [name, row, more] of [["failed", FAILED, {}], ["broken", BROKEN, {}], ["refused", DOWN, { refusal: { key: "x", error: "not enough VRAM" } }]]) {
          reset(); const talk = state(row, more), { under, panel } = press("machine-build-tab", "log"); seen[name] = [talk, under, panel.includes("CUDA error")]; } return seen; })""",
     _j({"failed": [state("не запустилась", f"{LATER} Старт {LEAD} {OFF}", under=[NO_VRAM], talk="later", start=START), [NO_VRAM], True],
         "broken": [state(less(FACTS, "Скорость", "Чтение запроса", "Слоты", Состояние="не отвечает"), f"{COMES} {LEAD} {OFF}", {word: words for word, words in SAID.items() if word != "Скорость"},
                          under=["ошибка HTTP 500: engine is dead"], talk="comes"), ["ошибка HTTP 500: engine is dead"], False],
         "refused": [state("стоит", f"{LATER} Старт {LEAD} {OFF}", under=["not enough VRAM"], talk="later", start=START), ["not enough VRAM"], False]}),
     "не запустилась, не отвечает, в запуске отказано: причина стоит под фактами сразу, журнал открывать не надо, и с открытым журналом она на месте. У той, что не отвечает, память ещё занята — это видно"),

    ("a_note_and_a_warning", "", """await ru(() => { const seen = {}; for (const tab of ["talk", "log"]) { reset(); seen[tab] = open({ ...UP, memory: { ...UP.memory, chargeBytes: 46 * GIB } }, { note: "keep it warm", tab }).under; } return seen; })""",
     _j({tab: ["keep it warm", "46.0 ГиБ/44.0 ГиБ"] for tab in ("talk", "log")}),
     "заметка о сборке и предупреждение стоят между фактами и карточкой при обеих вкладках"),

    ("whoever_looks", "", """await ru(() => { const seen = {}; for (const [name, row, more] of [["offline", UP, { online: false }], ["viewer", UP, { admin: false }], ["viewerDown", DOWN, { admin: false }]]) { reset(); seen[name] = state(row, more); } return seen; })""",
     _j({"offline": state(FACTS, f"{LEAD} {FIELD}", SAID, field=OPEN), "viewer": state(FACTS, f"{LEAD} {FIELD}", SAID, field=OPEN),
         "viewerDown": state("стоит", f"{LATER} Старт {LEAD} {OFF}", talk="later", start={**START, "shut": True, "starts": False})}),
     "машина не на связи: стоит её последний отчёт, как на всей странице; человек без прав администратора видит то же, а «Старт» ему закрыт: это «Питание» пути, и включает его администратор (#753)"),

    # ─────────────────────────────── requirements 2, 8 and 10, clarifications 1 and 11: the path and the ways into the step
    ("the_last_step_of_the_path", "", """await ru(() => { open(UP, { step: "" }); const landed = shown(), power = hook("machine-build-show-power"), acts = "[data-node-cell-stop], [data-node-cell-launch]";
        const path = DOC.querySelector("[data-build-rail]").children.map((el) => seen(el.querySelector("small") || el)), toggle = DOC.querySelector(".launch-path-switch.is-power [data-node-cell-stop]");
        const apart = [seen(power), !!toggle, power.contains(toggle), !!power.closest(acts), !!toggle.closest("[data-build-step]")]; DOC.press('[data-build-step="params"]'); const left = [shown(), power.getAttribute("aria-pressed")];
        DOC.press('[data-t="machine-build-show-power"]'); return { landed, path, apart, left, back: [shown(), hook("machine-build-show-power").getAttribute("aria-pressed")] }; })""",
     _j({"landed": "power", "path": ["Модель", "1 · Айдишник движка", "2 · Квант", "3 · Настройки", "Зафиксировать зафиксировано", "4 · Место", "Питание работает"],
         "apart": ["Питание работает", True, False, False, False], "left": ["params", "true"], "back": ["power", "true"]}),
     "готовая сборка открывается на «Питании», это последний шаг пути, «Сводки и разговора» нет. Слова «Питание» и строка под ними открывают шаг, как у остальных, а плитка переключателя стоит вне"
     " этого нажатия: промах рядом с ней модель не останавливает"),

    ("links_of_before", "", """(() => { const seen = {}; for (const tab of ["talk", "log", "overview", "power", "settings", ""]) { reset(); open(); const B = mb.MACHINE_BUILD; B.inspected = ""; B.nodes.clear(); B.tabs.clear();
          new CELL_DETAILS.constructor().arrive(st.topology.nodes[0], B.drawn.cells, B, `http://local/machine?host=h1&cell=c22001&tab=${tab}`); draw(); seen[tab] = [shown(), page().tabs.find((one) => one.startsWith("●")) ?? null]; } return seen; })()""",
     _j({"talk": ["power", "● Talk"], "log": ["power", "● Log"], "overview": ["power", "● Talk"], "power": ["power", "● Talk"], "settings": ["params", None], "": ["power", "● Talk"]}),
     "ссылки с прежними словами ведут туда, где это теперь: `tab=talk` — «Питание» и «Разговор», `tab=log` — «Питание» и «Журнал», `overview` и `power` — «Питание»"),

    ("a_link_asks_for_its_path_in_the_window_once", "", """await (async () => { const B = mb.MACHINE_BUILD, { location } = globalThis, seen = {}; const asked = []; B.bringPath = () => asked.push(shown());
        const reports = async (n) => { for (let i = 0; i < n; i += 1) { draw(); await settle(); } return asked.splice(0); };
        try { for (const link of ["c22001", "c22001&tab=log", "c22001&tab=settings", "cdead0001"]) { reset(); open(); await reports(1); Object.assign(B, { inspected: "", everPicked: false }); B.nodes.clear(); CELL_DETAILS.arrived = CELL_DETAILS.sought = false;
          globalThis.location = { href: `http://local/machine?host=h1&cell=${link}` }; seen[link] = [await reports(1), await reports(3)]; } }
        finally { delete B.bringPath; Object.assign(globalThis, { location }); CELL_DETAILS.arrived = true; B.absent = null; } return seen; })()""",
     _j({"c22001": [["power"], []], "c22001&tab=log": [["power"], []], "c22001&tab=settings": [["params"], []], "cdead0001": [[], []]}),
     "сборку открыли ссылкой: путь просят показать в окне один раз, когда её шаг уже нарисован; negative: новые отчёты машины об этом не просят, и ссылка на сборку, которой нет, — тоже"),

    # ─────────────────────────────── requirement 4, clarifications 9 and 10: the tabs
    ("the_tab_is_kept_for_each_assembly", "", """(() => { const on = () => page().tabs.find((one) => one.startsWith("●")), step = (name) => { DOC.press(`[data-build-step="${name}"]`); draw(); }, seen = [];
        const B = mb.MACHINE_BUILD, at = (what) => seen.push([what, on() ?? null]); open(UP, { more: [{ cellId: "c22002", phase: "running" }] }); at("opened");
        press("machine-build-tab", "log"); at("pressed"); draw(); at("drawn anew"); step("params"); at("another step"); step("power"); at("back"); B.inspect("c22002", "power"); draw(); at("another assembly");
        B.inspect("c22001"); draw(); at("back to it"); press("machine-build-tab", "log"); at("pressed again"); press("machine-build-tab", "talk"); at("the other"); return seen; })()""",
     _j([["opened", "● Talk"], ["pressed", "● Log"], ["drawn anew", "● Log"], ["another step", None], ["back", "● Log"], ["another assembly", "● Talk"], ["back to it", "● Log"], ["pressed again", "● Log"],
         ["the other", "● Talk"]]),
     "первой открыта «Разговор»; открытую вкладку страница помнит у каждой сборки отдельно: перепись страницы, другой шаг и другая сборка её не сбивают"),

    ("the_log_is_read_while_its_tab_is_open", "", """await (async () => { const seen = [], at = async (what) => { await settle(); seen.push([what, asked()]); }, step = (name) => DOC.press(`[data-build-step="${name}"]`);
        const reply = () => { globalThis.__fetchReply["/api/cell-log?cell=c22001"] = LOG("load", "listening"); globalThis.__fetchReply[`/api/cell-log?cell=c22001&run=${encodeURIComponent(RUN)}`] = LOG("load", "listening", "slot 1 is idle"); };
        reply(); open(); await at("opened"); await beats(30); await at("30 s at the talk"); step("params"); step("power"); await at("another step and back"); DOC.press('[data-t="machine-build-show-power"]'); await at("the step pressed again");
        press("machine-build-tab", "log"); await at("the log opened"); await beats(5); await at("5 s at the log"); draw(); await at("drawn anew"); step("params"); await beats(30); await at("30 s at another step"); step("power"); await at("back to the log");
        press("machine-build-tab", "talk"); await beats(30); await at("30 s at the talk again"); reset(); reply(); open(DOWN, { tab: "log" }); await at("a link to the log of one that stands"); await beats(30); await at("30 s at it");
        reset(); open({ ...UP, genTps: 30 }, { tab: "log", engine: { RUNNER: "ollama", ENGINE_MODEL: "qwen3:8b", ENGINE_PORT: "11434" }, host: { engines: [ENG({ models: [MDL({ loaded: true })] })] } }); await beats(30); await at("one inside an engine"); return seen; })()""",
     _j([["opened", []], ["30 s at the talk", []], ["another step and back", []], ["the step pressed again", []], ["the log opened", ["c22001"]], ["5 s at the log", [f"c22001 {RUN}"]], ["drawn anew", []],
         ["30 s at another step", []], ["back to the log", [f"c22001 {RUN}"]], ["30 s at the talk again", []], ["a link to the log of one that stands", ["c22001"]], ["30 s at it", []], ["one inside an engine", []]]),
     "ловушка 1: журнал читается, только пока открыта его вкладка. С открытым «Разговором» за 30 с — ни одного запроса, нажатие на «Питание» тоже ничего не читает. Вкладку открыли или вернулись на неё —"
     " читается сразу, дальше раз в 5 с у работающей. У стоящей — один раз, у сборки внутри движка — ни разу: своего журнала у неё нет"),

    ("the_log_on_its_tab", "", """await both(async () => { globalThis.__fetchReply["/api/cell-log?cell=c22001"] = LOG("load", "listening"); open(UP, { tab: "log" }); await settle(); const log = hook("cell-log"), panel = hook("machine-build-tab-panel");
        const parts = [...panel.querySelector(".cw-panel-log").children, ...log.children].filter((el) => el !== log).map((el) => el.classes[0]), run = hook("cell-log-run"), when = (el) => seen(el).split(" · ")[0];
        return { parts, quiet: seen(panel.querySelector(".cw-empty")), runs: run.children.map(when), count: seen(log.querySelector(".cw-tail-count")), refresh: seen(hook("cell-log-refresh")), lines: hook("cell-log-lines").textContent, note: seen(log.querySelector(".cw-tail-note")),
          titles: panel.querySelectorAll("h4").length, name: log.getAttribute("aria-label"), under: page().under }; })""",
     _j({code: {"parts": ["cw-empty", "cw-tail-head", "cw-tail-lines", "cw-tail-note"], "quiet": quiet, "runs": runs, "count": count, "refresh": refresh, "lines": "load\nlistening", "note": note, "titles": 0, "name": name, "under": []}
         for code, quiet, runs, count, refresh, note, name in (
             ("ru", QUIET_LOG, ["этот запуск", "прежний запуск"], "строк: 2", "Обновить", "Перечитывается каждые 5 с, пока сборка работает.", "Журнал сервера"),
             ("en", "No records: the assembly has reported no failure and no error.", ["this run", "earlier run"], "lines: 2", "Refresh", "Read again every 5 s while the assembly runs.", "The server's log"))}),
     "требование 6: на «Журнале» — сбои и ошибки сборки, выбор запуска, число строк, «Обновить», строки и чем журнал живёт. Заголовка «Журнал сервера» нет: его говорит вкладка, а чтецу экрана — имя раздела"),

    ("the_tabs_are_tabs", "", """(() => { open(); const [talk, log] = DOC.querySelectorAll('[role="tab"]'), panel = hook("machine-build-tab-panel"), list = DOC.querySelector('[role="tablist"]');
        const said = (el) => [el.tag, el.getAttribute("aria-selected"), el.getAttribute("aria-controls") === panel.getAttribute("id")]; const first = [said(talk), said(log), list.getAttribute("aria-label"), panel.getAttribute("role"), panel.getAttribute("aria-label")];
        press("machine-build-tab", "log"); return [first, hook("machine-build-tab-panel").getAttribute("aria-label")]; })()""",
     _j([[["button", "true", True], ["button", "false", True], "Sections of the Power step", "tabpanel", "Talk"], "Log"]),
     "вкладки и для чтеца экрана — вкладки: их ряд назван, открытая помечена, у содержимого имя открытой"),

    ("a_draft_has_no_tabs", "", """(() => { open(); mb.MACHINE_BUILD.inspected = ""; mb.MACHINE_BUILD.step = "power"; draw(); return [hook("machine-build-stage")?.getAttribute("data-t-id") ?? null, DOC.querySelectorAll('[role="tab"]').length, hook("machine-build-talk"), DOC.querySelectorAll('[data-t="machine-build-fact"]').length]; })()""",
     '["howto", 0, null, 0]',
     "у сборки, которой ещё нет, вкладок, разговора и фактов нет"),
]


# Real board readings, including the negative verdict from a past peak on card 1. A move to card 0
# still needs the engine ID's permission, even if the press comes from an older drawing (#772).
PREAMBLE += _RAN_SETUP + r"""
const { SavedTarget } = await j("launch-target.js");
const { PlannedBuild } = await j("build-values.js");
const { PlacePlan } = await j("place-plan.js");
const moveStart = async (id, measured, when) => {
  const peak = measured ? __peak([[1, 31949]]) : undefined;
  const row = (key, engineId, refusal) => __row(key, measured ? 28 : 10, peak, { engineId,
    ownLine: { refusal, modelField: "MODEL_FILE", roleFields: {} } });
  __ran(row("c1", "E1", null), row("c2", "E2", "unreviewed"), row("c3", "E3", "noAdapter"));
  const node = st.topology.nodes[0], server = node.servers.find(one => one.cellId === id);
  const refusal = server.ownLine.refusal, why = mh.MACHINE_PICK.cells.get(id).playTitle;
  if (when !== "refused") {
    server.ownLine = { ...server.ownLine, refusal: null };
    m.nodesLaneHtml("h1");
  }
  const cells = mh.MACHINE_PICK.cells, cell = cells.get(id), plan = new mp.MachinePlan(), build = new mb.MachineBuild();
  plan.set(id, mp.CellMove.of(cell.fit).to("0"), { target: "0", evict: ["read", "stop"].includes(when) ? ["c1"] : [] });
  const map = new mh.MachineMap(node, { cells, plan, chosen: id });
  build.inspected = id;
  build.plan = plan;
  build.admin = build.panel.deps.admin = () => true;
  build.html = (_, host, options) => {
    const power = build.switches(options).power;
    // The start of the plan stands at the foot of the step «Place» (#753), and the foot says why it is shut.
    const { node, taken, partsOf } = options, step = build.cellView({ ...options, room: { node, taken, partsOf } }).place;
    const foot = new PlacePlan(step).html(), button = new Page(foot).querySelector("[data-machine-plan-start]");
    return [!!cell.launch, !button.hasAttribute("disabled"), power.live,
      foot.includes(why), power.words === why, !!map.fit(server).peakShort];
  };
  const buttons = new mmods.MachineModels({ map, build }).buildRailHtml(null);
  const refuse = () => { server.ownLine = { ...server.ownLine, refusal }; };
  const sent = [], notify = words => sent.push(words === why ? "reason" : words);
  const saved = new SavedTarget({ map: () => map, file: s => build.fileOf(s), notify,
    read: async () => { if (when === "read") refuse(); },
    build: s => PlannedBuild.read({ server: s, row: { id: "my-engine" },
      reader: { read: async () => { if (when === "building") refuse(); }, data: { unread: 0, roles: [], groups: [], aliases: [],
        engineIds: [{ number: s.engineId, engine: "my-engine", fromCommands: false, ownLine: s.ownLine }] } } }) });
  let click;
  new mp.MachinePlanStart({
    save: async body => { sent.push(["save", body.config.MODEL_FILE, body.config.ENV]); return { ok: true, cellId: id }; },
    act: async (key, action) => { sent.push([action, key]); if (when === "stop") refuse(); return action === "stop"; },
    phase: async () => "stopped",
  }).bind({ addEventListener: (_, fn) => { click = fn; } }, { plan, target: p => saved.of(p),
    confirm: async () => { sent.push("ask"); return true; }, notify });
  if (when === "press") refuse();
  await click({ target: { closest: sel => sel === "[data-machine-plan-start]" ? {} : null } });
  return [buttons, sent, plan.busy];
};
"""
for cell in ("c2", "c3"):
    for measured in (True, False):
        for when, sent in {
            "refused": ["reason"], "press": ["reason"], "building": ["reason"], "read": ["ask", "reason"],
            "stop": ["ask", ["stop", "c1"], "reason"],
            "allowed": ["ask", ["save", f"{cell}.gguf", "CUDA_VISIBLE_DEVICES=0"], ["start", cell]],
        }.items():
            live = when != "refused"
            name = f"plan_{cell}_{'peak' if measured else 'file'}_{when}"
            PINS.append((name, "", f'await moveStart("{cell}", {json.dumps(measured)}, "{when}")',
                         _j([[live, live, live, not live, not live, measured], sent, False]),
                         f"#772: {name} checks both buttons, the current adapter refusal and every action"))


def main():
    return js_run("js power-step", ".probe_js_power_step.tmp.mjs", PREAMBLE, PINS, STUBS)


if __name__ == "__main__":
    sys.exit(main())
