import { MachineSize } from "./machine-size.js";
import { CaravanIcon } from "./caravan-icons.js";
import { EngineWords } from "./engine-words.js";
import { CARD_FOLD } from "./card-fold.js";
import { CellFilter, CellRow, EngineStrip, ShelfLine } from "./card-rows.js";
import { mbadge } from "./form.js";
import { lang, t } from "./i18n.js";
import { Dating } from "./i18n-data.js";
import { formatCtxTokens } from "./polling.js";
import { _reservingCells } from "./remote-cells.js";
import { runnerRegistry } from "./llama-edit.js";
import { escapeHtml } from "./utils.js";
import { CellChips } from "./cell-chips.js";
import { CellName } from "./cell-name.js";
import { HostWords } from "./host-words.js";
import { NodeGpu } from "./node-gpu.js";

// Engines on a machine that are not its cells — Ollama, LM Studio — as its
// scout finds them (scout 2.12+): a strip each over the machine's chips, and a
// shelf of an engine's models under the cells while its chip is pressed. None
// (an older scout, which cannot look) and [] (it looked, none) draw nothing.
// Installed-but-not-loaded models shown before "+N more installed".
const ENGINE_IDLE_SHOWN = 6;

// The caravan's shelf shows as many, then "+N more".
// Ollama's keep_alive -1 is an expiry decades away: "stays loaded".
const ENGINE_FOREVER_SEC = 365 * 86400;

// What a model's line says while an act on it runs, by the act — the
// engine's own acts (step 3); a cell's load is its cell's, on its line.
const ENGINE_ACT_BUSY = { unload: "nodeEngineUnloading", delete: "nodeEngineDeleting" };

// And what it says the engine refused.
const ENGINE_ACT_FAILED = { unload: "nodeEngineUnloadFailed", delete: "nodeEngineDeleteFailed" };

/**
 * The engines beside the caravan on a machine: a strip for each running engine, the shelf of those that are installed, the sizes they hold and
 * the filter of cells by the engine they run.
 */
export class NodeEngines {
  // Memory as its size reads: gigabytes from one, megabytes below — an engine's
  // 20 MB process written "0.0 GB" read as holding nothing. Also the sizes the
  // start of an engine cell that would not fit asks about (remote-cells.js).
  static engineSizeText(bytes) {
    const n = Number(bytes);
    return n >= 1024 ** 3 ? `${(n / 1024 ** 3).toFixed(1)} ${MachineSize.pageUnit}` : `${Math.round(n / 1024 ** 2)} ${MachineSize.smallUnit}`;
  }

  // What an engine's processes hold, as its strip and the live patch write it.
  static engineRamText(e) {
    return e?.ramBytes != null ? `RAM ${NodeEngines.engineSizeText(e.ramBytes)}` : "";
  }

  // What an engine holds on its machine's cards: the owners the GPU bars name
  // (the controller joins nvidia-smi with the engine's processes), summed over
  // the cards — LM Studio says nothing of it per model, so its card showed
  // "RAM" alone while the bar said "LM Studio · 1.2 GB". "" when no card names it.
  static engineVramText(n, e) {
    const mib = (Array.isArray(n?.gpus) ? n.gpus : []).flatMap((g) => NodeGpu.gpuOutsideOwners(g))
      .filter((o) => o.engine === e?.kind).reduce((sum, o) => sum + o.mib, 0);
    return mib > 0 ? `VRAM ${NodeEngines.engineSizeText(mib * 1024 ** 2)}` : "";
  }

  // A model made a router output directly (step 2, docs/foreign-engines.md) can
  // only be turned off from the board now: an engine's model is reached through
  // a cell in it (2026-09-26, the operator's choice — no new outputs here; the
  // controller's API still takes one). No switch on any other model.
  static engineExposeBtnHtml(n, e, m) {
    if (m.remote || !m.outputId || m.exposed !== true) return "";
    return `<button class="node-engine-expose on" type="button" data-t="node-engine-expose"
      data-t-id="${escapeHtml(m.outputId)}" data-engine-expose="${escapeHtml(String(n.id))}"
      data-engine-kind="${escapeHtml(String(e.kind || ""))}" data-engine-model="${escapeHtml(m.name)}"
      data-engine-exposed="1" aria-pressed="true"
      title="${escapeHtml(t("nodeEngineUnexposeTitle"))}">${CaravanIcon.html("output")} ${escapeHtml(t("nodeEngineExposed"))}</button>`;
  }

  // The engine's server itself (step 3г, scout 2.16+) is its strip's switch:
  // on while it runs. The scout offers the one act that makes sense now — stop
  // a running server, start a stopped one — and the switch does that act; with
  // none on offer (an older scout, another user's service) it is off-limits and
  // says why. While an act runs, "starting…" / "stopping…" beside it.
  static engineLeverHtml(n, e) {
    const id = escapeHtml(`${n.id}:${e.kind}:${e.port}`);
    const controls = Array.isArray(e.controls) ? e.controls : [];
    const op = controls.includes("stop") ? "stop" : (controls.includes("start") ? "start" : "");
    const on = op ? op === "stop" : e.state === "ok";
    const knob = '<span class="fr-knob" aria-hidden="true"></span>';
    if (e.serverAction?.op) {
      const busy = escapeHtml(t(e.serverAction.op === "start" ? "nodeEngineStarting" : "nodeEngineStopping"));
      return `<button type="button" class="fr-switch" role="switch" aria-checked="${on}" disabled title="${busy}" aria-label="${busy}">${knob}</button>`
        + `<span class="node-engine-busy" data-t="node-engine-server-busy" data-t-id="${id}"><span class="topology-spinner" aria-hidden="true"></span> ${busy}</span>`;
    }
    const why = escapeHtml(op ? t(op === "start" ? "nodeEngineStartTitle" : "nodeEngineStopTitle")
      : t(e.runBy === "other" ? "nodeEngineRunByOther" : "engineServerFixed"));
    const attrs = op
      ? `data-t="${op === "start" ? "node-engine-start" : "node-engine-stop"}" data-t-id="${id}" data-engine-serve="${op}"`
        + ` data-engine-host="${escapeHtml(String(n.id))}" data-engine-kind="${escapeHtml(String(e.kind || ""))}"`
        + ` data-engine-label="${escapeHtml(String(e.label || e.kind || ""))}" data-engine-machine="${escapeHtml(String(n.name || n.id))}"`
      : "disabled";
    return `<button type="button" class="fr-switch" role="switch" aria-checked="${on}" ${attrs} title="${why}" aria-label="${why}">${knob}</button>`;
  }

  // Nothing is downloaded into an engine from the board (the operator's call,
  // 2026-09-27): a model gets into Ollama or LM Studio by the engine's own
  // means, and the strip shows what is there. A scout that still offers "pull"
  // among its controls is not taken up on it.
  // Where it listens: on 127.0.0.1 only — the isolation its cells rely on —
  // or on the network, with its port's firewall badge, as a cell's port has.
  static engineWhereHtml(e) {
    const port = escapeHtml(String(e.port));
    if (e.listen === "loopback") {
      return `<span class="node-engine-listen" title="${escapeHtml(t("nodeEngineLoopbackHint"))}">${escapeHtml(t("nodeEngineLoopback"))}</span>`
        + `<code class="es-addr">127.0.0.1:${port}</code>`;
    }
    return `<code class="es-addr">:${port}</code>${e.listen === "network" ? HostWords.firewallBadge(e.firewall) : ""}`;
  }

  // Under the strip's first line: how the engine answered when not as it
  // should, what the server refused last, in its words, that another user runs
  // it (a system service — the operator's to stop), and a model it serves as a
  // router output with no cell, with the switch that turns that output off.
  static engineNotesHtml(n, e) {
    const bits = [];
    if (e.state === "stopped") bits.push(`<span class="node-engine-state">${escapeHtml(t("nodeEngineStopped"))}</span>`);
    else if (e.state === "auth") bits.push(`<span class="node-engine-state warn">${escapeHtml(t("nodeEngineAuth"))}</span>`);
    else if (e.state === "unreachable") bits.push(`<span class="node-engine-state err">${escapeHtml(t("nodeEngineUnreachable"))}</span>`);
    const err = e.serverError;
    if (err?.op) {
      const text = t(err.op === "start" ? "nodeEngineStartFailed" : "nodeEngineStopFailed", { error: err.error || "" });
      bits.push(`<span class="node-engine-act-error" title="${escapeHtml(err.error || "")}">${CaravanIcon.html("warn")} ${escapeHtml(text)}</span>`);
    }
    if (e.runBy === "other") bits.push(`<span class="node-engine-note">${escapeHtml(t("nodeEngineRunByOther"))}</span>`);
    (Array.isArray(e.models) ? e.models : []).filter((m) => m && m.exposed === true && m.outputId).forEach((m) => {
      bits.push(`<span class="node-engine-note es-output">${CaravanIcon.html("output")} ${escapeHtml(t("engineOutputNote", { model: m.name }))}</span>${NodeEngines.engineExposeBtnHtml(n, e, m)}`);
    });
    return bits.join("");
  }

  // An engine's server as a strip over the machine's chips (2026-09-26, the
  // operator's choice B, in place of the engine's card).
  static nodeEngineStripHtml(n, e) {
    const ram = e.ramBytes != null
      ? `<span class="node-engine-ram" data-live-engine-ram title="${escapeHtml(t("nodeEngineRamTitle"))}">${escapeHtml(NodeEngines.engineRamText(e))}</span>` : "";
    // Always the slot, so the live patch can fill it when the engine takes the
    // card and empty it when it lets go — without rebuilding the strip.
    const vram = `<span class="node-engine-ram" data-t="node-engine-vram" data-live-engine-vram title="${escapeHtml(t("nodeEngineVramTitle"))}">${escapeHtml(NodeEngines.engineVramText(n, e))}</span>`;
    const boot = e.autostart === true
      ? `<span class="es-boot" title="${escapeHtml(t("nodeEngineAutostart"))}">${CaravanIcon.html("boot-on")}</span>` : "";
    return new EngineStrip({
      key: `${n.id}:${e.kind}:${e.port}`, engine: String(e.kind || ""), state: String(e.state || ""),
      label: String(e.label || e.kind || ""), version: String(e.version || ""), lever: NodeEngines.engineLeverHtml(n, e), boot,
      memory: vram + ram, where: NodeEngines.engineWhereHtml(e), notes: NodeEngines.engineNotesHtml(n, e),
      title: t("nodeEngineOnDemandHint"),
    }).html();
  }

  static engineActErrorHtml(m) {
    const err = m.actionError;
    if (!err?.op) return "";
    const text = t(ENGINE_ACT_FAILED[err.op] || "nodeEngineUnloadFailed", { error: err.error || "" });
    return `<span class="node-engine-act-error" title="${escapeHtml(err.error || "")}">${CaravanIcon.html("warn")} ${escapeHtml(text)}</span>`;
  }

  // What a model the engine holds takes, as its line's chip says it on hover:
  // its video memory, the part in RAM from 64 MiB, its window, and when
  // keep_alive lets it go — a clock time, which a line rebuilt only when
  // something changes cannot let go stale the way "in 4 min" would.
  static engineHeldBits(m) {
    const bits = [];
    if (m.vramBytes != null) bits.push(`VRAM ${NodeEngines.engineSizeText(m.vramBytes)}`);
    if (m.memBytes != null && m.vramBytes != null && m.memBytes - m.vramBytes >= 64 * 1024 ** 2) {
      bits.push(`RAM ${NodeEngines.engineSizeText(m.memBytes - m.vramBytes)}`);
    }
    if (m.contextLength != null) bits.push(formatCtxTokens(m.contextLength));
    const at = m.expiresAt ? Date.parse(m.expiresAt) : NaN;
    // Kept until unloaded: LM Studio says it (staysLoaded, scout 2.15), Ollama
    // by an expiry decades away.
    if (m.staysLoaded === true || at - Date.now() > ENGINE_FOREVER_SEC * 1000) bits.push(t("nodeEngineStaysLoaded"));
    else if (at > Date.now()) {
      bits.push(t("nodeEngineUnloadsAt", { t: Dating.of(lang).time(new Date(at)) }));
    }
    return bits;
  }

  // The acts on a model with no cell: while one runs, its words instead; a
  // model held outside any cell can be unloaded, one lying on the disk deleted
  // where the engine offers it (Ollama) — the delete waits under the pointer.
  // Loading is not among them: a model is reached through a cell, and its "+".
  static shelfActsHtml(n, e, m) {
    const key = escapeHtml(`${n.id}:${e.kind}:${m.name}`);
    if (m.action?.op) {
      const busy = escapeHtml(t(ENGINE_ACT_BUSY[m.action.op] || "nodeEngineUnloading"));
      return `<span class="node-engine-busy" data-t="node-engine-busy" data-t-id="${key}"><span class="topology-spinner" aria-hidden="true"></span> ${busy}</span>`;
    }
    const controls = Array.isArray(e.controls) ? e.controls : [];
    const common = `data-engine-host="${escapeHtml(String(n.id))}" data-engine-kind="${escapeHtml(String(e.kind || ""))}"`
      + ` data-engine-label="${escapeHtml(String(e.label || e.kind || ""))}" data-engine-model="${escapeHtml(m.name)}"`;
    if (m.loaded === true && controls.includes("unload")) {
      const why = escapeHtml(t("nodeEngineUnloadTitle"));
      return `<button class="node-engine-act unload" type="button" data-t="node-engine-unload" data-t-id="${key}"`
        + ` data-engine-act="unload" ${common} title="${why}" aria-label="${why}">${CaravanIcon.html("unload")}</button>`;
    }
    if (m.loaded === false && controls.includes("delete")) {
      const why = escapeHtml(t("nodeEngineDeleteTitle"));
      return `<button class="node-engine-act delete sl-del" type="button" data-t="node-engine-delete" data-t-id="${key}"`
        + ` data-engine-act="delete" ${common}`
        + ` data-engine-machine="${escapeHtml(String(n.name || n.id))}" title="${why}" aria-label="${why}">${CaravanIcon.html("delete")}</button>`;
    }
    return "";
  }

  static shelfLineHtml(n, e, m) {
    const kind = String(e.kind || "");
    const key = `${n.id}:${kind}:${m.name}`;
    // One reserve at a time on a machine (remote-cells.js keeps it by the
    // machine: the cell has no id until the controller answers): a second "+"
    // before the first cell came back would make a second cell.
    const reserving = _reservingCells.has(String(n.id));
    const busyOp = m.action?.op || "";
    const reserve = reserving || busyOp ? ""
      : `data-engine-reserve="${escapeHtml(String(n.id))}" data-engine-kind="${escapeHtml(kind)}"`
        + ` data-engine-model="${escapeHtml(m.name)}"`;
    const why = reserving ? t("shelfReserveBusy")
      : busyOp ? t(ENGINE_ACT_BUSY[busyOp] || "nodeEngineUnloading") : t("shelfReserveTitle", { model: m.name });
    const held = m.loaded === true ? (m.vramBytes ?? m.memBytes ?? null) : null;
    const memory = held != null
      ? mbadge("vram", `${escapeHtml((Number(held) / 2 ** 30).toFixed(1))}${MachineSize.suffix}`, NodeEngines.engineHeldBits(m).join(" · "))
      : (m.fileBytes != null && !m.remote
        ? mbadge("vram-est", `≈${escapeHtml((Number(m.fileBytes) / 2 ** 30).toFixed(1))}${MachineSize.suffix}`, t("vramEstChipTitle")) : "");
    const remote = m.remote
      ? `<span class="node-engine-cloud" title="${escapeHtml(t("nodeEngineCloudModelHint"))}">${CaravanIcon.html("cloud")}</span>` : "";
    return new ShelfLine({
      key, engine: kind, name: m.name, remote, job: CellChips.engineJobs(m, { skip: ["llm"] }), params: m.params || "",
      memory, reserve, why, acts: NodeEngines.shelfActsHtml(n, e, m), error: NodeEngines.engineActErrorHtml(m), loaded: m.loaded === true,
    }).html();
  }

  // The models an engine holds that no cell serves (2026-09-26, variant B):
  // dashed lines under its server's strip, each with "+" to make one. Held outside any
  // cell first (they take memory now), then a model still a router output, then
  // the rest up to six and "+N more installed" — every model is still in the
  // reserve dialog. An engine that is not answering has no list to show: its
  // strip says why. When every model has a cell, that is said, not left blank.
  static nodeEngineShelfHtml(n, e, servers = []) {
    if (e.state !== "ok" || !Array.isArray(e.models)) return "";
    const kind = String(e.kind || "");
    const label = String(e.label || kind);
    const served = new Set(servers.filter((srv) => CellName.engineOf(srv)?.id === kind)
      .map((srv) => String(srv?.slotConfig?.ENGINE_MODEL || "").trim()));
    const free = e.models.filter((m) => m && !served.has(m.name));
    const loaded = free.filter((m) => m.loaded === true);
    const idle = free.filter((m) => m.loaded !== true);
    const outputs = idle.filter((m) => m.exposed === true);
    const rest = idle.filter((m) => m.exposed !== true);
    const shown = [...outputs, ...rest.slice(0, Math.max(0, ENGINE_IDLE_SHOWN - outputs.length))];
    const lines = [...loaded, ...shown].map((m) => NodeEngines.shelfLineHtml(n, e, m)).join("");
    const caption = free.length
      ? `<div class="engine-shelf-caption"><span class="ncf-dot up" aria-hidden="true"></span>${escapeHtml(t("shelfCaption", { engine: label }))}`
        + `<span class="ncf-count">${free.length}</span></div>` : "";
    const more = idle.length > shown.length
      ? `<div class="node-engine-more topology-muted">${escapeHtml(t("nodeEngineMoreInstalled", { n: idle.length - shown.length }))}</div>` : "";
    const unknown = e.installedKnown === false
      ? `<div class="node-engine-state">${escapeHtml(t("nodeEngineInstalledUnknown"))}</div>` : "";
    const said = !e.models.length
      ? (e.installedKnown !== false ? `<div class="node-engine-state topology-muted">${escapeHtml(t("nodeEngineNoModels"))}</div>` : "")
      : (!free.length ? `<div class="node-engine-state topology-muted">${t("shelfAllHaveCells", { engine: label }, true)}</div>` : "");
    const colour = CellRow.launcher(kind);
    return `<div class="engine-shelf${colour ? ` engine-${colour}` : ""}" data-t="engine-shelf" data-t-id="${escapeHtml(`${n.id}:${kind}`)}">`
      + `${caption}${lines}${more}${unknown}${said}</div>`;
  }

  // Every engine the machine's chips offer, as a group each (the operator's
  // choice, 2026-09-26, twice): its server's strip and right under it the shelf
  // of the models it holds that no cell serves — an engine's server is the
  // machine's, and a model waiting for a cell is seen without looking for it. An
  // engine the machine does not report, offered because a cell of the machine
  // runs in it, is named so — its cells cannot start — not left as an empty space.
  static nodeEngineGroupsHtml(n, servers) {
    const reported = Array.isArray(n?.engines) ? n.engines : [];
    return NodeEngines.offeredEngineRunners(n, servers).map((r) => {
      const e = reported.find((x) => String(x.kind || "") === r.id);
      if (e) return `<div class="node-launcher-group">${NodeEngines.nodeEngineStripHtml(n, e)}${NodeEngines.nodeEngineShelfHtml(n, e, servers)}</div>`;
      const colour = CellRow.launcher(r.id);
      return `<div class="node-launcher-group"><div class="engine-strip missing${colour ? ` engine-${colour}` : ""}" data-t="node-engine-missing"`
        + ` data-t-id="${escapeHtml(`${n.id}:${r.id}`)}">${escapeHtml(t("engineNotReported", { engine: EngineWords.label(r, lang, t) }))}</div></div>`;
    }).join("");
  }

  // The handles of a machine's engine models made router outputs: their cables
  // land at the machine's chips, always drawn — the shelf line that names one is
  // gone while its engine does not answer.
  static engineOutputAnchorsHtml(n) {
    return (Array.isArray(n?.engines) ? n.engines : []).flatMap((e) => (Array.isArray(e.models) ? e.models : [])
      .filter((m) => m && m.exposed === true && m.outputId)
      .map((m) => `<span class="topology-handle server-input engine-input" data-topology-engine-input="1"`
        + ` data-output-id="${escapeHtml(m.outputId)}" title="${escapeHtml(`${m.name} · ${e.label || e.kind}`)}"></span>`)).join("");
  }

  // A machine's chips over its cells (2026-09-25): all of them, the caravan's
  // own, or each engine next to it that can hold a cell — offered when there is
  // a choice to make: the machine reports such an engine, or has a cell in one.
  // A launcher chosen once that the machine no longer offers shows them all, so
  // no list can stay narrowed to nothing with no chip to widen it.
  static nodeCellFilter(n, servers = []) {
    const launcher = (srv) => CellName.engineOf(srv)?.id || "caravan";
    const reported = Array.isArray(n?.engines) ? n.engines : [];
    const offered = NodeEngines.offeredEngineRunners(n, servers);
    if (!offered.length) return new CellFilter({ hostId: n?.id });
    const count = (id) => servers.filter((srv) => launcher(srv) === id).length;
    const caravan = t("launcherCaravan");
    const options = [
      { id: "", label: t("cellsFilterAll"), count: servers.length, title: t("cellsFilterAllTitle") },
      { id: "caravan", label: caravan, count: count("caravan"), title: t("cellsFilterOnly", { launcher: caravan }) },
      ...offered.map((r) => {
        const e = reported.find((x) => String(x.kind || "") === r.id) || null;
        const name = String(EngineWords.label(r, lang, t, e?.label));
        const up = e ? e.state === "ok" : null;
        const state = up === null ? "" : `\n${t(up ? "cellsFilterEngineUp" : "cellsFilterEngineDown", { engine: name })}`;
        return { id: r.id, label: name, count: count(r.id), up, title: `${t("cellsFilterOnly", { launcher: name })}${state}` };
      }),
    ];
    const want = CARD_FOLD.launcherOf(n?.id);
    return new CellFilter({ hostId: n?.id, chosen: options.some((o) => o.id === want) ? want : "", options,
                            anchors: NodeEngines.engineOutputAnchorsHtml(n) });
  }

  // The engines next to a machine that can hold its cells and are offered on
  // its chips: the registry's runners of engine cells (engineCell) that the
  // machine reports, or that one of its cells runs in. The chips and the strips
  // over the cells ask this one question.
  static offeredEngineRunners(n, servers = []) {
    const reported = Array.isArray(n?.engines) ? n.engines : [];
    return runnerRegistry().filter((r) => r.engineCell === true
      && (reported.some((e) => String(e.kind || "") === r.id) || servers.some((srv) => CellName.engineOf(srv)?.id === r.id)));
  }
}
