// Security → agent accounts. The controller supplies the action and target field table.

import { appConfirm } from "./dialogs.js";
import { EngineGroups } from "./engine-groups.js";
import { lang, t } from "./i18n.js";
import { Dating } from "./i18n-data.js";
import { api, copyText, escapeHtml, isConflict } from "./utils.js";

// The stores an account may download models to (#364): the right `models.download` is granted per store, so the editor shows which
// stores it holds and lets the operator change them. The stores offered are the controller's own `resources.stores` — the list it
// checks a grant's `storeId` against — never a second list of the page. Rules without state, kept apart so the pins hold them.
export class StoreGrants {
  static ACTION = "models.download";

  /** The store IDs the account's grants allow, in the grants' order. */
  static allowed(grants) {
    return (grants || []).filter((grant) => grant.action === this.ACTION).map((grant) => grant.target?.storeId)
      .filter((id) => typeof id === "string");
  }

  /** One row a store: every store the controller names, then a granted ID it does not name (`known: false`), so a grant is never hidden. */
  static rows(stores, grants) {
    const allowed = this.allowed(grants);
    const known = (Array.isArray(stores) ? stores : []).map((store) => ({
      id: store.id, label: store.name ? `${store.name} (${store.id})` : store.id, checked: allowed.includes(store.id), known: true,
    }));
    const strangers = allowed.filter((id) => !known.some((row) => row.id === id))
      .map((id) => ({ id, label: id, checked: true, known: false }));
    return [...known, ...strangers];
  }

  /**
   * What the block says. `unread`: the controller's answer has no `resources.stores` — nothing can be offered, which is not "no
   * store". `none-known`: it names no store. `none-allowed`: no store is allowed, so the agent cannot download. `allowed`: some are.
   */
  static state(stores, grants) {
    if (!Array.isArray(stores)) return "unread";
    if (this.allowed(grants).length) return "allowed";
    return stores.length ? "none-allowed" : "none-known";
  }

  /** The account's grants with `models.download` held on exactly `ids`; every other grant stays as it was, in its place. */
  static replaced(grants, ids) {
    return [...(grants || []).filter((grant) => grant.action !== this.ACTION),
      ...ids.map((storeId) => ({ action: this.ACTION, target: { storeId } }))];
  }
}

export class AgentAccessPanel {
  static #panels = new WeakMap();
  static #accountsUrl = "/api/auth/agents";
  static #auditUrl = "/api/auth/agent-audit";
  static #actions = {
    "catalog.read": "agentActCatalog", "params.read": "agentActParams",
    "aliases.write": "agentActAliases", "sets.write": "agentActSets",
    "drafts.prepare": "agentActDraft", "assemblies.start": "agentActStart", "assemblies.startAssigned": "agentActStartAssigned",
    "assemblies.stop": "agentActStop", "assemblies.restart": "agentActRestart",
    // No grant names engines.install since #715: its word stays for the journal's old events, which are history.
    "engines.install": "agentActInstall", "models.download": "agentActDownload",
    // The operator's list of weight endings (#722): one list for the whole caravan, so the right names no resource.
    "weightEndings.write": "agentActWeightEndings",
    // Custom launch & versioned adapters on engine IDs (#719): caravan-wide grants; agents cannot self-review.
    "engine_ids.write": "agentActEngineIdsWrite",
    "engine_ids.review": "agentActEngineIdsReview",
    // The engine IDs a model is marked for (#720): one set of marks for the whole caravan, so the right names no resource.
    "model_fits.write": "agentActModelFitsWrite",
    "create": "agentAdd", "issue": "agentIssue", "rotate": "agentRotate", "revoke": "agentRevoke", "set-grants": "agentGrantsChanged",
  };
  static #fields = {
    hostId: "agentHostId", engineId: "agentEngineId", modelId: "agentModelId", groupId: "agentGroupId",
    cellId: "agentCellId", gpuUuids: "agentGpuUuids", storeId: "agentStoreId", agentId: "agentAccountId",
    aliasId: "agentAliasId", setId: "agentSetId",
  };
  static #tokenStates = {
    active: "agentTokenActive", expired: "agentTokenExpired", revoked: "agentTokenRevoked", unissued: "agentTokenUnissued",
  };
  static #results = {
    ok: "saved", allowed: "agentAllowed", denied: "agentDenied", refused: "agentDenied", conflict: "agentRevisionConflict", failed: "failed",
    looked: "agentLooked",
  };

  static mount(root) {
    if (!root) return;
    const panel = new AgentAccessPanel(root);
    this.#panels.set(root, panel);
    void panel.load();
  }

  static hideToken(root) {
    this.#panels.get(root)?.dismissToken();
  }

  constructor(root) {
    this.root = root;
    this.accounts = [];
    this.actions = [];
    this.resources = {};
    this.selected = "";
    this.secret = "";
    this.busy = false;
    this.auditReading = 0;
    root.addEventListener("change", (event) => this.changed(event.target));
    root.addEventListener("input", (event) => {
      if (event.target.name === "hostId") this.paintGpus();
    });
    root.addEventListener("click", (event) => {
      const button = event.target.closest("[data-agent-click]");
      if (button && !this.busy) void this.clicked(button);
    });
    root.addEventListener("submit", (event) => {
      const form = event.target;
      if (!form.dataset.agentForm) return;
      event.preventDefault();
      if (!this.busy) void this.submitted(form);
    });
  }

  account() {
    return this.accounts.find((account) => account.id === this.selected);
  }

  static actionLabel(action) {
    const word = this.#actions[action];
    return word ? t(word) : action;
  }

  static fieldLabel(field) {
    const word = this.#fields[field];
    return word ? t(word) : field;
  }

  static targetLabel(target) {
    return Object.entries(target || {}).map(([field, value]) =>
      `${this.fieldLabel(field)} · ${Array.isArray(value) ? value.join(", ") || "CPU" : value}`).join(" · ");
  }

  static grantLabel(grant) {
    return `${this.actionLabel(grant.action)} · ${this.targetLabel(grant.target)}`;
  }

  static when(epoch) {
    return typeof epoch === "number" ? Dating.of(lang).dateTime(epoch) : "—";
  }

  static expiryInput() {
    const soon = new Date(Date.now() + 86_400_000);
    return new Date(soon.getTime() - soon.getTimezoneOffset() * 60_000).toISOString().slice(0, 16);
  }

  status(message) {
    const node = this.root.querySelector("[data-agent-message]");
    if (node) node.textContent = message;
  }

  async load() {
    this.root.innerHTML = `<h3 class="security-sub">${escapeHtml(t("agentAccounts"))}</h3>
      <p class="muted" role="status" data-agent-message>${escapeHtml(t("loading"))}</p>`;
    try {
      const answer = await api(AgentAccessPanel.#accountsUrl);
      if (!this.root.isConnected) return;
      this.accounts = answer.accounts;
      this.actions = answer.actions;
      this.resources = answer.resources;
      this.selected = this.account()?.id ?? this.accounts[0]?.id ?? "";
      this.paint();
      void this.audit();
    } catch (error) {
      this.status(error.message);
    }
  }

  paint() {
    const current = this.account();
    const options = this.accounts.map((row) =>
      `<option value="${escapeHtml(row.id)}"${row.id === this.selected ? " selected" : ""}>${escapeHtml(row.name)}</option>`).join("");
    this.root.innerHTML = `<h3 class="security-sub">${escapeHtml(t("agentAccounts"))}</h3>
      <p data-agent-message role="status" class="agent-access-message"></p>
      <fieldset class="agent-access-controls" data-agent-controls${this.busy ? " disabled" : ""}>
        <form class="auth-form" data-agent-form="create">
          <label>${escapeHtml(t("agentName"))}<input name="name" required maxlength="64" autocomplete="off"></label>
          <button type="submit">${escapeHtml(t("agentAdd"))}</button>
        </form>
        ${current ? `<label class="auth-form">${escapeHtml(t("agentAccount"))}
          <select data-agent-account>${options}</select></label>${this.accountHtml(current)}` : ""}
      </fieldset>`;
    this.paintFields();
    this.paintToken();
  }

  accountHtml(account) {
    const words = AgentAccessPanel.#tokenStates[account.tokenState];
    const hasToken = account.tokenState === "active" || account.tokenState === "expired";
    const grants = account.grants.map((grant, index) =>
      `<li><span>${escapeHtml(AgentAccessPanel.grantLabel(grant))}</span>
        <button type="button" class="mini-btn danger" data-agent-click="remove-grant" data-index="${index}"
          aria-label="${escapeHtml(t("agentRemoveGrant"))} · ${escapeHtml(AgentAccessPanel.grantLabel(grant))}">${escapeHtml(t("agentRemoveGrant"))}</button></li>`).join("");
    const actions = this.actions.map((action) =>
      `<option value="${escapeHtml(action.id)}">${escapeHtml(AgentAccessPanel.actionLabel(action.id))}</option>`).join("");
    return `<p class="agent-account-status">
        <span>${escapeHtml(t(words))}</span>
        ${account.expiresAt === null ? "" : `<span>${escapeHtml(t("agentExpires"))} · ${escapeHtml(AgentAccessPanel.when(account.expiresAt))}</span>`}
        <code title="${escapeHtml(t("agentAccountId"))}">${escapeHtml(account.id)}</code>
      </p>
      <form class="auth-form" data-agent-form="issue">
        <label>${escapeHtml(t("agentExpires"))}<input type="datetime-local" name="expires" required value="${AgentAccessPanel.expiryInput()}"></label>
        <button type="submit">${escapeHtml(t(hasToken ? "agentRotate" : "agentIssue"))}</button>
        ${hasToken ? `<button type="button" class="danger" data-agent-click="revoke">${escapeHtml(t("agentRevoke"))}</button>` : ""}
      </form>
      <div data-agent-token></div>
      <h4 class="security-sub">${escapeHtml(t("agentGrants"))}</h4>
      ${grants ? `<ul class="agent-grants">${grants}</ul>` : `<p class="muted">${escapeHtml(t("agentNoGrants"))}</p>`}
      ${this.storesHtml(account)}
      <form class="auth-form agent-grant-form" data-agent-form="grant">
        <label>${escapeHtml(t("actionLabel"))}<select name="action" data-agent-action>${actions}</select></label>
        <div class="agent-grant-fields" data-agent-fields></div>
        <button type="submit">${escapeHtml(t("agentAddGrant"))}</button>
      </form>
      <h4 class="security-sub">${escapeHtml(t("agentAudit"))}</h4>
      <form class="auth-form" data-agent-form="audit">
        <label>${escapeHtml(t("agentOperationId"))}<input name="operationId" autocomplete="off"></label>
        <button type="submit">${escapeHtml(t("agentAuditFind"))}</button>
      </form>
      <div data-agent-audit role="status"></div>`;
  }

  static #storeWords = { unread: "agentStoresUnread", "none-known": "agentStoresNoneKnown", "none-allowed": "agentStoresNoneAllowed" };

  /** The stores the account may download models to: a box a store, and the state in words. */
  storesHtml(account) {
    const stores = this.resources?.stores;
    const state = StoreGrants.state(stores, account.grants);
    const rows = StoreGrants.rows(stores, account.grants);
    const boxes = rows.map((row) => `<label class="agent-store"><input type="checkbox" data-agent-store data-t="agent-store"
        data-t-id="${escapeHtml(row.id)}" value="${escapeHtml(row.id)}"${row.checked ? " checked" : ""}>
        ${escapeHtml(row.label)}${row.known ? "" : ` — ${escapeHtml(t("agentStoreUnknown"))}`}</label>`).join("");
    const words = state === "allowed"
      ? t("agentStoresAllowed", { list: rows.filter((row) => row.checked).map((row) => row.label).join(", ") })
      : t(AgentAccessPanel.#storeWords[state]);
    return `<fieldset class="agent-stores" data-t="agent-stores" data-t-state="${state}">
        <legend>${escapeHtml(t("agentStores"))}</legend>${boxes}
        <p class="muted" data-agent-stores-said>${escapeHtml(words)}</p>
      </fieldset>`;
  }

  /** The boxes as they stand now go to the controller as the account's whole `models.download` grants. */
  async storesPicked(ids) {
    const account = this.account();
    if (!account || this.busy) return;
    await this.setGrants(account, StoreGrants.replaced(account.grants, ids));
  }

  list(field, entries) {
    if (!entries?.length) return "";
    return `<datalist id="agent-${field}-choices">${entries.map(({ id, label }) =>
      `<option value="${escapeHtml(id)}" label="${escapeHtml(label || id)}"></option>`).join("")}</datalist>`;
  }

  entries(field) {
    if (field === "hostId") return (this.resources.hosts || []).map((row) => ({ id: row.id, label: row.name }));
    if (field === "engineId") return (this.resources.engines || []).map((row) => ({ id: row.id, label: EngineGroups.label(row) }));
    if (field === "groupId") return (this.resources.groups || []).map((row) => ({
      id: row.id, label: row.label || (row.labelKey ? t(row.labelKey) : row.id),
    }));
    if (field === "storeId") return (this.resources.stores || []).map((row) => ({ id: row.id, label: row.name || row.id }));
    return [];
  }

  paintGpus() {
    const field = this.root.querySelector("[data-agent-gpu-choices]");
    if (!field) return;
    const id = this.root.querySelector('[name="hostId"]')?.value.trim();
    const host = (this.resources.hosts || []).find((row) => row.id === id);
    field.innerHTML = this.list("gpuUuids", (host?.gpus || []).map((row) => ({ id: row.id, label: row.name })));
  }

  paintFields() {
    const fields = this.root.querySelector("[data-agent-fields]");
    if (!fields) return;
    const action = this.root.querySelector("[data-agent-action]")?.value;
    const schema = this.actions.find((choice) => choice.id === action);
    fields.innerHTML = (schema?.fields || []).map((field) => {
      const label = escapeHtml(AgentAccessPanel.fieldLabel(field));
      if (field === "gpuUuids") {
        return `<label>${escapeHtml(t("agentPlacement"))}<select name="placement" data-agent-placement>
          <option value="gpu">GPU</option><option value="cpu">CPU</option></select></label>
          <label>${label}<input name="gpuUuids" list="agent-gpuUuids-choices" required placeholder="GPU-…"></label>
          <span data-agent-gpu-choices></span>`;
      }
      const list = this.list(field, this.entries(field));
      return `<label>${label}<input name="${escapeHtml(field)}" ${list ? `list="agent-${field}-choices"` : ""}
        required maxlength="512" autocomplete="off"></label>${list}`;
    }).join("");
    this.paintGpus();
  }

  paintToken() {
    const holder = this.root.querySelector("[data-agent-token]");
    if (!holder) return;
    holder.innerHTML = this.secret ? `<div class="agent-token-box">
      <p>${escapeHtml(t("agentTokenOnce"))}</p>
      <code class="auth-token">${escapeHtml(this.secret)}</code>
      <div class="button-row"><button type="button" data-agent-click="copy">${escapeHtml(t("agentTokenCopy"))}</button>
      <button type="button" data-agent-click="dismiss">${escapeHtml(t("close"))}</button></div>
    </div>` : "";
  }

  dismissToken() {
    this.secret = "";
    this.paintToken();
  }

  changed(input) {
    if (input.matches("[data-agent-account]")) {
      this.selected = input.value;
      this.secret = "";
      this.paint();
      void this.audit();
    }
    if (input.matches("[data-agent-action]")) this.paintFields();
    if (input.matches("[data-agent-store]")) {
      const picked = [...this.root.querySelectorAll("[data-agent-store]")].filter((box) => box.checked).map((box) => box.value);
      void this.storesPicked(picked);
    }
    if (input.matches("[data-agent-placement]")) {
      const gpus = input.form.elements.namedItem("gpuUuids");
      gpus.disabled = input.value === "cpu";
      gpus.required = !gpus.disabled;
    }
  }

  async save(body) {
    if (this.busy || !this.root.isConnected) return;
    this.busy = true;
    this.root.querySelector("[data-agent-controls]").disabled = true;
    this.status("");
    try {
      const result = await api(AgentAccessPanel.#accountsUrl, { method: "POST", body });
      if (!this.root.isConnected) return;
      const index = this.accounts.findIndex((account) => account.id === result.account.id);
      if (index < 0) this.accounts.push(result.account);
      else this.accounts[index] = result.account;
      this.selected = result.account.id;
      if (body.action !== "set-grants") {
        const visible = this.root.closest('.sys-panel[data-panel="security"]')?.classList.contains("active");
        this.secret = visible ? result.token || "" : "";
      }
      this.paint();
      this.status(t("saved"));
      void this.audit();
    } catch (error) {
      if (isConflict(error) && body.action !== "create") {
        this.secret = "";
        await this.load();
        this.status(t("agentConflict"));
      } else {
        this.status(error.message);
      }
    } finally {
      this.busy = false;
      const controls = this.root.querySelector("[data-agent-controls]");
      if (controls) controls.disabled = false;
    }
  }

  async submitted(form) {
    const fields = new FormData(form);
    const action = form.dataset.agentForm;
    if (action === "create") {
      await this.save({ action, name: fields.get("name") });
      return;
    }
    if (action === "audit") {
      await this.audit(fields.get("operationId").trim());
      return;
    }
    const account = this.account();
    if (!account) return;
    if (action === "issue") {
      const expiresAt = Math.floor(new Date(fields.get("expires")).getTime() / 1000);
      if (!Number.isFinite(expiresAt)) return;
      if (account.tokenState === "active" && !await appConfirm(t("agentRotateConfirm"), { confirmLabel: t("agentRotate"), danger: true })) return;
      await this.save({ action, id: account.id, revision: account.revision, expiresAt });
      return;
    }
    const schema = this.actions.find((choice) => choice.id === fields.get("action"));
    if (!schema) return;
    const target = Object.fromEntries(schema.fields.map((field) => [
      field, field === "gpuUuids"
        ? fields.get("placement") === "cpu" ? [] : fields.get("gpuUuids").split(",").map((id) => id.trim())
        : fields.get(field).trim(),
    ]));
    await this.setGrants(account, [...account.grants, { action: schema.id, target }]);
  }

  async setGrants(account, grants) {
    await this.save({ action: "set-grants", id: account.id, revision: account.revision, grants });
  }

  async clicked(button) {
    const action = button.dataset.agentClick;
    if (action === "dismiss") {
      this.dismissToken();
      return;
    }
    if (action === "copy") {
      this.status(t(await copyText(this.secret) ? "agentTokenCopied" : "agentTokenCopyFailed"));
      return;
    }
    const account = this.account();
    if (!account) return;
    if (action === "remove-grant") {
      await this.setGrants(account, account.grants.filter((_, index) => index !== Number(button.dataset.index)));
    }
    if (action === "revoke" && await appConfirm(t("agentRevokeConfirm"), { confirmLabel: t("agentRevoke"), danger: true })) {
      await this.save({ action, id: account.id, revision: account.revision });
    }
  }

  async audit(operation = "") {
    const target = this.root.querySelector("[data-agent-audit]");
    if (!target) return;
    const reading = ++this.auditReading;
    const query = new URLSearchParams({ agentId: this.selected });
    if (operation) query.set("operationId", operation);
    target.textContent = t("loading");
    try {
      const result = await api(`${AgentAccessPanel.#auditUrl}?${query}`);
      if (reading !== this.auditReading || !target.isConnected) return;
      target.innerHTML = result.events.length
        ? `<ul class="agent-grants">${result.events.map((event) => this.eventHtml(event)).join("")}</ul>`
        : `<p class="muted">${escapeHtml(t("agentAuditEmpty"))}</p>`;
    } catch (error) {
      if (reading === this.auditReading && target.isConnected) target.textContent = error.message;
    }
  }

  eventHtml(event) {
    const result = AgentAccessPanel.#results[event.result];
    const after = event.target?.after;
    const target = Array.isArray(after)
      ? after.map((grant) => AgentAccessPanel.grantLabel(grant)).join(" / ") || t("agentNoGrants")
      : AgentAccessPanel.targetLabel(event.target);
    return `<li><div><span>${escapeHtml(AgentAccessPanel.when(event.at))} · ${escapeHtml(event.actor)} ·
      ${escapeHtml(AgentAccessPanel.actionLabel(event.action))} · ${escapeHtml(result ? t(result) : event.result)}</span>
      ${target ? `<div class="muted">${escapeHtml(target)}</div>` : ""}
      ${event.operationId ? `<code>${escapeHtml(event.operationId)}</code>` : ""}</div></li>`;
  }
}
