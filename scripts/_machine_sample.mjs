// A machine like a live one, for the tests of its page (issue #653): two cards, three builds that run with RAM limits of their own, builds that
// stand with a measurement of their runs, an older one or none, and an on-demand group on the second card. Every fact is a field the
// controller's /api/topology sends; the names are nobody's.
export const GIB = 2 ** 30;
export const AT = 1797516300; // 17.12.2026 14:05 (TZ=UTC)

/** What a build's runs held at the most (`server.peak`): MiB of RAM and of the second card, null for the one nobody read. */
export const peak = (ram, card, over = {}) => ({ state: "measured", checked: false, warn: false, ram: ram === null ? null : { mib: ram, at: AT },
  cards: card === null ? null : [{ card: 1, mib: card, at: AT }], ...over });

/** An engine that takes all its card has free and keeps its weights in RAM too; and one that is weighed by its files. */
export const FREE = { how: "free", keepsRam: true, family: "pinned", fields: { ENV: "CUDA_VISIBLE_DEVICES=1" }, floorMiB: 256, reserve: "256" };
export const FILES = { how: "spread", bytes: GIB, source: "files", family: "llama", fields: {} };

const bytes = (gib) => (gib === null ? null : gib * GIB);
/** The Linux scope of a build that runs, in GiB: what is charged to it, MemoryHigh and MemoryMax. */
export const limits = (charge, high, max) => ({ chargeBytes: bytes(charge), highBytes: bytes(high), maxBytes: bytes(max), highSaid: "operator" });

export const cell = (cellId, phase = "stopped", extra = {}) => ({ cellId, phase, slotConfig: { RUNNER: "basalt", MODEL_FILE: cellId + ".basalt" }, ...extra });
export const runs = (cellId, card, mib, ramGib, memory) => cell(cellId, "running", { fit: card ? FREE : FILES, gpuIndexes: [card], gpuMem: { [card]: mib }, ramBytes: ramGib * GIB, memory });
export const RUNNING = () => [runs("crun1", 1, 25600, 17.4, limits(17.4, 44, 48.4)), runs("crun2", 0, 9000, 2, limits(2, 44, 48.4)), runs("crun3", 0, 4000, 1, limits(1, 12, 13))];

export const machine = (servers, over = {}) => ({ id: "box", platform: "linux", role: "host", servers, cpu: { ram: { totalGb: 125.5, usedGb: 24 } },
  gpus: [{ index: 0, name: "RTX 3090", memoryTotalMiB: 24576, memoryUsedMiB: 13100 }, { index: 1, name: "RTX 5090", memoryTotalMiB: 32607, memoryUsedMiB: 25700 }], ...over });

/** An on-demand group on the second card, `ids` in its turn; `run` — what the controller says of a member's start. */
export const group = (ids, run = {}) => ({ id: "gone0001", hostId: "box", on: true, cards: [1], sliceMinutes: 5, waitSeconds: 10,
  cells: ids.map((cellId) => ({ cellId, mark: "held", ...(run[cellId] ? { run: { card: null, error: null, revision: "r", ...run[cellId] } } : {}) })) });
