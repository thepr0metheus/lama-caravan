import { CaravanIcon } from "./caravan-icons.js";
import { CellMemory } from "./cell-memory.js";
import { LaidRow } from "./cell-name.js";
import { CellFields } from "./cell-plan.js";
import { mbadge } from "./form.js";
import { t } from "./i18n.js";
import { _envDeviceState, runnerRegistry } from "./llama-edit.js";
import { CellFit } from "./machine-head.js";
import { runnerDefaultDevice } from "./memory.js";
import { MachineSize } from "./machine-size.js";
import { ON_DEMAND } from "./on-demand-view.js";
import { PeakMark } from "./peak-mark.js";
import { CardPin } from "./placement.js";
import { state } from "./state.js";
import { escapeHtml } from "./utils.js";

/** Where the cell computes and what it holds: its card or processor, its memory badges, its VRAM claim. */
export class CellPlace {
  // A cell explicitly pinned to the GPU — TTS_DEVICE/DEVICE=cuda|gpu or
  // --device cuda in its ENV/COMMAND. The pin is authoritative even when the cell
  // currently holds no VRAM: with an explicit pin the launcher either lands on the
  // GPU or fails outright, it never quietly falls back. Measured VRAM alone is not
  // enough to call a cell "CPU" — a model reads its weights off disk for the first
  // 13-18s and allocates nothing on the card in that window, and the host's
  // GPU→process mapping refreshes on its own beat after that.
  static pinnedToGpu(srv) {
    const cfg = (srv && srv.slotConfig) || {};
    const envCmd = `${String(cfg.ENV || "")}\n${String(cfg.COMMAND || "")}`;
    return /(?:^|[\s;,])(?:TTS_DEVICE|DEVICE)=(?:cuda|gpu)\b|--device[=\s]+(?:cuda|gpu)\b/i.test(envCmd);
  }

  constructor(card) {
    const { _runner, _scfg, engineModel, engineName, engineRunner } = card.make;
    const { cellId, node, s } = card;
    const { isReserved, phase, running } = card.life;
    // Device chip — every non-reserved cell wears one. Runtime truth first: a
    // RUNNING cell shows its actual device (unit pids vs nvidia compute-apps;
    // command cells included). A STOPPED cell shows the CONFIGURED target —
    // pins are scanned in COMMAND *and* ENV (the Device selector writes
    // TTS_DEVICE=cpu|cuda there; empty CUDA_VISIBLE_DEVICES = hard CPU).
    const cfgSaysCpu = String(_scfg.N_GPU_LAYERS ?? "").trim() === "0"
      || _envDeviceState(_scfg.ENV || "", _scfg.COMMAND || "") === "cpu";
    const cfgSaysGpu = CellPlace.pinnedToGpu(s);
    // Device chip carries WHERE (⚡ GPU0); the memory badge carries HOW MUCH and
    // sits next to the model name — live VRAM held by the cell's processes
    // (multi-GPU sums up, the per-GPU split lives in the tooltip).
    // What its processes hold is read off its report once, by the class the live patch reads it with (cell-memory.js).
    const _measured = CellMemory.measured(s, node);
    const _gpuList = _measured.cards;
    const devGpuTxt = _gpuList.map((g) => `GPU${g.i}`).join(" · ");
    // Hovering the card lights up this cell's slice of the node's VRAM bar. The
    // bar knows only the node-wide total in use, so the card has to carry its own
    // per-GPU claim ("<gpuIndex>:<MiB>") for the hover handler to size the band.
    const _vramClaim = running
      ? _gpuList.filter((g) => g.mib > 0).map((g) => `${g.i}:${g.mib}`).join(",")
      : "";
    // An engine cell's memory is its engine's for this model: what the engine says it holds while the cell runs, split into what is on the
    // card and what is not.
    const engineLive = running && engineModel?.loaded === true;
    // A runner whose start takes a measured amount whatever the model file weighs says so in the registry: a
    // stopped cell wears that figure, not the file's size (llama.cpp-omni's GGUF is 4.7 GB, its cell takes 12.5). A Qwen4 build's
    // figure is its start's, as the controller says it (LaidRow).
    const laid = LaidRow.of(runnerRegistry().find((r) => r.id === _runner) || {}, _scfg, () => ON_DEMAND.reserveOf(node, cellId, _scfg, { values: s.slotValues, engineId: s.engineId }));
    const _runnerRow = laid.row;
    // What the build asks for: a build on values by the words of its values (CellFields.byRoles, #651 step 5), never by the fields its move
    // left for the way back. Its window, slots, cache, threads and batches below, and the split its bench lays it by.
    const asked = CellFields.ofConfig(_scfg, {}, _runnerRow);
    const plannedVramGb = Number(_runnerRow.vramPlan?.fixedMiB || 0) / 1024;
    // A build whose engine has no rule of its own — an engine ID's own line is one — takes what its runs held, whatever its file weighs (#772).
    const ran = engineRunner ? null : PeakMark.of(s.peak)?.ran ?? null;
    // One truth for the chip AND the card accent (.cpu-cell → blue instead of
    // green/amber): running with no GPU memory AND no GPU pin, or stopped with
    // CPU pinned in the config. The pin has to count — measuring VRAM alone
    // labeled a GPU-pinned cell "CPU" for the whole window before it allocates,
    // which reads as the Device setting having been ignored.
    // Stopped without a pin, where it computes is its registry row's to say (memory.js runnerDefaultDevice, the same row as the form's
    // compute tiles): a card for llama (with offload) and for a package that says neither `devices.cpu_only` nor `devices.auto_device`;
    // the processor for one that says `cpu_only` — it deliberately stays OUT of runnerDefaultsGpu AND counts as a CPU cell even without
    // a TTS_DEVICE=cpu pin; "auto" for a package that says `auto_device` (a bare custom command resolves its device at start, by a
    // VRAM probe) and for a runner the registry does not list. Strata has no CPU mode at all: its engine streams experts to a card.
    const _defaultDevice = runnerDefaultDevice(_runner);
    const runnerDefaultsGpu = _defaultDevice === "gpu";
    // A runner that runs on one card says which while it stands, as a running cell does (⚡ GPU0): its pin, else card 0, where the
    // start lands (placement.js CardPin; 2026-10-27, "the 3090 seems chosen but is not shown"). seamless takes CUDA whenever it sees
    // a card (engines/seamless/seamless_server.py), so it is no "auto" either.
    const oneCardPin = runnerRegistry().find((r) => r.id === _runner)?.oneCard ? CardPin.card(_scfg.ENV) : "";
    const runnerCpuOnly = _defaultDevice === "cpu";
    const isCpuCell = !engineRunner && ((running && !devGpuTxt && !cfgSaysGpu)
      || (!running && (cfgSaysCpu || runnerCpuOnly) && !isReserved)
      || (running && runnerCpuOnly));
    // A start that takes its card's free memory (a Strata Flash-Next pack; a Qwen4 build does not, LaidRow) is expected to hold what the bench
    // lays it at (CellFit "free"): its card's free room less its reserve, while the card has its floor — the bench and the badges say one figure.
    const takesFree = !engineRunner && !isCpuCell && !!_runnerRow.vramPlan?.takesFree;
    const freePlace = takesFree
      ? CellFit.of(CellFit.facts({ how: "free", config: _scfg, defaults: state.config || {}, row: _runnerRow })).place(node) : null;
    // The two badges of the memory it holds (cell-memory.js): the RAM and the video memory, each measured, expected, none or not told. An engine
    // cell says what its engine says: the card's share, and what is left of the total in RAM.
    const engineVram = Number.isFinite(Number(engineModel?.vramBytes)) && engineModel?.vramBytes != null ? Number(engineModel.vramBytes) : null;
    const engineTotal = Number.isFinite(Number(engineModel?.memBytes)) && engineModel?.memBytes != null ? Number(engineModel.memBytes) : null;
    const memory = engineRunner
      ? CellMemory.of({ live: engineLive, reserved: isReserved, gpuKnown: engineVram !== null, vramBytes: engineVram, heldTitle: t("cellEngineMemTitle", { engine: engineName }),
                        limitWhy: _measured.limitWhy,
                        ramBytes: engineVram !== null && engineTotal !== null ? Math.max(0, engineTotal - engineVram) : null })
      : CellMemory.of({ live: CellMemory.holds(phase), phase, reserved: isReserved, cpu: isCpuCell, ..._measured,
                        plannedGb: ran ? ran.mib / 1024 : plannedVramGb, plannedTitle: ran ? t("machineSizeRan", { gb: MachineSize.tenth(ran.mib / 1024) }) : laid.words, ramReserveMiB: _runnerRow.ramPlan?.fixedMiB,
                        fileBytes: laid.build ? 0 : Number(s.modelSizeBytes) || 0,
                        takesFree, everyCard: !!_runnerRow.vramPlan?.everyCard, devices: _scfg[_runnerRow.vramPlan?.deviceField],
                        freeBytes: freePlace?.verdict === "free" ? freePlace.needGb * 2 ** 30 : null });
    const memBadge = memory.html();
    // Where an engine computes is the engine's to say: its cell names the engine
    // (the runner chip) and the memory it holds, not a device of its own.
    // Where the cell computes, said once: the card's chip and the window's line of where the model is placed.
    const device = engineRunner ? null : (running && devGpuTxt)
      ? { kind: "gpu", icon: CaravanIcon.html("gpu"), word: devGpuTxt, tip: "" }
      : (isCpuCell
          ? { kind: "cpu", icon: CaravanIcon.html("cpu"), word: "CPU", tip: t("topologyCpuCellsHint") }
          : ((!running && !isReserved)
              ? ((cfgSaysGpu || runnerDefaultsGpu)
                  ? { kind: "gpu", icon: CaravanIcon.html("gpu"), word: oneCardPin ? `GPU${oneCardPin}` : "GPU", tip: t("topologyDeviceCfgGpuHint") }
                  : { kind: "dev", icon: CaravanIcon.html("settings"), word: "auto", tip: t("topologyDeviceAutoHint") })
              : null));
    const deviceChip = device ? mbadge(device.kind, `${device.icon} ${escapeHtml(device.word)}`, device.tip) : "";
    Object.assign(this, { _runnerRow, _vramClaim, asked, deviceChip, isCpuCell, memBadge, memory, plannedVramGb, ran });
  }
}
