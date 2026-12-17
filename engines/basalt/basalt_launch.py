#!/usr/bin/env python3
"""Basalt's documented Python server, with one cell's runtime directory.

The server of the release its package pins (engines/basalt/engine.toml; the hooks
used here were checked the same from 0.3.2 to 0.5.5: modelfile.cache_root,
handler.make_handler with _json and _cors, server.main and its flags, the /health and
/metrics answers) has no cache-root CLI setting. Its cache_root hook is redirected
in this process to keep two cells' logs and conversations apart; installed source
and the operator's existing ~/.cache/basalt are never modified. The release and its
Python are its package's: the scout installs them, with Pillow 13.0.0 in place of the
release's 12.3.0, and this runs on them. A release installed in a folder of its own
(~/engines/basalt/<version>, #713) runs the same way; the same hooks were read again
in 0.8.0 (serve/engine/modelfile.py, serve/handler.py, serve/server.py, and its
/metrics answers JSON to the scout's Accept, serve/prometheus.py wants_prometheus).
"""
import argparse
import hashlib
import importlib
import json
import math
import os
from pathlib import Path
import re
import subprocess
import sys


class BasaltHttp:
    """Adapt readiness and the scout's Prometheus scrape without changing Basalt's JSON web API."""
    #: Basalt's own words (its /metrics `live.state`) for a request under way: reading its prompt, writing its answer.
    BUSY = ("reading", "generating")

    def __init__(self, factory):
        self.factory = factory

    @staticmethod
    def health(code, obj):
        if code == 200 and isinstance(obj, dict) and obj.get("service") == "basalt" and (obj.get("loaded") is False or obj.get("loading") is True):
            return 503, {**obj, "status": "loading"}
        return code, obj

    @staticmethod
    def told(value):
        """A figure Basalt said: a finite number from 0. Anything else is not told, and never written as a measured zero."""
        return isinstance(value, (int, float)) and not isinstance(value, bool) and math.isfinite(value) and value >= 0

    @staticmethod
    def decode_rate(row):
        """How fast a finished request wrote its answer, as Basalt measured it; None where it says none (no token written)."""
        rate = row.get("decode_tok_s")
        return rate if BasaltHttp.told(rate) and rate > 0 else None

    @staticmethod
    def prompt_rate(row):
        """How fast a finished request read its prompt: the tokens its cache did not hold over the prompt's seconds — the pp rate of Basalt's
        `done` line (pp=34333/32831c 0.6s 2464t/s). None where a figure is not told, or the cache held the whole prompt."""
        tokens, reused, ms = row.get("prompt_tokens"), row.get("reused"), row.get("prompt_ms")
        if not (BasaltHttp.told(tokens) and BasaltHttp.told(reused) and BasaltHttp.told(ms) and ms > 0 and tokens > reused):
            return None
        return round((tokens - reused) / (ms / 1000), 1)

    @staticmethod
    def last(rows, rate):
        """The rate of the newest finished request that says one (Basalt lists them newest first), None while none does."""
        return next((value for value in map(rate, rows) if value is not None), None)

    #: The homes Basalt names for a sampled expert, one digit each (`XMAP` of `serve/engine/console.py`, Basalt v0.6.0, github.com/jesdga95/basalt,
    #: and `docs/running.md` of v0.5.5 and v0.6.0: "0 VRAM, 1 peer card, 2 RAM, 3 file"); 3 is the file, the disk. A digit not in this list
    #: is a home this adapter was not told of, and then the map is not counted.
    HOMES = (0, 1, 2, 3)
    FILE = 3

    @staticmethod
    def expert_cells(obj):
        """(cells of Basalt's experts map, those that lie in the file) of its `experts_map.tier`, one entry per sampled expert; None where the
        map is not told whole: none yet, a model without experts, or a home no digit of HOMES names. Never (n, 0) made of a map not read."""
        experts_map = obj.get("experts_map") if isinstance(obj, dict) else None
        tier = experts_map.get("tier") if isinstance(experts_map, dict) else None
        homes = BasaltHttp.HOMES
        if not isinstance(tier, list) or not tier or not all(type(home) is int and home in homes for home in tier):
            return None
        return len(tier), tier.count(BasaltHttp.FILE)

    @staticmethod
    def metrics(obj):
        live = obj.get("live") if isinstance(obj, dict) else None
        if not isinstance(live, dict):
            return b""
        slots = live.get("slots") if isinstance(live.get("slots"), dict) else {}
        decode, prompt = live.get("tok_s"), live.get("prefill_tok_s_mean")
        # Basalt says its speeds only while a request is under way, and keeps its finished requests, newest first, each with its own: between
        # requests the last measured one's is the speed, as llama.cpp's held rate is (issue #123: the tile said no request was measured while
        # the log said `s1 done … tg=275 237.5t/s`). Mid-request a figure the request does not say yet is no earlier request's.
        if live.get("state") not in BasaltHttp.BUSY:
            rows = [row for row in obj.get("requests") or [] if isinstance(row, dict)]
            if not BasaltHttp.told(decode):
                decode = BasaltHttp.last(rows, BasaltHttp.decode_rate)
            if not BasaltHttp.told(prompt):
                prompt = BasaltHttp.last(rows, BasaltHttp.prompt_rate)
        values = {"vllm:num_requests_running": slots.get("active"), "vllm:num_requests_waiting": live.get("queued"),
                  "llamacpp:predicted_tokens_seconds": decode, "llamacpp:prompt_tokens_seconds": prompt}
        # How many cells of the experts map there are and how many lie in the file (#661): both, or neither.
        cells = BasaltHttp.expert_cells(obj)
        if cells is not None:
            values["experts:cells"], values["experts:cells_on_disk"] = cells
        return "".join(f"{key} {value}\n" for key, value in values.items() if BasaltHttp.told(value)).encode()

    def make_handler(self, target, *args, **kwargs):
        parent = self.factory(target, *args, **kwargs)
        class ReadyHandler(parent):
            def _json(self, code, obj, *args, **kwargs):
                path = self.path.split("?", 1)[0]
                if path in ("/health", "/api/health"):
                    code, obj = BasaltHttp.health(code, obj)
                if path == "/metrics" and code == 200 and "text/plain" in self.headers.get("Accept", ""):
                    body = BasaltHttp.metrics(obj)
                    self.send_response(200)
                    self.send_header("Content-Type", "text/plain; version=0.0.4")
                    self.send_header("Content-Length", str(len(body)))
                    self._cors()
                    self.end_headers()
                    self.wfile.write(body)
                    return None
                return super()._json(code, obj, *args, **kwargs)
        return ReadyHandler


class BasaltLaunch:
    """Own the selected physical card, upstream arguments and process-local cache hook."""

    def __init__(self, args, env=None):
        self.args = args
        self.env = os.environ if env is None else env

    def card(self):
        visible = self.env.get("CUDA_VISIBLE_DEVICES", "0")
        if not visible.isdigit():
            raise ValueError("Basalt needs one numeric CUDA_VISIBLE_DEVICES card; select a Blackwell GPU")
        return visible

    PEER = "0.7.3-peer-aaec0942c"
    SOURCE = "aaec0942c50a7c5877833cab6fc7a8b99df29564"
    #: The releases whose words this launcher was checked against, each by its number: their lines differ, and a release speaks its own.
    KNOWN = ("0.5.5", "0.6.0", "0.7.3")
    #: The newest of them, 0.8.0 (its data/flags.toml, #713): a release of this number or newer speaks its words, as one installed in a
    #: folder of its own does. A newer release that drops a word again needs this launcher changed.
    NEWEST = "0.8.0"
    #: The releases whose server takes the requests at once as --max-running: 0.7.0 dropped --parallel.
    LATE = ("0.7.3", PEER, NEWEST)
    #: A version folder's name: the release's number, with or without its v, and maybe a word of an own build after it.
    NUMBER = re.compile(r"v?(\d+)\.(\d+)\.(\d+)(?:-[\w.-]+)?")

    def version(self):
        return Path(self.args.release).parent.name if self.args.release else None

    @classmethod
    def number(cls, name):
        """(major, minor, patch) of a version folder's name; None for a name that is no version (releases/, the home of before)."""
        found = cls.NUMBER.fullmatch(name or "")
        return tuple(map(int, found.groups())) if found else None

    def release(self):
        """The release whose words this start speaks, decided by the folder's number: the peer build by its whole name (its Ampere card
        needs that very build), a known release by its number, NEWEST for that number or newer. None for any other — older than the
        known ones, between them (0.6.1 to 0.7.2), or no number at all: their line stays the one of before, no rule of a release in it."""
        version = self.version()
        if version == self.PEER:
            return self.PEER
        number = self.number(version)
        if number is None:
            return None
        if number >= self.number(self.NEWEST):
            return self.NEWEST
        return next((known for known in self.KNOWN if self.number(known) == number), None)

    def physical(self):
        gpu = getattr(self.args, "gpu", "0")
        mode = getattr(self.args, "gpu_mode", None)
        share = getattr(self.args, "gpu_share", None)
        if gpu == "0" and not mode and not share:
            return [self.card()]
        visible = self.env.get("CUDA_VISIBLE_DEVICES", "").split(",")
        if gpu != "0,1" or len(visible) != 2 or not all(n.isascii() and n.isdigit() for n in visible) or len(set(map(int, visible))) != 2:
            raise ValueError("Basalt needs two distinct physical cards and --gpu 0,1")
        # A pair on NEWEST is not confirmed: the controller refuses it first (pack.rs, PackPair), and so does this.
        if self.release() == "0.5.5":
            if mode or share:
                raise ValueError("Basalt 0.5.5 chooses its own split")
        elif self.release() not in ("0.6.0", "0.7.3", self.PEER) or mode not in ("peer", "split"):
            raise ValueError("this release needs a supported GPU mode")
        if share is not None:
            parts = [float(n) for n in share.split(",")]
            if len(parts) != 2 or not all(n > 0 and math.isfinite(n) for n in parts) or not math.isfinite(sum(parts)):
                raise ValueError("expected two positive GPU shares")
        return [str(int(n)) for n in visible]

    def ampere(self, names):
        if self.version() != self.PEER or self.args.gpu_mode != "peer" or names != ["RTX 5090", "RTX 3090"]:
            raise ValueError("RTX 3090 requires an RTX 5090 primary and the peer build")
        release = Path(self.args.release).resolve()
        mark = json.loads((release.parent / ".caravan-engine.json").read_text())
        if not isinstance(mark, dict) or mark.get("state") != "installed" or mark.get("commit") != self.SOURCE or mark.get("peerAmpere") is not True:
            raise ValueError("unconfirmed PEER_AMPERE build")
        with (release / "bin/basalt").open("rb") as binary:
            if mark.get("binarySha256") != hashlib.file_digest(binary, "sha256").hexdigest():
                raise ValueError("PEER_AMPERE binary changed")
        sys.path.insert(0, str(release))
        model = importlib.import_module("serve.engine.modelfile").ModelFile(self.args.model)
        meta = json.loads(model.read("meta")).get("gguf_kv")
        if not isinstance(meta, dict) or meta.get("general.architecture") not in (
                "qwen4exp", "deepseek41", "glm5next", "glm5-next", "hy4flash", "hy_v4_flash"):
            raise ValueError("unconfirmed model for an Ampere peer")
        if "NVFP4" in str(self.args.model).upper() and meta["general.architecture"] not in ("qwen4exp", "hy4flash", "hy_v4_flash"):
            raise ValueError("no NVFP4 expert rows for this model on an Ampere peer")

    def check_gpu(self, run=subprocess.run):
        selected = self.physical()
        result = run(["nvidia-smi", "--query-gpu=index,compute_cap,name", "--format=csv,noheader,nounits"],
                     capture_output=True, text=True, check=True, timeout=10)
        cards = {}
        for line in result.stdout.splitlines():
            index, capability, *name = (s.strip() for s in line.split(",", 2))
            cards[index] = (capability, name[0].removeprefix("NVIDIA ").removeprefix("GeForce ") if name else "")
        if any(n not in cards for n in selected) or cards[selected[0]][0] != "12.0":
            raise ValueError("Basalt needs an NVIDIA Blackwell sm_120 main GPU and all selected cards")
        if len(selected) == 2 and cards[selected[1]][0] != "12.0":
            if cards[selected[1]][0] != "8.6":
                raise ValueError("unsupported second GPU")
            self.ampere([cards[n][1] for n in selected])

    def cache_root(self):
        root = Path(self.args.work).resolve()
        root.mkdir(parents=True, exist_ok=True)
        return root

    def accepts_kv(self, arch, version, slots):
        """Only the package formats supported by this adapter. Old releases retain their own parser. NEWEST takes the alias's value as it
        is (the owner, 17.12.2026, #713): Basalt names a value it refuses; its table gives GLM no --kv at all."""
        kv = self.args.kv
        if kv == "auto" or version is None:
            return True
        if arch in ("glm5next", "glm5-next") and version in self.LATE:
            return False
        if version == self.NEWEST:
            return True
        if arch in ("deepseek41", "ernie55", "hy4flash", "hy_v4_flash", "gemma4"):
            return kv in ("fp8", "fp16")
        if arch == "inkling2":
            return kv in ("fp8", "fp16") or (version != "0.5.5" and kv == "int8")
        if arch in ("qwen35", "qwen35moe"):
            return kv in ("fp16", "int8")
        if arch == "qwen4exp":
            if slots > 1 and version in ("0.5.5", "0.6.0"):
                return kv == "int8" or (version == "0.6.0" and kv == "fp16")
            return kv in ("fp16", "int8", "k8v4") or (kv == "q4_0" and version != self.PEER)
        return True

    def slot_words(self, arch):
        version = self.release()
        late = version in self.LATE
        glm = arch in ("glm5next", "glm5-next")
        slots = self.args.parallel
        if slots is None:
            slots = 1
        if not 1 <= slots <= 8:
            raise ValueError("expected 1..8 slots")
        if not self.accepts_kv(arch, version, slots):
            raise ValueError(f"{arch} does not support --kv {self.args.kv} with {slots} slots on {self.version()}")
        if late and (glm or arch == "ernie55"):
            if slots != 1:
                raise ValueError(f"{arch} supports one slot only")
            return []  # Even an explicit 1 would send a flag the model does not accept.
        return ["--max-running" if late else "--parallel", str(slots)]

    def words(self):
        args = self.args
        # The scout already masks CUDA to the selected physical cards. Basalt's planning
        # flag indexes that visible list; its plan restores the physical token
        # for the engine child. Passing the nvidia-smi index here applies it twice.
        selected = self.physical()
        context = args.context
        arch = None
        release = self.release()
        if context == 0 or release is not None:
            modelfile = importlib.import_module("serve.engine.modelfile")
            meta = json.loads(modelfile.ModelFile(args.model).read("meta")).get("gguf_kv")
            if not isinstance(meta, dict) or not meta.get("general.architecture"):
                raise ValueError("the pack context or architecture is unknown")
            arch = meta["general.architecture"]
        if context == 0:
            context = meta.get(f"{meta.get('general.architecture')}.context_length")
            if not isinstance(context, int) or isinstance(context, bool) or not 256 <= context <= 1048576:
                raise ValueError("the pack's trained context is unknown; set an explicit context size")
        words = ["basalt-server", "--engine-bin", str(Path(args.release).resolve() / "bin/basalt"),
                 "--model", str(Path(args.model).resolve()), "--host", "127.0.0.1", "--port", str(args.port),
                 "--gpu", "0,1" if len(selected) == 2 else "0", "--max-context", str(context), *self.slot_words(arch),
                 "--min-free-vram-mib", "256", "--vram-reserve-mib", "256", "--ram-reserve-mib", "2048"]
        # Preserve the legacy single-card entry point on releases predating the packaged adapters.
        if arch == "qwen4exp" or release is None:
            words.append("--resident-experts")
        if getattr(args, "gpu_mode", None):
            words += ["--gpu-mode", args.gpu_mode]
        if getattr(args, "gpu_share", None):
            words += ["--gpu-share", args.gpu_share]
        words += self.resident_budget()
        words += self.conversation_cache()
        if args.kv != "auto":
            words += ["--kv", args.kv]
        if args.vision == "dynamic":
            # The scout forwards remote requests over loopback. Keep their image sources under Basalt's remote policy.
            words += ["--vision", args.vision, "--image-remote-only"]
        return words

    #: The experts this start keeps in RAM, in MiB, as the caravan weighed them (#327) or the operator named them in the alias
    #: «Эксперты в RAM, ГиБ» (#328, the field BASALT_RESIDENT_GIB): its memory scope's ceiling was sized by it.
    BUDGET_ENV = "CARAVAN_RESIDENT_EXPERTS_MIB"
    #: The bounds of a budget, in GiB: Basalt refuses --resident-budget-gib 0 ("needs N > 0", 0.5.5) in its log, after the scout started
    #: it (#342). The alias «Эксперты в RAM, ГиБ» names the same bounds in contract/ready_aliases.json, and a test holds the two equal.
    LEAST_GIB, MOST_GIB = 1, 4096

    def resident_budget(self):
        """The experts' budget in RAM the start says, whole GiB down: Basalt otherwise sizes them by the machine's free RAM at its start,
        which the caravan read earlier, and above the scope's ceiling the kernel takes its pages back (#327). A budget the operator
        named (#328) rides the line; the caravan weighed the need by it, so the weighed figure, where said, is that budget held by
        the scope's ceiling, and it wins. Neither said: the engine's own choice, as before. Never a budget of 0 (#342)."""
        said = str(self.env.get(self.BUDGET_ENV, "")).strip()
        if said:
            if not said.isdigit():
                raise ValueError(f"{self.BUDGET_ENV} is a whole number of MiB, not {said!r}")
            # The caravan tells no figure under the least budget: it tells nothing, or refuses the start before the scout (#342). One
            # that comes all the same is refused here in words, never passed whole GiB down as the 0 the engine refuses.
            if int(said) < self.LEAST_GIB * 1024:
                raise ValueError(f"{self.BUDGET_ENV}={said} is under the least budget Basalt takes, {self.LEAST_GIB} GiB")
            return ["--resident-budget-gib", str(int(said) // 1024)]
        # Nothing told (the caravan did not weigh the experts, or weighed them under a GiB): the operator's budget as the line says it.
        asked = str(getattr(self.args, "resident_budget_gib", None) or "auto").strip()
        if asked == "auto":
            return []
        if not asked.isdigit() or not self.LEAST_GIB <= int(asked) <= self.MOST_GIB:
            raise ValueError(f"--resident-budget-gib is {self.LEAST_GIB}..{self.MOST_GIB} GiB or auto, not {asked!r}")
        return ["--resident-budget-gib", str(int(asked))]

    #: The most RAM the conversation cache takes, in MiB: the alias `cache-ram` names the same bound in contract/ready_aliases.json, and a
    #: test holds the two equal (#618).
    MOST_CACHE_MIB = 1048576

    def conversation_cache(self):
        """The RAM Basalt keeps for conversations it parks beside the one it serves, in MiB (#618): the engine's own
        --conversation-cache-mib, which basalt-server passes to the engine as typed (serve/config.py of 0.5.5 and 0.6.0). 0, the
        engine's own default, is off, and the line stays the line of before: the flag rides it only above 0. -1, the alias's «no
        limit», is llama.cpp's word: Basalt takes no such budget, and the caravan refuses it before the scout, as this does here."""
        asked = str(getattr(self.args, "conversation_cache_mib", None) or "0").strip()
        if not asked.isdigit() or int(asked) > self.MOST_CACHE_MIB:
            raise ValueError(f"--conversation-cache-mib is 0..{self.MOST_CACHE_MIB} MiB (0: no cache), not {asked!r}")
        return ["--conversation-cache-mib", str(int(asked))] if int(asked) > 0 else []

    def run(self):
        sys.path.insert(0, str(Path(self.args.release).resolve()))
        modelfile = importlib.import_module("serve.engine.modelfile")
        modelfile.cache_root = self.cache_root
        handler = importlib.import_module("serve.handler")
        handler.make_handler = BasaltHttp(handler.make_handler).make_handler
        server = importlib.import_module("serve.server")
        sys.argv = self.words()
        return server.main()

    @classmethod
    def main(cls):
        parser = argparse.ArgumentParser(description=__doc__)
        parser.add_argument("--check-gpu", action="store_true")
        parser.add_argument("--gpu", choices=("0", "0,1"), default="0")
        parser.add_argument("--gpu-mode", choices=("peer", "split"))
        parser.add_argument("--gpu-share")
        parser.add_argument("--release")
        parser.add_argument("--model")
        parser.add_argument("--work")
        parser.add_argument("--port", type=int)
        parser.add_argument("--context", type=int)
        parser.add_argument("--parallel", type=int)
        parser.add_argument("--kv", default="auto")
        parser.add_argument("--vision", choices=("off", "dynamic"), default="off")
        parser.add_argument("--resident-budget-gib", default="auto")
        parser.add_argument("--conversation-cache-mib", default="0")
        args = parser.parse_args()
        try:
            launcher = cls(args)
            if args.check_gpu:
                launcher.check_gpu()
                return 0
            return launcher.run()
        except (ValueError, OSError, subprocess.SubprocessError) as error:
            print(f"basalt: {error}", file=sys.stderr)
            return 1


if __name__ == "__main__":
    raise SystemExit(BasaltLaunch.main())
