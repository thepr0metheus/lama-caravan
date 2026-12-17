import { CaravanIcon } from "./caravan-icons.js";
// What a model DOES — as opposed to what launches it.
//
// The vocabulary and what a cell does live twice, here and in rust/crates/admin/src/common/model_jobs.rs,
// because both the server and the browser decide by them; both are run against
// ONE table of cases, contract/model_jobs.json, and diverging twins is exactly
// the defect that put the rule in a file of its own. What a row of the model
// picker does is decided here alone, against the same table: the program never
// asks it (its twin there was called by tests only, and went with issue #363).
//
// The vocabulary is about INPUT → OUTPUT, because that is what the operator is
// choosing between:
//
//     llm               text → text
//     embed             text → vectors
//     asr               speech → text
//     tts               text → speech
//     translate         text → text in another language
//     speech-translate  speech → text in another language
//     voice-chat        speech (or text) → speech: a model you talk to, and it talks back
//     robot-policy      camera frames + robot state + instruction → robot actions
//
// `speech-translate` is separate from `asr` on purpose: SeamlessM4T returns the
// TARGET language only and never produces a transcript of the source, so a
// consumer picking it up as a recognizer would get a translation labelled as a
// transcription.

import { AliasRoles } from "./alias-roles.js";

//: The vocabulary, one row per job, in the order chips are drawn in — what each
//: job is said by, side by side, as the program's ModelKind::WORK holds its own
//: (rust/crates/rules/src/model_kind.rs):
//:   mark, label — how a job is drawn: the mark and the i18n key of its label.
//:     Here, beside the vocabulary itself, because BOTH surfaces draw it — the
//:     picker row and the cell card. They each held their own copy for a day,
//:     written differently (emoji literals in one, \u escapes in the other),
//:     which is precisely how two copies of one fact stop looking like copies
//:     and then quietly disagree. `speech-translate` wears both marks: it is the
//:     compound job, and a lone globe would read as plain text translation.
//:   window — what the length of one request of the job is measured in:
//:     "tokens" for a job that reads text, "audio" for one that hears a
//:     recording (its window is a length of sound), "none" for a job whose
//:     window no page draws — a voice, a talk, a robot. The board draws a
//:     cell's window by it (topology-nodes.js) and /models says by it which
//:     models take a window in tokens (model-facts.js TOKEN_JOBS); a list of
//:     four engine ids decided the board's until issue #450.
//: One row per job, not a table per fact: the job `translate` is written once
//: here (scripts/check_engine_names.py counts the lines that name it, and that
//: list only melts).
const WORK = [
  { job: "llm", mark: "text", label: "jobLlm", window: "tokens" },
  { job: "embed", mark: "embedding", label: "jobEmbed", window: "tokens" },
  { job: "asr", mark: "asr", label: "jobAsr", window: "audio" },
  { job: "tts", mark: "tts", label: "jobTts", window: "none" },
  { job: "translate", mark: "translation", label: "jobTranslate", window: "tokens" },
  { job: "speech-translate", mark: "speech-translate", label: "jobSpeechTranslate", window: "audio" },
  { job: "voice-chat", mark: "voice", label: "jobVoiceChat", window: "none" },
  { job: "robot-policy", mark: "robot", label: "jobRobotPolicy", window: "none" },
];

//: The whole vocabulary. Order is the order chips are drawn in.
export const JOBS = WORK.map((row) => row.job);
export const JOB_ICONS = Object.fromEntries(WORK.map((row) => [row.job, row.mark]));
export const JOB_MARKS = Object.fromEntries(WORK.map((row) => [row.job, CaravanIcon.html(row.mark)]));
export const JOB_LABELS = Object.fromEntries(WORK.map((row) => [row.job, row.label]));
export const JOB_WINDOWS = Object.fromEntries(WORK.map((row) => [row.job, row.window]));

// Whether work of these jobs takes its window as a length of sound: a cell that
// does one of them is a speech cell on the board, whatever launches it, and the
// CTX_SIZE its config carries is no window of its. No job, or a word outside the
// vocabulary, takes none — a window nobody said is not guessed.
export function windowInSound(jobs) {
  return (Array.isArray(jobs) ? jobs : []).some((job) => JOB_WINDOWS[job] === "audio");
}

//: Words a cell may report in `kinds` that mean one of ours. Cell servers grew
//: their own spellings before there was a vocabulary, so a dotted kind is read
//: by its first segment and the aliases carry the rest.
const KIND_ALIASES = {
  stt: "asr",
  asr: "asr",
  tts: "tts",
  translate: "translate",
  "speech-translate": "speech-translate",
  llm: "llm",
  embed: "embed",
  // How the engines next to the cells say it of their models: LM Studio types
  // each one "llm", "vlm" (vision-language — text out, a chat model) or
  // "embedding".
  vlm: "llm",
  embedding: "embed",
  "voice-chat": "voice-chat",
  "robot-policy": "robot-policy",
  // A vision-language-action model, as the field calls it.
  vla: "robot-policy",
};

// The vocabulary's order, not the caller's — so two cells reporting the same
// pair of jobs draw the same pair of chips in the same places.
function ordered(found) {
  return JOBS.filter((job) => found.has(job));
}

// What a runner does, from its registry row: the words its package says (`engine.jobs`, carried as `jobs`), in the
// vocabulary's order. A row whose package says nothing (a typed command, an engine next to the cells) does nothing named.
function jobsOfRow(row) {
  return ordered(new Set(Array.isArray(row?.jobs) ? row.jobs : []));
}

// Deterministic specialist for a checkpoint's job chip. Compatibility is decided separately.
export function stOwnerIn(runners, arch) {
  const a = String(arch || "");
  if (!a || !Array.isArray(runners)) return null;
  return runners.reduce((best, row) => (row?.stArchs || []).includes(a) && (!best || row.id < best.id) ? row : best, null);
}

// What a model in the picker does, from the row the picker already has and the runners' registry rows (`runners`: each with
// the jobs its package says and the architectures it claims — issue #363; the program's rows, contract/controller.json, are
// what the table of cases runs against). An unknown kind answers with nothing: a row whose job we cannot name must say
// nothing rather than guess "llm", which is how the silence started. So do rows that were not read (`runners` not a list):
// a folder or a runner's own model then has a job nobody here can name.
export function jobsForArtifact(kind, sttVariant = "", arch = "", family = "", runners = null) {
  const k = String(kind || "").trim();
  if (k === "model") {
    if (String(sttVariant || "").trim()) return ["asr"];
    // `family` is what the controller already worked out from the file's own
    // pooling_type (chat models carry none) or its name — an embedding server
    // returns vectors, and llama.cpp cannot serve chat from the same instance.
    return String(family || "") === "embedding" ? ["embed"] : ["llm"];
  }
  if (!Array.isArray(runners)) return [];
  if (k === "st") {
    // A folder of an architecture a package claims does what that package's engine does; any other folder is a chat
    // checkpoint, which vLLM serves — whatever its name begins with: the package supplies the words for the job chip.
    const owner = stOwnerIn(runners, arch);
    return owner ? jobsOfRow(owner) : ["llm"];
  }
  // A kind that is a runner's id does what that runner does. A folder of a package's table of models is of the kind `table` (#438),
  // which names no runner: the picker and the facts read its job by the runner its row names (`jobsOfRunner`: form.js #440,
  // model-facts.js #441). A hub cache (`hf-cache`, #436) is no runner's kind: it does nothing.
  return jobsOfRunner(k, runners);
}

// What a folder of a package's table of models does (#437, issue #441): what the runner its row names does. The clean-up's listing
// says that runner (`runner`), whatever word the folder's kind says: `table` since #438, the runner's id before. A runner the rows do
// not hold, and rows that were not read, name no job: nobody here can say one.
export function jobsOfRunner(id, runners) {
  if (!Array.isArray(runners)) return [];
  const own = runners.find((row) => row?.id === String(id || ""));
  return own ? jobsOfRow(own) : [];
}

// The canonical jobs behind whatever a cell reported in `kinds`. Read by first
// segment so "stt.whisper" counts as speech recognition without the reader
// having to know the engine; unknown words are dropped rather than shown.
export function jobsFromKinds(kinds) {
  const found = new Set();
  for (const raw of kinds || []) {
    const head = String(raw || "").trim().toLowerCase().split(".")[0];
    const job = KIND_ALIASES[head];
    if (job) found.add(job);
  }
  return ordered(found);
}

// What a RUNNING cell does. The cell's own `kinds` wins when it says anything:
// it is the live report, and what its runner does (`runnerJobs`: the words its
// package says, `engine.jobs`, carried on the runner's registry row — issue #363)
// is only what a runner is usually for. That order matters most for the custom
// runner, which has no package and so no words: the live report is the only
// thing that can name a TTS cell as one — voice cloning runs as a typed command,
// not as a runner of its own.
export function jobsForCell(runnerJobs, kinds = []) {
  const live = jobsFromKinds(kinds);
  if (live.length) return live;
  return ordered(new Set(Array.isArray(runnerJobs) ? runnerJobs : []));
}

// The runner that launches a cell: its RUNNER, a command cell's "custom", or
// llama-server. One rule for the cell card, its detail window and Routing's
// rows — the card and the window each held a copy, written differently. Here,
// beside the vocabulary, since the controller tells the proxy what each cell does
// by the same rule (rust/crates/admin/src/common/model_jobs.rs cell_runner_id, one table of
// cases for both in scripts/test_model_jobs.py, 1.3.502).
export function cellRunnerId(cfg) {
  const c = cfg || {};
  return String(c.RUNNER || "").trim().toLowerCase()
    || (String(c.CELL_KIND || "").toLowerCase() === "command" ? "custom" : "llama-server");
}

// What a cell DOES, from its record — the card's job chips, Routing's row
// marks and, through the controller's twin (cell_jobs), the kind a pool tells
// its clients in /v1/models.
//
// The live `kinds` outrank what the runner does (`runnerJobs`, its package's
// words), which is the only way a TTS cell can be named as one: voice cloning
// runs as a typed command, so its runner is "custom", which has no package to
// say anything. A cell whose job cannot be named has none rather than a guessed one.
export function cellJobs(runnerJobs, cellMeta, cfg) {
  // An embedding server answers /v1/embeddings and returns vectors; llama.cpp
  // cannot serve chat from the same instance. The runner is still llama-server,
  // so the runner table alone called it a chat model — and a live
  // Qwen3-Embedding cell wore "💬 LLM" on the board until this branch existed. The role `embedding-mode` as llama.cpp's line keeps it
  // (AliasRoles.llama, the controller's `LlamaRoleFields::words`): the word of a build on values (#651 step 5), never the field its move
  // left; the field of a build on fields. No other engine carries it.
  const embeds = AliasRoles.llama(cfg).word(AliasRoles.EMBEDDING_MODE).toLowerCase();
  if (embeds && !["", "0", "no", "false", "off"].includes(embeds)) return ["embed"];
  // A cell this controller holds no settings for (made by the controller that ran on the machine
  // before) has no runner on record: the runner id defaults to llama-server, and every such cell —
  // a speech recogniser, an embedding server — wore the chat mark (2026-10-12). What the cell says
  // about itself (its kinds, read by the controller) is all there is; nothing said, no job.
  if (!cfg || !Object.keys(cfg).length) return jobsForCell([], (cellMeta || {}).kinds || []);
  return jobsForCell(runnerJobs, (cellMeta || {}).kinds || []);
}
