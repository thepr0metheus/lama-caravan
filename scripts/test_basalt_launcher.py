#!/usr/bin/env python3
"""Basalt's owned runtime: physical card checks, per-cell caches, and the release a start runs on — the one its package installed
(engines/basalt/engine.toml), else the one installed before the package, else none, and nothing installed. Tests orchestrate the real
launcher."""
import argparse
import importlib.util
import json
from pathlib import Path
import re
import subprocess
import sys
import tempfile
import tomllib
import unittest
from unittest.mock import patch

sys.dont_write_bytecode = True  # the adapter lives in its package's folder, which holds no Python cache of a test's
ROOT = Path(__file__).resolve().parents[1]
LAUNCHER = ROOT / "engines/basalt/run_basalt.sh"
SPEC = importlib.util.spec_from_file_location("basalt_launch", ROOT / "engines/basalt/basalt_launch.py")
MODULE = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(MODULE)


class BasaltLauncherTest(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory(prefix="caravan-basalt-")
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        self.args = argparse.Namespace(release=str(self.root / "release"), model=str(self.root / "model.basalt"),
            work=str(self.root / "cell/cache"), port=22045, context=4096, parallel=2, kv="auto", vision="off")

    def test_model_flags_on_a_pair_and_on_return_to_a_single_card(self):
        for version in ("0.7.3", MODULE.BasaltLaunch.PEER, "0.6.0", "0.5.5"):
            self.args.release = str(self.root / version / "release")
            late = version in ("0.7.3", MODULE.BasaltLaunch.PEER)
            flag = "--max-running" if late else "--parallel"
            for arch in (["glm5next", "glm5-next", "ernie55"] if late else []) + ["deepseek41", "qwen4exp"]:
                for pair in (True, False):
                    with self.subTest(version=version, arch=arch, pair=pair), patch.object(MODULE.importlib, "import_module") as module:
                        module.return_value.ModelFile.return_value.read.return_value = json.dumps({"gguf_kv":{"general.architecture":arch}})
                        self.args.gpu = "0,1" if pair else "0"
                        self.args.gpu_mode = "peer" if pair and version != "0.5.5" else None
                        self.args.parallel = 1
                        launcher = MODULE.BasaltLaunch(self.args, {"CUDA_VISIBLE_DEVICES":"1,0" if pair else "1"})
                        words = launcher.words()
                        self.assertEqual("--resident-experts" in words, arch == "qwen4exp")
                        if arch in ("glm5next", "glm5-next", "ernie55"):
                            self.assertNotIn(flag, words)
                            self.args.parallel = None
                            self.assertNotIn(flag, launcher.words())
                            if arch.startswith("glm"):
                                self.args.kv = "fp16"
                                with self.assertRaisesRegex(ValueError, "kv"):
                                    launcher.words()
                                self.args.kv = "auto"
                            self.args.parallel = 2
                            with self.assertRaisesRegex(ValueError, "slot"):
                                launcher.words()
                        else:
                            self.assertEqual(words[words.index(flag)+1], "1")
                            self.args.parallel = 8
                            self.assertIn("8", launcher.words())
                            self.args.parallel = 9
                            with self.assertRaisesRegex(ValueError, "slots"):
                                launcher.words()

    def test_kv_types_follow_the_version_and_adapter(self):
        for version in ("0.5.5", "0.6.0", "0.7.3", MODULE.BasaltLaunch.PEER):
            self.args.release = str(self.root / version / "release")
            for arch in ("deepseek41", "qwen4exp", "ernie55", "qwen35", "hy4flash", "inkling2", "gemma4"):
                if version == "0.5.5" and arch in ("ernie55", "gemma4"):
                    continue
                for slots in (1, 2):
                    if arch == "ernie55" and slots == 2 and version != "0.6.0":
                        continue
                    self.args.parallel = slots
                    allowed = {"fp16", "fp8"}
                    if arch == "qwen4exp":
                        allowed = {"fp16", "int8", "q4_0", "k8v4"}
                        if version == MODULE.BasaltLaunch.PEER:
                            allowed.remove("q4_0")
                        if slots > 1 and version in ("0.5.5", "0.6.0"):
                            allowed = {"int8"} if version == "0.5.5" else {"int8", "fp16"}
                    if arch == "qwen35":
                        allowed = {"int8", "fp16"}
                    if arch == "inkling2" and version != "0.5.5":
                        allowed.add("int8")
                    for kv in ("auto", "int8", "fp16", "fp8", "q4_0", "k8v4"):
                        with self.subTest(version=version, arch=arch, slots=slots, kv=kv):
                            self.args.kv = kv
                            launcher = MODULE.BasaltLaunch(self.args, {"CUDA_VISIBLE_DEVICES":"1"})
                            if kv == "auto" or kv in allowed:
                                launcher.slot_words(arch)
                            else:
                                with self.assertRaisesRegex(ValueError, "kv"):
                                    launcher.slot_words(arch)

    #: The line a start of each release says, as the launcher said it before #713 (taken from it on 2026-12-17, the commit of 2.2.0): the
    #: head every one shares, then each release's own words. The releases known by name keep theirs word for word, and so do a release of
    #: before them (0.3.2) and the home of before (releases/), whose folder names no version.
    HEAD = ("basalt-server --engine-bin <release>/bin/basalt --model <model> --host 127.0.0.1 --port 22045 --gpu 0 --max-context 4096 ")
    RESERVES = "--min-free-vram-mib 256 --vram-reserve-mib 256 --ram-reserve-mib 2048"
    BEFORE = {
        ("0.5.5", "qwen4exp", 2, "int8"): f"--parallel 2 {RESERVES} --resident-experts --kv int8",
        ("0.5.5", "deepseek41", 1, "auto"): f"--parallel 1 {RESERVES}",
        ("0.6.0", "qwen4exp", 2, "fp16"): f"--parallel 2 {RESERVES} --resident-experts --kv fp16",
        ("0.6.0", "deepseek41", 2, "fp8"): f"--parallel 2 {RESERVES} --kv fp8",
        ("0.7.3", "qwen4exp", 2, "q4_0"): f"--max-running 2 {RESERVES} --resident-experts --kv q4_0",
        ("0.7.3", "glm5next", 1, "auto"): RESERVES,
        ("0.7.3", "ernie55", 1, "auto"): RESERVES,
        ("0.7.3-peer-aaec0942c", "qwen4exp", 1, "int8"): f"--max-running 1 {RESERVES} --resident-experts --kv int8",
        ("0.3.2", "qwen4exp", 2, "auto"): f"--parallel 2 {RESERVES} --resident-experts",
        ("releases", "qwen4exp", 2, "auto"): f"--parallel 2 {RESERVES} --resident-experts",
    }

    def line(self, folder, arch, slots, kv, release_name=None):
        """The words a start of the release in `folder` says for a pack of `arch`, on one card, with the paths named <release> and <model>;
        and whether the pack's architecture was read for them."""
        release = self.root / folder / (release_name or f"basalt-v{folder.removeprefix('v')}-linux-x64")
        self.args.release, self.args.parallel, self.args.kv = str(release), slots, kv
        with patch.object(MODULE.importlib, "import_module") as module:
            module.return_value.ModelFile.return_value.read.return_value = json.dumps({"gguf_kv": {"general.architecture": arch}})
            words = MODULE.BasaltLaunch(self.args, {"CUDA_VISIBLE_DEVICES": "1"}).words()
        said = " ".join(words).replace(str(release.resolve()), "<release>").replace(str(Path(self.args.model).resolve()), "<model>")
        return said, module.called

    def test_the_lines_of_the_releases_of_before_are_word_for_word_those_of_before(self):
        """#713 keeps every start that worked: the releases this launcher knew by name, the peer build, a release of before them and the home
        of before say what they said."""
        for (folder, arch, slots, kv), own in self.BEFORE.items():
            with self.subTest(folder=folder, arch=arch):
                said, _ = self.line(folder, arch, slots, kv, "basalt-v0.3.2-linux-x64" if folder == "releases" else None)
                self.assertEqual(said, self.HEAD + own)

    def test_the_number_of_the_folder_names_the_release_not_its_spelling(self):
        """#713: the version is the folder's number, with or without its v, and with a word of an own build after it: v0.7.3 speaks 0.7.3's
        words. Only the peer build is known by its whole name: its Ampere card needs that very build."""
        for folder in ("v0.7.3", "0.7.3-own"):
            with self.subTest(folder=folder):
                said, read = self.line(folder, "qwen4exp", 2, "q4_0")
                self.assertEqual(said, self.HEAD + self.BEFORE[("0.7.3", "qwen4exp", 2, "q4_0")])
                self.assertTrue(read, "the pack's architecture is read for a release known by its number")
        self.assertEqual(self.line("v0.5.5", "qwen4exp", 2, "int8")[0], self.HEAD + self.BEFORE[("0.5.5", "qwen4exp", 2, "int8")])
        with self.assertRaisesRegex(ValueError, "kv"):
            self.line("0.7.3-peer-aaec0942c", "qwen4exp", 2, "q4_0")
        self.assertEqual(self.line("0.7.3-peer-own", "qwen4exp", 2, "q4_0")[0], self.HEAD + self.BEFORE[("0.7.3", "qwen4exp", 2, "q4_0")],
                         "negative: another build of 0.7.3 is 0.7.3, not the peer build")
        for folder in ("0.6.5", "0.7.0", "v0.7.2"):
            with self.subTest(folder=folder):
                said, read = self.line(folder, "qwen4exp", 2, "auto")
                self.assertEqual(said, self.HEAD + self.BEFORE[("0.3.2", "qwen4exp", 2, "auto")],
                                 "boundary: a release between the known ones is none of them: the line of before, no release's rules in it")
                self.assertFalse(read)

    @staticmethod
    def flags_080():
        """What Basalt 0.8.0's own table (data/flags.toml) declares, recorded from its release archive: tests/golden/basalt/flags-0.8.0.json
        says how and from what."""
        return json.loads((ROOT / "tests/golden/basalt/flags-0.8.0.json").read_text(encoding="utf-8"))

    @staticmethod
    def takes(table, word, arch):
        """Does Basalt 0.8.0 take `word` for a pack of `arch`? basalt-server reads its own options and hands the engine every other word as
        typed (serve/config.py of 0.8.0), and the engine takes a flag for the models its row names: `models` only these, `except` all but
        these, neither every model. A word both read takes the engine's row: the server hands it on (--max-running)."""
        name = word.removeprefix("--")
        row = table["engine"].get(name)
        if row is None:
            return name in table["server"]
        return arch in row["models"] if "models" in row else arch not in row.get("except", [])

    def test_0_8_0_and_newer_speak_only_words_basalt_0_8_0_takes_for_the_model(self):
        """#713: a release installed in a folder of its own that is 0.8.0 or newer by its number speaks the words of 0.8.0 — the requests at
        once as --max-running (0.7.0 dropped --parallel, and 0.8.0 refuses a word it does not know with exit 78), --resident-experts for
        qwen4exp alone, the architecture read from the pack — and each of its words is one the table of 0.8.0 names for the pack's model.
        Flash-Next and Qwen4-35B-A3B both carry qwen4exp (docs/models/qwen4-35b-a3b.md of 0.8.0)."""
        table = self.flags_080()
        packs = (("qwen4exp", "Qwen3.8-Flash-Next-NVFP4.basalt", 2, "int8"), ("qwen4exp", "Qwen4-35B-A3B-NVFP4.basalt", 2, "int8"),
                 ("deepseek41", "DeepSeek-V4.1-Flash.basalt", 2, "fp8"), ("glm5next", "GLM-5.3-Flash.basalt", 1, "auto"),
                 ("ernie55", "ERNIE-5.5-Flash.basalt", 1, "fp8"))
        self.args.resident_budget_gib, self.args.conversation_cache_mib, self.args.vision = "30", "4096", "dynamic"
        for folder in ("0.8.0", "v0.8.0", "0.8.0-own", "0.8.1", "0.9.0", "1.0.0"):
            for arch, pack, slots, kv in packs:
                with self.subTest(folder=folder, pack=pack):
                    self.args.model = str(self.root / pack)
                    said, read = self.line(folder, arch, slots, kv)
                    words = said.split()
                    self.assertTrue(read, "the pack's architecture is read: its words depend on it")
                    self.assertNotIn("--parallel", words, "0.7.0 dropped it, and 0.8.0 exits 78 on a word it does not know")
                    self.assertEqual(words[words.index("--max-running") + 1] if "--max-running" in words else None,
                                     None if arch in ("glm5next", "ernie55") else str(slots), "one slot of GLM and ERNIE says none")
                    self.assertEqual("--resident-experts" in words, arch == "qwen4exp")
                    refused = [word for word in words[1:] if word.startswith("--") and not self.takes(table, word, arch)]
                    self.assertEqual(refused, [], f"words Basalt 0.8.0 does not take for {arch}")
        with self.assertRaisesRegex(ValueError, "one slot"):
            self.line("0.8.0", "glm5next", 2, "auto")
        self.assertFalse(self.takes(table, "--parallel", "qwen4exp"), "negative: the table holds what 0.8.0 refuses")
        self.assertFalse(self.takes(table, "--resident-experts", "deepseek41"))
        self.assertFalse(self.takes(table, "--max-running", "glm5next"))

    def test_0_8_0_hands_the_engine_the_kv_of_the_alias_as_it_is(self):
        """#713, the owner's word of 17.12.2026: the caravan hands Basalt the commands of the aliases as they are, and the engine names a value
        it refuses (q4_0 of Flash-Next and Qwen4-35B-A3B, gone in 0.8.0). Only GLM, whose row in 0.8.0's table takes no --kv, is refused
        here, as 0.7.3's line refuses it."""
        for kv in ("int8", "fp16", "q4_0", "k8v4"):
            said, _ = self.line("0.8.0", "qwen4exp", 2, kv)
            self.assertTrue(said.endswith(f"--kv {kv}"), said)
        for arch, kv in (("qwen4exp", "fp8"), ("deepseek41", "int8")):
            with self.subTest(arch=arch, kv=kv):
                self.assertTrue(self.line("0.8.0", arch, 1, kv)[0].endswith(f"--kv {kv}"),
                                "0.8.0 hands on a value 0.7.3's table refuses: the release says itself what it takes")
                with self.assertRaisesRegex(ValueError, f"{arch} does not support --kv {kv}"):
                    self.line("0.7.3", arch, 1, kv)
        with self.assertRaisesRegex(ValueError, "glm5next does not support --kv fp16"):
            self.line("0.8.0", "glm5next", 1, "fp16")
        self.assertNotIn("--kv", self.line("0.8.0", "glm5next", 1, "auto")[0])

    def test_two_cards_on_0_8_0_are_refused_as_unconfirmed(self):
        """#713: the controller has no confirmed pair of cards for 0.8.0 (rust/crates/admin/src/fleet/ram_plan/train/pack.rs, PackPair) and
        refuses one first; the launcher refuses it too, as it did a release it did not know."""
        self.args.release = str(self.root / "0.8.0/basalt-v0.8.0-linux-x64")
        self.args.gpu, self.args.gpu_mode, self.args.gpu_share = "0,1", "peer", None
        with self.assertRaisesRegex(ValueError, "this release needs a supported GPU mode"):
            MODULE.BasaltLaunch(self.args, {"CUDA_VISIBLE_DEVICES": "1,0"}).physical()

    def test_the_physical_blackwell_card_and_automatic_pack_cache_type(self):
        launcher = MODULE.BasaltLaunch(self.args, {"CUDA_VISIBLE_DEVICES": "1"})
        result = subprocess.CompletedProcess([], 0, "0, 8.6\n1, 12.0\n")
        launcher.check_gpu(run=lambda *args, **kwargs: result)
        words = launcher.words()
        # CUDA enumerates only the cards the scout exposed. On this fleet the
        # selected physical RTX 5090 is #1, but its in-process ordinal is zero.
        physical = ["RTX 3090", "RTX 5090"]
        visible = [physical[int(card)] for card in launcher.env["CUDA_VISIBLE_DEVICES"].split(",")]
        ordinal = int(words[words.index("--gpu") + 1])
        self.assertLess(ordinal, len(visible), "the old physical ordinal refuses with '1 GPU is visible (0-0)'")
        self.assertEqual(visible[ordinal], "RTX 5090", "do not move the model onto the physical GPU 0")
        self.assertEqual(launcher.card(), "1", "hardware capability checks still use nvidia-smi numbering")
        self.assertEqual(words[words.index("--host") + 1], "127.0.0.1")
        registry = MODULE.json.loads((ROOT / "contract/controller.json").read_text())
        plan = next(row for row in registry["runners"] if row["id"] == "basalt")["vramPlan"]
        self.assertEqual(int(words[words.index("--vram-reserve-mib") + 1]), plan["reserveMiB"])
        self.assertEqual(int(words[words.index("--min-free-vram-mib") + 1]), plan["floorMiB"])
        self.assertNotIn("--kv", words, "DeepSeek and Qwen have different defaults: retain the pack's")
        self.args.kv = "q4_0"
        self.assertEqual(launcher.words()[-2:], ["--kv", "q4_0"])
        with self.assertRaisesRegex(ValueError, "Blackwell"):
            MODULE.BasaltLaunch(self.args, {"CUDA_VISIBLE_DEVICES": "0"}).check_gpu(run=lambda *args, **kwargs: result)
        with self.assertRaisesRegex(ValueError, "one numeric"):
            MODULE.BasaltLaunch(self.args, {"CUDA_VISIBLE_DEVICES": "0,1"}).card()

    def test_the_pair_is_local_to_an_ordered_mask_and_requires_approval_for_ampere(self):
        self.args.release = str(self.root / "0.5.5/release")
        self.args.gpu = "0,1"
        self.args.gpu_mode = None
        self.args.gpu_share = None
        launcher = MODULE.BasaltLaunch(self.args, {"CUDA_VISIBLE_DEVICES": "2,1"})
        result = subprocess.CompletedProcess([], 0, "1, 12.0\n2, 12.0\n")
        launcher.check_gpu(run=lambda *args, **kwargs: result)
        with patch.object(MODULE.importlib, "import_module") as module:
            model = module.return_value.ModelFile.return_value
            model.read.return_value = '{"gguf_kv":{"general.architecture":"deepseek41"}}'
            self.assertNotIn("--resident-experts", launcher.words())
            model.read.return_value = '{"gguf_kv":{"general.architecture":"qwen4exp"}}'
            words = launcher.words()
            self.assertIn("--resident-experts", words)
        self.assertEqual(words[words.index("--gpu")+1], "0,1")
        self.assertNotIn("--gpu-mode", words)
        result = subprocess.CompletedProcess([], 0, "1, 8.6\n2, 12.0\n")
        with self.assertRaises(ValueError):
            launcher.check_gpu(run=lambda *args, **kwargs: result)

    def test_the_experts_budget_the_caravan_weighed_is_the_engine_s_and_none_leaves_its_own_choice(self):
        """Issue #327: the start says what it weighed of the experts in RAM; the engine keeps no more, whole GiB down."""
        result = subprocess.CompletedProcess([], 0, "0, 12.0\n")
        launcher = MODULE.BasaltLaunch(self.args, {"CUDA_VISIBLE_DEVICES": "0", "CARAVAN_RESIDENT_EXPERTS_MIB": "32013"})
        launcher.check_gpu(run=lambda *args, **kwargs: result)
        words = launcher.words()
        self.assertEqual(words[words.index("--resident-budget-gib") + 1], "31")
        self.assertIn("--resident-experts", words, "the same resident mode, held to the budget")
        free = MODULE.BasaltLaunch(self.args, {"CUDA_VISIBLE_DEVICES": "0"})
        free.check_gpu(run=lambda *args, **kwargs: result)
        self.assertNotIn("--resident-budget-gib", free.words(), "negative: nothing weighed, the engine's own choice")
        odd = MODULE.BasaltLaunch(self.args, {"CUDA_VISIBLE_DEVICES": "0", "CARAVAN_RESIDENT_EXPERTS_MIB": "lots"})
        odd.check_gpu(run=lambda *args, **kwargs: result)
        with self.assertRaisesRegex(ValueError, "whole number of MiB"):
            odd.words()

    def test_a_told_budget_under_a_gib_never_reaches_the_engine_as_nought(self):
        """Issue #342: Basalt 0.5.5 refuses --resident-budget-gib 0 ("needs N > 0") in its log, after the scout started it. The caravan
        tells no figure under a GiB — it tells nothing, or refuses the start before the scout —; one that reaches the launcher all the
        same is refused here in words that name it, never passed whole GiB down as 0."""
        for under in ("0", "1", "1023"):
            launcher = MODULE.BasaltLaunch(self.args, {"CUDA_VISIBLE_DEVICES": "0", "CARAVAN_RESIDENT_EXPERTS_MIB": under})
            with self.assertRaisesRegex(ValueError, f"CARAVAN_RESIDENT_EXPERTS_MIB={under} is under the least budget Basalt takes, 1 GiB"):
                launcher.words()
        least = MODULE.BasaltLaunch(self.args, {"CUDA_VISIBLE_DEVICES": "0", "CARAVAN_RESIDENT_EXPERTS_MIB": "1024"}).words()
        self.assertEqual(least[least.index("--resident-budget-gib") + 1], "1", "negative: a GiB is the least budget, and it is told")
        least_gib, _ = self.budget_bounds()
        self.assertEqual(MODULE.BasaltLaunch.LEAST_GIB, least_gib, "the launcher's least budget is the alias's own least")

    def test_the_operator_s_budget_rides_the_line_and_the_weighed_figure_wins_where_said(self):
        """Issue #328: the alias «Эксперты в RAM, ГиБ» rides the line as --resident-budget-gib. The caravan weighed the need by it, so
        the figure the start says (#327) is that budget held by the scope's ceiling and wins; where nothing was weighed the line's
        budget stands as written; auto leaves the engine's own choice."""
        result = subprocess.CompletedProcess([], 0, "0, 12.0\n")
        def words(budget, env=None):
            self.args.resident_budget_gib = budget
            launcher = MODULE.BasaltLaunch(self.args, {"CUDA_VISIBLE_DEVICES": "0", **(env or {})})
            launcher.check_gpu(run=lambda *args, **kwargs: result)
            return launcher.words()
        said = words("30")
        self.assertEqual(said[said.index("--resident-budget-gib") + 1], "30", "nothing weighed: the operator's budget as written")
        held = words("30", {"CARAVAN_RESIDENT_EXPERTS_MIB": "26489"})
        self.assertEqual(held[held.index("--resident-budget-gib") + 1], "25", "the weighed figure, held by the ceiling, wins")
        self.assertEqual(held.count("--resident-budget-gib"), 1, "one budget, never two")
        self.assertNotIn("--resident-budget-gib", words("auto"), "negative: auto and nothing weighed is the engine's own choice")
        least, most = self.budget_bounds()
        for good in (least, most):
            said = words(str(good))
            self.assertEqual(said[said.index("--resident-budget-gib") + 1], str(good), "the alias's own bounds are budgets")
        for bad in (str(least - 1), str(most + 1), "lots"):
            with self.assertRaisesRegex(ValueError, f"{least}..{most} GiB or auto"):
                words(bad)

    @staticmethod
    def budget_bounds():
        """The bounds of the alias «Эксперты в RAM, ГиБ» in the dictionary: the launcher's own check is held to them (#328)."""
        aliases = MODULE.json.loads((ROOT / "contract/ready_aliases.json").read_text())["aliases"]
        kind = next(alias for alias in aliases if alias["key"] == "experts-in-ram-gib")["template"]
        return kind["min"], kind["max"]

    def test_the_line_carries_the_operator_s_budget_to_the_helper(self):
        """Issue #328: run_basalt.sh reads --resident-budget-gib, refuses a word that is no budget, and hands the helper the budget."""
        text = LAUNCHER.read_text()
        self.assertIn('--resident-budget-gib "$BUDGET"', text, "the helper is handed the budget")
        self.assertIn("BUDGET=auto", text, "nothing said is auto")
        model = self.root / "pack.basalt"
        model.write_text("x")
        least, most = self.budget_bounds()
        for bad in (str(least - 1), str(most + 1), "lots"):
            run = subprocess.run(["bash", str(LAUNCHER), "22045", "--resident-budget-gib", bad, str(model)],
                                 capture_output=True, text=True, timeout=30)
            self.assertNotEqual(run.returncode, 0, bad)
            self.assertIn(f"resident budget must be {least}..{most} GiB, or auto", run.stderr, bad)
        for good in (str(least), str(most), "auto"):
            run = subprocess.run(["bash", str(LAUNCHER), "22045", "--resident-budget-gib", good, str(model)],
                                 capture_output=True, text=True, timeout=30)
            self.assertNotIn("resident budget", run.stderr, f"negative: {good} passes the launcher's check")

    @staticmethod
    def cache_bounds():
        """The bounds of the alias `cache-ram` in the dictionary: -1 (llama.cpp's «no limit») to its most MiB (#618)."""
        aliases = MODULE.json.loads((ROOT / "contract/ready_aliases.json").read_text())["aliases"]
        kind = next(alias for alias in aliases if alias["key"] == "cache-ram")["template"]
        return kind["min"], kind["max"]

    def test_the_conversation_cache_rides_the_server_line_only_above_nought(self):
        """Issue #618: the alias `cache-ram` reaches Basalt as its engine's own --conversation-cache-mib, which basalt-server passes to
        the engine as typed (serve/config.py of 0.5.5 and 0.6.0). Nothing asked or 0 is the engine's own default, off: the server's line
        stays the line of before. -1 is the alias's «no limit», a word of llama.cpp's that Basalt does not take: refused in words."""
        launcher = MODULE.BasaltLaunch(self.args, {"CUDA_VISIBLE_DEVICES": "0"})
        before = launcher.words()
        self.assertNotIn("--conversation-cache-mib", before, "nothing asked: no cache")
        for off in ("0", 0, ""):
            self.args.conversation_cache_mib = off
            self.assertEqual(launcher.words(), before, f"{off!r}: the line of before, word for word")
        self.args.conversation_cache_mib = "6144"
        said = launcher.words()
        self.assertEqual(said[said.index("--conversation-cache-mib") + 1], "6144", "the budget the operator named, in MiB")
        self.assertEqual(said.count("--conversation-cache-mib"), 1, "one budget, never two")
        self.assertEqual([word for word in said if word not in ("--conversation-cache-mib", "6144")], before,
                         "and nothing else of the line moves")
        unlimited, most = self.cache_bounds()
        self.assertEqual(MODULE.BasaltLaunch.MOST_CACHE_MIB, most, "the launcher's most is the alias's own most")
        self.args.conversation_cache_mib = str(most)
        self.assertIn(str(most), launcher.words(), "the alias's most is a budget")
        for bad in (str(unlimited), str(most + 1), "lots", "1.5"):
            self.args.conversation_cache_mib = bad
            with self.assertRaisesRegex(ValueError, f"--conversation-cache-mib is 0..{most} MiB"):
                launcher.words()

    def test_the_line_carries_the_conversation_cache_to_the_helper(self):
        """Issue #618: run_basalt.sh reads --conversation-cache-mib wherever the caravan's line puts it — after the pack, as a group of
        its start line —, hands the helper 0 where nothing is said, and refuses a word that is no budget before anything runs."""
        text = LAUNCHER.read_text()
        self.assertIn('--conversation-cache-mib "$CACHE"', text, "the helper is handed the budget")
        self.assertIn("CACHE=0", text, "nothing said is none")
        version = self.root / "home/engines/basalt/0.5.5"
        self.place(version / "basalt-v0.5.5-linux-x64")
        (version / ".caravan-engine.json").write_text("{}")
        env = {"CARAVAN_ENGINE_HOME": str(version)}
        ran, asked = self.start(env)
        self.assertEqual(ran.returncode, 0, ran.stderr)
        self.assertIn("--conversation-cache-mib 0", asked[-1], "nothing said: the helper is told none")
        _, most = self.cache_bounds()
        model = self.root / "model.basalt"
        for good in ("6144", str(most)):
            ran = subprocess.run(["bash", str(LAUNCHER), "22045", "--context", "4096", str(model), "--conversation-cache-mib", good],
                                 env={**self.start_env(), **env}, cwd=self.root, text=True, capture_output=True, timeout=30)
            self.assertEqual(ran.returncode, 0, ran.stderr)
            self.assertIn(f"--conversation-cache-mib {good}", self.asked()[-1], "the group after the pack reaches the helper")
        for bad in ("-1", str(most + 1), "lots", "99999999999999999999"):
            ran = subprocess.run(["bash", str(LAUNCHER), "22045", str(model), "--conversation-cache-mib", bad],
                                 env={**self.start_env(), **env}, cwd=self.root, text=True, capture_output=True, timeout=30)
            self.assertNotEqual(ran.returncode, 0, bad)
            self.assertIn(f"conversation cache must be 0..{most} MiB, 0 for none", ran.stderr, bad)

    def test_a_flag_the_launcher_does_not_know_is_refused_in_words_and_nothing_runs(self):
        """Issue #651 step 3: a build on values starts from the commands of its aliases, and the launcher takes each flag it knows
        wherever the line puts it — between the port and the pack, as the line of values says them, or after the pack, as the line of
        fields says its cache. A flag it does not know is refused in words, never taken for the port or the pack; a third word too."""
        version = self.root / "home/engines/basalt/0.5.5"
        self.place(version / "basalt-v0.5.5-linux-x64")
        (version / ".caravan-engine.json").write_text("{}")
        env = {**self.start_env(), "CARAVAN_ENGINE_HOME": str(version)}
        model = str(self.root / "model.basalt")
        def run(*words):
            return subprocess.run(["bash", str(LAUNCHER), *words], env=env, cwd=self.root, text=True, capture_output=True, timeout=30)
        values = run("22045", "--parallel", "2", "--kv", "q4_0", "--conversation-cache-mib", "4096", "--resident-budget-gib", "30",
                     "--context", "8192", "--vision", "dynamic", model)
        self.assertEqual(values.returncode, 0, values.stderr)
        said = self.asked()[-1]
        for flag in ("--port 22045", f"--model {model}", "--context 8192", "--parallel 2", "--kv q4_0", "--vision dynamic",
                     "--resident-budget-gib 30", "--conversation-cache-mib 4096"):
            self.assertIn(flag, said, "the line of values: the port and the pack in place, each flag where its alias put it")
        before = len(self.asked())
        for words, refusal in (
            (("22045", "--flash", model), "basalt: unknown flag --flash"),
            (("22045", "--context=8192", model), "basalt: unknown flag --context=8192"),
            (("22045", model, "--conversation-cache-mib", "0", "extra"), "basalt: one port and one pack, and extra is a third word"),
        ):
            ran = run(*words)
            self.assertEqual(ran.returncode, 2, ran.stderr)
            self.assertIn(refusal, ran.stderr, words)
        self.assertEqual(len(self.asked()), before, "a refused start runs nothing")

    def test_image_input_enables_the_engine_with_remote_image_policy(self):
        launcher = MODULE.BasaltLaunch(self.args, {"CUDA_VISIBLE_DEVICES": "1"})
        self.assertNotIn("--vision", launcher.words())
        self.assertNotIn("--image-remote-only", launcher.words())
        self.args.vision = "dynamic"
        self.assertEqual(launcher.words()[-3:], ["--vision", "dynamic", "--image-remote-only"])

    def test_cache_redirection_is_process_local_and_does_not_change_installed_source(self):
        launcher = MODULE.BasaltLaunch(self.args, {})
        class Metadata:
            cache_root = None
        class Server:
            @staticmethod
            def main():
                self.assertEqual(Metadata.cache_root(), Path(self.args.work).resolve())
                return 7
        class Handler:
            @staticmethod
            def make_handler(_target):
                return object
        with patch.object(MODULE.importlib, "import_module", side_effect=[Metadata, Handler, Server]), patch.object(MODULE.sys, "argv", []):
            self.assertEqual(launcher.run(), 7)
        self.assertTrue(Path(self.args.work).is_dir())

    def test_new_server_can_pass_a_surface_and_response_headers_to_the_adapter(self):
        class Handler:
            path = "/health"

            def _json(self, code, obj, headers=None):
                return code, headers

        def factory(target, surface=None, web_port=None):
            self.assertEqual((target, surface, web_port), ("model", "api", 8123))
            return Handler

        handler = MODULE.BasaltHttp(factory).make_handler("model", surface="api", web_port=8123)
        headers = {"Retry-After": "2"}
        self.assertEqual(handler()._json(200, {"service": "basalt", "loading": True}, headers=headers), (503, headers))

    def test_http_success_does_not_claim_a_loading_model_is_ready(self):
        sample = {"service": "basalt", "status": "ok", "loaded": False, "loading": True, "percent": 42}
        code, body = MODULE.BasaltHttp.health(200, sample)
        self.assertEqual((code, body["status"], body["percent"]), (503, "loading", 42))
        self.assertEqual(sample["status"], "ok", "do not mutate the upstream report")
        ready = {**sample, "loaded": True, "loading": False}
        self.assertEqual(MODULE.BasaltHttp.health(200, ready), (200, ready))
        self.assertEqual(MODULE.BasaltHttp.health(200, {"status": "ok"}), (200, {"status": "ok"}))
        metrics = MODULE.BasaltHttp.metrics({"live": {"slots": {"active": 2}, "queued": 3, "tok_s": 42.5, "prefill_tok_s_mean": None}}).decode()
        self.assertIn("vllm:num_requests_running 2\n", metrics)
        self.assertIn("vllm:num_requests_waiting 3\n", metrics)
        self.assertIn("llamacpp:predicted_tokens_seconds 42.5\n", metrics)
        self.assertNotIn("prompt_tokens_seconds", metrics, "an unknown rate is never a measured zero")
        self.assertEqual(MODULE.BasaltHttp.metrics({}), b"")

    def test_between_requests_the_speed_is_the_last_finished_one(self):
        """Issue #123: Basalt says its speeds only while a request is under way (`live.tok_s` is None between them) and keeps its finished
        requests, newest first; the adapter said nothing between requests, and the Speed tile said no request was measured while the log said
        `s1 done pp=34333/32831c 0.6s 2464t/s tg=275 237.5t/s`."""
        older = {"id": "r_0001", "decode_tok_s": 201.0, "prompt_tokens": 2000, "reused": 0, "prompt_ms": 1000.0}
        done = {"id": "r_0002", "decode_tok_s": 237.5, "prompt_tokens": 34333, "reused": 32831, "prompt_ms": 609.6}
        idle = {"state": "idle", "slots": {"total": 1, "active": 0, "queue_depth": 0}, "queued": 0, "tok_s": None, "prefill_tok_s_mean": None}
        said = MODULE.BasaltHttp.metrics({"live": idle, "requests": [done, older]}).decode()
        self.assertIn("llamacpp:predicted_tokens_seconds 237.5\n", said, "the newest finished request's decode speed: the log's tg rate")
        self.assertIn("llamacpp:prompt_tokens_seconds 2463.9\n", said, "its prompt read: the 1502 tokens the cache did not hold in 0.61 s")
        self.assertIn("vllm:num_requests_running 0\n", said, "and that none runs: the board shows it as the last speed, not as work")
        # The newest that wrote no token (a cancel) says no speed: the last measured is the one before it.
        cancelled = {"id": "r_0003", "decode_tok_s": None, "prompt_tokens": 900, "reused": 900, "prompt_ms": 0}
        said = MODULE.BasaltHttp.metrics({"live": idle, "requests": [cancelled, done, older]}).decode()
        self.assertIn("llamacpp:predicted_tokens_seconds 237.5\n", said)
        self.assertIn("llamacpp:prompt_tokens_seconds 2463.9\n", said, "a prompt the cache held whole was read at no rate")
        # A request under way: its own figures, and none of an earlier request's.
        writing = {**idle, "state": "generating", "slots": {"total": 1, "active": 1, "queue_depth": 0}, "tok_s": 216.7, "prefill_tok_s_mean": 2400.0}
        said = MODULE.BasaltHttp.metrics({"live": writing, "requests": [done]}).decode()
        self.assertIn("llamacpp:predicted_tokens_seconds 216.7\n", said)
        self.assertNotIn("237.5", said)
        reading = {**writing, "state": "reading", "tok_s": None, "prefill_tok_s_mean": 2400.0}
        said = MODULE.BasaltHttp.metrics({"live": reading, "requests": [done]}).decode()
        self.assertNotIn("predicted_tokens_seconds", said, "reading its prompt, it writes at no speed yet: not the last request's 237.5")
        self.assertIn("llamacpp:prompt_tokens_seconds 2400.0\n", said)
        # Nothing finished yet, or nothing told: no speed — never a zero, never a guess.
        for rows in ([], [{"decode_tok_s": 0, "prompt_tokens": 10, "reused": None, "prompt_ms": 5.0}], "junk", [None, 7]):
            said = MODULE.BasaltHttp.metrics({"live": idle, "requests": rows}).decode()
            self.assertNotIn("tokens_seconds", said, f"no speed from {rows!r}")
            self.assertIn("vllm:num_requests_running 0\n", said)

    def recorded(self):
        """The answer of a live Basalt 0.6.0 as an earlier desk recorded it (`_record` of the file says how): not made up."""
        answer = json.loads((ROOT / "tests/golden/basalt/metrics-0.6.0.json").read_text(encoding="utf-8"))
        answer.pop("_record")
        return answer

    def test_the_recorded_answer_says_how_many_cells_of_the_experts_map_there_are_and_how_many_lie_on_the_disk(self):
        """Issue #661: Basalt says in `experts_map.tier` where each sampled expert lives (0 VRAM, 1 peer card, 2 RAM, 3 file — `serve/engine/console.py`
        of Basalt 0.6.0); the adapter carried four figures to the scout and none of these. The recorded answer holds 640 cells, none in the file."""
        answer = self.recorded()
        self.assertEqual(len(answer["experts_map"]["tier"]), 640, "the length the issue names for the live server")
        said = MODULE.BasaltHttp.metrics(answer).decode()
        self.assertIn("experts:cells 640\n", said)
        self.assertIn("experts:cells_on_disk 0\n", said, "a measured nought: the map was read and no cell lay in the file")
        self.assertIn("vllm:num_requests_running 0\n", said, "the four figures of before stay")
        self.assertIn("llamacpp:predicted_tokens_seconds 99.8\n", said)

    def test_cells_in_the_file_are_counted_by_the_code_basalt_names_for_it(self):
        """The record holds no cell in the file, so this one is made from it: 30 of its cells in RAM (2) are turned to 3, the number of the
        desk's own measurement at 24 GiB (`tiers` {0: 323, 2: 287, 3: 30}, 08.12). Nothing else changes."""
        answer = self.recorded()
        tier = answer["experts_map"]["tier"]
        ram = [at for at, home in enumerate(tier) if home == 2][:30]
        for at in ram:
            tier[at] = 3
        said = MODULE.BasaltHttp.metrics(answer).decode()
        self.assertIn("experts:cells 640\n", said)
        self.assertIn("experts:cells_on_disk 30\n", said)
        for home in (0, 1, 2):
            only = {**answer, "experts_map": {**answer["experts_map"], "tier": [home] * 10}}
            self.assertIn("experts:cells_on_disk 0\n", MODULE.BasaltHttp.metrics(only).decode(), f"negative: code {home} is no file")
        every = {**answer, "experts_map": {**answer["experts_map"], "tier": [3] * 10}}
        self.assertIn("experts:cells_on_disk 10\n", MODULE.BasaltHttp.metrics(every).decode())

    def test_a_map_that_is_not_told_whole_says_neither_figure(self):
        """A map Basalt did not give (none yet, a dense model's), an empty one, or one with a code the documentation does not name, says no
        figure: never a nought for «none on the disk», which the board would read as a measure."""
        answer = self.recorded()
        tier = answer["experts_map"]["tier"]
        broken = [None, "map", [], {}, {"tier": None}, {"tier": []}, {"tier": "0202"}, {"tier": [0, 2, 4]}, {"tier": [0, 2, -1]},
                  {"tier": [0, 2, None]}, {"tier": [0, True, 3]}, {"tier": [0.0, 2.0]}, {"tier": [0, "3"]}]
        for experts_map in broken:
            said = MODULE.BasaltHttp.metrics({**answer, "experts_map": experts_map}).decode()
            self.assertNotIn("experts:cells", said, f"no figure from {experts_map!r}")
            self.assertIn("vllm:num_requests_running 0\n", said, "the other figures are not lost with it")
        without = {key: value for key, value in answer.items() if key != "experts_map"}
        self.assertNotIn("experts:cells", MODULE.BasaltHttp.metrics(without).decode())
        self.assertEqual(len(tier), 640, "the record itself is untouched")

    def test_an_explicit_empty_context_uses_the_pack_header_and_unknown_is_refused(self):
        class Pack:
            data = b'{"gguf_kv":{"general.architecture":"qwen4exp","qwen4exp.context_length":262144}}'
            def __init__(self, _path):
                pass
            def read(self, section):
                self.assert_section = section
                return self.data
        class Metadata:
            ModelFile = Pack
        self.args.context = 0
        launcher = MODULE.BasaltLaunch(self.args, {})
        with patch.object(MODULE.importlib, "import_module", return_value=Metadata):
            words = launcher.words()
            self.assertEqual(words[words.index("--max-context") + 1], "262144")
            Pack.data = b'{"gguf_kv":{}}'
            with self.assertRaisesRegex(ValueError, "unknown"):
                launcher.words()

    def place(self, release, mark=None):
        """A release as an install leaves it: its venv's Python a stand-in that writes what it was asked, and the engine a file."""
        for name in (".venv/bin/python", "bin/basalt"):
            path = release / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text('#!/bin/sh\necho "$0 $*" >> "$BASALT_ASKED"\n')
            path.chmod(0o755)
        if mark:
            (release / mark).write_text("")
        return release

    def start_env(self):
        """The machine run_basalt.sh starts on in these tests: the rule of an engine's home beside it in $HOME, a Linux x86-64 `uname`, a
        pack in the library, and the file the stand-in release writes what it was asked into."""
        home = self.root / "home"
        home.mkdir(exist_ok=True)
        (home / "engine_home.sh").write_text((ROOT / "cells/engine_home.sh").read_text())
        tools = self.root / "tools"
        tools.mkdir(exist_ok=True)
        uname = tools / "uname"
        uname.write_text('#!/bin/sh\n[ "$1" = -s ] && echo Linux || echo x86_64\n')
        uname.chmod(0o755)
        (self.root / "model.basalt").write_text("pack")
        return {"HOME": str(home), "PATH": f"{tools}:/usr/bin:/bin", "BASALT_ASKED": str(self.root / "asked.txt")}

    def asked(self):
        """What the stand-in release was asked, a line a call; none where nothing ran."""
        asked = self.root / "asked.txt"
        return asked.read_text().splitlines() if asked.exists() else []

    def start(self, env_more, *options):
        """run_basalt.sh as the scout runs it: from its package's folder, the rule of an engine's home beside it in $HOME."""
        env = {**self.start_env(), **env_more}
        ran = subprocess.run(["bash", str(LAUNCHER), "22045", "--context", "4096", *options, str(self.root / "model.basalt")], env=env,
                             cwd=self.root, text=True, capture_output=True, timeout=30)
        return ran, self.asked()

    def test_peer_release_needs_evidence_and_a_supported_pack(self):
        release = self.root / MODULE.BasaltLaunch.PEER / "basalt-peer-linux-x64"
        (release / "bin").mkdir(parents=True)
        binary = release / "bin/basalt"
        binary.write_bytes(b"synthetic")
        mark = release.parent / ".caravan-engine.json"
        self.args.release = str(release)
        self.args.gpu = "0,1"
        self.args.gpu_mode = "peer"
        self.args.gpu_share = "3,1"
        launcher = MODULE.BasaltLaunch(self.args, {"CUDA_VISIBLE_DEVICES": "2,1"})
        report = "1, 8.6, NVIDIA GeForce RTX 3090\n2, 12.0, NVIDIA GeForce RTX 5090\n"
        check = lambda: launcher.check_gpu(run=lambda *a, **k: subprocess.CompletedProcess([], 0, report))
        proof = {"commit": launcher.SOURCE, "state": "installed", "peerAmpere": True,
                 "binarySha256": MODULE.hashlib.sha256(binary.read_bytes()).hexdigest()}
        for missing in proof:
            mark.write_text(json.dumps({k: v for k, v in proof.items() if k != missing}))
            with self.assertRaises(ValueError):
                check()
        mark.write_text(json.dumps(proof))
        with patch.object(sys, "path", sys.path.copy()), patch.object(MODULE.importlib, "import_module") as module:
            model = module.return_value.ModelFile.return_value
            model.read.return_value = '{"gguf_kv":{"general.architecture":"qwen4exp"}}'
            check()
            words = launcher.words()
            self.assertIn("--max-running", words)
            self.assertNotIn("--parallel", words)
            self.assertEqual(words[words.index("--gpu-mode"):][:4], ["--gpu-mode", "peer", "--gpu-share", "3,1"])
            model.read.return_value = '{"gguf_kv":{"general.architecture":"gemma4"}}'
            with self.assertRaises(ValueError):
                check()
            binary.write_bytes(b"other")
            with self.assertRaisesRegex(ValueError, "changed"):
                check()
        for mode, shares in [("split", "3,1"), ("peer", "nan,1"), ("peer", "0,1"), ("pool", "3,1")]:
            self.args.gpu_mode, self.args.gpu_share = mode, shares
            with self.assertRaises(ValueError):
                check()

    def test_pair_options_cross_the_package_launcher_twice_in_order(self):
        version = self.root / "home/engines/basalt/0.6.0"
        self.place(version / "basalt-v0.6.0-linux-x64")
        (version / ".caravan-engine.json").write_text("{}")
        options = ["--gpu", "0,1", "--gpu-mode", "peer", "--gpu-share", "3,1"]
        ran, asked = self.start({"CARAVAN_ENGINE_HOME": str(version), "CUDA_VISIBLE_DEVICES": "2,1"}, *options)
        self.assertEqual(ran.returncode, 0, ran.stderr)
        self.assertEqual(len(asked), 2)
        for line in asked:
            self.assertEqual(line.count(" ".join(options)), 1)

    def test_a_start_runs_on_the_release_of_the_version_its_package_installed(self):
        version = self.root / "home/engines/basalt/0.3.2"
        release = self.place(version / "basalt-v0.3.2-linux-x64")
        (version / ".caravan-engine.json").write_text("{}")
        ran, asked = self.start({"CARAVAN_ENGINE_HOME": str(version)})
        self.assertEqual(ran.returncode, 0, ran.stderr)
        python = str(release / ".venv/bin/python")
        self.assertTrue(asked[0].startswith(f"{python} ") and asked[0].endswith(" --check-gpu"), asked)
        self.assertIn(f"--release {release} --port 22045", asked[1], "the release of the version the start named")
        # The home of before stands beside it: the version the start names wins.
        old = self.place(self.root / "home/basalt/releases/basalt-v0.3.2-linux-x64", ".caravan-installed")
        ran, asked = self.start({"CARAVAN_ENGINE_HOME": str(version)})
        self.assertIn(f"--release {release} ", asked[-1], "negative: not the home of before")
        self.assertNotIn(str(old), " ".join(asked))

    def test_a_start_that_names_no_version_runs_the_release_its_launcher_installed_before(self):
        old = self.place(self.root / "home/basalt/releases/basalt-v0.3.2-linux-x64", ".caravan-installed")
        ran, asked = self.start({})
        self.assertEqual(ran.returncode, 0, ran.stderr)
        self.assertIn(f"--release {old} ", asked[-1])
        self.assertIn("--vision off", asked[-1])

    def test_a_start_passes_the_chosen_vision_mode_to_the_adapter(self):
        version = self.root / "home/engines/basalt/0.5.5"
        self.place(version / "basalt-v0.5.5-linux-x64")
        (version / ".caravan-engine.json").write_text("{}")
        ran, asked = self.start({"CARAVAN_ENGINE_HOME": str(version)}, "--vision", "dynamic")
        self.assertEqual(ran.returncode, 0, ran.stderr)
        self.assertIn("--vision dynamic", asked[-1])

    def test_nothing_is_installed_where_no_release_stands(self):
        ran, asked = self.start({})
        self.assertNotEqual(ran.returncode, 0)
        self.assertIn("install the package basalt", ran.stderr)
        self.assertEqual(asked, [], "nothing ran")
        self.assertFalse((self.root / "home/engines/basalt").exists(), "and nothing was made")
        # A release of before with no mark of a finished install is none.
        self.place(self.root / "home/basalt/releases/basalt-v0.3.2-linux-x64")
        ran, _ = self.start({})
        self.assertIn("install the package basalt", ran.stderr)
        # The version the start names, empty or with two releases in it, is refused by its place.
        version = self.root / "home/engines/basalt/0.3.2"
        version.mkdir(parents=True)
        ran, _ = self.start({"CARAVAN_ENGINE_HOME": str(version)})
        self.assertIn(f"no Basalt release in the package's version at {version}", ran.stderr)
        self.place(version / "basalt-v0.3.2-linux-x64")
        self.place(version / "basalt-v0.5.5-linux-x64")
        ran, _ = self.start({"CARAVAN_ENGINE_HOME": str(version)})
        self.assertIn("no Basalt release in the package's version", ran.stderr, "two releases are no one release")
        # One release whose install stopped before its Python: the start says so, and runs nothing.
        (version / "basalt-v0.5.5-linux-x64/bin/basalt").unlink()
        (version / "basalt-v0.5.5-linux-x64/.venv/bin/python").unlink()
        (version / "basalt-v0.5.5-linux-x64/bin").rmdir()
        (version / "basalt-v0.5.5-linux-x64/.venv/bin").rmdir()
        (version / "basalt-v0.5.5-linux-x64/.venv").rmdir()
        (version / "basalt-v0.5.5-linux-x64").rmdir()
        (version / "basalt-v0.3.2-linux-x64/.venv/bin/python").unlink()
        ran, asked = self.start({"CARAVAN_ENGINE_HOME": str(version)})
        self.assertIn("has no .venv/bin/python or bin/basalt — install it again", ran.stderr)
        self.assertEqual(asked, [], "nothing ran")

    def test_the_package_puts_pillow_13_in_place_of_12_3_before_anything_is_installed(self):
        package = tomllib.loads((ROOT / "engines/basalt/engine.toml").read_text())
        steps = package["install"]
        rewrite = next(step["run"] for step in steps if " sed " in step["run"])
        version = self.root / "version"
        # The release's one top folder, named by the version the package pins.
        release = version / f"basalt-v{package['source']['archive']['version']}-linux-x64"
        release.mkdir(parents=True)
        (release / "requirements.txt").write_text("jinja2==3.1.6\npillow==12.3.0\npsutil==7.2.2\n")
        done = subprocess.run(["sh", "-c", rewrite], cwd=version, capture_output=True, text=True, timeout=30)
        self.assertEqual(done.returncode, 0, done.stderr)
        said = (release / ".caravan-requirements.txt").read_text()
        self.assertEqual(said, "jinja2==3.1.6\npillow==13.0.0\npsutil==7.2.2\n")
        (release / "requirements.txt").write_text("jinja2==3.1.6\npillow==12.4.0\n")
        done = subprocess.run(["sh", "-c", rewrite], cwd=version, capture_output=True, text=True, timeout=30)
        self.assertNotEqual(done.returncode, 0, "a release that no longer pins 12.3.0 stops the install: the pin is reviewed again")
        step = steps.index(next(step for step in steps if " sed " in step["run"]))
        later = " ".join(step["run"] for step in steps[step + 1:])
        self.assertIn(".caravan-requirements.txt", later, "pip installs the rewritten list")
        self.assertNotIn("requirements.txt", " ".join(s["run"] for s in steps[:step]), "and nothing before it reads the release's own")

    def test_every_step_works_in_the_archive_s_one_top_folder_whichever_release_it_is(self):
        """#306: the pinned release and the ones of [[newer]] install by the same steps, each in its archive's one top folder, found as the
        launcher finds it; a step that named the folder of one release would find nothing to work in under another."""
        package = tomllib.loads((ROOT / "engines/basalt/engine.toml").read_text())
        releases = [(package["source"]["archive"]["version"], package["source"]["archive"]["url"])]
        releases += [(newer["version"], newer["url"]) for newer in package.get("newer", [])]
        self.assertGreater(len(releases), 1, "a release past the pin is offered beside it")
        for version, url in releases:
            self.assertTrue(url.endswith(f"/v{version}/basalt-v{version}-linux-x64.tar.gz"),
                            f"{version}: the archive is the release of the version that names the folder")
        named = {word for step in package["install"] for word in re.findall(r"basalt-v[0-9][0-9.]*-linux-x64", step["run"])}
        self.assertEqual(named, set(), "negative: no step names the folder of one release")
        self.assertTrue(all(step["run"].startswith("cd basalt-*-linux-x64 && ") for step in package["install"]),
                        "each step goes into the archive's one top folder first")
        for version, _ in releases:
            folder = self.root / f"version-{version}"
            (folder / f"basalt-v{version}-linux-x64").mkdir(parents=True)
            went = subprocess.run(["sh", "-c", 'cd basalt-*-linux-x64 && pwd'], cwd=folder, capture_output=True, text=True, timeout=30)
            self.assertEqual(went.stdout.strip().rsplit("/", 1)[-1], f"basalt-v{version}-linux-x64", went.stderr)
        empty = self.root / "version-none"
        empty.mkdir()
        went = subprocess.run(["sh", "-c", package["install"][0]["run"]], cwd=empty, capture_output=True, text=True, timeout=30)
        self.assertNotEqual(went.returncode, 0, "negative: a release of another layout stops its install at the first step")

if __name__ == "__main__":
    unittest.main()
