#!/bin/bash
# vLLM-Omni voice cell launcher (CARAVAN command cell): models that ANSWER IN A VOICE through vLLM's OpenAI API.
# POST /v1/chat/completions with "modalities":["text","audio"] returns the answer's text in message.content and a
# base64 wav (24 kHz, mono) in message.audio.data. The llama.cpp and vLLM cells of the caravan answer in text only;
# these have a speech decoder behind the language model, and vLLM-Omni runs both as stages.
#
# Usage: run_vllm_omni.sh <port> <recipe> <model-dir> [--install-only]
#   recipe     step-audio2  stepfun-ai/Step-Audio-2-mini. A spoken question in, a spoken answer out. English and
#                           Chinese. About 25 GiB of the card.
#              qwen3-omni   Qwen3-Omni-30B-A3B-Instruct as the AWQ 4-bit checkpoint of cyankiwi (the speech stages
#                           stay bf16). Text, speech, images in; speech out in 10 languages, Russian among them.
#                           About 30 GiB: the WHOLE card, and no other cell may hold GPU memory while it runs.
#              qwen3-tts    Qwen3-TTS 12Hz (0.6B or 1.7B; Base, CustomVoice or VoiceDesign — one checkpoint a cell). A
#                           text in, a voice out through POST /v1/audio/speech, in 10 languages, Russian among them; a
#                           Base checkpoint speaks in the voice of a sample (ref_audio + ref_text, or one stored with
#                           POST /v1/audio/voices). About 9 GiB of whichever card it runs on.
#   model-dir  the checkpoint folder of the models library, as the /hf page lays it out
#   --install-only  checks the engine and writes the deploy file, then exits; nothing is installed
#
# Each recipe is an engine with a package of its own (engines/<recipe>/engine.toml, issue #229; this file is Qwen3-Omni's,
# and the cells of the other two run it by its name): the scout installs vLLM-Omni into the venv of the package's version,
# ~/engines/<recipe>/<version>/venv, and a start names that folder (CARAVAN_ENGINE_HOME) when the machine says it holds
# the version whole. $OMNI_VENV, the owner's word, overrules. A machine where this launcher installed a recipe before the
# packages — in ~/venvs/omni-<recipe> or ~/engines/omni/venvs/omni-<recipe>, marked done — runs it there until that
# install is removed. Nothing is installed here. One venv per recipe: the step-audio2 package puts modules with the
# generic names `utils` and `token2wav` into site-packages, which a second model's imports must not meet.
#
# Why the odd bits, each a defect that was paid for (2026-10-15):
#  * PATH carries the venv's bin: FlashInfer compiles its sampling kernels at the first start with `ninja`, which lives
#    there; without it the engine dies at its warm-up with FileNotFoundError: 'ninja'.
#  * The deploy file is written at EVERY start from this script: the file the engine reads can never be older than the
#    launcher. The default files of vLLM-Omni put the stages on two cards (2 x H100); here all stages share device 0 and
#    the budgets add up to what one RTX 5090 (32 GB) holds. It is written to the cell's scratch folder
#    (CARAVAN_CELL_SCRATCH), which the scout empties at the cell's start and removes at its stop, and the engine runs
#    there; $OMNI_HOME overrules, and a start without a scratch folder (by hand) writes to ~/omni while it is there,
#    else ~/engines/omni.
#  * The engine gives up on its own start after 600 s in total (--init-timeout) and 300 s per stage. A 26 GB checkpoint
#    read from a NAS at 20-50 MB/s needs 8-20 minutes: the first start of Qwen3-Omni died at 600 s with the weights still
#    arriving. The limits here are 40 and 30 minutes; the page cache makes the next start fast.
#  * Step-Audio's second stage (Token2Wav) loads its models at the FIRST request, not at start: /health answers 200
#    before that. The first spoken answer takes about a minute; the next ones take seconds.
#  * The checkpoint of Step-Audio 2 mini has a `token2wav/` folder (.pt and .onnx files) which the /hf page's plan leaves
#    out (issue #338). Without it the engine starts and fails at the first request. An engine never downloads (#228): a
#    library folder without it is refused here, before vLLM-Omni starts. Until 30.11.2026 this launcher fetched the folder
#    from the hub into a folder of its own, at the commit this recipe was proven on.
#  * Qwen3-TTS's stages are given MiB, not shares of a card (2026-10-21): vLLM-Omni's own file gives each 0.3 of the card,
#    19 GB of a 5090 for a model of 4 GB, so that two of them (a Base and a CustomVoice) did not fit one card together,
#    and none fitted beside other cells on the 24 GB one. The engine takes shares, so the share is worked out here from
#    the card the cell runs on. Its talker fills what it is given with its KV cache; its decoder takes what it needs.
set -euo pipefail

# The flag may stand anywhere: it is taken out first, and what is left is <port> <recipe> <model-dir>.
INSTALL_ONLY=""
ARGS=()
for arg in "$@"; do
  if [ "$arg" = "--install-only" ]; then INSTALL_ONLY=1; else ARGS+=("$arg"); fi
done
PORT="${ARGS[0]:-}"
RECIPE="${ARGS[1]:-}"
MODEL_DIR="${ARGS[2]:-}"

say() { echo "vllm-omni: $*"; }
die() { echo "vllm-omni: $1" >&2; exit "${2:-1}"; }

[ -n "$PORT" ] && [ -n "$RECIPE" ] && [ -n "$MODEL_DIR" ] || die "usage: run_vllm_omni.sh <port> <step-audio2|qwen3-omni|qwen3-tts> <model-dir> [--install-only]" 2

# One engines root (issue #7): the rule lives in engine_home.sh — override, then the version folder the start names (issue #229),
# then the old home if it is still there, else ~/engines/<name>.
# The [ -f ] guards are for bash 3.2 (macOS): a failed "." exits the shell there even inside ||.
if [ -f "$(dirname "$0")/engine_home.sh" ]; then . "$(dirname "$0")/engine_home.sh"
elif [ -f "$HOME/engine_home.sh" ]; then . "$HOME/engine_home.sh"
else echo "vllm-omni: engine_home.sh not found beside the launcher or in \$HOME" >&2; exit 1; fi
# Where the deploy file goes and the engine runs: the owner's place, else the cell's scratch folder, else the omni home of
# before. Only the place that is used is made.
WORK="${CARAVAN_CELL_SCRATCH:-}"
if [ -n "${OMNI_HOME:-}" ]; then WORK=""; fi
OMNI_HOME="$(engine_home omni "$HOME/omni" "${OMNI_HOME:-}")"
WORK="${WORK:-$OMNI_HOME}"
VENV="$(engine_home "omni/venvs/omni-$RECIPE" "$HOME/venvs/omni-$RECIPE" "${OMNI_VENV:-}" "${CARAVAN_ENGINE_HOME:+$CARAVAN_ENGINE_HOME/venv}")"

yaml_step_audio2() {
  cat <<'YAML'
async_chunk: true
trust_remote_code: true
enable_prefix_caching: false
stages:
  - stage_id: 0
    devices: "0"
    tensor_parallel_size: 1
    max_num_seqs: 1
    gpu_memory_utilization: 0.60
    enforce_eager: true
    async_scheduling: false
    max_num_batched_tokens: 1024
    default_sampling_params: {temperature: 0.7, top_p: 0.9, top_k: -1, max_tokens: 1024, seed: 42, repetition_penalty: 1.05}
  - stage_id: 1
    devices: "0"
    max_num_seqs: 1
    gpu_memory_utilization: 0.25
    enforce_eager: true
    async_scheduling: false
    max_num_batched_tokens: 2048
    hf_overrides: {architectures: ["StepAudio2Token2WavForConditionalGeneration"]}
    default_sampling_params: {temperature: 0.0, top_p: 1.0, top_k: -1, max_tokens: 1, seed: 42}
YAML
}

yaml_qwen3_omni() {
  cat <<'YAML'
# Three stages on ONE card: the thinker (the language model, MoE on Marlin), the talker (speech codes), code2wav (the
# vocoder). Budgets are shares of the card and add up to 0.92. The first audio frame leaves after 1 codec frame, not 4.
async_chunk: true
connectors:
  connector_of_shared_memory:
    name: SharedMemoryConnector
    extra:
      initial_codec_chunk_frames: 1
      codec_chunk_frames: 25
      codec_left_context_frames: 25
stages:
  - stage_id: 0
    max_num_batched_tokens: 4096
    max_model_len: 4096
    max_num_seqs: 2
    gpu_memory_utilization: 0.655
    moe_backend: marlin
    trust_remote_code: true
    enable_prefix_caching: false
    devices: "0"
    default_sampling_params: {temperature: 0.0, max_tokens: 2048}
  - stage_id: 1
    max_num_batched_tokens: 8192
    max_model_len: 8192
    max_num_seqs: 2
    gpu_memory_utilization: 0.225
    moe_backend: triton
    trust_remote_code: true
    enable_prefix_caching: false
    devices: "0"
    input_connectors:
      from_stage_0: connector_of_shared_memory
    default_sampling_params: {seed: 42, temperature: 0.9, top_k: 50, max_tokens: 4096, repetition_penalty: 1.05}
  - stage_id: 2
    max_num_batched_tokens: 8192
    max_model_len: 8192
    max_num_seqs: 1
    gpu_memory_utilization: 0.04
    enforce_eager: true
    trust_remote_code: true
    enable_prefix_caching: false
    enable_chunked_prefill: false
    async_scheduling: false
    devices: "0"
    input_connectors:
      from_stage_1: connector_of_shared_memory
    default_sampling_params: {temperature: 0.0, top_p: 1.0, top_k: -1, max_tokens: 65536, repetition_penalty: 1.1}
# CUDA graphs for a short prompt's prefill (with 2 sequences the default captures up to 4 tokens only).
platforms:
  cuda:
    stages:
      - stage_id: 0
        compilation_config:
          custom_ops: ["+rotary_embedding"]
          cudagraph_capture_sizes: [1, 2, 4, 8, 16, 32, 48, 64]
      - stage_id: 1
        compilation_config:
          cudagraph_capture_sizes: [1, 2, 4, 8, 16, 32, 48, 64]
YAML
}

# vLLM-Omni 0.30's own qwen3_tts.yaml with two changes: the stages' budgets (TALKER_SHARE, DECODER_SHARE: worked out
# from MiB below) and four requests at once where it takes 64.
yaml_qwen3_tts() {
  cat <<YAML
# Two stages on one card: the talker (the words to speech codes; its KV cache fills its budget) and code2wav (the codes
# to 24 kHz audio), chunk by chunk through shared memory. The first audio leaves after one codec frame.
model_runner: v2
async_chunk: true
connectors:
  connector_of_shared_memory:
    name: SharedMemoryConnector
    extra:
      codec_streaming: true
      connector_get_sleep_s: 0.01
      connector_get_max_wait_first_chunk: 3000
      connector_get_max_wait: 300
      codec_chunk_frames: 25
      codec_left_context_frames: 72
      initial_codec_chunk_frames: 1
      decode_batch_max_size: 4
stages:
  - stage_id: 0
    max_num_seqs: 4
    gpu_memory_utilization: ${TALKER_SHARE}
    trust_remote_code: true
    enable_prefix_caching: false
    async_scheduling: true
    max_num_batched_tokens: 512
    max_model_len: 4096
    devices: "0"
    output_connectors:
      to_stage_1: connector_of_shared_memory
    default_sampling_params: {temperature: 0.9, top_k: 50, max_tokens: 4096, min_tokens: 2, repetition_penalty: 1.05}
    silence_ban_frames: 0
    subtalker_sampling_params: {do_sample: true, temperature: 0.9, top_k: 50, top_p: 1.0}
  - stage_id: 1
    dtype: bfloat16
    max_num_seqs: 4
    gpu_memory_utilization: ${DECODER_SHARE}
    enforce_eager: false
    trust_remote_code: true
    enable_prefix_caching: false
    async_scheduling: true
    max_num_batched_tokens: 65536
    max_model_len: 65536
    devices: "0"
    input_connectors:
      from_stage_0: connector_of_shared_memory
    default_sampling_params: {temperature: 0.0, top_p: 1.0, top_k: -1, max_tokens: 65536, repetition_penalty: 1.0}
YAML
}

# The memory of card $1, MiB. nvidia-smi counts the cards as CUDA does here: every engine starts with
# CUDA_DEVICE_ORDER=PCI_BUS_ID, the board's numbering.
card_mib() {
  local total
  total="$(nvidia-smi -i "$1" --query-gpu=memory.total --format=csv,noheader,nounits 2>/dev/null | head -n 1 | tr -d ' ')" || true
  [[ "$total" =~ ^[0-9]+$ ]] && [ "$total" -gt 0 ] || die "cannot read the memory of card $1 with nvidia-smi: the stages' shares of it are unknown"
  echo "$total"
}

share_of() { awk -v mib="$1" -v total="$2" 'BEGIN { printf "%.3f", mib / total }'; }

case "$RECIPE" in
  step-audio2)
    NAME="stepfun-ai/Step-Audio-2-mini"
    SERVE_FLAGS="--enforce-eager"
    TOKEN2WAV_COMMIT="e36fdd5d71e0ea22f09dd94bbab9bfc544ca1e36"
    ;;
  qwen3-omni)
    NAME="qwen3-omni"
    SERVE_FLAGS=""
    export PYTORCH_CUDA_ALLOC_CONF=expandable_segments:True
    ;;
  qwen3-tts)
    # One name whatever the checkpoint: the port says which, and a request may name it as its pool does.
    NAME="qwen3-tts"
    SERVE_FLAGS=""
    # The talker's weights are 3.6 GiB at 1.7B (1.7 GiB at 0.6B); the rest of its budget is its KV cache: 17 776 tokens,
    # four requests of 4096. The decoder took 1.3-1.7 GB with four requests at once (2026-10-22, RTX 3090 and 5090): it
    # does not fill its budget, but vLLM wants the budget free at its start. Their sum is the runner's vram_mib.
    TALKER_MIB=6144
    DECODER_MIB=2560
    ;;
  *) die "unknown recipe '$RECIPE': step-audio2, qwen3-omni or qwen3-tts" 2 ;;
esac

[ -f "$MODEL_DIR/config.json" ] || die "$MODEL_DIR/config.json is missing: download the model on the /hf page first"
compgen -G "$MODEL_DIR/*.safetensors" >/dev/null || die "$MODEL_DIR holds no .safetensors weights: download the model on the /hf page first"

# The engine, before the card is asked. The package's venv is whole when the start names it: the controller names only a
# version the machine says it holds whole. A venv of before is whole when this launcher marked it done for the recipe (the
# marker was written when its install ended, never when the venv was made).
if [ -z "${OMNI_VENV:-}" ] && [ -z "${CARAVAN_ENGINE_HOME:-}" ] && [ ! -f "$VENV/.installed-$RECIPE" ]; then
  die "no vLLM-Omni for $RECIPE at $VENV: install the package $RECIPE on this machine (the /engines page)"
fi
[ -x "$VENV/bin/vllm" ] || die "no vLLM-Omni at $VENV — $VENV/bin/vllm is missing: install the package $RECIPE on this machine (the /engines page)"

# Budgets in MiB become shares of the cell's card before the engine starts: a card that cannot hold them says so
# now. The card is the first the cell sees: the one the cell is pinned to (CUDA_VISIBLE_DEVICES), else the first.
if [ -n "${TALKER_MIB:-}" ]; then
  CARD="${CUDA_VISIBLE_DEVICES:-0}"
  CARD="${CARD%%,*}"
  CARD_MIB="$(card_mib "$CARD")"
  [ "$((TALKER_MIB + DECODER_MIB))" -lt "$CARD_MIB" ] \
    || die "card $CARD has $CARD_MIB MiB, and the two stages of Qwen3-TTS need $((TALKER_MIB + DECODER_MIB))"
  TALKER_SHARE="$(share_of "$TALKER_MIB" "$CARD_MIB")"
  DECODER_SHARE="$(share_of "$DECODER_MIB" "$CARD_MIB")"
fi

mkdir -p "$WORK"
# One file a cell, by its port: two cells of one recipe on two cards are given two budgets, and a file the second
# rewrote while the first was starting gave the first the second card's shares (found live, 2026-10-22).
YAML="$WORK/$RECIPE-$PORT.yaml"
"yaml_${RECIPE//-/_}" > "$YAML"

if [ "$RECIPE" = "step-audio2" ] && [ ! -d "$MODEL_DIR/token2wav" ]; then
  die "$MODEL_DIR/token2wav is missing: Step-Audio 2 reads its second stage there, and an engine never downloads. Put the token2wav/ folder of stepfun-ai/Step-Audio-2-mini (commit $TOKEN2WAV_COMMIT) into the model's folder of the library; the /hf page does not fetch it yet (issue #338)" 2
fi
SERVE_DIR="$MODEL_DIR"

if [ -n "$INSTALL_ONLY" ]; then
  say "ready (install-only): venv $VENV, deploy file $YAML, model $SERVE_DIR"
  exit 0
fi

say "serving $NAME on port $PORT: weights from $SERVE_DIR, engine $VENV"
# Any name a client gives the model is this one: a cell serves one model, and the caravan routes by its port. A pool
# that leads here is named by the operator (Open WebUI sends the pool's name), and vLLM answered every name but its
# own `--served-model-name` with 404 "The model ... does not exist" (2026-10-22).
export PATH="$VENV/bin:$PATH" VLLM_WORKER_MULTIPROC_METHOD=spawn MAX_JOBS="${MAX_JOBS:-4}" VLLM_SKIP_MODEL_NAME_VALIDATION=1
cd "$WORK"
# On the machine's loopback, as every cell listens: the scout reaches it there (rules::CellDoor::LISTEN).
# shellcheck disable=SC2086
exec vllm serve "$SERVE_DIR" --omni --served-model-name "$NAME" --host 127.0.0.1 --port "$PORT" \
    --stage-init-timeout 1800 --init-timeout 2400 --trust-remote-code $SERVE_FLAGS --deploy-config "$YAML"
