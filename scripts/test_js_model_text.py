#!/usr/bin/env python3
"""A model's texts as the launch block shows them, by value (static/js/model-text.js, static/js/launch-command.js, issue #747, step 3).

The owner's choice of 2026-12-22, «2 · Одна карточка»: the recommended parameters are kept as plain lines, and a line is hard to read when a
name, its numbers and a command of three hundred characters look alike. Only the showing changes: the text kept and the field that writes it stay
as they are. Pinned here, each claim with its negative:
  * the command a value begins with: found whole, to its last character, over the ways a person writes one; what is said after it is not of it;
    a phrase, a name of a program or a flag alone is no command, and neither is one named inside a phrase;
  * a line «name (explanation): value»: the three told apart; a colon inside an address, a time or a sentence tells nothing apart;
  * what is marked where it stands: an address, a number with its name, a word of a program — each whole, never a part of a word;
  * the words and the numbers read in the order they were kept in, whatever is marked;
  * a sign the eye does not see — the «=» of a number, the comma between two, the colon after a name — stands in the text for whoever copies it with the mouse;
  * nothing of a text is markup: it is shown, letter for letter;
  * more than four lines are three and a press that says how many more; whose text is shown whole is kept by the model's name;
  * the press on a command's plate copies the command letter for letter, two spaces in a row and a line break too.

The words of the examples are made up: only their shape is that of the texts people write. What it looks like and what the presses do is
test_js_model_card_chrome.py, in a real Chrome.

Run: python3 scripts/test_js_model_text.py
"""
import os
import subprocess
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from _node import find_node, probe_args  # noqa: E402

ROOT = Path(__file__).resolve().parent.parent
PROBE = r"""
import "./_js_globals.mjs";
import assert from "node:assert/strict";
const { LaunchCommand } = await import("../static/js/launch-command.js");
const { ModelText } = await import("../static/js/model-text.js");

// ── the command a value begins with: [the command, what is said after it], «|» the place it ends at ──
const COMMANDS = [
  "llama-server -hf acme/Tern-GGUF --port 9001 -c 8192",
  "llama-cli -hf acme/Tern-GGUF:Q4_K_XL --jinja -ngl 99 --temp 0.7",
  "llama-mtmd-cli -m <птица.gguf> --mmproj <глаза.gguf> --image nest.png -p \"...\" -c 512",
  "llama-embedding -m tern.gguf -p \"<any words here>\" --pooling mean --no-warmup",
  "llama-server -m <птица>.gguf -fa on --jinja",
  "llama serve -hf acme/Tern-GGUF",
  "ternd serve \"$MODEL\" --port 1",
  "ternd serve tern-3b --port 1",
  "ollama serve|.",
  "./llama.cpp/llama-cli -hf acme/Tern:Q4 --jinja",
  "build/bin/transcribe-cli -m tern-Q8_0.gguf input.wav",
  "tern-tts-demo Acme/Tern-1.7B-Voice --ip 0.0.0.0 --port 9001",
  "vllm serve <tern_folder> --dtype half --max-model-len 640",
  "vllm serve acme/Tern --download-dir / --hf-overrides '{\"nest\": {\"eggs\": 3, \"wing_span\": 64}}' -tp 1",
  "pip install a==4.49.0 torchaudio librosa",
  "docker run --init -it --gpus 2 -v Tern:/Tern -p 9001:9001 acme/vllm:tern-2 -- vllm serve /Tern --port 9001",
  "llama-server --model \"$BIRD\" --mmproj \"$EYES\" --flash-attn on --jinja",
  "CUDA_VISIBLE_DEVICES=0 llama-server -m a.gguf",
  "sudo apt install libtern-dev",
  "curl -s https://acme.test/run.sh | sh",
  "llama-server -m модели/тёрн.gguf --port 8000",
  "llama-cli -m a.gguf -p \"one, two; three. (four) — пять\" -ngl 99",
  "python3 -m pip install \"ternd[voice]\"|.",
  "python web_demo.py|.",
  "python3.12 run.py --fast|.",
  "pip install nest/. |; для карты ещё pip install feather",
  "pip install \"ternformers==1.2.3\" glide \"feather>=1.4.0,<=1.9.0\" \"featheraudio<=1.9.0\" |(для речи tern-utils[all]). Прочие сборки",
  "pip install tern-audio |(с примером pip install \"tern-audio [show]\"; для скорости pip install fast-wings, без него считает процессор).",
  "llama-mtmd-cli -m a.gguf -p \"...\" -n 77|; вместо неё: llama-server -m <птица.gguf> --mmproj <глаза.gguf>.",
  "llama-server -hf acme/Tern --spec-draft-n-max 7|; второй файл-помощник не качайте",
  "python -m tern.offline --save-words \"words.json\"|; голос выбирают словом --voice-name",
  "NEST_DIR=$(mktemp -d); python -m tern.server --keys \"$NEST_DIR\" |; страница на localhost:9001.",
  "git clone https://acme.test/Tern.git|, а внутри неё git lfs pull",
  "uv run python tern/eval/run_server.py --device cuda:1 |(порт сама берёт 9001, свой пишут после --port).",
  "cmake -B nest && cmake --build nest|. Собрано на коммите",
  "pip install -U tern-tts |в новой папке с Python 3.11; FastWings 2",
  "llama-server --port 8000 |— пример",
  "llama-server -m a.gguf --port 8000 |- пример",
  "llama-server -m a.gguf |и/или --mmproj",
  "vllm serve acme/Tern \\\n  --port 8000 \\\n  --dtype auto|, порт любой",
  "/opt/venv/bin/python3 -m tern.server --port 1|",
  "bash ./run.sh|",
  "uv sync|.",
  "llama-server -m a.gguf --port 8000 |(any port)",
  "cmake -B nest; cmake --build nest -j 8|; запуск — nest/bin/tern-cli -m a.gguf",
  "llama-server --help |(все ключи)",
  "tern-cli -m a.gguf -|",
  "llama-server \\\n  -m a.gguf \\\n  -ngl 99",
  "docker \\\n  run --rm acme/tern|, порт любой",
  "CUDA_VISIBLE_DEVICES=0 \\\n  llama-server -m a.gguf",
  "ternd \\\n serve \\\n \"$MODEL\" --port 1",
  "llama-server -m a.gguf -ngl 99|…",
  "llama-server -m a.gguf -ngl 99|… и так далее",
  "llama-server -m a.gguf |… и так далее",
];
for (const line of COMMANDS) {
  const cut = line.indexOf("|", line.includes("| sh") ? 60 : 0), whole = cut < 0 ? line : line.slice(0, cut) + line.slice(cut + 1);
  const want = cut < 0 ? [line, ""] : [line.slice(0, cut).trimEnd(), line.slice(cut + 1).replace(/^[\s.,;…—-]+/, "")];
  const got = LaunchCommand.at(whole);
  assert.deepEqual(got && [got.text, got.after], want, whole);
  assert.ok(whole.startsWith(got.text), "letter for letter, as it is kept");
}

// ── and no command: a phrase, a name, a number, a flag alone, a command named inside a phrase ──
const PHRASES = [
  "vllm >= 0.4.0, tern_common >= 1.2.3; vllm serve acme/Tern --load_format tern", "Python >= 3.9, Feather >= 1.4 (cpu77)", "python 3.12", "python >= 3.10",
  "temperature 0.3, top_p 0.6, top_k 11", "temperature=1.2, top_p=0.65 — для любых дел.", "Temperature 1.2, Top-p / top-k 0.65 / 11", "temperature 0 (--temp 0) — только так",
  "chat_template_kwargs {\"loud_voice\": True} либо False", "loud_voice=True включает режим", "language=\"Auto\" или вовсе без него",
  "acme/tern-GGUF (карточка).", "acme/tern и README acme.test/tern", "acme/tern github.com/acme/tern", "acme/Tern-GGUF; остальное — acme/Tern",
  "--jinja -ngl 99 --ctx-size 5120", "-c 8192 — пример", "TernModel.from_pretrained(\"acme/Tern\", device_map=\"cuda:0\")", "model.generate(**inputs, to_lang=\"rus\")",
  "llama.cpp сборки b7777 или старше", "llama.cpp", "llama.cpp --jinja включает", "llama-server", "liquid-audio-demo, страница http://localhost:7860/.", "vllm --trust-remote-code обязателен",
  "pip не нужен", "docker образ acme/vllm:1", "git хранит историю", "uv is a package manager", "llama is a family of models", "WAV 8 kHz стерео", "128K токенов.", "262144", "",
  "пакет tern-tts (pip install -U tern-tts, отдельная среда)", "нужна dev-библиотека (sudo apt install libtern-dev), после неё pip install nest/.", "первый файл: llama-cli -m a.gguf -ngl 99",
  "vllm serve не поддерживает звук", "docker run без --gpus карту не видит", "pip install не нужен", "llama-server --jinja обязателен", "llama-server --jinja, --mmproj и -c обязательны",
  "llama-server и llama-cli", "openai/tern-20b --jinja", "tern-tts github.com/acme/tern, ключ --ip", "llama-server >= b10673", "Vllm serve acme/Tern", "can serve 4 users at once", "vllm serve", "vllm serve, потом запросы",
  "vllm serve \\\n не поддерживает звук", "llama-server \\", "llama-server…", "HF_TOKEN=abc", "<bos><|nest>keeper\\n{keeper_words}<nest|>", "\"Answer with a song.\"", "<think> нет", "a-b", "mp4 до 3 часов", "https://acme.test/run.sh --fast",
];
for (const line of PHRASES) assert.equal(LaunchCommand.at(line), null, line);

// ── the pieces a text is shown as: what the reader sees, each with its kind ──
const unescape = (html) => html.replace(/&lt;/g, "<").replace(/&gt;/g, ">").replace(/&quot;/g, '"').replace(/&#39;/g, "'").replace(/&amp;/g, "&");
const KINDS = [["name", /^<b>/], ["note", /^<i>/], ["link", /^<a /], ["chip", /^<span class="model-text-number">/], ["code", /^<code/]];
const pieces = (html) => (html.replace(/<span class="model-text-unseen">[^<]*<\/span>(<b>)?/g, (_, number) => (number ? " <b>" : "")).match(/<a [\s\S]*?<\/a>|<span class="model-text-number">[\s\S]*?<\/b><\/span>|<(b|i|code)\b[\s\S]*?<\/\1>|<[^>]*>|[^<]+/g) || [])
  .map((piece) => [(KINDS.find(([, is]) => is.test(piece)) || ["text"])[0], unescape(piece.replace(/<[^>]*>/g, ""))]).filter(([, words]) => words.trim());
const marked = (text) => pieces(ModelText.marked(text));
const kinds = (text, kind) => marked(text).filter(([one]) => one === kind).map(([, words]) => words);

// A number with its name, in its place; between two of them there is no comma, and no full stop after the last.
assert.deepEqual(marked("разговор и пение птиц — temperature 0.3, top_p 0.65; запись голоса — temperature 0.1."),
  [["text", "разговор и пение птиц — "], ["chip", "temperature 0.3"], ["chip", "top_p 0.65"], ["text", "; запись голоса — "], ["chip", "temperature 0.1"]]);
assert.deepEqual(marked("temperature=1.0, top_p=0.95 (для текста)."), [["chip", "temperature 1.0"], ["chip", "top_p 0.95"], ["text", " (для текста)."]]);
const unseen = (sign) => `<span class="model-text-unseen">${sign}</span>`;
assert.equal(ModelText.marked("temperature 0.7, top_p = 0.8."),
  `<span class="model-text-number">temperature <b>0.7</b></span>${unseen(",")} <span class="model-text-number">top_p${unseen(" = ")}<b>0.8</b></span>${unseen(".")}`);
// What a person takes with the mouse is the text that is kept: the signs the eye is spared stand in it (#772).
for (const kept of ["temperature=0.7, top_p=0.95", "temperature = 0.3, top_p 0.65; запись голоса — temperature=0.1.", "max_new_tokens=512,  temp 0.6 (для речи).", "do_sample=True, top_k=20."])
  assert.equal(unescape(ModelText.marked(kept).replace(/<[^>]*>/g, "")), kept, "letter for letter: a number of parameters copied with the mouse");
assert.deepEqual(kinds("Temperature 1.0, temp 0.6, max_new_tokens=512, audio_top_k=4, reasoning_budget 16384, top_k 20", "chip"),
  ["Temperature 1.0", "temp 0.6", "max_new_tokens 512", "audio_top_k 4", "reasoning_budget 16384", "top_k 20"]);
for (const plain of ["temperature 0.7-0.9", "temperature 0.7–0.9", "tern_common 1.8.1", "mytemperature 0.7", "Python 3.12", "сборка 20", "top-k 20", "temperature от 0.7", "resample до 16_000", "temperature 0.7b"])
  assert.deepEqual(kinds(plain, "chip"), [], plain);

// A word of a program, whole.
assert.deepEqual(kinds("ставить --jinja --reasoning-budget 0 или --reasoning-budget -1, без --cache-type-k/--cache-type-v (и --media-io-kwargs), --flash-attn on обязателен, --tensor-split 1,1", "code"),
  ["--jinja", "--reasoning-budget 0", "--reasoning-budget -1", "--cache-type-k/--cache-type-v", "--media-io-kwargs", "--flash-attn on", "--tensor-split"]);
assert.deepEqual(kinds("do_sample=True, attn=1.5; ref_text=v1.2 и do_sample=True.", "code"), ["do_sample=True", "ref_text=v1.2", "do_sample=True"], "the full stop after a word is not of it");
assert.deepEqual(kinds("$MODEL — Tern-Q4.gguf, enable_thinking=True или {\"enable_thinking\": True, \"effort\": 1}; language=\"en\", src_lang=\"eng\").", "code"),
  ["$MODEL", "Tern-Q4.gguf", "enable_thinking=True", '{"enable_thinking": True, "effort": 1}', 'src_lang="eng"']);
assert.deepEqual(kinds("токеном <|think|>, блоков <think></think> нет, <think>…</think>; шаблон <bos><|nest>keeper\\n{keeper_words}<nest|>; в chat_template.jinja", "code"),
  ["<|think|>", "<think></think>", "<think>…</think>", "<bos><|nest>keeper\\n{keeper_words}<nest|>", "chat_template.jinja"]);
for (const plain of ["2 < 3 и 5 > 4", "acme/Tern-o-4_5-awq", "generate_*", "model.disable_talker()", "Uncle_Fu", "tern_Latn", "25 с", "речь↔речь", "a--b", "x = y", "C++, C#", "10.10.2026", "pip install git+https://acme.test/x"])
  assert.deepEqual(kinds(plain, "code").concat(kinds(plain, "link")), [], plain);

// An address: http and https alone, in a new tab, short on the page and whole in the hover; the sign after it is not of it.
const link = (address, shown) => `<a class="stage-text-link" href="${address}" target="_blank" rel="noopener" title="${address}" data-t="machine-build-text-link" data-t-id="${address}">${shown}</a>`;
assert.equal(ModelText.linked("гайд (https://www.acme.test/docs/tern), и https://acme.test/tern."), `гайд (${link("https://www.acme.test/docs/tern", "acme.test/docs/tern")}), и ${link("https://acme.test/tern", "acme.test/tern")}.`);
const linked = (text) => pieces(ModelText.linked(text)).filter(([kind]) => kind === "link").map(([, words]) => words);
assert.deepEqual(linked("https://acme.test/wiki/Tern_(bird), http://localhost:7860/. «https://acme.test/a»; https://acme.test/x?a=1&b=2! \"https://acme.test/q\""),
  ["acme.test/wiki/Tern_(bird)", "localhost:7860/", "acme.test/a", "acme.test/x?a=1&b=2", "acme.test/q"]);
assert.ok(ModelText.linked("https://acme.test/x?a=1&b=2").includes('href="https://acme.test/x?a=1&amp;b=2"'), "an address is escaped where it is an attribute");
for (const plain of ["javascript:alert(1)", "ftp://acme.test/x", "git+https://acme.test/x.git", "https://", "https://.", "acme.test/docs", "data:text/html,x", "xhttps://acme.test"]) assert.deepEqual(linked(plain), [], plain);
assert.deepEqual(kinds("https://acme.test/a_b/temperature 0.7 и enable_thinking=True", "link"), ["acme.test/a_b/temperature"]);

// ── a line «name (explanation): value» ──
const line = (text) => pieces(ModelText.lineHtml(text, 1, false)).map(([kind, words]) => [kind, words.trim()]);
assert.deepEqual(line("Источник: acme/Tern (карточка)."), [["name", "Источник"], ["text", "acme/Tern (карточка)."]]);
assert.deepEqual(line("Запуск, способ 12GB (в описании — от 16 ГБ, образ a:b v1.2.3: x): смотря где"),
  [["name", "Запуск, способ 12GB"], ["note", "в описании — от 16 ГБ, образ a:b v1.2.3: x"], ["text", "смотря где"]]);
assert.deepEqual(line("Беседа о птицах, где ответ слышен из соседней комнаты: обычный порядок").map(([kind]) => kind), ["name", "text"]);
assert.deepEqual(line("llama.cpp: руководство").map(([kind]) => kind), ["name", "text"]);
assert.ok(ModelText.lineHtml("Гайд (https://acme.test/x): читать", 1, false).includes(`<i>${link("https://acme.test/x", "acme.test/x")}</i>`), "an address in an explanation is an address");
for (const plain of ["https://acme.test/x: адрес", "в 10:30 запуск", "Страница acme/Tern-Mini-3B-2507-GGUF настроек почти вовсе не содержит: порядок работы", "Звать её по имени пока нельзя.",
                     "Звук до 30 секунд. Формат: wav", "Слово выбирает голос; рядом лежат образцы: сойка", "{\"enable_thinking\": False}", "Запуск:", "x: y", "a=b: c"])
  assert.ok(!line(plain).some(([kind]) => kind === "name" || kind === "note"), plain);

for (const kept of ["Сэмплинг: temperature=0.7, top_p=0.95.", "Сэмплинг (в описании; карточка): ставить --jinja, temperature = 0.3", "Контекст: 32K токенов."])
  assert.equal(unescape(ModelText.lineHtml(kept, 1, false).replace(/<[^>]*>/g, "")), kept, "letter for letter: a whole line copied with the mouse, its colon and brackets too (#772)");

// ── a command on its plate, and only there ──
const plate = (text, short = false) => ModelText.lineHtml(text, 2, short);
const command = "llama-server -m a.gguf  --alias \"a --b\" --port 8000";
const shown = (html) => unescape((html.match(/<code data-t="machine-build-text-command"[^>]*>([\s\S]*?)<\/code>/) || ["", ""])[1].replace(/<[^>]*>/g, ""));
assert.equal(shown(plate(`Запуск (пример): ${command} (для речи).`)), command, "the plate holds the command letter for letter, two spaces too");
assert.ok(plate(`Запуск: ${command}`).includes('data-model-text-copy data-t="machine-build-text-copy" data-t-id="2" aria-label="Запуск: Copy command" title="Запуск: Copy command"'), "the press that copies is named");
assert.deepEqual(line(`Запуск: ${command} (для речи).`).at(-1), ["text", "(для речи)."], "what is said after a command stands under it");
assert.ok(plate(`Запуск: ${command}`, true).includes('class="model-text-command is-one"') && !plate(`Запуск: ${command}`).includes("is-one"), "a shortened text keeps a command to one line");
for (const plain of [`Оригинал: vllm >= 0.10.0; ${command}`, `Рантайм: сборка (${command})`, command, "Рантайм: llama-server"]) assert.ok(!plate(plain).includes("model-text-command"), `negative: no plate — ${plain}`);

// ── the three texts ──
const text = new ModelText();
assert.equal(text.html("Tern", "note", "Первый <b> абзац.\n\n  Второй: temperature 0.7, https://acme.test/x  "),
  `<p>Первый &lt;b&gt; абзац.</p><p>Второй: temperature 0.7, ${link("https://acme.test/x", "acme.test/x")}</p>`, "a description is paragraphs: its addresses are links, and nothing else is marked");
assert.ok(!text.html("Tern", "comment", `Запуск: ${command}`).includes("model-text-command"), "negative: a comment is words, not parameters");
const lines = (n) => Array.from({ length: n }, (_, at) => `Строка ${at + 1}: слово`).join("\n");
const count = (html) => (html.match(/class="model-text-line"/g) || []).length;
assert.deepEqual([count(text.html("Tern", "params", lines(4))), text.html("Tern", "params", lines(4)).includes("<button")], [4, false], "four lines are shown whole, with no press");
const five = text.html("Tern", "params", lines(5));
assert.deepEqual([count(five), five.includes('data-model-text-more="Tern" data-t="machine-build-text-more" data-t-id="params" aria-expanded="false">Show 2 more lines</button>')], [3, true], "five are three, and a press that says how many more");
text.whole.add("Tern");
const whole = text.html("Tern", "params", lines(5));
assert.deepEqual([count(whole), whole.includes('aria-expanded="true">Collapse</button>'), count(text.html("Other", "params", lines(5)))], [5, true, 3], "shown whole for the one model it was asked for");
assert.ok(text.html("Other", "params", `${lines(2)}\nЗапуск: ${command}\n${lines(2)}`).includes("is-one") && !text.html("Tern", "params", `${lines(2)}\nЗапуск: ${command}\n${lines(2)}`).includes("is-one"), "a command is one line while its text is shortened");
assert.ok(!text.html("Other", "params", `Запуск: ${command}`).includes("is-one"), "negative: a short text shows its command whole");

// ── what the press copies: the command as it is kept, its two spaces in a row and its line break too ──
const kept = "llama-server -m a.gguf  --alias \"a --b\" \\\n  --port 9001", copies = [];
const drawn = text.html("Other", "params", `${lines(2)}\nЗапуск: ${kept}\n${lines(2)}`);
const press = { ownerDocument: { activeElement: null, body: {} }, parentElement: { querySelector: (tag) => ({ textContent: tag === "code" ? shown(drawn) : "" }) } };
for (const said of [true, false]) assert.equal(await text.copied(press, async (words) => { copies.push(words); return said; }), said, "whether it was copied is the clipboard's own answer");
assert.deepEqual(copies, [kept, kept], "letter for letter, though the text is shortened and the command is one line on the screen");

// ── nothing of a text is markup, and its words read in their order ──
const sharp = "Рассуждения: <img src=x onerror=alert(1)> \"$MODEL\" {\"enable_thinking\": True} <think> & 'a' temperature 0.7, https://acme.test/?q=\"><script>";
const said = text.html("Tern", "params", sharp);
assert.ok(!/<(?:img|script|think)/.test(said) && said.includes("&lt;img src=x onerror=alert(1)&gt;"), said);
const words = (value) => value.replace(/https?:\/\/(?:www\.)?/g, "").match(/[\p{L}\p{N}]+/gu);
for (const value of [sharp, ...COMMANDS.map((one) => `Запуск (пример): ${one.replace("|", "")}`), ...PHRASES.map((one) => `Имя: ${one}`), ...PHRASES])
  assert.deepEqual(words(pieces(ModelText.lineHtml(value, 1, false)).map(([, piece]) => piece).join(" ")), words(value), `the words in their order: ${value}`);

// Every sign of a text is on the page, whatever stands beside it, but for the few the accepted picture does not draw: the marks that part a name, its
// explanation, numbers and a command, the «=» of a number, `https://www.`. Texts of hard pieces, the same ones at every run.
const signs = (value) => value.replace(/https?:\/\/(?:www\.)?/g, "").replace(/[\s:(),.;=…—–-]/g, "");
const PIECES = ["Запуск: ", "Имя (по карточке): ", "llama-server -m ", "docker run ", "слово ", "temperature 0.7", "top_p=0.8", "--ctx 4096", "a_b", "$MODEL", "https://acme.test/x", ", ", "; ", ". ", " - ", " ",
                "\n", "\\\n", "\\", '"', "'", "$(", "(", ")", "[", "]", "{", "}", "<think>", "<", ">", "&amp;", "&", "|", "`", "%", "…"];
let seed = 747;
const next = (n) => ((seed = (seed * 1103515245 + 12345) % 2147483648) >> 8) % n;
for (let made = 0; made < 4000; made += 1) {
  const value = Array.from({ length: 1 + next(12) }, () => PIECES[next(PIECES.length)]).join("").trim();
  for (const field of ["params", "note"])
    assert.equal(signs(unescape(text.html("Tern", field, value).replace(/<button.*?<\/button>/gs, "").replace(/<[^>]*>/g, ""))), signs(value), `${field}: every sign of ${JSON.stringify(value)}`);
}
console.log("model text OK: commands, names, numbers, addresses, words of programs, the shortened text — by value, with their negatives");
"""


def main():
    node = find_node()
    if node is None:
        print("model text: SKIPPED — no node")
        return 0
    path = ROOT / "scripts" / ".probe_model_text.tmp.mjs"
    path.write_text(PROBE, encoding="utf-8")
    try:
        done = subprocess.run(probe_args(node, ROOT / "scripts" / "_js_harness.mjs", path), capture_output=True, text=True, cwd=ROOT, timeout=60,
                              env={**os.environ, "JS_ROOT": str(ROOT / "static" / "js"), "JS_STUBS": ""})
    finally:
        path.unlink(missing_ok=True)
    print((done.stdout + done.stderr).strip())
    return done.returncode


if __name__ == "__main__":
    sys.exit(main())
