import { CaravanIcon } from "./caravan-icons.js";
// The /system page sections: controller info, the vLLM of before, the GPU
// driver, security, diagnostics, the models-disk GC — and the window the
// board's crash banner opens to restore a machine's archived llama.cpp build.
// Renderers null-guard their targets: some ids exist only on the board page,
// some only on /system. (The controller's own service/runtime/CPU/GPU panels
// of the classic view went with its cells in step 6.9, and its own llama.cpp
// build with #428 and #433: llama.cpp on a machine is its package on /engines.)
import { AgentAccessPanel } from "./agent-access-panel.js";
import { appConfirm, settleAppConfirm } from "./dialogs.js";
import { helpTip, lang, t } from "./i18n.js";
import { Dating } from "./i18n-data.js";
import { setState, state, ui } from "./state.js";
import { EngineGroups } from "./engine-groups.js";
import { PackageStanding } from "./package-standing.js";
import { $, api, escapeHtml, toast } from "./utils.js";
// Close the shared confirm dialog (the repair/update flows fill it directly).
function closeConfirmModal() {
  settleAppConfirm(false);
}

// The state-driven System sections — refreshed after repair/update instead of
// the board-wide renderAll (this module also runs on /system, no board there).
function renderSystemSections() {
  renderKnownProblems();
  renderProjectGitBranch();
}

export function renderSectionTips() {
  // Only targets some page still has: the classic view's (service, runtime,
  // config, backups…) and the retired monitor drawer's went with their markup.
  const targets = {
    knownProblemsTip: "knownProblemsHelp",
    repairUserServiceTip: "repairUserServiceHelp",
    nvidiaMonitorTip: "nvidiaMonitorHelp",
    nvidiaIntervalTip: "monitorIntervalHelp",
    topologyLlamaServersTip: "topologyLlamaServersHelp",
    topologyMachinesTip: "topologyMachinesHelp",
    topologyClientsTip: "topologyClientsHelp",
  };
  Object.entries(targets).forEach(([id, key]) => {
    const el = $(id);
    if (el) el.innerHTML = helpTip(key);
  });
}

// ── Models-disk GC modal ─────────────────────────────────────────────────────

export async function openModelGcModal() {
  const overlay = $("modelGcOverlay");
  overlay.hidden = false;
  $("modelGcList").innerHTML = `<span class="muted">…</span>`;
  $("modelGcSummary").textContent = "";
  $("modelGcSelected").textContent = "";
  try {
    const data = await api("/api/models/unused");
    const unused = (data.files || []).filter((f) => !f.referenced)
      .sort((a, b) => b.sizeBytes - a.sizeBytes);
    $("modelGcSummary").textContent = t("gcSummary", {
      path: data.path, count: String(data.unusedCount), gb: String(data.unusedGb) });
    if (!unused.length) {
      $("modelGcList").innerHTML = `<p class="muted">${escapeHtml(t("gcNoUnused"))}</p>`;
      return;
    }
    $("modelGcList").innerHTML = unused.map((f) => `
      <label class="model-gc-row">
        <input type="checkbox" data-gc-file="${escapeHtml(f.path)}" data-gc-size="${f.sizeBytes}">
        <span class="model-gc-name" title="${escapeHtml(f.path)}">${escapeHtml(f.path)}</span>
        <span class="model-gc-meta">${f.sizeGb} GB · ${f.ageDays}d</span>
      </label>`).join("");
    const updateSel = () => {
      const picked = [...document.querySelectorAll("[data-gc-file]:checked")];
      const gb = picked.reduce((a, el) => a + Number(el.dataset.gcSize), 0) / 2 ** 30;
      $("modelGcSelected").textContent = picked.length
        ? `${picked.length} · ${gb.toFixed(1)} GB` : "";
    };
    $("modelGcList").addEventListener("change", updateSel);
  } catch (err) {
    $("modelGcList").innerHTML = `<p class="muted">${escapeHtml(String(err.message || err))}</p>`;
  }
}

export function bindModelGc() {
  $("modelGcBtn")?.addEventListener("click", openModelGcModal);
  $("modelGcClose")?.addEventListener("click", () => { $("modelGcOverlay").hidden = true; });
  $("modelGcOverlay")?.addEventListener("click", (e) => {
    if (e.target === $("modelGcOverlay")) $("modelGcOverlay").hidden = true;
  });
  $("modelGcSelectAll")?.addEventListener("click", () => {
    document.querySelectorAll("[data-gc-file]").forEach((el) => { el.checked = true; });
    $("modelGcList").dispatchEvent(new Event("change"));
  });
  $("modelGcDelete")?.addEventListener("click", async () => {
    const files = [...document.querySelectorAll("[data-gc-file]:checked")].map((el) => el.dataset.gcFile);
    if (!files.length) return;
    if (!(await appConfirm(t("gcConfirm", { count: String(files.length) }), { confirmLabel: t("gcDelete") }))) return;
    const btn = $("modelGcDelete");
    btn.disabled = true; btn.classList.add("btn-busy");
    try {
      const res = await api("/api/models/gc", { method: "POST", body: JSON.stringify({ files }) });
      toast(t("gcFreed", { gb: String(res.freedGb) }));
      openModelGcModal();
      api("/api/controller-info").then(renderControllerInfo).catch(() => {});
    } catch (err) {
      toast(err.message);
    } finally {
      btn.disabled = false; btn.classList.remove("btn-busy");
    }
  });
}

// ── Security panel: accounts, sessions, fleet token ─────────────────────────

export function refreshSecurity() {
  api("/api/auth/overview").then(renderSecurity).catch(() => {
    // A failure here means no session, which the 401 handler already redirects.
  });
}

function fmtWhen(ts) {
  return ts ? Dating.of(lang).dateTime(ts) : "—";
}

export function renderSecurity(sec) {
  const el = $("securityInfo");
  if (!el || !sec) return;
  $("authLogoutBtn").hidden = !sec.user;
  // No account means no board since 1.3.453: every page of a fresh controller
  // leads to /setup, so this panel never meets `enabled: false`. Should an
  // answer say it anyway, the panel draws nothing rather than a second
  // first-account form — /setup is the one place that makes it.
  if (!sec.enabled) {
    el.innerHTML = "";
    return;
  }
  const users = (sec.users || []).map((u) => {
    const role = u.role || "admin";
    const target = role === "admin" ? "viewer" : "admin";
    return `
    <div class="diagnostic-row">
      <span>${escapeHtml(u.username)}${u.username === sec.user ? " · " + escapeHtml(t("authYou")) : ""}
        <em class="auth-role ${role}">${escapeHtml(role === "viewer" ? t("authRoleViewer") : "admin")}</em></span>
      <strong>
        <button class="mini-btn" data-auth-role="${escapeHtml(u.username)}:${target}" title="${escapeHtml(t("authToggleRole"))}">${CaravanIcon.html("forward")} ${escapeHtml(target)}</button>
        <button class="mini-btn" data-auth-passwd="${escapeHtml(u.username)}">${escapeHtml(t("authSetPassword"))}</button>
        <button class="mini-btn danger" data-auth-del="${escapeHtml(u.username)}" aria-label="${escapeHtml(t("a11yDeleteUser"))}: ${escapeHtml(u.username)}">${CaravanIcon.html("close")}</button>
      </strong>
    </div>`;
  }).join("");
  const allSessions = sec.sessions || [];
  const sessions = allSessions.slice(0, 5).map((sess) => `
    <div class="diagnostic-row">
      <span>${escapeHtml(sess.username)} · ${escapeHtml(sess.ip || "?")}</span>
      <strong>${escapeHtml(fmtWhen(sess.lastSeen))}
        <button class="mini-btn danger" data-auth-revoke="${escapeHtml(sess.id)}" aria-label="${escapeHtml(t("a11yRevokeSession"))}: ${escapeHtml(sess.username)}">${CaravanIcon.html("close")}</button>
      </strong>
    </div>`).join("")
    + (allSessions.length > 5 ? `<p class="muted">+${allSessions.length - 5}</p>` : "");
  el.innerHTML = `
    <div class="llama-chip good"><span>${escapeHtml(t("authStatus"))}</span><strong>${escapeHtml(t("authOn"))} · ${escapeHtml(sec.user || "")}</strong></div>
    <h3 class="security-sub">${escapeHtml(t("authUsers"))}</h3>
    <div class="diagnostic-list">${users}</div>
    <form id="authAddForm" class="auth-form">
      <input id="authAddUser" placeholder="${escapeHtml(t("authUsername"))}" autocomplete="off" aria-label="${escapeHtml(t("a11yUsername"))}">
      <input id="authAddPass" type="password" placeholder="${escapeHtml(t("authPassword"))}" autocomplete="new-password" aria-label="${escapeHtml(t("a11yPassword"))}">
      <select id="authAddRole" aria-label="${escapeHtml(t("a11yNewUserRole"))}">
        <option value="admin">admin</option>
        <option value="viewer">${escapeHtml(t("authRoleViewer"))}</option>
      </select>
      <button type="submit">${escapeHtml(t("authAddUser"))}</button>
    </form>
    <h3 class="security-sub">${escapeHtml(t("authSessions"))}
      <button class="mini-btn" id="authRevokeOthers">${escapeHtml(t("authRevokeOthers"))}</button></h3>
    <div class="diagnostic-list">${sessions}</div>
    <h3 class="security-sub">${escapeHtml(t("authFleetToken"))}</h3>
    <p class="muted">${escapeHtml(t("authFleetTokenHint"))}</p>
    <div class="button-row">
      <button id="authShowToken" type="button">${escapeHtml(t("authShowToken"))}</button>
      <button id="authRegenToken" type="button" class="danger">${escapeHtml(t("authRegenToken"))}</button>
    </div>
    <p id="authTokenOut" class="muted"></p>
    ${sec.role === "admin" ? '<section id="agentAccessInfo" class="agent-access"></section>' : ""}`;
  AgentAccessPanel.mount($("agentAccessInfo"));

  $("authAddForm").addEventListener("submit", async (ev) => {
    ev.preventDefault();
    try {
      await api("/api/auth/users", { method: "POST", body: JSON.stringify({
        action: "create", username: $("authAddUser").value.trim(), password: $("authAddPass").value,
        role: $("authAddRole").value }) });
      toast(t("saved"));
      refreshSecurity();
    } catch (err) { toast(err.message); }
  });
  el.querySelectorAll("[data-auth-role]").forEach((b) => b.addEventListener("click", async () => {
    const [user, role] = b.dataset.authRole.split(":");
    try {
      await api("/api/auth/users", { method: "POST", body: JSON.stringify({
        action: "set-role", username: user, role }) });
      refreshSecurity();
    } catch (err) { toast(err.message); }
  }));
  el.querySelectorAll("[data-auth-del]").forEach((b) => b.addEventListener("click", async () => {
    try {
      await api("/api/auth/users", { method: "POST", body: JSON.stringify({
        action: "delete", username: b.dataset.authDel }) });
      refreshSecurity();
    } catch (err) { toast(err.message); }
  }));
  el.querySelectorAll("[data-auth-passwd]").forEach((b) => b.addEventListener("click", async () => {
    const pass = prompt(t("authNewPasswordPrompt", { user: b.dataset.authPasswd }));
    if (!pass) return;
    try {
      await api("/api/auth/users", { method: "POST", body: JSON.stringify({
        action: "set-password", username: b.dataset.authPasswd, password: pass }) });
      toast(t("saved"));
    } catch (err) { toast(err.message); }
  }));
  el.querySelectorAll("[data-auth-revoke]").forEach((b) => b.addEventListener("click", async () => {
    try {
      await api("/api/auth/sessions/revoke", { method: "POST", body: JSON.stringify({ id: b.dataset.authRevoke }) });
      refreshSecurity();
    } catch (err) { toast(err.message); }
  }));
  $("authRevokeOthers")?.addEventListener("click", async () => {
    try {
      await api("/api/auth/sessions/revoke", { method: "POST", body: JSON.stringify({ others: true }) });
      refreshSecurity();
    } catch (err) { toast(err.message); }
  });
  $("authShowToken").addEventListener("click", async () => {
    const res = await api("/api/auth/fleet-token", { method: "POST", body: JSON.stringify({}) });
    $("authTokenOut").innerHTML = `<code class="auth-token">${escapeHtml(res.fleetToken)}</code>`;
  });
  $("authRegenToken").addEventListener("click", async () => {
    if (!(await appConfirm(t("authRegenConfirm"), { confirmLabel: t("authRegenToken") }))) return;
    const res = await api("/api/auth/fleet-token", { method: "POST", body: JSON.stringify({ regenerate: true }) });
    $("authTokenOut").innerHTML = `<code class="auth-token">${escapeHtml(res.fleetToken)}</code> · ${escapeHtml(t("authRegenDone"))}`;
  });
}

// The Controller card: what this host runs (admin/proxy services, cells),
// app git and models-disk headroom.
export function renderControllerInfo(info) {
  const el = $("controllerInfo");
  if (!el || !info) return;
  // Container mode: there is no user systemd to repair — the button would
  // only ever answer with a 400.
  if (info.container) $("repairUserServiceBtn")?.closest(".button-with-tip")?.remove();
  const chips = [];
  for (const svc of info.services || []) {
    const activeTxt = svc.ok ? `${svc.active || "?"} / ${svc.sub || "?"}` : "n/a";
    const good = svc.active === "active";
    const since = svc.since ? ` · ${svc.since.replace(/^\w+ /, "")}` : "";
    chips.push(`<div class="llama-chip ${good ? "good" : "warn"}"><span>${escapeHtml(svc.unit || "")}</span><strong>${escapeHtml(activeTxt)}${svc.pid && svc.pid !== "0" ? ` · PID ${escapeHtml(svc.pid)}` : ""}${escapeHtml(since)}</strong></div>`);
  }
  const git = info.projectGit || {};
  chips.push(`<div class="llama-chip ${git.dirtyCount ? "warn" : "good"}"><span>${t("ctrlAppGit")}</span><strong>${escapeHtml(git.baked ? t("gitBaked") : (git.branch || "n/a"))}${git.head ? " @ " + escapeHtml(git.head) : ""}${git.dirtyCount ? ` +${git.dirtyCount}` : ""}</strong></div>`);
  const disk = info.disk || {};
  if (disk.error) {
    chips.push(`<div class="llama-chip warn"><span>${t("ctrlDisk")}</span><strong>${escapeHtml(disk.path || "")}: ${escapeHtml(disk.error)}</strong></div>`);
  } else if (disk.totalGb != null) {
    const low = (disk.freeGb || 0) < 50;
    chips.push(`<div class="llama-chip ${low ? "warn" : "good"}"><span>${t("ctrlDisk")}</span><strong>${disk.freeGb} GB ${t("ctrlDiskFree")} / ${disk.totalGb} GB</strong></div>`);
  }
  const models = info.models || {};
  if (models.count != null) {
    chips.push(`<div class="llama-chip"><span>${t("ctrlModels")}</span><strong>${models.count} · ${models.totalGb || 0} GB</strong></div>`);
  }
  el.innerHTML = chips.join("");
}
// ── HuggingFace Browser moved to /hf (static/js/hf-page.js) ─────────────────


// ── GPU driver: two versions, one button, and a watchdog that stays quiet ────
// The card shows RUNNING and INSTALLED separately on purpose: after an install
// they differ until the machine reboots, and one number would say "updated"
// where the truth is "will be updated". The reboot itself stays the operator's
// — it drops every cell on the host.
export async function loadDriverPanel() {
  const el = $("driverSummary");
  if (!el) return;
  let info;
  try {
    info = await api("/api/gpu-driver");
  } catch (err) {
    el.textContent = err.message;
    return;
  }
  _driverInfo = info;
  const installed = info.installed || null;
  const newest = info.newest || null;
  const chip = (label, value, kind = "") =>
    `<div class="llama-chip ${kind}"><span>${escapeHtml(label)}</span><strong>${escapeHtml(value)}</strong></div>`;
  el.innerHTML = [
    // An empty number with a reason is the "installed, kernel still old"
    // state, and the reason is shown instead of a dash: a dash would read as
    // "no driver".
    chip(t("driverRunning"), info.running || info.runningError || "n/a", info.running ? "good" : "warn"),
    chip(t("driverInstalled"), installed ? `${installed.package} ${installed.version}` : "n/a"),
    chip(t("driverNewest"), newest ? `${newest.package} ${newest.version}` : "n/a",
         info.updateAvailable ? "warn" : "good"),
    // Two reasons, two badges. They used to be indistinguishable: on a host
    // where the running and installed versions already matched, the single
    // badge still insisted the kernel had yet to switch to the new driver.
    info.rebootForDriver ? chip(t("driverReboot"), t("driverRebootValue"), "warn") : "",
    info.rebootPending
      ? chip(t("driverRebootOs"),
             (info.rebootPendingPackages || []).length
               // The package list comes from the OS itself; it's what
               // explains that the reboot isn't about us.
               ? `${t("driverRebootOsValue")}: ${(info.rebootPendingPackages || []).join(", ")}`
               : t("driverRebootOsValue"),
             "warn")
      : "",
    info.auto?.lastCheckAt
      ? chip(t("driverLastCheck"), Dating.of(lang).dateTime(info.auto.lastCheckAt)) : "",
  ].filter(Boolean).join("");
  const btn = $("driverUpdateBtn");
  if (btn) {
    btn.disabled = !info.updateAvailable;
    btn.title = info.updateAvailable && newest
      ? t("driverUpdateTip", { package: newest.package, version: newest.version })
      : t("driverUpToDateTip");
  }
  const check = $("driverAutoCheck"), install = $("driverAutoInstall");
  if (check) check.checked = !!info.auto?.check;
  if (install) install.checked = !!info.auto?.install;
}

let _driverInfo = null;

export async function saveDriverAuto() {
  const body = { check: !!$("driverAutoCheck")?.checked, install: !!$("driverAutoInstall")?.checked };
  try {
    await api("/api/gpu-driver/auto", { method: "POST", body });
    await loadDriverPanel();
  } catch (err) { toast(err.message); }
}

// The install itself is confirmed: it replaces the kernel module the cards are
// running on, and the machine keeps the old one until a reboot.
export function openDriverUpdateModal() {
  const newest = _driverInfo?.newest;
  if (!newest) return;
  $("confirmTitle").textContent = t("driverUpdateTitle");
  $("confirmText").textContent = t("driverUpdateText", { package: newest.package, version: newest.version });
  $("confirmMeta").hidden = false;
  $("confirmMeta").innerHTML = [
    [t("driverRunning"), _driverInfo.running || "?"],
    [t("driverInstalled"), _driverInfo.installed
      ? `${_driverInfo.installed.package} ${_driverInfo.installed.version}` : "n/a"],
    [t("driverNewest"), `${newest.package} ${newest.version}`],
  ].map(([label, value]) => `
    <div><span>${escapeHtml(label)}</span><strong>${escapeHtml(String(value))}</strong></div>
  `).join("");
  // What happens between installing and rebooting is said BEFORE the
  // install: new libraries will meet the old kernel module, and starting a
  // cell won't be possible until the machine reboots. Learning this
  // afterward means learning it at the moment a cell has already failed to
  // come up.
  $("confirmText").textContent += " " + t("driverUpdateWarn");
  $("confirmPath").textContent = `apt-get install -y ${newest.package}`;
  $("confirmDelete").textContent = t("driverUpdate");
  $("confirmDelete").classList.add("danger");
  ui.pendingConfirm = async () => {
    closeConfirmModal();
    const log = $("driverUpdateLog");
    if (log) log.textContent = t("driverUpdateStarting");
    try {
      await api("/api/gpu-driver/update", { method: "POST", body: { package: newest.package } });
      pollDriverUpdate();
    } catch (err) {
      if (log) log.textContent = err.message;
      toast(err.message);
    }
  };
  $("confirmOverlay").hidden = false;
}

let _driverPollTimer = 0;
export async function pollDriverUpdate() {
  clearTimeout(_driverPollTimer);
  let job;
  try {
    // The install runs on the controller's machine, by its scout (scout 2.24+).
    job = await api("/api/gpu-driver/update-status");
  } catch (err) {
    toast(err.message);
    return;
  }
  const el = $("driverUpdateLog");
  // No scout, or it did not answer: its words, not a log of "..." that never moves.
  if (job.ok === false) {
    if (el) el.textContent = job.error || "";
    return;
  }
  if (el) {
    el.textContent = (job.lines || []).join("\n") || "...";
    el.scrollTop = el.scrollHeight;
  }
  if (job.running) {
    _driverPollTimer = setTimeout(pollDriverUpdate, 2000);
    return;
  }
  if (job.done && job.rc === 0) {
    toast(t("driverUpdateDone"));
    loadDriverPanel();
  } else if (job.done) {
    toast(job.error || `driver update failed (rc=${job.rc})`);
  }
}

// ── vLLM runner: pip-versioned, so PyPI is the archive — a machine's scout
//    lists the small version history of its venv and installs any pin in a
//    job of its own. The controller keeps no venv: its machine's vLLM cells
//    run through that machine's scout like any other's. Since vLLM is a
//    package (#229) this block is the venv of before's alone: a machine that
//    holds a version of the package says what its assemblies start on and
//    sends to /engines, where its versions change — the update job here
//    refuses there (the scout's vllm.rs); a machine on its venv of before
//    keeps the block, with the way to the package under it. ──────────────────
let _vllmPollTimer = null;

export async function loadVllmPanel() {
  const el = $("vllmSummary");
  if (!el) return;
  // The machine shown is the picker's own value — "" before the first answer,
  // and then the controller asks about its own machine.
  const picked = $("vllmHost")?.value || "";
  let info;
  try {
    info = await api(`/api/fleet/vllm?hostId=${encodeURIComponent(picked)}`);
  } catch (err) {
    el.textContent = err.message;
    return;
  }
  renderVllmMachines(info);
  if (info.ok === false) {
    el.innerHTML = `<p class="llama-builds-empty">${escapeHtml(info.error || "")}</p>`;
    return;
  }
  const machine = (info.machines || []).find((mc) => mc.id === info.hostId) || { id: info.hostId, name: info.hostId };
  const open = `<a href="${escapeHtml(EngineGroups.href("engines", "vllm"))}" data-t="system-vllm-engines">${escapeHtml(t("vllmPackageOpen"))}</a>`;
  const pkg = PackageStanding.read(info.package);
  if (pkg) {
    el.innerHTML = `<p class="llama-builds-empty" data-t="system-vllm-package" data-t-state="${escapeHtml(pkg.state)}">`
      + `${escapeHtml(pkg.words(t))} ${escapeHtml(t("vllmPackageEngines"))} ${open}</p>`;
    return;
  }
  const cur = info.version || "";
  const rows = (info.history || []).filter((r) => r.version !== cur);
  const curRow = info.installed
    ? `<div class="llama-build-row"><span class="llama-build-ver">vllm ${escapeHtml(cur)}</span>
         <span class="llama-build-meta">${escapeHtml(info.venv || "")}</span>
         <button type="button" class="llama-build-restore" data-vllm-update="">${escapeHtml(t("vllmUpdateLatest"))}</button></div>`
    : `<p class="llama-builds-empty">${escapeHtml(t("vllmNotInstalled").replace("{v}", info.pinnedDefault || ""))}</p>`;
  const move = info.installed
    ? `<p class="llama-builds-empty" data-t="system-vllm-move">${escapeHtml(t("vllmPackageMove", { v: info.pinnedDefault || "" }))} ${open}</p>` : "";
  el.innerHTML = curRow + rows.map((r) => `
    <div class="llama-build-row">
      <span class="llama-build-ver">vllm ${escapeHtml(r.version)}</span>
      <span class="llama-build-meta">${escapeHtml(r.seenAt ? Dating.of(lang).dateTime(r.seenAt) : "")}</span>
      <button type="button" class="llama-build-restore" data-vllm-update="${escapeHtml(r.version)}">${escapeHtml(t("restoreBuild"))}</button>
    </div>`).join("") + move;
  el.querySelectorAll("[data-vllm-update]").forEach((btn) => {
    btn.addEventListener("click", () => openVllmUpdateModal(btn.getAttribute("data-vllm-update") || "", cur, machine));
  });
}

// The machines to choose from: each keeps its own vLLM in its own venv.
function renderVllmMachines(info) {
  const sel = $("vllmHost");
  if (!sel) return;
  const machines = info.machines || [];
  sel.innerHTML = machines.map((mc) => `<option value="${escapeHtml(mc.id)}"${mc.id === info.hostId ? " selected" : ""}>`
    + `${escapeHtml(mc.name || mc.id)}${mc.online ? "" : ` · ${escapeHtml(t("vllmOffline"))}`}</option>`).join("");
  sel.value = info.hostId || "";
  if (sel.parentElement) sel.parentElement.hidden = !machines.length;   // the label with it
  sel.disabled = machines.length < 2;
  if (!sel.dataset.bound) {
    sel.dataset.bound = "1";
    sel.addEventListener("change", () => loadVllmPanel());
  }
}

function openVllmUpdateModal(version, currentVersion, machine) {
  $("confirmTitle").textContent = t("vllmUpdateTitle");
  $("confirmText").textContent = t("vllmUpdateText");
  $("confirmMeta").hidden = false;
  $("confirmMeta").innerHTML = [
    [t("vllmMachine"), machine.name || machine.id],
    [t("restoreFrom"), `vllm ${currentVersion || "?"}`],
    [t("restoreTo"), version ? `vllm ${version}` : t("vllmUpdateLatest")],
  ].map(([label, value]) => `
    <div><span>${escapeHtml(label)}</span><strong>${escapeHtml(String(value))}</strong></div>
  `).join("");
  $("confirmPath").textContent = version ? `pip install vllm==${version}` : "pip install --upgrade vllm";
  $("confirmDelete").textContent = version ? t("restoreBuild") : t("vllmUpdateLatest");
  $("confirmDelete").classList.add("danger");
  ui.pendingConfirm = async () => {
    closeConfirmModal();
    const log = $("llamaUpdateLog");
    if (log) log.textContent = version ? `pip install vllm==${version}...` : "pip install --upgrade vllm...";
    try {
      await api("/api/fleet/vllm/update", { method: "POST", body: JSON.stringify({ hostId: machine.id, version }) });
      pollVllmUpdate(machine.id);
    } catch (err) {
      if (log) log.textContent = err.message;
      toast(err.message);
    }
  };
  $("confirmOverlay").hidden = false;
}

// The install job on that machine, into the section's log, until it ends.
export async function pollVllmUpdate(hostId) {
  clearTimeout(_vllmPollTimer);
  let job;
  try {
    job = await api(`/api/fleet/vllm/update-status?hostId=${encodeURIComponent(hostId)}`);
  } catch (err) {
    toast(err.message);
    return;
  }
  const el = $("llamaUpdateLog");
  if (job.ok === false) {
    if (el) el.textContent = job.error || "";
    return;
  }
  if (el) {
    el.textContent = (job.lines || []).join("\n") || "...";
    el.scrollTop = el.scrollHeight;
  }
  if (job.running) {
    _vllmPollTimer = setTimeout(() => pollVllmUpdate(hostId), 2000);
    return;
  }
  if (job.done && job.rc === 0) {
    toast(t("vllmInstallDone"));
    loadVllmPanel();
  } else if (job.done) {
    toast(job.error || `vLLM install failed (rc=${job.rc})`);
  }
}

// The board's crash-watchdog banner (suspect-banner.js) opens it: one
// confirmation that says what will happen (from → to, cells keep running) and
// what the escape hatches are if the restored build misbehaves too. `host` —
// the machine with a scout ({hostId, name, version}) whose build it is: its
// scout restores the build, and the escape hatches are that machine's. A
// restore always names its machine: the controller keeps no llama.cpp of its
// own since #428. The window goes with the banner (#431).
export function openRestoreBuildModal(buildId, buildMeta, host) {
  const fmtVer = (v) => String(v || "").replace("version: ", "b").split("\n")[0];
  const currentVer = fmtVer(host.version) || "?";
  const targetVer = fmtVer(buildMeta?.version || buildMeta?.commit || buildId);
  $("confirmTitle").textContent = t("restoreBuildTitle");
  $("confirmText").textContent = `${t("restoreBuildText")} ${t("restoreBuildRecoveryHost")}`;
  $("confirmMeta").hidden = false;
  $("confirmMeta").innerHTML = [
    [t("restoreFrom"), `${currentVer} · ${host.name || host.hostId}`],
    [t("restoreTo"), targetVer],
  ].map(([label, value]) => `
    <div><span>${escapeHtml(label)}</span><strong>${escapeHtml(String(value))}</strong></div>
  `).join("");
  $("confirmPath").textContent = buildId;
  $("confirmDelete").textContent = t("restoreBuild");
  $("confirmDelete").classList.add("danger");
  ui.pendingConfirm = async () => {
    closeConfirmModal();
    // The machine's scout runs it as its update job: the card's "building…"
    // chip follows it, and the next report says which build runs.
    try {
      await api("/api/fleet/llama-restore", { method: "POST", body: JSON.stringify({ hostId: host.hostId, id: buildId }) });
      toast(t("llamaSuspectRestoring"));
    } catch (err) {
      toast(err.message);
    }
  };
  $("confirmOverlay").hidden = false;
}

export function renderProjectGitBranch() {
  const el = $("projectGitBranch");
  if (!el) return;
  const git = state.projectGit || {};
  el.dataset.fromState = "1";
  const branch = git.branch || "n/a";
  const dirty = Number(git.dirtyCount || 0);
  // What the build is besides its version: an image's commit (an image has no checkout; the commit /healthz names), or a checkout's branch
  // and its dirty files.
  const build = git.baked ? (git.head || "n/a") : `git: ${branch}${dirty ? ` +${dirty}` : ""}`;
  const about = git.baked ? t("gitBakedTitle", { head: git.head || "n/a" })
    : git.ok === false ? `Project git branch unavailable: ${git.error || "unknown error"}`
    : `Project branch ${branch}${git.head ? ` @ ${git.head}` : ""}${dirty ? `, ${dirty} dirty file${dirty === 1 ? "" : "s"}` : ""}`;
  // The chip says the version whole and the build in its hover (issue #89: in a full bar a machine's page cut "v2.1.7 · b460eaa3" to
  // "v2.1.7 · b460eaa…" and wrapped the brand onto two lines). The version changes with every delivery, so it names the build by itself.
  // With no version known, the chip says the build.
  const version = state.appVersion ? `v${state.appVersion}` : "";
  el.textContent = version || build;
  el.title = version ? `${version} · ${build}\n${about}` : about;
  el.classList.toggle("dirty", !git.baked && dirty > 0);
}

export function renderKnownProblems() {
  const diagnostics = state.diagnostics || {};
  const checks = diagnostics.checks || [];
  const row = (check) => `
    <div class="diagnostic-row ${escapeHtml(check.kind || "")}">
      <span>${escapeHtml(check.title || "")}</span>
      <strong>${escapeHtml(check.detail || "")}</strong>
    </div>
  `;
  // The single-server unit is legacy: when it is intentionally off (cells do
  // the serving) its checks and the PID-0 how-to collapse into a details
  // block instead of shouting red at every visitor.
  const isLegacy = (c) => /legacy/i.test(c.title || "");
  const mainRows = checks.filter((c) => !isLegacy(c)).map(row).join("");
  const legacyRows = checks.filter(isLegacy).map(row).join("");
  const legacyArticle = `
    <article class="problem-item">
      <h3>${escapeHtml(t("problemUserBusTitle"))}</h3>
      <p>${escapeHtml(t("problemUserBusCause"))}</p>
      <p>${escapeHtml(t("problemUserBusFix"))}</p>
    </article>
    <div class="diagnostic-list">${legacyRows}</div>
  `;
  const legacyBlock = diagnostics.legacyActive
    ? legacyArticle
    : `<details class="legacy-details">
         <summary>${escapeHtml(t("legacyProblems"))}</summary>
         ${legacyArticle}
       </details>`;
  // All green → just the checks; the how-to prose appears only when a check
  // is actually red/amber (the old always-on advice read as "known problems"
  // even on a perfectly healthy install).
  const unhealthy = checks.some((c) => !isLegacy(c) && (c.kind === "bad" || c.kind === "warn"));
  const advice = unhealthy
    ? `<p>${escapeHtml(diagnostics.summary || "")}</p><p>${escapeHtml(diagnostics.fix || "")}</p>`
    : "";
  const kpEl = $("knownProblems");
  if (!kpEl) return;
  kpEl.innerHTML = `
    <article class="problem-item">
      <div class="diagnostic-list">${mainRows}</div>
      ${advice}
    </article>
    ${legacyBlock}
  `;
}

export function openRepairUserServiceModal() {
  $("confirmTitle").textContent = t("repairUserServiceTitle");
  $("confirmText").textContent = t("repairUserServiceText");
  const meta = [
    [t("service"), state.paths?.service || "llamacpp-current.service"],
    [t("pid"), state.service?.MainPID || "n/a"],
    [t("actionLabel"), t("repairUserService")],
  ];
  $("confirmMeta").hidden = false;
  $("confirmMeta").innerHTML = meta.map(([label, value]) => `
    <div><span>${escapeHtml(label)}</span><strong>${escapeHtml(String(value))}</strong></div>
  `).join("");
  $("confirmPath").textContent = state.paths?.service || "llamacpp-current.service";
  $("confirmDelete").textContent = t("repairUserService");
  $("confirmDelete").classList.add("danger");
  ui.pendingConfirm = async () => {
    closeConfirmModal();
    const data = await api("/api/repair/user-service", { method: "POST", body: JSON.stringify({}) });
    setState(data.state);
    renderSystemSections();
    toast(t("repairComplete"));
  };
  $("confirmOverlay").hidden = false;
}


