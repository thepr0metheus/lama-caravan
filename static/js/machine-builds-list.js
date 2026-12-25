// #733. The drawer lists the machine's saved assemblies. Model selection belongs to the builder.
// Keep the rack's measurements, the group's ordering and the existing row actions.
import { escapeHtml } from "./utils.js";
import { BuildLimit } from "./build-limit.js";
import { MachineBuildsRow } from "./machine-builds-row.js";
import { CellMemory } from "./cell-memory.js";
import { RunTime } from "./run-time.js";
import { t } from "./i18n.js";

export class MachineBuildsList {
  static STATES = {
    running: "pathPhaseRunning", stopped: "pathPhaseStopped", error: "pathPhaseError", broken: "pathPhaseBroken",
    stopping: "pathPhaseStopping", starting: "pathPhaseStarting", resolving: "pathPhaseStarting",
    warming: "cwStateWarming", loading: "loading", downloading: "cwStateDownloading", unknown: "pathPhaseUnknown",
  };

  static servers(servers) {
    const index = new Map();
    for (const server of servers || []) {
      const id = String(server?.cellId ?? "");
      if (id && !server.virtual && !index.has(id)) index.set(id, server);
    }
    return index;
  }

  static waits(node) {
    return node?.role === "host" && !!node?.waiting;
  }

  static phase(server, facts) {
    const raw = server.phase || server.status?.phase;
    if (facts?.motion === "stop") return "stopping";
    if (facts?.motion === "start" && !CellMemory.onItsWay(raw)) return "starting";
    if (raw === "ready") return "running";
    if (raw === "failed") return "error";
    return Object.hasOwn(this.STATES, raw) ? raw : "unknown";
  }

  static counts(node, list) {
    const result = { cells: 0, running: 0, coming: 0, starting: [], stopping: [], failed: [] };
    let checking = 0;
    for (const [id, server] of this.servers(node.servers)) {
      if ((server.phase || server.status?.phase) === "reserved") continue;
      result.cells++;
      if (this.waits(node)) continue;
      const run = list?.reports?.get(id)?.run;
      const phase = run ? MachineBuildsRow.runPhase(run.state) : this.phase(server, list?.facts?.(id));
      if (run) result.reported = true;
      if (phase === "running") result.running++;
      else if (CellMemory.onItsWay(phase)) result.starting.push(server);
      else if (phase === "stopping") result.stopping.push(server);
      else if (phase === "error" || phase === "failed") result.failed.push(server);
      else if (phase === "unknown" || phase === "leaving") checking++;
    }
    result.coming = result.starting.length;
    if (checking) result.checking = checking;
    return result;
  }

  static summary({ running, cells, checking }, key = "machineBandRunning") {
    const known = checking === cells ? "" : t(key, { n: running, m: cells });
    return [known, checking ? t("buildsChecking", { n: checking }) : ""].filter(Boolean).join(" · ");
  }

  static row(map, server, holder, dashes, member) {
    const id = String(server.cellId);
    const pending = this.waits(map.node);
    const said = this.phase(server, map.cells.get(id));
    const phase = pending ? "unknown" : said;
    const words = pending ? t("nodeScoutWaiting") : t(this.STATES[phase]);
    const row = holder ? map.rack.holderRow(holder)
      : !member && phase === "stopped" ? map.rack.configRow(server, dashes, words) : map.rack.standingRow(server, dashes);
    if (member && !holder) {
      row.t = "on-demand-list-row";
      row.pick = `data-machine-pick="${escapeHtml(id)}" data-t="on-demand-list-row" data-t-id="${escapeHtml(id)}"`;
    }
    const measured = !pending && !!holder?.pieces.length;
    if (pending) {
      row.waiting = true;
      row.title = words;
      row.figure = "";
      row.fill = null;
    }
    if (!measured && (phase === "stopping" || server.stopping)) {
      row.figure = "";
      row.title = row.name;
    }
    const ramMissing = measured && !holder.places.some(p => p.ram) && map.ramUnweighed(id);
    const cardMissing = measured && Array.isArray(server.gpuIndexes) && server.gpuIndexes.some(i => CellMemory.bytes(server.gpuMem?.[i]) === null);
    if (ramMissing || cardMissing) {
      row.figure = "≥" + row.figure;
      row.title += "\n" + t("buildsPartial");
    }
    // A build that stands says the RAM limit it will start under; one that runs says the limits of its own scope (RamLaneLimits.words).
    if (!holder && ["stopped", "error"].includes(phase)) {
      const limit = new BuildLimit(server, map.node, map.groups.ceilings);
      row.limit = limit.words();
      if (limit.open && map.groups.admin) row.itemAttrs = [row.itemAttrs, BuildLimit.ASK].filter(Boolean).join(" ");
    }
    row.phase = phase;
    row.status = row.fill == null ? words : words + " " + row.fill + "%";
    row.title = [words, row.title, row.limit].filter(Boolean).join("\n");
    row.when ??= { words, title: words };
    const last = map.lastStopOf(server);
    const began = map.node.online !== false && Number(server.startedAt) > 0 ? Number(server.startedAt) : null;
    // What its machine said of it last, and when it stopped: its place in its group, a silence of the machine included (on-demand-list.js).
    if (member) Object.assign(row, { heard: said, last });
    return MachineBuildsRow.of(server, map.cells.get(id) || {}, row, { member, stop: phase === "stopped" ? last : null, measured,
      time: member ? { began, last, times: new RunTime(map.when) } : null });
  }

  static rows(map, holders, dashes) {
    const list = map.groups;
    const servers = this.servers(map.cellsMade());
    const members = list.members();
    const rows = list.items({
      rowOf: (id) => {
        const server = servers.get(id);
        return server && (server.phase || server.status?.phase) !== "reserved" ? this.row(map, server, holders.get(id), dashes, true) : null;
      },
      cardOf: (index) => map.cardLabel(index),
      buildOf: (id) => servers.has(id) ? MachineBuildsRow.nameOf(servers.get(id), map.cells.get(id) || {}) : null,
    });
    if (list.groups.length && rows[0]) {
      const label = escapeHtml(t("machineOnDemandTitle"));
      const section = `<div class="build-section">${label} <b>${list.groups.length}</b><span>${escapeHtml(t("buildsByCard"))}</span></div>`;
      rows[0].html = section + rows[0].html;
      if (rows[0].live) rows[0].live.still = section + rows[0].live.still;
    }
    const running = [], moving = [], idle = [], reserved = [];
    for (const [id, server] of servers) {
      if ((server.phase || server.status?.phase) === "reserved") {
        reserved.push({ key: "reserved:" + id, note: t("cwStateReserved") + " · " + id });
        continue;
      }
      if (members.has(id)) continue;
      const row = this.row(map, server, holders.get(id), dashes, false);
      if (row.phase === "running") running.push(row);
      else if (row.phase === "stopping" || CellMemory.onItsWay(row.phase)) moving.push(row);
      else idle.push(row);
    }
    const outside = [...running, ...moving, ...idle];
    if (list.membership.problem) rows.push(map.rack.group("membership-unknown", t(list.membership.problem)));
    else {
      const section = map.rack.group("outside", t("machineBuildsOutside", { n: outside.length }));
      const stopped = idle.filter(row => row.phase === "stopped").length;
      const summary = this.waits(map.node) ? "" : t("buildsSummary", { n: running.length, m: stopped });
      section.html = `<div class="build-section" ${section.caption.attrs}>${escapeHtml(section.caption.words)}<span>${escapeHtml(summary)}</span>${list.outsideTarget()?.html || ""}</div>`;
      rows.push(section);
    }
    outside.forEach((row, i) => {
      row.itemCls = "build-outside" + (!i ? " first" : "") + (i === outside.length - 1 ? " last" : "");
    });
    rows.push(...outside, ...reserved);
    const other = [...holders.values()].filter(({ note }) => !note.cellId).sort((a, b) => b.gb - a.gb);
    if (other.length) rows.push(map.rack.group("other-processes", t("machineBuildsProcesses")), ...other.map(h => map.rack.holderRow(h)));
    return MachineBuildsRow.finish(rows);
  }
}
