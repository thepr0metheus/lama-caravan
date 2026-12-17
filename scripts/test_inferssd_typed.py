#!/usr/bin/env python3
"""The cell's policy contract, especially the retired launch environment.

No engine is built here. Real launch metadata is written into a temporary cell
folder and read independently, including two starts and a host without RAM facts.
"""
import argparse
import importlib.util
import json
import sys
import tempfile
import unittest
from pathlib import Path

sys.dont_write_bytecode = True  # the wrapper lives in its package's folder, which holds no Python cache of a test's
ROOT = Path(__file__).resolve().parents[1]
SPEC = importlib.util.spec_from_file_location("inferssd_launch", ROOT / "engines/inferssd/inferssd_launch.py")
MODULE = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(MODULE)


class TypedInferSSDTest(unittest.TestCase):
    def setUp(self):
        self.temporary = tempfile.TemporaryDirectory(prefix="caravan-typed-inferssd-")
        self.addCleanup(self.temporary.cleanup)
        self.root = Path(self.temporary.name).resolve()
        self.memory = self.root / "meminfo"
        self.memory.write_text("MemTotal: 16777216 kB\nMemAvailable: 10485760 kB\n")
        for name in ("resources.json", "inferssd", "model with spaces.gguf"):
            (self.root / name).write_text("{}")
        self.args = argparse.Namespace(resources=str(self.root / "resources.json"),
            executable=str(self.root / "inferssd"), model=str(self.root / "model with spaces.gguf"),
            work=str(self.root / "cell"), port=22032, context=65536, batch=4096, ubatch=256)

    def launcher(self, env=None):
        return MODULE.InferSSDLaunch(self.args, {} if env is None else env, self.memory)

    def test_policy_and_owned_launch_replace_the_legacy_environment(self):
        legacy = {key: "obsolete" for key in MODULE.InferSSDLaunch.RETIRED}
        command, env = self.launcher({**legacy, "CUDA_VISIBLE_DEVICES": "1", "CUDA_DEVICE_ORDER": "PCI_BUS_ID"}).prepare()
        self.assertEqual(command[1:3], ["launch", "--execute"])
        typed = command[:command.index("--")]
        values = dict(zip(typed[3::2], typed[4::2]))
        self.assertEqual(values["--model"], self.args.model)
        self.assertEqual(values["--context"], "65536")
        self.assertEqual((values["--batch"], values["--ubatch"]), ("4096", "256"))
        self.assertEqual(values["--port"], "22032")
        settings = dict(command[index + 1].split("=", 1) for index, word in enumerate(command) if word == "--set")
        self.assertEqual(settings["vram.reserve_mib"], "256")
        # Installed v0.1.1's parse() rejects a smaller margin. The pre-fix
        # command omitted it, leaving the upstream default 64 below reserve + 64.
        self.assertGreaterEqual(int(settings.get("vram.margin_mib", "64")), int(settings["vram.reserve_mib"]) + 64)
        self.assertEqual(env, {"CUDA_VISIBLE_DEVICES": "1", "CUDA_DEVICE_ORDER": "PCI_BUS_ID"})
        policy = json.loads(Path(values["--runtime-policy"]).read_text())
        self.assertEqual(policy["memory_budget_bytes"], 10485760 * 1024 - 512 * 1024**2)
        self.assertEqual(policy["platform"], "linux")
        self.assertEqual(policy["minimum_memlock_bytes"], 0)
        for key in ("lock_path", "stop_path"):
            self.assertTrue(Path(policy[key]).is_relative_to(self.root / "cell"))
        self.assertEqual(values["--prompt-cache"], str(self.root / "cell/prompt-cache"))
        self.assertFalse(Path(values["--output-dir"]).exists(), "InferSSD must own exclusive receipt directory creation")
        second, _ = self.launcher().prepare()
        self.assertNotEqual(second[second.index("--output-dir") + 1], values["--output-dir"])
        self.assertNotIn("--set", second, "an unpinned launch must not invent a GPU reserve")

    def test_the_server_keeps_metrics_for_the_board_s_speed(self):
        """Issue #139: the server answered /metrics with 501, and the overview had no speed beside a Talk tab that measured 4-6 t/s.
        Its own flags follow every typed option and "--", where v0.1.1 hands them to its llama-server."""
        for env in ({"CUDA_VISIBLE_DEVICES": "1"}, {}):
            command, _ = self.launcher(env).prepare()
            separator = command.index("--")
            self.assertEqual(command[separator + 1:], ["--metrics"], env)
            self.assertNotIn("--metrics", command[:separator], "negative: no typed option of the launcher's own")
            self.assertTrue(all(word != "--set" for word in command[separator:]), "negative: a typed option after -- is the server's")

    def test_unreadable_or_insufficient_ram_and_invalid_port_refuse_before_writing(self):
        for text in ("MemTotal: 16777216 kB\n", "MemTotal: 1024 kB\nMemAvailable: 512 kB\n"):
            self.memory.write_text(text)
            with self.assertRaisesRegex(ValueError, "RAM|MemAvailable"):
                self.launcher().prepare()
            self.assertFalse((self.root / "cell").exists())
        self.args.port = 65536
        with self.assertRaisesRegex(ValueError, "port"):
            self.launcher().prepare()

    def test_the_registry_lays_its_ram_by_the_launcher_s_own_rule(self):
        """Issue #144: the machine page lays an InferSSD start's RAM by its registry row's ramPlan (contract/controller.json, the runner
        registry's own words): the free RAM less what this launcher leaves the host, refused when that leaves no more. Two copies of one
        rule — held equal here, both ways round: the budget it writes and the one it refuses."""
        runners = json.loads((ROOT / "contract/controller.json").read_text())["runners"]
        plan = next(row for row in runners if row["id"] == "inferssd")["ramPlan"]
        reserve = MODULE.InferSSDLaunch.HOST_RESERVE
        self.assertEqual((plan["takesFree"], plan["reserveMiB"] * 1024**2, plan["floorMiB"] * 1024**2), (True, reserve, reserve))
        free = 10485760 * 1024
        command, _ = self.launcher().prepare()
        policy = json.loads(Path(command[command.index("--runtime-policy") + 1]).read_text())
        self.assertEqual(policy["memory_budget_bytes"], free - plan["reserveMiB"] * 1024**2, "the budget is the free RAM less the plan's reserve")
        floor = plan["reserveMiB"] + plan["floorMiB"]
        for available_mib, starts in ((floor, False), (floor + 1, True)):
            self.memory.write_text(f"MemTotal: 16777216 kB\nMemAvailable: {available_mib * 1024} kB\n")
            if starts:
                self.launcher().prepare()
            else:
                with self.assertRaisesRegex(ValueError, "RAM"):
                    self.launcher().prepare()
        self.assertTrue(all("ramPlan" not in row for row in runners if row["id"] in ("personaplex", "basalt", "llama-server")),
                        "negative: a runner with no such rule says none")

    def test_invalid_prefill_sizes_refuse_before_creating_a_receipt(self):
        for batch, ubatch in ((0, 1), (1024, 0), (512, 1024)):
            self.args.batch, self.args.ubatch = batch, ubatch
            with self.assertRaisesRegex(ValueError, "batch"):
                self.launcher().prepare()
            self.assertFalse((self.root / "cell").exists())


if __name__ == "__main__":
    unittest.main()
