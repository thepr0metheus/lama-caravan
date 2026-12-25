#!/usr/bin/env python3
"""Pin a linked package's form and saved values against the real editor (#406).

#651 step 5.4c: the fields are named by the package's own words for them (`words.fields`), else by the field itself, and typed as plain
words — the page reads no meaning of the dictionary for them, and asks for none (no /api/launch-sets). The row below still carries
`paramCarriers` with a list for the cache: a stale dictionary the form must not read."""
import sys

from _js_pins import run

PREAMBLE = r"""
import "./_js_globals.mjs";
const le = await import("../static/js/llama-edit.js");
const { CellConfig } = await import("../static/js/cell-config.js");
const { FormFields } = await import("../static/js/form-fields.js");
const { readConfigForm } = await import("../static/js/form.js");
const { CELL_FORM, submitRemoteLlamaStart } = await import("../static/js/remote-cells.js");
const { setState, setTopology } = await import("../static/js/state.js");
const id = "sierra-serve";
const row = { id, words: { name: { en: "Sierra serve" }, fields: { CTX_SIZE: { en: "Context, tokens", ru: "Контекст, токены" } } },
  sharedPicker: "source", modelField: "MODEL_FILE",
  artifacts: ["llm-gguf"], start: { fields: ["CTX_SIZE", "KV_CACHE_DTYPE", "MMPROJ_FILE"], extra: true },
  paramCarriers: { context: { fields: ["CTX_SIZE"], choices: [] },
    "kv-cache": { fields: ["KV_CACHE_DTYPE"], choices: ["q4_0", "q8_0"] },
    parallel: { fields: ["PARALLEL"], choices: [] } } };
const el = (value = "") => ({ value, style: { display: "none", removeProperty() {}, setProperty() {} }, dataset: {}, textContent: "", innerHTML: "",
  querySelector: () => null, querySelectorAll: () => [], closest: () => null, classList: { add() {}, remove() {} } });
const saved = { RUNNER: id, MODEL_FILE: "m/q.gguf", CTX_SIZE: "8192", KV_CACHE_DTYPE: "q8_0", MMPROJ_FILE: "m/projector.gguf",
  PARALLEL: "7", EXTRA_ARGS: "--verbose", ENV: "OMP_NUM_THREADS=4" };
const panel = () => globalThis.__fields["tr-packageFields"];
const html = () => panel().innerHTML;
const env = () => globalThis.__fields["tr-envFields"].style.display !== "none";
const wait = () => new Promise((resolve) => setImmediate(resolve));
const open = async (runner = row, kept = false, engine = { id, package: "link" }) => {
  setState({ config: {}, runners: [{ id: "custom", sharedPicker: "ignored" }, ...(runner ? [runner] : [])], models: [], artifacts: [] });
  CELL_FORM.held.cellId = kept ? "c1" : "";
  CELL_FORM.held.hostId = "h1";
  setTopology({ nodes: kept ? [{ servers: [{ cellId: "c1", isSlot: true, slotConfig: saved }] }] : [] });
  globalThis.__fetchReply["/api/engine-catalog"] = { engines: [engine] };
  le.applyConfigToForm(saved, "tr-");
  await wait();
};
function reset() {
  globalThis.__fetchReply = {};
  globalThis.__fetchCalls.length = 0;
  globalThis.__fields = { toast: el(), cellEditor: el(), "tr-CELL_KIND": el(), "tr-RUNNER": el(),
    "tr-MODEL_FILE": el(), "tr-packageFields": el(), "tr-envFields": el(), "tr-ENV": el() };
}
"""

PINS = [
    ("fields", "await open();",
     r'[...html().matchAll(/data-package-field="([^"]+)"/g)].map((match) => match[1])',
     '["CTX_SIZE","KV_CACHE_DTYPE","MMPROJ_FILE","EXTRA_ARGS"]',
     "пакет по ссылке показывает три поля строки и EXTRA_ARGS"),
    ("titles_and_kinds", "await open();",
     r'[/Context, tokens<\/label>/.test(html()), /KV_CACHE_DTYPE<\/label>/.test(html()), /MMPROJ_FILE<\/label>/.test(html()),'
     r' /<input type="text"[^>]*data-package-field="CTX_SIZE"/.test(html()), /<input type="text"[^>]*data-package-field="KV_CACHE_DTYPE"/.test(html()),'
     r' /<select|type="number"|KV cache type|Context window/.test(html()),'
     r' globalThis.__fetchCalls.some((call) => call.path === "/api/launch-sets")]',
     "[true,true,true,true,true,false,false]",
     "#651, 5.4c: подпись — слова пакета о поле, иначе имя поля; ввод — простое поле. negative: ни выбора, ни числа, ни подписи "
     "словаря, словарь не запрошен"),
    ("restored", "await open(row, true);",
     r'[html().includes(`value="8192"`), html().includes(`data-package-field="KV_CACHE_DTYPE" value="q8_0"`),'
     r' html().includes(`value="m/projector.gguf"`), html().includes("--verbose")]',
     "[true,true,true,true]", "форма открывает сохранённые слова полей и EXTRA_ARGS"),
    ("extra_and_env", "await open();",
     r'[html().includes(`data-package-field="EXTRA_ARGS"`), env()]',
     "[true,true]", "{extra} открывает EXTRA_ARGS, пакет открывает ENV"),
    ("no_extra", "await open({ ...row, start: { ...row.start, extra: false } });",
     r'[html().includes(`data-package-field="CTX_SIZE"`), html().includes(`data-package-field="EXTRA_ARGS"`), env()]',
     "[true,false,true]", "без {extra} остаются поля и ENV, EXTRA_ARGS скрыт"),
    # What the window of /engines asks before it names a field to a person (#760): the fields the form draws, and no other.
    ("fields_said_as_shown", 'const modelFiles = ["MODEL_FILE", "MMPROJ_FILE", "SPEC_DRAFT_MODEL_FILE"];'
     ' const drawn = async (start) => { await open({ ...row, modelFiles, start }); const form = FormFields.of(id);'
     ' return ["CTX_SIZE", "KV_CACHE_DTYPE", "MMPROJ_FILE", "SPEC_DRAFT_MODEL_FILE", "EXTRA_ARGS", "CHAT_TEMPLATE_FILE", "COMMAND", "ENV", "MODEL_FILE"].map((field) => [field,'
     ' field === "ENV" ? env() : field === "MODEL_FILE" || html().includes(`data-package-field="${field}"`), form.shows(field)]); };',
     r'await (async () => { const said = [await drawn(row.start), await drawn({ ...row.start, extra: false }), await drawn({ unreadable: "bad start line" })];'
     r' return [said.flat().filter(([, there, says]) => there !== says), ...said.map((one) => one.filter(([, there]) => there).map(([field]) => field))]; })()',
     '[[],["CTX_SIZE","KV_CACHE_DTYPE","MMPROJ_FILE","EXTRA_ARGS","ENV","MODEL_FILE"],["CTX_SIZE","KV_CACHE_DTYPE","MMPROJ_FILE","ENV","MODEL_FILE"],["MODEL_FILE"]]',
     "FormFields говорит о поле пакета то же, что рисует форма: поля строки, свои слова только с {extra}, переменные. negative: строка, которую не прочесть, не рисует "
     "ни поля; файл, который движок читает, а строка не называет, поля не имеет"),
    ("absent", "await open(null, true);",
     r'[/\[start\]/.test(html()), html().includes("data-package-field"), env()]',
     "[true,false,false]", "сохранённая ячейка без [start] показывает только причину"),
    ("unreadable", 'await open(null, true, { id, package: "link", unreadable: "bad start line" });',
     r'[html().includes("bad start line"), html().includes("data-package-field"), env()]',
     "[true,false,false]", "сохранённая ячейка показывает отказ каталога"),
    ("new_without_runner", "await open(null);",
     r'[html(), env()]', '["",false]', "новая ячейка не предлагает пакет без раннера"),
    ("save", "await open({ ...row, start: { ...row.start, extra: false } });"
     ' panel().querySelectorAll = () => [{ dataset: { packageField: "CTX_SIZE" }, value: "4096" }];',
     r'await (async () => { await submitRemoteLlamaStart({ confirmed: true });'
     r' const call = globalThis.__fetchCalls.find((entry) => entry.path === "/api/topology/server-cell/save-config");'
     r' const config = JSON.parse(call.body).config; return [config.CTX_SIZE, config.ENV, config.MODEL_FILE,'
     r' Object.hasOwn(config, "PARALLEL"), Object.hasOwn(config, "EXTRA_ARGS")]; })()',
     '["4096","OMP_NUM_THREADS=4","m/q.gguf",false,false]', "форма сохраняет правку, ENV и модель, отбрасывает поля вне строки"),
    ("model_field", 'await open({ ...row, modelField: "MMPROJ_FILE" });',
     r'[globalThis.__fields["tr-MODEL_FILE"].value, readConfigForm("tr-").MMPROJ_FILE, html().includes(`data-package-field="MMPROJ_FILE"`)]',
     '["m/projector.gguf","m/projector.gguf",false]', "общий выбор загружает и сохраняет поле модели из реестра без второго поля"),
    ("flag", 'await open({ ...row, start: { fields: ["ENABLE_FLASH_ATTN"], extra: false },'
     ' paramCarriers: { "flash-attention": { fields: ["ENABLE_FLASH_ATTN"], choices: [] } } });',
     r'[/<input type="text" id="tr-package-ENABLE_FLASH_ATTN" data-package-field="ENABLE_FLASH_ATTN" value="">/.test(html()), /<select/.test(html())]',
     "[true,false]", "#651, 5.4c: поле флага — простое поле, пустое — слово движка; negative: смысл словаря не делает из него выбор"),
    ("config", 'const config = CellConfig.of(saved, [{ ...row, start: { ...row.start, extra: false } }]);',
     r'[config.CTX_SIZE, config.KV_CACHE_DTYPE, config.MMPROJ_FILE, config.MODEL_FILE,'
     r' Object.hasOwn(config, "PARALLEL"), Object.hasOwn(config, "EXTRA_ARGS")]',
     '["8192","q8_0","m/projector.gguf","m/q.gguf",false,false]', "общая сборка конфига сохраняет только поля строки и модель"),
]

if __name__ == "__main__":
    sys.exit(run("package-fields", "_js_probe_package_fields.mjs", PREAMBLE, PINS))
