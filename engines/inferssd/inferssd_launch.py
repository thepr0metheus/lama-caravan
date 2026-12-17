"""One InferSSD cell's typed launch policy and receipts.

The package owns installation (engine.toml beside this file); this object owns
the runtime inputs. InferSSD's
owned runtime supplies its loopback listener, systemd scope and process cleanup.
It receives an explicit RAM envelope and a prompt cache on the cell's disk.
"""
from __future__ import annotations

import argparse
import json
import os
import uuid
from pathlib import Path


class InferSSDLaunch:
    """Prepare one start without the environment aliases retired by v0.1.1."""

    HOST_RESERVE = 512 * 1024 * 1024
    VRAM_RESERVE_MIB = 256
    RETIRED = ("LAUNCH_SCOPE", "LLAMA_SERVER_HOST", "PROMPT_CACHE_DIR", "VRAM_RESERVE_MIB")
    # The server's own flags, after the typed options and "--" (v0.1.1 hands them to its llama-server): --metrics, whose
    # /metrics the scout reads as it reads llama.cpp's, so the board says the speed of the last request. Without it the
    # server answered 501 there, and the overview had no speed to show (issue #139).
    SERVER_FLAGS = ("--metrics",)

    def __init__(self, args, environment=None, memory_info=None):
        self.args = args
        self.env = dict(os.environ if environment is None else environment)
        self.memory_info = Path("/proc/meminfo") if memory_info is None else Path(memory_info)
        self.work = Path(args.work).resolve()

    def memory_budget(self):
        """Current available RAM less host headroom, never the checkpoint size."""
        memory = {}
        for line in self.memory_info.read_text().splitlines():
            fields = line.split()
            if fields and fields[0] in ("MemAvailable:", "MemTotal:"):
                if len(fields) != 3 or fields[2] != "kB":
                    raise ValueError("cannot read Linux RAM in kB")
                memory[fields[0][:-1]] = int(fields[1]) * 1024
        if not all(name in memory for name in ("MemAvailable", "MemTotal")):
            raise ValueError("cannot read MemAvailable and MemTotal; no RAM budget was guessed")
        budget = min(memory.values()) - self.HOST_RESERVE
        if budget <= self.HOST_RESERVE:
            raise ValueError("not enough available RAM for InferSSD and the host reserve")
        return budget

    def prepare(self):
        """Return the explicit command and environment; write only launch metadata."""
        if not 1 <= self.args.port <= 65535 or self.args.context < 1:
            raise ValueError("port must be 1..65535 and context must be positive")
        if not 1 <= self.args.ubatch <= self.args.batch:
            raise ValueError("batch and ubatch must be positive, with ubatch not exceeding batch")
        resources = Path(self.args.resources).resolve(strict=True)
        executable = Path(self.args.executable).resolve(strict=True)
        model = Path(self.args.model).resolve(strict=True)
        budget = self.memory_budget()
        self.work.mkdir(parents=True, exist_ok=True)
        run = uuid.uuid4().hex
        policy = self.work / ("policy-" + run + ".json")
        # Each cell owns its lease: one cell on another card must not lock this one.
        document = {
            "platform": "linux",
            "lock_path": str(self.work / "runtime.lock"),
            "stop_path": str(self.work / "runtime.stop"),
            "memory_budget_bytes": budget,
            "host_reserve_bytes": self.HOST_RESERVE,
            "minimum_memlock_bytes": 0,
            "cleanup_seconds": 30,
        }
        with policy.open("x", encoding="utf-8") as stream:
            json.dump(document, stream, indent=2)
            stream.write("\n")
        command = [str(executable), "launch", "--execute", "--resources", str(resources),
                   "--runtime-policy", str(policy), "--model", str(model),
                   "--port", str(self.args.port), "--context", str(self.args.context),
                   "--batch", str(self.args.batch), "--ubatch", str(self.args.ubatch),
                   "--prompt-cache", str(self.work / "prompt-cache"),
                   "--output-dir", str(self.work / "runs" / run)]
        if self.env.get("CUDA_VISIBLE_DEVICES"):
            # v0.1.1's default margin is 64 MiB, and its resolver requires
            # margin >= reserve + 64: overriding only reserve refuses the start.
            command += ["--set", f"vram.reserve_mib={self.VRAM_RESERVE_MIB}",
                        "--set", f"vram.margin_mib={self.VRAM_RESERVE_MIB + 64}"]
        command += ["--", *self.SERVER_FLAGS]
        for key in self.RETIRED:
            self.env.pop(key, None)
        return command, self.env

    def execute(self):
        command, environment = self.prepare()
        print(f"inferssd: typed launch on 127.0.0.1:{self.args.port}; receipts in {self.work}", flush=True)
        os.execvpe(command[0], command, environment)

    @classmethod
    def main(cls, memory_info=None):
        parser = argparse.ArgumentParser(description=__doc__)
        parser.add_argument("--resources", required=True)
        parser.add_argument("--executable", required=True)
        parser.add_argument("--work", required=True)
        parser.add_argument("--port", type=int, required=True)
        parser.add_argument("--context", type=int, required=True)
        parser.add_argument("--batch", type=int, default=1024)
        parser.add_argument("--ubatch", type=int, default=1024)
        parser.add_argument("model")
        try:
            cls(parser.parse_args(), memory_info=memory_info).execute()
        except (OSError, ValueError) as error:
            parser.exit(1, f"inferssd: {error}\n")


if __name__ == "__main__":
    InferSSDLaunch.main()
