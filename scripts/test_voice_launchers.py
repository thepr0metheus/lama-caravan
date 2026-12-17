#!/usr/bin/env python3
"""Value snapshot: the launchers of the voice cells (engines/personaplex/run_personaplex.sh, engines/lfm-audio/run_lfm_audio.sh,
engines/qwen3-omni/run_vllm_omni.sh, engines/minicpm-omni/run_minicpm_omni.sh), and the install steps of their packages that can
run here.

A launcher is what a custom-command cell runs. Since issue #229 each of these engines is its package's: the scout installs it, and the
launcher only finds it and becomes the server (exec). The engines are tens of gigabytes and need a GPU, so the tools around them are
stand-ins here: `uv`, `git`, `cmake`, the venv's `python` and the servers are scripts that write down what they were asked, and a call
to one of them that should not happen shows in what they wrote. What is pinned is what the launcher decides: which engine it takes,
what it refuses and in which words, and what the server process finally gets (arguments, environment, folder). `sed`, `awk` and `tar`
are the machine's own: the patches a package makes are `sed` and `awk` lines, and BSD and GNU `sed` disagree about `-i`. The launcher
sees NO other tool of the machine (the PATH is a folder of links to the plain utilities).

Pinned, each claim with the answer that would pass it wrongly:
  * a missing weight file stops the launcher BEFORE the engine is looked at, and says which file is missing;
  * a launcher installs nothing, `--install-only` or not: it serves on the version its start names (CARAVAN_ENGINE_HOME), else on an
    install of before that the launcher of before marked done, and otherwise refuses in words that name the package — an install of
    before without the mark is not taken for one; the owner's own place (an override) is taken at his word;
  * PersonaPlex's package patches the one unconditional hub call in each of the two files and no other line of them, and gives
    server.py's one `web.run_app` line `host=args.host` (upstream starts it with none, and it listened on every address); a source
    whose line is not as the pin has it stops the install, and the launcher refuses a server whose line has no host;
  * MiniCPM-o's package patches its one duplex line, exactly once, and configures the build for the architecture of every card of the
    machine, kept beside the build; the launcher refuses a build that was not made for a card of the machine, and says which;
  * what a start makes from its model (a deploy file, a layout of links, the unpacked voices) goes to the cell's scratch folder;
  * `--install-only` ends the run before the server starts, wherever it stands among the arguments;
  * the server is started with the weights of the models library and with the hub OFF (HF_HUB_OFFLINE=1), with the
    compiler off (NO_TORCH_COMPILE), and WITHOUT the machine's LD_LIBRARY_PATH (older CUDA libraries shadow torch's own).

Run: python3 scripts/test_voice_launchers.py
"""
import os
import shutil
import subprocess
import sys
import tempfile
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
CELLS = ROOT / "cells"
sys.path.insert(0, str(Path(__file__).resolve().parent))
from _cell_files import CellFiles  # noqa: E402
PIN = "3428dfd95309a7f3c84fd93259ded0f810d1ff91"
DEPS = ("numpy<2.2", "safetensors<0.5", "huggingface-hub<0.25", "einops==0.7.0", "sentencepiece==0.2.0", "sphn==0.1.9", "aiohttp<3.11", "tqdm")
# gzip: GNU tar runs it to unpack a .tgz (bsdtar, the macOS one, does it itself, which hid the want of it until the GitLab runner).
# tr, sort, paste: the architectures of the machine's cards, run through nvidia-smi's compute capabilities (run_minicpm_omni.sh).
# head, awk: a card's memory read through nvidia-smi and turned into the shares of Qwen3-TTS's stages (run_vllm_omni.sh).
# grep, mv: the patch of llama.cpp-omni's one line, found once and written back (run_minicpm_omni.sh); basename: the stand-in git.
UTILITIES = ("sed", "tar", "gzip", "rm", "mkdir", "cp", "chmod", "dirname", "touch", "cat", "env", "ln", "find", "wc", "tr", "sort", "paste",
             "head", "awk", "grep", "mv", "basename")

_fail = []


def check(cond, msg):
    print(("  ok  " if cond else " FAIL ") + msg)
    if not cond:
        _fail.append(msg)


# The stand-ins. They write one line per call to $LOG; the tests read it back. $UV_FAIL / $GIT_FAIL name the one
# sub-command that fails (after it is written down), the way a dropped network does.
UV = r'''#!/bin/bash
echo "uv $*" >> "$LOG"
[ "$UV_FAIL" = "$1" ] && exit 3
case "$1" in
  venv)  dest="${@: -1}"; mkdir -p "$dest/bin"; cp "$STUB_PYTHON" "$dest/bin/python"; cp "$STUB_VLLM" "$dest/bin/vllm"
         chmod +x "$dest/bin/python" "$dest/bin/vllm" ;;
esac
'''

GIT = r'''#!/bin/bash
echo "git $*" >> "$LOG"
dir=""
if [ "$1" = "-C" ]; then dir="$2"; shift 2; fi
[ "$GIT_FAIL" = "$1" ] && exit 4
case "$1" in
  clone)     dest="${@: -1}"; mkdir -p "$dest/.git" "$dest/moshi/moshi" "$dest/tools/omni"
             cp "$FIXTURES/server.py" "$dest/moshi/moshi/server.py"; cp "$FIXTURES/offline.py" "$dest/moshi/moshi/offline.py"
             cp "$FIXTURES/omni.cpp" "$dest/tools/omni/omni.cpp"
             echo "not-the-pin" > "$dest/.git/SHA" ;;
  rev-parse) cat "$dir/.git/SHA" ;;
  checkout)  if [ "${@: -2:1}" = "--" ]; then cp "$FIXTURES/$(basename "${@: -1}")" "$dir/${@: -1}"; else echo "${@: -1}" > "$dir/.git/SHA"; fi ;;
esac
'''

# The venv's python: `-I -c` is the launcher asking where the venv imports moshi from (the answer is the venv's
# .moshi-server, as the install laid it; none, and it fails as a Python that finds no moshi does); anything else
# is the server being started. How it was asked — isolated, or a module run — goes to $LOG.python.
PYTHON = r'''#!/bin/bash
here="$(cd "$(dirname "$0")" && pwd)"
case "$1" in
  -I) echo "$0 -I" >> "$LOG.python"; shift ;;
  -m) echo "$0 -m $2" >> "$LOG.python" ;;
esac
if [ "$1" = "-c" ]; then [ -f "$here/../.moshi-server" ] || exit 1; cat "$here/../.moshi-server"; exit 0; fi
if [ "$1" = "-" ]; then      # a script on stdin: the hub download of the one folder Step-Audio needs
  cat > "$LOG.script"; echo "FETCH ${*:2}" >> "$LOG"; mkdir -p "$2/token2wav"; : > "$2/token2wav/flow.pt"; exit 0
fi
{
  echo "SERVER $*"
  echo "CWD $PWD"
  echo "ENV HF_HUB_OFFLINE=${HF_HUB_OFFLINE-<unset>} NO_TORCH_COMPILE=${NO_TORCH_COMPILE-<unset>} PYTHONUNBUFFERED=${PYTHONUNBUFFERED-<unset>} LD_LIBRARY_PATH=${LD_LIBRARY_PATH-<unset>}"
} >> "$LOG"
'''

# The venv's `vllm`: the engine being started.
VLLM = r'''#!/bin/bash
{
  echo "VLLM $*"
  echo "CWD $PWD"
  echo "ENV PATH0=${PATH%%:*} SPAWN=${VLLM_WORKER_MULTIPROC_METHOD-<unset>} MAX_JOBS=${MAX_JOBS-<unset>} ALLOC=${PYTORCH_CUDA_ALLOC_CONF-<unset>} ANY_NAME=${VLLM_SKIP_MODEL_NAME_VALIDATION-<unset>}"
} >> "$LOG"
'''

# The stand-ins of the MiniCPM-o build: cmake (the build step makes the server), nvidia-smi (the card's compute capability), the server.
CMAKE = r'''#!/bin/bash
echo "cmake $*" >> "$LOG"
if [ "$1" = "--build" ]; then
  [ "$CMAKE_FAIL" = "build" ] && exit 5
  mkdir -p "$2/bin"; cp "$STUB_OMNI_SERVER" "$2/bin/llama-omni-server"; chmod +x "$2/bin/llama-omni-server"
fi
'''
NVIDIA_SMI = r'''#!/bin/bash
echo "${STUB_CAP:-12.0}"
'''
# nvidia-smi asked one card's memory: $STUB_CARDS is "<index>:<MiB> ...", as the machine of the fleet has them (an RTX
# 3090 and an RTX 5090). A card it does not have is an error, as it is for the real tool. Each call is written to
# $LOG.smi, so the launcher's other calls read as before.
NVIDIA_SMI_MEMORY = r'''#!/bin/bash
echo "$*" >> "$LOG.smi"
card=""; prev=""
for a in "$@"; do [ "$prev" = "-i" ] && card="$a"; prev="$a"; done
for pair in $STUB_CARDS; do
  if [ "${pair%%:*}" = "$card" ]; then echo "${pair#*:}"; exit 0; fi
done
echo "No devices were found" >&2
exit 6
'''
OMNI_SERVER = r'''#!/bin/bash
{
  echo "OMNI $*"
  echo "CWD $PWD"
} >> "$LOG"
'''

# The lines of the PersonaPlex source the launcher patches, as the pinned commit has them, among lines it must not touch.
SERVER_PY = '''def main():
    args = parse()
    voices_tgz = hf_hub_download(hf_repo, "voices.tgz")

    # Download config.json to increment download counter
    # No worries about double-counting since config.json will be cached the second time
    hf_hub_download(args.hf_repo, "config.json")

    logger.info("loading mimi")
    args.mimi_weight = hf_hub_download(args.hf_repo, loaders.MIMI_NAME)
    hf_hub_download(args.hf_repo, "tokenizer.model")
    logger.info(f"Access the Web UI directly at {protocol}://{host_ip}:{args.port}")
    web.run_app(app, port=args.port, ssl_context=ssl_context)
'''
#: server.py's last line as upstream has it, and as the launcher leaves it: the server listens where --host says.
RUN_APP_WAS = "    web.run_app(app, port=args.port, ssl_context=ssl_context)\n"
RUN_APP_NOW = "    web.run_app(app, host=args.host, port=args.port, ssl_context=ssl_context)\n"
# llama.cpp-omni's tools/omni/omni.cpp at the pin, as far as the launcher's patch reads it: the one line it changes, once.
OMNI_WAS = "    const int max_audio_tokens = ctx_omni->duplex_mode ? 26 : 500;"
OMNI_NOW = "    const int max_audio_tokens = (ctx_omni->duplex_mode && !is_end_of_turn) ? 26 : 500;"
OMNI_CPP = ("static bool generate_audio_tokens_local(struct omni_context * ctx_omni, bool is_end_of_turn = false) {\n"
            "    // duplex: 26 (max_token_per_chunk = 25 + 1); simplex: 500\n"
            f"{OMNI_WAS}\n"
            "    return max_audio_tokens > 0;\n"
            "}\n")

OFFLINE_PY = '''def run(hf_repo):
    # Download config.json to increment download counter
    # No worries about double-counting since config.json will be cached the second time
    hf_hub_download(hf_repo, "config.json")

    mimi_weight = hf_hub_download(hf_repo, loaders.MIMI_NAME)  # type: ignore
'''
SERVER_PATCHED = SERVER_PY.replace('    hf_hub_download(args.hf_repo, "config.json")\n', "    pass\n").replace(RUN_APP_WAS, RUN_APP_NOW)
OFFLINE_PATCHED = OFFLINE_PY.replace('    hf_hub_download(hf_repo, "config.json")\n', "    pass\n")
ENV_PLAIN = "ENV HF_HUB_OFFLINE=<unset> NO_TORCH_COMPILE=<unset> PYTHONUNBUFFERED=<unset> LD_LIBRARY_PATH=<unset>"


class Sandbox:
    """A home folder with stand-in tools first on the PATH, and the model folder the launcher expects."""

    def __init__(self):
        # resolve(): on macOS the temp folder is a link, and the server's $PWD is the real path.
        self.dir = Path(tempfile.mkdtemp(prefix="caravan-voice-launchers-")).resolve()
        self.home = self.dir / "home"
        self.bin = self.home / ".local" / "bin"
        self.bin.mkdir(parents=True)
        self.log = self.dir / "calls.log"
        self.log.write_text("")
        self.fixtures = self.dir / "fixtures"
        self.fixtures.mkdir()
        (self.fixtures / "server.py").write_text(SERVER_PY)
        (self.fixtures / "offline.py").write_text(OFFLINE_PY)
        (self.fixtures / "omni.cpp").write_text(OMNI_CPP)
        self.utilities = self.dir / "utilities"
        self.utilities.mkdir()
        for name in UTILITIES:
            os.symlink(shutil.which(name), self.utilities / name)
        for name, body in (("uv", UV), ("git", GIT)):
            self.tool(name, body)
        self.stub_python = self.dir / "stub_python"
        self.stub_python.write_text(PYTHON)
        self.stub_python.chmod(0o755)
        self.stub_vllm = self.dir / "stub_vllm"
        self.stub_vllm.write_text(VLLM)
        self.stub_vllm.chmod(0o755)
        self.stub_omni_server = self.dir / "stub_omni_server"
        self.stub_omni_server.write_text(OMNI_SERVER)
        self.stub_omni_server.chmod(0o755)
        (self.dir / "tmp").mkdir()

    def tool(self, name, body):
        path = self.bin / name
        path.write_text(body)
        path.chmod(0o755)

    def drop(self, name):
        (self.bin / name).unlink()

    def machine_tool(self, name, body):
        """A tool of the machine itself, on the PATH the launcher starts with: one a launcher that installs nothing still asks."""
        path = self.utilities / name
        path.write_text(body)
        path.chmod(0o755)

    def drop_machine_tool(self, name):
        (self.utilities / name).unlink()

    def personaplex_model(self):
        """The folder the /hf page lays out for nvidia/personaplex-7b-v1: five files, two of them real archives."""
        model = self.dir / "models" / "personaplex-7b-v1" / "nvidia" / "SAFETENSORS"
        model.mkdir(parents=True)
        for name in ("model.safetensors", "tokenizer-e351c8d8-checkpoint125.safetensors", "tokenizer_spm_32k_3.model"):
            (model / name).write_bytes(b"x")
        pack = self.dir / "pack"
        (pack / "voices").mkdir(parents=True)
        (pack / "voices" / "NATF0.pt").write_bytes(b"v")
        (pack / "dist").mkdir()
        (pack / "dist" / "index.html").write_text("<html></html>")
        subprocess.run(["tar", "-czf", str(model / "voices.tgz"), "-C", str(pack), "voices"], check=True)
        subprocess.run(["tar", "-czf", str(model / "dist.tgz"), "-C", str(pack), "dist"], check=True)
        return model

    def run(self, launcher, *args, env=None, cwd=None):
        full = {"HOME": str(self.home), "PATH": str(self.utilities), "LOG": str(self.log),
                "STUB_PYTHON": str(self.stub_python), "STUB_VLLM": str(self.stub_vllm), "FIXTURES": str(self.fixtures), "UV_FAIL": "", "GIT_FAIL": "",
                "STUB_OMNI_SERVER": str(self.stub_omni_server), "CMAKE_FAIL": "", "TMPDIR": str(self.dir / "tmp")}
        full.update(env or {})
        return subprocess.run(["/bin/bash", str(launcher), *args], env=full, capture_output=True, text=True,
                              cwd=str(cwd or self.dir), timeout=60)

    def calls(self):
        return [line for line in self.log.read_text().splitlines() if line]

    def forget(self):
        self.log.write_text("")

    def close(self):
        shutil.rmtree(self.dir, ignore_errors=True)


def personaplex_engine(box, venv, server_text=None, mark=False):
    """PersonaPlex as an install leaves it: the venv's python, and the server file the venv imports moshi from (its python says where,
    as the real one's import system finds it), patched as the package's install patches it."""
    (venv / "bin").mkdir(parents=True, exist_ok=True)
    shutil.copy(box.stub_python, venv / "bin" / "python")
    server = venv / "lib" / "python3.12" / "site-packages" / "moshi" / "server.py"
    server.parent.mkdir(parents=True, exist_ok=True)
    server.write_text(SERVER_PATCHED if server_text is None else server_text)
    (venv / ".moshi-server").write_text(str(server))
    if mark:
        (venv / ".deps-installed").write_text("")
    return server


def personaplex():
    """Issue #229: the engine is its package's. The launcher installs nothing: it serves on the venv of the version its start names,
    else on a venv of before that it marked done, and refuses in words otherwise; the voices and the page go to the cell's scratch."""
    box = Sandbox()
    try:
        launcher = placed(box, "run_personaplex.sh")
        model = box.personaplex_model()
        version = box.home / "engines" / "personaplex" / "3428dfd"
        venv = version / "venv"
        scratch = box.dir / "scratch" / "c22021"
        scratch.mkdir(parents=True)
        assets = scratch / "assets"
        package = {"CARAVAN_ENGINE_HOME": str(version), "CARAVAN_CELL_SCRATCH": str(scratch)}

        # A weight file is missing: refused before the engine is looked at, and the file is named.
        (model / "tokenizer_spm_32k_3.model").unlink()
        r = box.run(launcher, "22021", str(model), env=package)
        check(r.returncode == 1 and "tokenizer_spm_32k_3.model is missing" in r.stderr and box.calls() == [],
              "a missing tokenizer: exit 1, and the message names the file")
        (model / "tokenizer_spm_32k_3.model").write_bytes(b"x")
        (model / "dist.tgz").rename(model / "dist.tgz.away")
        r = box.run(launcher, "22021", str(model), env=package)
        check(r.returncode == 1 and "dist.tgz is missing" in r.stderr and box.calls() == [],
              "the page's archive missing: the same refusal (the page is part of what the cell serves)")
        (model / "dist.tgz.away").rename(model / "dist.tgz")
        r = box.run(launcher, env={"LLAMA_MODELS_DIR": str(box.dir / "no-library")})
        check(r.returncode == 1 and f"{box.dir}/no-library/personaplex-7b-v1/nvidia/SAFETENSORS/model.safetensors is missing" in r.stderr,
              "no arguments: the library is looked for under $LLAMA_MODELS_DIR, as <model>/<author>/<format>")
        # Not run: a machine that has the NAS mounted would find the model there and the test would depend on the machine.
        check("${LLAMA_MODELS_DIR:-/mnt/lama-caravan/models}/personaplex-7b-v1/nvidia/SAFETENSORS" in launcher.read_text(),
              "without $LLAMA_MODELS_DIR the library is /mnt/lama-caravan/models, the folder the NAS is mounted at")

        # No engine anywhere: refused in words, the package to install named; nothing installed, nothing made.
        for flag in ((), ("--install-only",)):
            box.forget()
            r = box.run(launcher, "22021", str(model), *flag, env={"CARAVAN_CELL_SCRATCH": str(scratch)})
            check(r.returncode == 1 and "install the package personaplex on this machine (the /engines page)" in r.stderr and box.calls() == [],
                  f"no engine anywhere {flag}: exit 1, the package is named, nothing runs: " + r.stderr.strip()[-160:])
        check(not (box.home / "engines").exists() and not assets.exists(), "negative: no venv, no version folder, nothing unpacked")
        r = box.run(launcher, "22021", str(model), env=package)
        check(r.returncode == 1 and f"{venv}/bin/python is missing" in r.stderr, "a start that names a version without its venv: refused")

        # The package's venv: the voices and the page unpacked into the scratch folder, the server started there.
        personaplex_engine(box, venv)
        box.forget()
        r = box.run(launcher, "22021", str(model), "--install-only", env=package)
        check(r.returncode == 0 and "ready (install-only)" in r.stdout and box.calls() == [],
              "--install-only: the engine checked, the assets unpacked, no server: " + repr(box.calls()))
        check((assets / "voices" / "NATF0.pt").is_file() and (assets / "dist" / "index.html").is_file(),
              "the voices and the page are unpacked from the library's archives into the cell's scratch folder")
        box.forget()
        r = box.run(launcher, "22021", str(model), env={**package, "LD_LIBRARY_PATH": "/usr/local/cuda/lib64"})
        calls = box.calls()
        check(r.returncode == 0 and "serving on port 22021" in r.stdout, "serving: exit 0 and says which port")
        want = (f"SERVER -m moshi.server --host 127.0.0.1 --port 22021 --static {assets}/dist --voice-prompt-dir {assets}/voices "
                f"--moshi-weight {model}/model.safetensors --mimi-weight {model}/tokenizer-e351c8d8-checkpoint125.safetensors "
                f"--tokenizer {model}/tokenizer_spm_32k_3.model")
        check(calls[:1] == [want], "the server gets the port, the page, the voices and the three weight files of the library: " + repr(calls))
        check(calls[1:2] == [f"CWD {assets}"], "the server runs in the folder of its assets, where no module of the engine's name stands")
        check(calls[2:] == ["ENV HF_HUB_OFFLINE=1 NO_TORCH_COMPILE=1 PYTHONUNBUFFERED=1 LD_LIBRARY_PATH=<unset>"],
              "hub off, compiler off, unbuffered, and the machine's LD_LIBRARY_PATH NOT passed on; and nothing else ran — no uv, no git, "
              "no install: " + repr(calls[2:]))
        check(Path(str(box.log) + ".python").read_text().splitlines()[:1] == [f"{venv}/bin/python -I"],
              "the engine is found by the venv's own Python, isolated from the folder the launcher stands in")

        # A server whose run_app has no host: refused, not started on every address.
        server = personaplex_engine(box, venv, SERVER_PY)
        box.forget()
        r = box.run(launcher, "22021", str(model), env=package)
        check(r.returncode == 1 and f"{server} starts its server with no host" in r.stderr and box.calls() == [],
              "negative: a server.py with no host on its run_app line: exit 1, the file named, no server: " + r.stderr.strip()[-160:])
        personaplex_engine(box, venv)
        (venv / ".moshi-server").unlink()
        box.forget()
        r = box.run(launcher, "22021", str(model), env=package)
        check(r.returncode == 1 and "its Python finds no moshi: install the package personaplex" in r.stderr and box.calls() == [],
              "negative: a venv whose Python finds no moshi: refused, the package named")
        personaplex_engine(box, venv)

        # A venv of before serves while the start names no version — only marked done; the version the start names wins over it,
        # and $PPLEX_VENV, the owner's word, over both.
        legacy = box.home / "personaplex-venv"
        personaplex_engine(box, legacy)
        box.forget()
        r = box.run(launcher, "22021", str(model), env={"CARAVAN_CELL_SCRATCH": str(scratch)})
        check(r.returncode == 1 and "install the package personaplex" in r.stderr and box.calls() == [],
              "negative: a venv of before never marked done (an install that stopped halfway) does not serve")
        (legacy / ".deps-installed").write_text("")
        Path(str(box.log) + ".python").write_text("")
        box.forget()
        r = box.run(launcher, "22021", str(model), env={"CARAVAN_CELL_SCRATCH": str(scratch)})
        check(r.returncode == 0 and Path(str(box.log) + ".python").read_text().splitlines()[-1:] == [f"{legacy}/bin/python -m moshi.server"],
              "the venv of before, marked done, serves until it is removed")
        Path(str(box.log) + ".python").write_text("")
        box.run(launcher, "22021", str(model), env=package)
        check(Path(str(box.log) + ".python").read_text().splitlines()[-1:] == [f"{venv}/bin/python -m moshi.server"],
              "the version the start names wins over the venv of before")
        mine = box.dir / "mine"
        personaplex_engine(box, mine)
        Path(str(box.log) + ".python").write_text("")
        box.run(launcher, "22021", str(model), env={**package, "PPLEX_VENV": str(mine)})
        check(Path(str(box.log) + ".python").read_text().splitlines()[-1:] == [f"{mine}/bin/python -m moshi.server"],
              "$PPLEX_VENV, the owner's word, wins over both, unmarked")

        # Without a scratch folder (by hand) the assets go where they went before: ~/pplex-assets while it is there, else
        # ~/engines/personaplex/assets — refused where the package's versions stand; $PPLEX_ASSETS overrules the scratch folder.
        old_assets = box.home / "pplex-assets"
        old_assets.mkdir()
        box.forget()
        r = box.run(launcher, "22021", str(model), env={"CARAVAN_ENGINE_HOME": str(version)})
        check(r.returncode == 0 and (old_assets / "voices" / "NATF0.pt").is_file() and f"CWD {old_assets}" in box.calls(),
              "by hand: the assets of before, ~/pplex-assets")
        shutil.rmtree(old_assets)
        (version / ".caravan-engine.json").write_text("{}")
        r = box.run(launcher, "22021", str(model), env={"CARAVAN_ENGINE_HOME": str(version)})
        check(r.returncode == 1 and "holds the versions of a package" in r.stderr,
              "by hand, where the package's versions stand: no folder of before is made among them, and it says so")
        given = box.dir / "given-assets"
        box.forget()
        r = box.run(launcher, "22021", str(model), env={**package, "PPLEX_ASSETS": str(given)})
        check(r.returncode == 0 and (given / "dist" / "index.html").is_file() and f"CWD {given}" in box.calls(),
              "$PPLEX_ASSETS wins over the scratch folder")

        # Defaults, and the flag among the arguments.
        library = {"LLAMA_MODELS_DIR": str(box.dir / "models"), **package}
        box.forget()
        box.run(launcher, env=library)
        check([c for c in box.calls() if c.startswith("SERVER")][:1] == [want.replace("--port 22021", "--port 8030")],
              "no arguments: port 8030, and the folder under $LLAMA_MODELS_DIR")
        for args in (("--install-only", "8030", str(model)), ("8030", "--install-only", str(model)), ("8030", str(model), "--install-only")):
            box.forget()
            r = box.run(launcher, *args, env=package)
            check(r.returncode == 0 and box.calls() == [],
                  f"`--install-only` at place {args.index('--install-only') + 1} of 3: still only the flag, no server, nothing installed")
    finally:
        box.close()


def personaplex_package_steps():
    """The steps of engines/personaplex/engine.toml that patch the source, run where the scout runs them — in the version's folder,
    over the archive's one top folder: the one line of each file, and only it; a source whose line is not as the pin has it stops the
    install before anything is installed from it."""
    package = tomllib.loads((ROOT / "engines" / "personaplex" / "engine.toml").read_text())
    steps = [step["run"] for step in package["install"]]
    patches = [step for step in steps if " sed " in step]
    check(len(patches) == 2 and steps.index(patches[-1]) < steps.index("python3 -m venv venv"),
          "two patches, both before the venv is made: " + repr([s[:60] for s in steps]))
    top = f"personaplex-{PIN}"
    check(package["source"]["archive"]["url"].endswith(f"/{PIN}.tar.gz") and PIN.startswith(package["source"]["archive"]["version"]),
          "the package's archive is the commit the launcher of before pinned, and its version names that commit")

    def lay(server, offline):
        folder = Path(tempfile.mkdtemp(prefix="caravan-personaplex-steps-"))
        moshi = folder / top / "moshi" / "moshi"
        moshi.mkdir(parents=True)
        (moshi / "server.py").write_text(server)
        (moshi / "offline.py").write_text(offline)
        return folder, moshi

    def run(step, folder):
        return subprocess.run(["sh", "-c", step], cwd=folder, capture_output=True, text=True, timeout=30)

    folder, moshi = lay(SERVER_PY, OFFLINE_PY)
    try:
        ran = [run(step, folder).returncode for step in patches]
        check(ran == [0, 0], "the pinned source: both patches apply: " + repr(ran))
        check((moshi / "server.py").read_text() == SERVER_PATCHED,
              "server.py: the config.json call became `pass`, run_app was given the host; the voices, mimi, log and comment lines are as they were")
        check(RUN_APP_NOW in SERVER_PATCHED and RUN_APP_WAS not in SERVER_PATCHED, "the pinned value itself: no run_app without a host is left")
        check((moshi / "offline.py").read_text() == OFFLINE_PATCHED, "offline.py: the same, with its own spelling of the argument")
        check(not list(moshi.glob("*.orig")), "the sed backup files are not left behind")
    finally:
        shutil.rmtree(folder, ignore_errors=True)
    for why, server, offline, at in (
            ("server.py without the hub call", SERVER_PY.replace('    hf_hub_download(args.hf_repo, "config.json")\n', ""), OFFLINE_PY, 0),
            ("offline.py without it", SERVER_PY, OFFLINE_PY.replace('    hf_hub_download(hf_repo, "config.json")\n', ""), 0),
            ("a server started some other way", SERVER_PY.replace(RUN_APP_WAS, "    serve(app, port=args.port)\n"), OFFLINE_PY, 1)):
        folder, moshi = lay(server, offline)
        try:
            check(run(patches[at], folder).returncode != 0, f"negative: {why}: the step stops the install")
        finally:
            shutil.rmtree(folder, ignore_errors=True)
    folder = Path(tempfile.mkdtemp(prefix="caravan-personaplex-steps-"))
    try:
        check(run(patches[0], folder).returncode != 0, "negative: an archive of another layout (no top folder of its own) stops at the first step")
    finally:
        shutil.rmtree(folder, ignore_errors=True)


def lfm_engine(box, checkout, synced=False):
    """liquid-audio as an install leaves it: the checkout's .venv with its python; `synced`, the mark of the launcher of before."""
    venv = checkout / ".venv"
    (venv / "bin").mkdir(parents=True, exist_ok=True)
    shutil.copy(box.stub_python, venv / "bin" / "python")
    if synced:
        (venv / ".synced").write_text("")
    return venv


def lfm_audio():
    """Issue #229: the engine is its package's. The launcher installs nothing: it serves on the .venv of the version its start names
    (the checkout is the version's folder), else on a venv of before that it marked done, and refuses in words otherwise."""
    box = Sandbox()
    try:
        # Placed as the scout places it: the launcher, its server and the rule of an engine's home side by side in $HOME.
        launcher = placed(box, "run_lfm_audio.sh")
        (box.home / "lfm_audio_server.py").write_text("# stand-in\n")
        model = box.dir / "models" / "LFM2.5-Audio-1.5B" / "LiquidAI" / "SAFETENSORS"
        version = box.home / "engines" / "lfm-audio" / "v1.3.0"
        package = {"CARAVAN_ENGINE_HOME": str(version)}

        # No engine anywhere: refused in words, the package named; no uv, no git, nothing made.
        for flag in ((), ("--install-only",)):
            box.forget()
            r = box.run(launcher, "22031", str(model), *flag)
            check(r.returncode == 1 and "install the package lfm-audio on this machine (the /engines page)" in r.stderr and box.calls() == [],
                  f"no engine anywhere {flag}: exit 1, the package is named, nothing runs: " + r.stderr.strip()[-160:])
        check(not (box.home / "engines").exists() and not (box.home / "lfm25").exists(), "negative: no venv, no folder, no clone is made")
        r = box.run(launcher, "22031", str(model), env=package)
        check(r.returncode == 1 and f"{version}/.venv/bin/python is missing" in r.stderr, "a start that names a version without its venv: refused")

        # The package's version: its .venv, the server beside the launcher.
        venv = lfm_engine(box, version)
        box.forget()
        r = box.run(launcher, "22031", str(model), env=package)
        calls = box.calls()
        check(r.returncode == 0 and "serving on port 22031" in r.stdout, "serving: exit 0 and says which port")
        check(calls == [f"SERVER {box.home}/lfm_audio_server.py 22031 {model}", f"CWD {box.dir}", ENV_PLAIN],
              "the server file next to the launcher gets the port and the folder; nothing else runs — no uv, no git: " + repr(calls))
        check(f"engine {venv}" in r.stdout, "the start says the engine it runs on: " + r.stdout.strip()[-160:])

        # A venv of before serves while the start names no version — only marked done; the version the start names wins over it,
        # and $LFM_HOME, the owner's word, over both, unmarked.
        legacy = box.home / "lfm25" / "liquid-audio"
        lfm_engine(box, legacy)
        box.forget()
        r = box.run(launcher, "22031", str(model))
        check(r.returncode == 1 and "install the package lfm-audio" in r.stderr and box.calls() == [],
              "negative: a venv of before never marked done (a sync that stopped halfway) does not serve")
        (legacy / ".venv" / ".synced").write_text("")
        box.forget()
        r = box.run(launcher, "22031", str(model))
        check(r.returncode == 0 and f"engine {legacy}/.venv" in r.stdout, "the venv of before, marked done, serves until it is removed")
        box.forget()
        r = box.run(launcher, "22031", str(model), env=package)
        check(r.returncode == 0 and f"engine {venv}" in r.stdout, "the version the start names wins over the venv of before")
        mine = box.dir / "mine"
        lfm_engine(box, mine / "liquid-audio")
        box.forget()
        r = box.run(launcher, "22031", str(model), env={**package, "LFM_HOME": str(mine)})
        check(r.returncode == 0 and f"engine {mine}/liquid-audio/.venv" in r.stdout, "$LFM_HOME, the owner's word, wins over both, laid out as before")

        # Defaults, and the flag among the arguments.
        library = {"LLAMA_MODELS_DIR": str(box.dir / "models"), **package}
        box.forget()
        box.run(launcher, env=library)
        check(box.calls()[:1] == [f"SERVER {box.home}/lfm_audio_server.py 8031 {model}"],
              "no arguments: port 8031 and the library's folder: " + repr(box.calls()[:1]))
        box.forget()
        box.run(launcher, env={**library, "LFM_MODEL_DIR": "/elsewhere/lfm"})
        check(box.calls()[:1] == [f"SERVER {box.home}/lfm_audio_server.py 8031 /elsewhere/lfm"],
              "$LFM_MODEL_DIR wins over the library's folder: " + repr(box.calls()[:1]))
        box.forget()
        box.run(launcher, "8031", "/given/dir", env={**library, "LFM_MODEL_DIR": "/elsewhere/lfm"})
        check(box.calls()[:1] == [f"SERVER {box.home}/lfm_audio_server.py 8031 /given/dir"], "a folder given as an argument wins over both")
        for args in (("--install-only", "8031", str(model)), ("8031", "--install-only", str(model)), ("8031", str(model), "--install-only")):
            box.forget()
            r = box.run(launcher, *args, env=package)
            check(r.returncode == 0 and box.calls() == [], f"`--install-only` at place {args.index('--install-only') + 1} of 3: only the flag, no server")

        # The server file: next to the launcher, else in $HOME, else a refusal that says so.
        elsewhere = box.dir / "elsewhere"
        elsewhere.mkdir()
        shutil.copy(launcher, elsewhere / "run_lfm_audio.sh")
        box.forget()
        box.run(elsewhere / "run_lfm_audio.sh", "8031", str(model), env=package)
        check(box.calls()[:1] == [f"SERVER {box.home}/lfm_audio_server.py 8031 {model}"],
              "a launcher with no server beside it takes the one in $HOME: " + repr(box.calls()[:1]))
        (elsewhere / "lfm_audio_server.py").write_text("# beside\n")
        box.forget()
        box.run(elsewhere / "run_lfm_audio.sh", "8031", str(model), env=package)
        check(box.calls()[:1] == [f"SERVER {elsewhere}/lfm_audio_server.py 8031 {model}"],
              "a server beside the launcher wins over the one in $HOME: " + repr(box.calls()[:1]))
        (box.home / "lfm_audio_server.py").unlink()
        (elsewhere / "lfm_audio_server.py").unlink()
        box.forget()
        r = box.run(elsewhere / "run_lfm_audio.sh", "8031", str(model), env=package)
        check(r.returncode == 1 and "lfm_audio_server.py is not next to this launcher" in r.stderr and box.calls() == [],
              "no server file anywhere: exit 1 and the message says so, nothing is started")
    finally:
        box.close()


def engines_root():
    """Issues #7 and #229, end to end through a launcher as the scout runs it: an engine already in its old home keeps working there,
    one installed by its package runs in the version's folder, an explicit override wins over both, and where the package's versions
    stand no home of before is made among them."""
    box = Sandbox()
    try:
        launcher = placed(box, "run_lfm_audio.sh")
        (box.home / "lfm_audio_server.py").write_text("# stand-in\n")
        model = box.dir / "models" / "LFM2.5-Audio-1.5B" / "LiquidAI" / "SAFETENSORS"
        root = box.home / "engines" / "lfm-audio"

        # An engine already in its old home keeps working there, and nothing is made in the common root.
        lfm_engine(box, box.home / "lfm25" / "liquid-audio", synced=True)
        r = box.run(launcher, "8031", str(model), "--install-only")
        check(r.returncode == 0 and f"{box.home}/lfm25/liquid-audio/.venv" in r.stdout and not root.exists(),
              "an engine already in ~/lfm25: it runs there, and ~/engines/lfm-audio is not made")

        # A home of before in the common root (an install of this launcher before the package) is one too.
        shutil.rmtree(box.home / "lfm25")
        lfm_engine(box, root / "liquid-audio", synced=True)
        r = box.run(launcher, "8031", str(model), "--install-only")
        check(r.returncode == 0 and f"{root}/liquid-audio/.venv" in r.stdout, "an engine of before in ~/engines/lfm-audio/liquid-audio runs there")

        # Where the package's versions stand, a start that names none gets no home of before among them: it is refused, in words.
        shutil.rmtree(root)
        version = root / "v1.3.0"
        lfm_engine(box, version)
        (version / ".caravan-engine.json").write_text("{}")
        r = box.run(launcher, "8031", str(model), "--install-only")
        check(r.returncode == 1 and "holds the versions of a package" in r.stderr and not (root / "liquid-audio").exists(),
              "a start that names no version where the versions stand: refused, nothing made among them")
        r = box.run(launcher, "8031", str(model), "--install-only", env={"CARAVAN_ENGINE_HOME": str(version)})
        check(r.returncode == 0 and f"{version}/.venv" in r.stdout, "the start that names the version runs on it")

        # The override wins over both homes.
        elsewhere = box.dir / "elsewhere"
        lfm_engine(box, elsewhere / "liquid-audio")
        r = box.run(launcher, "8031", str(model), "--install-only", env={"LFM_HOME": str(elsewhere), "CARAVAN_ENGINE_HOME": str(version)})
        check(r.returncode == 0 and f"{elsewhere}/liquid-audio/.venv" in r.stdout, "$LFM_HOME wins over both homes")
    finally:
        box.close()


def vllm_omni_model(box, name, files):
    """A checkpoint folder of the library: the named files, empty."""
    model = box.dir / "models" / name
    model.mkdir(parents=True)
    for f in files:
        (model / f).write_bytes(b"x")
    return model


def deploy_file(omni, name):
    """A deploy file the launcher wrote, or "" when it wrote none by that name: a check that reads it goes red, and the
    run goes on to the checks after it."""
    path = omni / f"{name}.yaml"
    return path.read_text() if path.is_file() else ""


def budgets(yaml_text):
    import re
    return [float(x) for x in re.findall(r"gpu_memory_utilization:\s*([0-9.]+)", yaml_text)]


def omni_venv(box, folder):
    """A venv of vLLM-Omni as an install leaves it: its python and its vllm. The launcher only reads it."""
    (folder / "bin").mkdir(parents=True, exist_ok=True)
    shutil.copy(box.stub_python, folder / "bin" / "python")
    shutil.copy(box.stub_vllm, folder / "bin" / "vllm")
    return folder


def placed(box, name):
    """The launcher where the scout lays it: in $HOME, beside the rule of an engine's home (one name is one file there)."""
    launcher = box.home / name
    shutil.copy(CellFiles.named(name), launcher)
    shutil.copy(CELLS / "engine_home.sh", box.home / "engine_home.sh")
    return launcher


def uv_asked(calls):
    """The calls of a run that went to uv: an install."""
    return [call for call in calls if call.startswith("uv ")]


def vllm_omni():
    """The recipes of vLLM-Omni. Each engine is its package's (issue #229): the launcher installs nothing, serves a recipe on the venv of
    the version its start names, else on a venv of before that it marked done, and refuses in words otherwise. What a start writes goes
    to the cell's scratch folder."""
    box = Sandbox()
    try:
        launcher = placed(box, "run_vllm_omni.sh")
        omni = box.home / "engines" / "omni"
        step = vllm_omni_model(box, "step", ["config.json", "model-00001-of-00004.safetensors", "tokenizer.json"])
        (step / "token2wav").mkdir()
        qwen = vllm_omni_model(box, "qwen", ["config.json", "model-00001-of-00006.safetensors"])
        plain = vllm_omni_model(box, "plain", ["config.json"])
        nowhere = box.dir / "models" / "nowhere"
        version = box.home / "engines" / "qwen3-omni" / "0.30.0"
        scratch = box.dir / "scratch" / "c22031"
        scratch.mkdir(parents=True)
        package = {"CARAVAN_ENGINE_HOME": str(version), "CARAVAN_CELL_SCRATCH": str(scratch)}

        # Refusals: before the engine is looked at.
        r = box.run(launcher)
        check(r.returncode == 2 and "usage: run_vllm_omni.sh" in r.stderr and box.calls() == [], "no arguments: exit 2 and the usage line")
        r = box.run(launcher, "22031", "nonsense", str(qwen), env=package)
        check(r.returncode == 2 and "unknown recipe 'nonsense'" in r.stderr and box.calls() == [], "an unknown recipe: exit 2, and it is named")
        r = box.run(launcher, "22031", "qwen3-omni", str(nowhere), env=package)
        check(r.returncode == 1 and "config.json is missing" in r.stderr and box.calls() == [],
              "a folder with no config.json: exit 1, and the message sends to the /hf page")
        r = box.run(launcher, "22031", "qwen3-omni", str(plain), env=package)
        check(r.returncode == 1 and "no .safetensors weights" in r.stderr and box.calls() == [],
              "a folder with a config and no weights: the same refusal (a half-downloaded model)")

        # Qwen3-Omni with no engine anywhere: refused in words, the package to install named — with --install-only too, which does
        # not install a package's engine — and nothing installed or made.
        for flag in ((), ("--install-only",)):
            box.forget()
            r = box.run(launcher, "22031", "qwen3-omni", str(qwen), *flag)
            check(r.returncode == 1 and "install the package qwen3-omni on this machine (the /engines page)" in r.stderr and box.calls() == [],
                  f"no venv anywhere {flag}: exit 1, the package to install is named, uv is not asked: " + r.stderr.strip()[-160:])
        check(not omni.exists() and not (box.home / "engines" / "qwen3-omni").exists(),
              "negative: nothing is made — no venv, no folder of the omni home, no version folder")
        r = box.run(launcher, "22031", "qwen3-omni", str(qwen), env=package)
        check(r.returncode == 1 and f"{version}/venv/bin/vllm is missing" in r.stderr and box.calls() == [],
              "a start that names a version without its venv: refused, and the missing engine is named")

        # The package's venv: the engine of the version the start names; the deploy file and the engine's folder are the cell's scratch.
        venv = omni_venv(box, version / "venv")
        box.forget()
        r = box.run(launcher, "22031", "qwen3-omni", str(qwen), "--install-only", env=package)
        check(r.returncode == 0 and "ready (install-only)" in r.stdout and box.calls() == [],
              "--install-only on the package's venv: ready, nothing installed, no engine started: " + repr(box.calls()))
        text = deploy_file(scratch, "qwen3-omni-22031")
        check(budgets(text) == [0.655, 0.225, 0.04] and sum(budgets(text)) < 0.95,
              "qwen3-omni: three stages, budgets add up to less than the card: " + repr(budgets(text)))
        check(text.count('devices: "0"') == 3, "qwen3-omni: every stage on device 0 (the default files want two cards)")
        check("moe_backend: marlin" in text and "async_chunk: true" in text and "initial_codec_chunk_frames: 1" in text,
              "qwen3-omni: Marlin for the thinker's experts, chunks streamed, the first frame after one codec frame")
        box.forget()
        r = box.run(launcher, "22031", "qwen3-omni", str(qwen), env=package)
        calls = box.calls()
        want = (f"VLLM serve {qwen} --omni --served-model-name qwen3-omni --host 127.0.0.1 --port 22031 --stage-init-timeout 1800 --init-timeout 2400 "
                f"--trust-remote-code --deploy-config {scratch}/qwen3-omni-22031.yaml")
        check(r.returncode == 0 and calls[:1] == [want], "serving: the library's folder, the name clients ask for, the port, the deploy file: " + repr(calls[:1]))
        check(f"CWD {scratch}" in calls, "the engine runs in the cell's scratch folder")
        check(f"ENV PATH0={venv}/bin SPAWN=spawn MAX_JOBS=4 ALLOC=expandable_segments:True ANY_NAME=1" in calls,
              "the package's venv's bin FIRST on the PATH (FlashInfer needs its ninja), spawn, 4 compile jobs, expandable segments, and any "
              "name a client gives the model taken for it (a pool's name): " + repr(calls[-1:]))
        check(uv_asked(calls) == [] and not omni.exists(),
              "negative: uv is not asked, and the omni home of before is not made when the scratch folder holds what the start writes")
        (scratch / "qwen3-omni-22031.yaml").write_text("# an old copy\n")
        box.forget()
        box.run(launcher, "22031", "qwen3-omni", str(qwen), env={**package, "MAX_JOBS": "12"})
        check(deploy_file(scratch, "qwen3-omni-22031") == text, "the deploy file is rewritten at every start: it cannot be older than the launcher")
        check(any("MAX_JOBS=12" in c for c in box.calls()), "$MAX_JOBS from the cell's environment is kept")

        # A venv of before, which this launcher marked done for the recipe, serves while the start names no version.
        legacy = omni_venv(box, box.home / "venvs" / "omni-qwen3-omni")
        box.forget()
        r = box.run(launcher, "22031", "qwen3-omni", str(qwen), env={"CARAVAN_CELL_SCRATCH": str(scratch)})
        check(r.returncode == 1 and "install the package qwen3-omni" in r.stderr and box.calls() == [],
              "negative: a venv of before that was never marked done (an install that stopped halfway) does not serve, nor is finished")
        (legacy / ".installed-qwen3-omni").write_text("")
        box.forget()
        r = box.run(launcher, "22031", "qwen3-omni", str(qwen), env={"CARAVAN_CELL_SCRATCH": str(scratch)})
        check(r.returncode == 0 and f"ENV PATH0={legacy}/bin SPAWN=spawn MAX_JOBS=4 ALLOC=expandable_segments:True ANY_NAME=1" in box.calls()
              and uv_asked(box.calls()) == [], "the venv of before, marked done, serves until it is removed: " + repr(box.calls()[-1:]))
        box.forget()
        r = box.run(launcher, "22031", "qwen3-omni", str(qwen), env=package)
        check(r.returncode == 0 and f"ENV PATH0={venv}/bin SPAWN=spawn MAX_JOBS=4 ALLOC=expandable_segments:True ANY_NAME=1" in box.calls(),
              "the version the start names wins over the venv of before")
        mine = omni_venv(box, box.dir / "mine")
        box.forget()
        r = box.run(launcher, "22031", "qwen3-omni", str(qwen), env={**package, "OMNI_VENV": str(mine)})
        check(r.returncode == 0 and f"ENV PATH0={mine}/bin SPAWN=spawn MAX_JOBS=4 ALLOC=expandable_segments:True ANY_NAME=1" in box.calls()
              and uv_asked(box.calls()) == [], "$OMNI_VENV, the owner's word, wins over both, and is served as it stands")

        # Without a scratch folder (a start by hand) the deploy file goes where it went before: the omni home; $OMNI_HOME overrules.
        box.forget()
        r = box.run(launcher, "22031", "qwen3-omni", str(qwen), env={"CARAVAN_ENGINE_HOME": str(version)})
        check(r.returncode == 0 and f"CWD {omni}" in box.calls() and deploy_file(omni, "qwen3-omni-22031") == text,
              "no scratch folder: the deploy file and the engine's folder are ~/engines/omni, as before")
        deploy_files = box.dir / "deploy-files"
        box.forget()
        r = box.run(launcher, "22031", "qwen3-omni", str(qwen), env={**package, "OMNI_HOME": str(deploy_files)})
        check(r.returncode == 0 and f"CWD {deploy_files}" in box.calls() and deploy_file(deploy_files, "qwen3-omni-22031") == text,
              "$OMNI_HOME, the owner's word, wins over the scratch folder")

        # Step-Audio 2 mini: its own package's venv, its own engine flags; the deploy file in its cell's scratch folder.
        step_version = box.home / "engines" / "step-audio2" / "0.30.0"
        step_scratch = box.dir / "scratch" / "c22032"
        step_scratch.mkdir(parents=True)
        step_env = {"CARAVAN_ENGINE_HOME": str(step_version), "CARAVAN_CELL_SCRATCH": str(step_scratch)}
        box.forget()
        r = box.run(launcher, "22032", "step-audio2", str(step), env=step_env)
        check(r.returncode == 1 and f"{step_version}/venv/bin/vllm is missing: install the package step-audio2" in r.stderr and box.calls() == [],
              "step-audio2: a version without its venv is refused, its own package named: " + r.stderr.strip()[-160:])
        step_venv = omni_venv(box, step_version / "venv")
        box.forget()
        r = box.run(launcher, "22032", "step-audio2", str(step), env=step_env)
        calls = box.calls()
        check(r.returncode == 0 and calls[:1] == [f"VLLM serve {step} --omni --served-model-name stepfun-ai/Step-Audio-2-mini --host 127.0.0.1 "
                                                   f"--port 22032 --stage-init-timeout 1800 --init-timeout 2400 --trust-remote-code --enforce-eager "
                                                   f"--deploy-config {step_scratch}/step-audio2-22032.yaml"],
              "step-audio2 serving: eager mode on, the model folder is the library's: " + repr(calls[:1]))
        check(f"ENV PATH0={step_venv}/bin SPAWN=spawn MAX_JOBS=4 ALLOC=<unset> ANY_NAME=1" in calls,
              "step-audio2: its own package's venv, no allocator setting that was not proven for it")
        check(uv_asked(calls) == [], "negative: nothing is installed for it")
        text = deploy_file(step_scratch, "step-audio2-22032")
        check(budgets(text) == [0.6, 0.25] and text.count('devices: "0"') == 2 and "StepAudio2Token2WavForConditionalGeneration" in text,
              "step-audio2: the thinker and the Token2Wav stage on device 0, budgets " + repr(budgets(text)))
        old_step = omni_venv(box, box.home / "venvs" / "omni-step-audio2")
        box.forget()
        r = box.run(launcher, "22032", "step-audio2", str(step), env={"CARAVAN_CELL_SCRATCH": str(step_scratch)})
        check(r.returncode == 1 and "install the package step-audio2" in r.stderr and box.calls() == [],
              "negative: Step-Audio 2's venv of before, never marked done, does not serve")
        (old_step / ".installed-step-audio2").write_text("")
        box.forget()
        r = box.run(launcher, "22032", "step-audio2", str(step), env={"CARAVAN_CELL_SCRATCH": str(step_scratch)})
        check(r.returncode == 0 and f"ENV PATH0={old_step}/bin SPAWN=spawn MAX_JOBS=4 ALLOC=<unset> ANY_NAME=1" in box.calls(),
              "Step-Audio 2's venv of before, marked done, serves until it is removed")
        # One venv for two recipes, through the owner's $OMNI_VENV: each marker is its recipe's, and the owner's venv needs none.
        shared = omni_venv(box, box.dir / "shared")
        (shared / ".installed-qwen3-omni").write_text("")
        box.forget()
        r = box.run(launcher, "22032", "step-audio2", str(step), "--install-only", env={**step_env, "OMNI_VENV": str(shared)})
        check(r.returncode == 0 and "ready (install-only)" in r.stdout and box.calls() == [],
              "$OMNI_VENV: the owner's venv serves as it stands, and --install-only installs nothing into it")

        # The folder the /hf page leaves out (#338): an engine never downloads (#228), so a library folder without it is refused in
        # words, before vLLM-Omni starts. Until 30.11.2026 the launcher fetched it from the hub into a folder of its own.
        (step / "token2wav").rmdir()
        box.forget()
        r = box.run(launcher, "22032", "step-audio2", str(step), env=step_env)
        calls = box.calls()
        check(r.returncode == 2 and "token2wav is missing" in r.stderr + r.stdout and "issue #338" in r.stderr + r.stdout,
              "no token2wav/ in the library: refused in words: " + repr((r.returncode, r.stderr[-300:])))
        check(not any(c.startswith(("FETCH", "VLLM")) for c in calls), "negative: nothing fetched, nothing served: " + repr(calls))
        check(not (omni / "step-audio2-model").exists(), "negative: no folder of the launcher's own beside the library")
    finally:
        box.close()


def qwen3_tts():
    """The Qwen3-TTS recipe: its stages are given MiB, worked out into shares of the card the cell runs on. Its engine is its package's
    (issue #229): the launcher installs nothing."""
    box = Sandbox()
    try:
        launcher = placed(box, "run_vllm_omni.sh")
        tts = vllm_omni_model(box, "tts", ["config.json", "model.safetensors"])
        version = box.home / "engines" / "qwen3-tts" / "0.30.0"
        venv = omni_venv(box, version / "venv")
        scratch = box.dir / "scratch" / "c22033"
        scratch.mkdir(parents=True)
        cards = {"STUB_CARDS": "0:24576 1:32607", "CARAVAN_ENGINE_HOME": str(version), "CARAVAN_CELL_SCRATCH": str(scratch)}
        smi = Path(str(box.log) + ".smi")
        box.machine_tool("nvidia-smi", NVIDIA_SMI_MEMORY)

        # Card 0 when the cell is pinned to none: 6144 and 5120 MiB of 24576.
        r = box.run(launcher, "22033", "qwen3-tts", str(tts), "--install-only", env=cards)
        check(r.returncode == 0 and box.calls() == [], "qwen3-tts: its package's venv, nothing installed: " + r.stderr.strip()[-160:])
        text = deploy_file(scratch, "qwen3-tts-22033")
        check(budgets(text) == [0.25, 0.104] and "gpu_memory_utilization: 0.250" in text,
              "an unpinned cell: the shares of card 0 (24576 MiB) — 6144 and 2560 MiB: " + repr(budgets(text)))
        check(smi.read_text().splitlines() == ["-i 0 --query-gpu=memory.total --format=csv,noheader,nounits"],
              "nvidia-smi is asked the one card's memory, in MiB without units: " + repr(smi.read_text()))
        check(text.count('devices: "0"') == 2 and text.count("max_num_seqs: 4") == 2 and "model_runner: v2" in text
              and "to_stage_1: connector_of_shared_memory" in text and "from_stage_0: connector_of_shared_memory" in text
              and "min_tokens: 2" in text and "max_model_len: 65536" in text,
              "two stages on device 0 joined by shared memory, four requests at once, vLLM-Omni's own talker settings")
        check(text != "" and "$" not in text, "negative: the deploy file has no shell variable left unexpanded (and there is a file)")

        # The card the cell is pinned to: the shares are of THAT card, read in the board's numbering.
        for pin in ("1", "1,0"):
            smi.write_text("")
            box.forget()
            r = box.run(launcher, "22033", "qwen3-tts", str(tts), "--install-only", env={**cards, "CUDA_VISIBLE_DEVICES": pin})
            text = deploy_file(scratch, "qwen3-tts-22033")
            check(r.returncode == 0 and budgets(text) == [0.188, 0.079] and smi.read_text().startswith("-i 1 "),
                  f"CUDA_VISIBLE_DEVICES={pin}: the shares of card 1 (32607 MiB), not of card 0: " + repr(budgets(text)))

        # Two cells of the recipe on two cards: a file each, by port, each with its card's shares — one file for the
        # recipe gave a cell starting beside another the other card's budget (found live, 2026-10-22). The scout gives each
        # cell a scratch folder of its own; by hand both write to the one omni home of before, where the port keeps them apart.
        omni = box.home / "engines" / "omni"
        by_hand = {key: value for key, value in cards.items() if key != "CARAVAN_CELL_SCRATCH"}
        box.forget()
        box.run(launcher, "22034", "qwen3-tts", str(tts), "--install-only", env={**by_hand, "CUDA_VISIBLE_DEVICES": "0"})
        box.run(launcher, "22035", "qwen3-tts", str(tts), "--install-only", env={**by_hand, "CUDA_VISIBLE_DEVICES": "1"})
        check(budgets(deploy_file(omni, "qwen3-tts-22034")) == [0.25, 0.104]
              and budgets(deploy_file(omni, "qwen3-tts-22035")) == [0.188, 0.079],
              "two cells of one recipe, on cards 0 and 1: two deploy files by port, each with its own card's shares")
        check(not (omni / "qwen3-tts.yaml").exists(), "negative: no file of the recipe alone, which a second cell would rewrite")

        # Refusals before the engine starts.
        for env, words in (({**cards, "STUB_CARDS": "0:8192"}, "card 0 has 8192 MiB, and the two stages of Qwen3-TTS need 8704"),
                           ({**cards, "CUDA_VISIBLE_DEVICES": "5"}, "cannot read the memory of card 5 with nvidia-smi"),
                           ({**cards, "STUB_CARDS": "0:lots"}, "cannot read the memory of card 0 with nvidia-smi")):
            box.forget()
            r = box.run(launcher, "22033", "qwen3-tts", str(tts), env=env)
            check(r.returncode == 1 and words in r.stderr and box.calls() == [],
                  f"negative: {env.get('STUB_CARDS')} {env.get('CUDA_VISIBLE_DEVICES', '')} — exit 1, «{words}», no engine started "
                  f"({r.stderr.strip()[-120:]})")
        box.drop_machine_tool("nvidia-smi")
        box.forget()
        r = box.run(launcher, "22033", "qwen3-tts", str(tts), env=cards)
        check(r.returncode == 1 and "cannot read the memory of card 0" in r.stderr and box.calls() == [],
              "negative: no nvidia-smi on the machine: the same refusal, no share guessed")
        box.machine_tool("nvidia-smi", NVIDIA_SMI_MEMORY)
        box.forget()
        r = box.run(launcher, "22033", "qwen3-tts", str(box.dir / "models" / "nowhere"), env=cards)
        check(r.returncode == 1 and "config.json is missing" in r.stderr and box.calls() == [],
              "a folder with no checkpoint is refused first, before the card is asked")
        smi.write_text("")
        box.forget()
        r = box.run(launcher, "22033", "qwen3-tts", str(tts), env={"STUB_CARDS": "0:24576", "CARAVAN_CELL_SCRATCH": str(scratch)})
        check(r.returncode == 1 and "install the package qwen3-tts" in r.stderr and smi.read_text() == "" and box.calls() == [],
              "no engine anywhere: refused in words, the package named, before the card is asked")

        # Serving, as the scout starts it: the one name clients ask for, whatever the checkpoint; no allocator setting it was not proven
        # with; the deploy file and the engine's folder in the cell's scratch folder.
        box.forget()
        r = box.run(launcher, "22033", "qwen3-tts", str(tts), env=cards)
        calls = box.calls()
        check(r.returncode == 0 and calls[:1] == [f"VLLM serve {tts} --omni --served-model-name qwen3-tts --host 127.0.0.1 --port 22033 "
                                                   f"--stage-init-timeout 1800 --init-timeout 2400 --trust-remote-code --deploy-config {scratch}/qwen3-tts-22033.yaml"],
              "serving: the library's folder, the name `qwen3-tts`, the port, the deploy file in the scratch folder: " + repr(calls[:1]))
        check(calls[1:2] == [f"CWD {scratch}"] and budgets(deploy_file(scratch, "qwen3-tts-22033")) == [0.25, 0.104],
              "the engine runs in the cell's scratch folder, beside the deploy file of its card's shares")
        check(calls[2:] == [f"ENV PATH0={venv}/bin SPAWN=spawn MAX_JOBS=4 ALLOC=<unset> ANY_NAME=1"],
              "qwen3-tts: its package's venv, no allocator setting, any name of the model taken for it; nothing else ran: " + repr(calls[2:]))
    finally:
        box.close()


def minicpm_model(box, skip=(), prompt_cache_bytes=211613152):
    """openbmb/MiniCPM-o-4_5-gguf as the /hf page lays it out: three folders, ten files (the prompt cache is sparse)."""
    root = box.dir / "models" / "MiniCPM-o-4_5-gguf" / "openbmb"
    for folder, names in (("Q4_K_M", ["MiniCPM-o-4_5-Q4_K_M.gguf"]),
                          ("F16", ["MiniCPM-o-4_5-audio-F16.gguf", "MiniCPM-o-4_5-vision-F16.gguf", "MiniCPM-o-4_5-tts-F16.gguf"]),
                          ("default", ["MiniCPM-o-4_5-projector-F16.gguf", "encoder.gguf", "flow_matching.gguf", "flow_extra.gguf",
                                       "hifigan2.gguf", "prompt_cache.gguf"])):
        (root / folder).mkdir(parents=True, exist_ok=True)
        for name in names:
            if name in skip:
                continue
            with open(root / folder / name, "wb") as f:
                if name == "prompt_cache.gguf":
                    f.truncate(prompt_cache_bytes)
                else:
                    f.write(b"x")
    return root


def minicpm_build(box, src, archs=None, marked=False):
    """llama.cpp-omni as a build leaves it: the server, the architectures it was built for (build/.arch) and, for a build of the
    launcher of before, its marker of the pin and the patch."""
    (src / "build" / "bin").mkdir(parents=True, exist_ok=True)
    shutil.copy(box.stub_omni_server, src / "build" / "bin" / "llama-omni-server")
    if archs is not None:
        (src / "build" / ".arch").write_text(archs + "\n")
    if marked:
        (src / "build" / ".built-88bd37eb671f67cf8d747140ed100231756e0bc3-duplex-last-step-1").write_text("")
    return src


def minicpm_omni():
    """Issue #229: the engine is its package's. The launcher builds nothing: it serves the build of the version its start names, else a
    build of before that it marked done, refuses a build that was not made for every card of the machine, and lays the model out in
    the cell's scratch folder."""
    box = Sandbox()
    try:
        launcher = placed(box, "run_minicpm_omni.sh")
        box.machine_tool("nvidia-smi", NVIDIA_SMI)
        model = minicpm_model(box)
        version = box.home / "engines" / "minicpm-omni" / "b280"
        scratch = box.dir / "scratch" / "c22024"
        scratch.mkdir(parents=True)
        layout = scratch / "layout"
        package = {"CARAVAN_ENGINE_HOME": str(version), "CARAVAN_CELL_SCRATCH": str(scratch), "STUB_CAP": "8.6\n12.0"}

        # Refusals: before the server is looked at.
        r = box.run(launcher)
        check(r.returncode == 2 and "usage: run_minicpm_omni.sh" in r.stderr and box.calls() == [], "no arguments: exit 2 and the usage line")
        broken = Sandbox()
        try:
            broken_model = minicpm_model(broken, skip=("encoder.gguf",))
            r = broken.run(placed(broken, "run_minicpm_omni.sh"), "22035", str(broken_model), "--install-only")
            check(r.returncode == 1 and "encoder.gguf is not under" in r.stderr and broken.calls() == [],
                  "a model folder with a file missing: exit 1, the file is named, nothing runs")
        finally:
            broken.close()
        old = Sandbox()
        try:
            old_model = minicpm_model(old, prompt_cache_bytes=67000000)
            r = old.run(placed(old, "run_minicpm_omni.sh"), "22035", str(old_model), "--install-only")
            check(r.returncode == 1 and "67000000 bytes, not 211613152" in r.stderr and "older repository" in r.stderr and old.calls() == [],
                  "a prompt cache of the older repository (another voice): exit 1, the size is named, nothing runs")
        finally:
            old.close()

        # No server anywhere: refused in words, the package named; nothing built, nothing laid out.
        for flag in ((), ("--install-only",)):
            box.forget()
            r = box.run(launcher, "22035", str(model), *flag, env={"CARAVAN_CELL_SCRATCH": str(scratch)})
            check(r.returncode == 1 and "install the package minicpm-omni on this machine (the /engines page)" in r.stderr and box.calls() == [],
                  f"no server anywhere {flag}: exit 1, the package is named, nothing runs: " + r.stderr.strip()[-160:])
        check(not layout.exists() and not (box.home / "engines").exists(), "negative: no layout, no folder made")
        r = box.run(launcher, "22035", str(model), env=package)
        check(r.returncode == 1 and f"{version}/build/bin/llama-omni-server is missing" in r.stderr,
              "a start that names a version without its server: refused, the missing server named")

        # The package's build, for both cards of the machine: the layout in the cell's scratch folder, the server in its source folder.
        minicpm_build(box, version, "86;120")
        box.forget()
        r = box.run(launcher, "22035", str(model), "--install-only", env=package)
        check(r.returncode == 0 and "ready (install-only)" in r.stdout and box.calls() == [],
              "--install-only: the server checked, the model laid out, nothing built or started: " + repr(box.calls()))
        want = {"MiniCPM-o-4_5-Q4_K_M.gguf": ("Q4_K_M", "."), "MiniCPM-o-4_5-audio-F16.gguf": ("F16", "audio"),
                "MiniCPM-o-4_5-vision-F16.gguf": ("F16", "vision"), "MiniCPM-o-4_5-tts-F16.gguf": ("F16", "tts"),
                "MiniCPM-o-4_5-projector-F16.gguf": ("default", "tts"), "encoder.gguf": ("default", "token2wav-gguf"),
                "flow_matching.gguf": ("default", "token2wav-gguf"), "flow_extra.gguf": ("default", "token2wav-gguf"),
                "hifigan2.gguf": ("default", "token2wav-gguf"), "prompt_cache.gguf": ("default", "token2wav-gguf")}
        ok = all((layout / dest / name).is_symlink() and os.path.realpath(layout / dest / name) == os.path.realpath(model / folder / name)
                 for name, (folder, dest) in want.items())
        check(ok and len(want) == 10, "the ten files of the library are LINKED into the cell's own layout (8 GB are not copied)")
        sessions = box.dir / "tmp" / "omni_ws"
        for name, age_days in (("yesterday", 3), ("today", 0)):
            (sessions / name / "round_000").mkdir(parents=True)
            when = __import__("time").time() - age_days * 86400
            os.utime(sessions / name, (when, when))
        check((sessions / "yesterday").exists(), "an install-only run does not touch the sessions")
        box.forget()
        r = box.run(launcher, "22035", str(model), env=package)
        calls = box.calls()
        check(r.returncode == 0 and "serving on port 22035" in r.stdout, "serving: exit 0 and says which port")
        check(calls == [f"OMNI -m {layout}/MiniCPM-o-4_5-Q4_K_M.gguf --host 127.0.0.1 --port 22035 -ngl 99 -c 8192 --temp 0.7 --repeat-penalty 1.05",
                        f"CWD {version}"],
              "the server of the version gets the main GGUF of the layout, the port, the whole model on the GPU; it runs in its source "
              "folder (the reference voice is found relative to it); nothing else runs — no git, no cmake: " + repr(calls))
        check(not (sessions / "yesterday").exists() and (sessions / "today").is_dir(), "the sessions older than a day are removed, today's stay")

        # The cards: a build made for some of them is refused on a machine with another, and says which.
        (version / "build" / ".arch").write_text("120\n")
        box.forget()
        r = box.run(launcher, "22035", str(model), env=package)
        check(r.returncode == 1 and "was built for sm_120, and this machine has a card of sm_86" in r.stderr and box.calls() == [],
              "negative: built for the 5090 alone, beside a 3090: refused before the server starts: " + r.stderr.strip()[-160:])
        box.forget()
        r = box.run(launcher, "22035", str(model), env={**package, "STUB_CAP": "12.0\n12.0"})
        check(r.returncode == 0 and calls[:1] == box.calls()[:1], "two cards of the architecture it was built for: it serves")
        box.drop_machine_tool("nvidia-smi")
        box.forget()
        r = box.run(launcher, "22035", str(model), env=package)
        check(r.returncode == 0 and calls[:1] == box.calls()[:1],
              "no nvidia-smi: the cards are not known, nothing holds the build to them, and it serves (a mismatch is the server's own words)")
        box.machine_tool("nvidia-smi", NVIDIA_SMI)
        (version / "build" / ".arch").write_text("86;120\n")

        # A build of before serves while the start names no version — only marked done for the pin and the patch; the version the start
        # names wins over it, and $OMNI_SRC, the owner's word, over both.
        legacy = minicpm_build(box, box.home / "llama.cpp-omni", "86;120")
        box.forget()
        r = box.run(launcher, "22035", str(model), env={"CARAVAN_CELL_SCRATCH": str(scratch), "STUB_CAP": "8.6\n12.0"})
        check(r.returncode == 1 and "install the package minicpm-omni" in r.stderr and box.calls() == [],
              "negative: a build of before that was never marked done (a build that stopped halfway, or one without the patch) does not serve")
        minicpm_build(box, legacy, "86;120", marked=True)
        box.forget()
        r = box.run(launcher, "22035", str(model), env={"CARAVAN_CELL_SCRATCH": str(scratch), "STUB_CAP": "8.6\n12.0"})
        check(r.returncode == 0 and f"CWD {legacy}" in box.calls(), "the build of before, marked done, serves until it is removed")
        box.forget()
        r = box.run(launcher, "22035", str(model), env=package)
        check(r.returncode == 0 and f"CWD {version}" in box.calls(), "the version the start names wins over the build of before")
        mine = minicpm_build(box, box.dir / "mine")
        box.forget()
        r = box.run(launcher, "22035", str(model), env={**package, "OMNI_SRC": str(mine)})
        check(r.returncode == 0 and f"CWD {mine}" in box.calls(), "$OMNI_SRC, the owner's word, wins over both, unmarked and without a list of cards")

        # The layout: $OMNI_LAYOUT overrules the scratch folder; by hand, the folder of before while it is there, else the common root —
        # refused where the package's versions stand.
        given = box.dir / "given-layout"
        box.forget()
        r = box.run(launcher, "22035", str(model), env={**package, "OMNI_LAYOUT": str(given)})
        check(r.returncode == 0 and box.calls()[:1] and box.calls()[0].startswith(f"OMNI -m {given}/MiniCPM-o-4_5-Q4_K_M.gguf ")
              and (given / "MiniCPM-o-4_5-Q4_K_M.gguf").is_symlink(), "$OMNI_LAYOUT wins over the scratch folder")
        by_hand = {"CARAVAN_ENGINE_HOME": str(version), "STUB_CAP": "8.6\n12.0"}
        (box.home / "omni-gguf").mkdir()
        box.forget()
        r = box.run(launcher, "22035", str(model), env=by_hand)
        check(r.returncode == 0 and (box.home / "omni-gguf" / "MiniCPM-o-4_5-Q4_K_M.gguf").is_symlink(), "by hand: the layout of before, ~/omni-gguf")
        shutil.rmtree(box.home / "omni-gguf")
        (version / ".caravan-engine.json").write_text("{}")
        r = box.run(launcher, "22035", str(model), env=by_hand)
        check(r.returncode == 1 and "holds the versions of a package" in r.stderr,
              "by hand, where the package's versions stand: no layout of before is made among them, and it says so")

        for args in (("--install-only", "22035", str(model)), ("22035", "--install-only", str(model)), ("22035", str(model), "--install-only")):
            box.forget()
            r = box.run(launcher, *args, env=package)
            check(r.returncode == 0 and box.calls() == [], f"`--install-only` at place {args.index('--install-only') + 1} of 3: only the flag, no server")
    finally:
        box.close()


def minicpm_package_steps():
    """The steps of engines/minicpm-omni/engine.toml, run where the scout runs them — in the checkout of the version, with the machine's
    tools: the patch changes its one line and stops the install where the line is not there once; the configure is made for every card
    of the machine, keeps the list beside the build and the flags that were proven, and stops where the cards cannot be read."""
    package = tomllib.loads((ROOT / "engines" / "minicpm-omni" / "engine.toml").read_text())
    patch, configure, build, server = [step["run"] for step in package["install"]]
    check(package["source"]["git"]["commit"] == "88bd37eb671f67cf8d747140ed100231756e0bc3" and package["source"]["git"]["tag"] == "b280",
          "the package's source is the pin of the launcher of before, at its tag")
    box = Sandbox()
    try:
        box.tool("cmake", CMAKE)
        box.tool("nvcc", "#!/bin/bash\n")
        box.tool("nvidia-smi", NVIDIA_SMI)

        def tree(omni_cpp):
            folder = Path(tempfile.mkdtemp(prefix="v-", dir=box.dir))
            (folder / "tools" / "omni").mkdir(parents=True)
            (folder / "tools" / "omni" / "omni.cpp").write_text(omni_cpp)
            return folder

        def run(step, folder, **env):
            full = {"PATH": f"{box.bin}:{box.utilities}", "LOG": str(box.log), "HOME": str(box.home), **env}
            return subprocess.run(["/bin/sh", "-c", step], cwd=folder, env=full, capture_output=True, text=True, timeout=60)

        folder = tree(OMNI_CPP)
        r = run(patch, folder)
        omni = (folder / "tools" / "omni" / "omni.cpp").read_text()
        check(r.returncode == 0 and omni.count(OMNI_NOW) == 1 and OMNI_WAS not in omni and omni.replace(OMNI_NOW, OMNI_WAS) == OMNI_CPP,
              "the patch: the step that ends a duplex turn is voiced to its end (500), any other duplex step keeps 26; negative: no other "
              "line of the file changed: " + r.stderr[-120:])
        check(not (folder / "tools" / "omni" / "omni.cpp.patched").exists(), "no file of the patch is left beside it")
        for fixture, why in ((OMNI_CPP.replace(OMNI_WAS, "    const int max_audio_tokens = 26;"), "the line is not there (the code moved)"),
                             (OMNI_CPP.replace(OMNI_WAS, OMNI_WAS + "\n" + OMNI_WAS), "the line is there twice")):
            folder = tree(fixture)
            r = run(patch, folder)
            check(r.returncode != 0 and (folder / "tools" / "omni" / "omni.cpp").read_text() == fixture,
                  f"negative: {why}: the install stops, the file untouched — a patch that did not apply would cut the voice again in silence")

        for caps, arch, why in (("12.0", "120", "one card"), ("8.6\n12.0", "86;120", "a 3090 and a 5090"),
                                ("12.0\n8.6", "86;120", "the other order: the same list"),
                                ("12.0\n12.0", "120", "two cards of one architecture: one entry"), ("8.6\n8.9\n12.0", "86;89;120", "three kinds")):
            folder = tree(OMNI_CPP)
            box.forget()
            r = run(configure, folder, STUB_CAP=caps)
            calls = box.calls()
            check(r.returncode == 0 and (folder / "build" / ".arch").read_text() == arch + "\n"
                  and len(calls) == 1 and f"-DCMAKE_CUDA_ARCHITECTURES={arch} " in calls[0],
                  f"sm_{arch}: {why}, kept beside the build: " + repr(calls)[:200])
        check(calls[0] == (f"cmake -S . -B build -DCMAKE_BUILD_TYPE=Release -DGGML_CUDA=ON -DGGML_NATIVE=OFF -DCMAKE_CUDA_COMPILER={box.bin}/nvcc "
                           f"-DCMAKE_CUDA_ARCHITECTURES=86;89;120 -DCMAKE_CUDA_FLAGS=-Xcicc -O1 -DCMAKE_CXX_FLAGS=-DF_NOCACHE=-1 "
                           f"-DLLAMA_OPENSSL=OFF -DLLAMA_BUILD_TESTS=OFF -DLLAMA_BUILD_EXAMPLES=OFF -DCMAKE_EXE_LINKER_FLAGS=-Wl,--allow-shlib-undefined"),
              "the configure with the flags that were proven, the compiler the machine's PATH names: " + calls[0])
        folder = tree(OMNI_CPP)
        box.drop("nvidia-smi")
        box.forget()
        r = run(configure, folder)
        check(r.returncode != 0 and box.calls() == [] and not (folder / "build" / ".arch").exists(),
              "negative: no nvidia-smi: the install stops before the configure, and guesses no card")
        check(build == "cmake --build build --target llama-omni-server -j8" and server == "build/bin/llama-omni-server --help > /dev/null",
              "then the one target, and the server asked for its usage")
    finally:
        box.close()


def real_files():
    """The launchers as they are in the repository."""
    for name in ("run_personaplex.sh", "run_lfm_audio.sh", "run_vllm_omni.sh", "run_minicpm_omni.sh"):
        r = subprocess.run(["/bin/bash", "-n", str(CellFiles.named(name))], capture_output=True, text=True)
        check(r.returncode == 0, f"{name}: bash -n finds no syntax error " + r.stderr[:120])


def main():
    personaplex()
    personaplex_package_steps()
    lfm_audio()
    engines_root()
    vllm_omni()
    qwen3_tts()
    minicpm_omni()
    minicpm_package_steps()
    real_files()
    print()
    if _fail:
        print(f"FAILED: {len(_fail)}")
        for m in _fail:
            print("  -", m)
        return 1
    print("all ok")
    return 0


if __name__ == "__main__":
    sys.exit(main())
