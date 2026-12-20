import { CaravanIcon } from "./caravan-icons.js";
// The same settings root is remounted into the reserved workspace after a page drawing. Focused fields defer that drawing.
// Only the engine inspector lives above the page; the parameter carousel and command stay inside the workspace.
import { EngineWords } from "./engine-words.js";
import { DefaultCard, LaunchCards } from "./launch-cards.js";
import { LaunchSetEditor } from "./launch-set-editor.js";
import { LaunchParameterShelf } from "./launch-parameter-shelf.js";
import { LaunchEngineCard } from "./launch-engine-card.js";
import { EngineGroups } from "./engine-groups.js";
import { appConfirm } from "./dialogs.js";
import { AliasSettings } from "./alias-settings.js";
import { AliasRoles } from "./alias-roles.js";
import { BuildLineSources, ModelAdvicePlaces } from "./build-values.js";
import { SetOnEngine } from "./launch-sets.js";
import { Qwen4Build } from "./cell-config.js";
import { RamPlanAsk } from "./ram-plan.js";
import { Icon } from "./ui-parts.js";
import { lang, t } from "./i18n.js";
import { escapeHtml, toast } from "./utils.js";

export class LaunchSettingsPanel {
  constructor(builder) {
    this.builder = builder;
    this.shown = false;
    this.card = "";
    this.kind = "params";
    this.request = 0;
    this.commandKey = "";
    this.commandState = { state: "idle" };
    this.root = null;
    this.deps = {};
    this.shelf = new LaunchParameterShelf(() => this.root);
    this.engineCard = new LaunchEngineCard(builder);
    this.blocking = new Set();
    this.contents = "";
    this.inline = false;
    // The memory ceiling of the launch being built (issue #207): asked of the very config a start keeps, by the one asking the cell
    // form's RAM scale uses (ram-plan.js) — and the answer's state, so the node can name each absence instead of drawing a nought.
    // Made on first use, not here: this module stands in a ring of modules that leads back into ram-plan.js, and a page that reads
    // the ring from the other side has not finished reading the rule's module when constructors run (the board loads whole: no module
    // reads a binding before its owner ran, 93d2bcae).
    this._ramAsk = null;
    this.ceiling = { key: "", state: "" };   // which launch the question below belongs to, and how far it came: "", "asking", "fed"
  }

  bind(doc, deps) {
    Object.assign(this.deps, deps);
    this.doc = doc;
    this.shelf.bind(doc);
    this.editor = new LaunchSetEditor({ doc, catalog: () => DefaultCard.catalog(), write: deps.write, admin: deps.admin, reload: (id) => this.reload(id) });
    doc.addEventListener("keydown", (event) => { if (event.key === "Escape" && !this.editor.dialog?.open) this.dismiss(); });
    doc.addEventListener("input", (event) => this.input(event));
    doc.addEventListener("change", (event) => { if (event.target?.matches?.("select[data-launch-value]")) this.input(event); });
    doc.addEventListener("pointerdown", (event) => {
      if (this.card && this.kind === "engine" && !this.root?.contains(event.target) && !event.target?.closest?.("[data-t=\"machine-build\"], .launch-editor, #confirmOverlay")) this.close();
    });
    doc.addEventListener("scroll", () => this.position(), true);
    doc.defaultView?.addEventListener?.("resize", () => this.position());
  }

  async reload(id = "") {
    const b = this.builder;
    b.read = "";
    await b.readOnce(true);
    if (id) {
      const set = b.sets.find((set) => set.id === id);
      if (set) b.pick("params", set.source === "maker" ? "maker" : `set:${id}`);
    } else if (b.held.params?.id && !b.sets.some((set) => set.id === b.held.params.id)) b.unpick("params");
    this.invalidate(); b.changed(); this.paint();
  }

  open() {
    this.shown = true; this.card = "";
    if (this.builder.step !== "params") { this.builder.step = "params"; this.builder.redraw(); }
    this.paint();
  }
  close() { this.shown = false; this.card = ""; this.request += 1; if (this.commandState.state === "asking") this.commandKey = ""; if (this.root) this.root.hidden = true; }
  dismiss() {
    if (!this.card) return;
    const params = this.kind === "params";
    this.close();
    if (params && this.builder.step === "params") this.open();
  }
  showCard(kind, key) { this.kind = kind; this.card = this.card === key ? "" : key; this.shown = !this.card && kind === "params" && this.builder.step === "params"; this.paint(); }
  invalidate() { this.commandKey = ""; this.request += 1; }

  mounted(doc) {
    if (!doc?.querySelector?.('[data-t="machine-build"]')) { this.close(); return; }
    // A saved assembly reads its engine through the same inspector (issue #279): the engine card stays while its engine node is shown, and
    // goes when another node is. The params surface is still the cell's own (cell-settings), never this panel's, while a cell is inspected.
    const engineCard = !!this.card && this.kind === "engine";
    if (this.builder.inspected && !engineCard) { this.close(); return; }
    const shown = this.builder.inspected ? this.builder.nodeOf(this.builder.inspected) : this.builder.step;
    if (this.card && shown !== (this.kind === "engine" ? "engine" : "params")) this.close();
    this.shown = !this.card && !this.builder.inspected && this.builder.step === "params" && !!this.builder.picked.engine;
    if (this.root && !this.shown && !this.card) this.root.hidden = true;
    if (!this.shown && !this.card) return;
    this.paint();
  }

  element() {
    if (!this.root && this.doc?.body && this.doc?.createElement) {
      this.root = this.doc.createElement("section");
      this.root.className = "launch-settings";
      this.root.setAttribute("data-t", "machine-build-settings");
      this.root.setAttribute("role", "region");
      this.root.setAttribute("aria-label", t("launchReceives"));
      this.doc.body.appendChild(this.root);
    }
    return this.root;
  }

  paint() {
    const root = this.element();
    if (!root) return;
    root.hidden = !this.shown && !this.card;
    if (root.hidden) return;
    const slot = this.doc.querySelector?.("[data-launch-workspace-params]");
    this.inline = !!slot?.hasAttribute?.("data-launch-workspace-params") && !(this.card && this.kind === "engine");
    const into = this.inline ? slot : this.doc.body;
    if (into && root.parentElement !== into) into.appendChild?.(root);
    root.classList?.toggle("is-inline", this.inline);
    root.classList?.toggle("has-parameters", this.shown || this.inline && this.kind === "params");
    root.classList?.toggle("is-engine-card", !!this.card && this.kind === "engine");
    root.setAttribute?.("aria-label", t(this.card && this.kind === "engine" ? "machineBuildEngine" : "launchReceives"));
    // While the keyboard stands in a field of this surface, drawing the panel leaves that field, and its undo history, untouched. A drawing of the
    // page is another matter: it replaces the lane, this panel's field with it, and MachinePanes.resume gives the keyboard and the caret to
    // the fresh field (issue #682) — the field is a new element, its undo history starts again.
    if (!root.contains(this.doc.activeElement) || !this.doc.activeElement?.matches?.("input, select, textarea")) {
      const html = this.card ? this.cardHtml() : this.html();
      if (html !== this.contents) { root.innerHTML = html; this.contents = html; }
    }
    if (!this.shown && !this.card) { root.hidden = true; return; }
    this.shelf.restore();
    this.position();
    if (this.shown || this.inline && this.kind === "params") this.readCommand();
  }

  position() {
    const root = this.root;
    if (!root || root.hidden) return;
    if (this.inline) { root.style.left = ""; root.style.top = ""; root.style.width = ""; root.style.maxHeight = ""; return; }
    if (this.card && this.kind === "engine") { this.engineCard.place(root, this.doc, this.card); return; }
    const anchor = this.doc.querySelector('[data-t="machine-build"]')?.getBoundingClientRect();
    if (anchor) {
      const height = this.doc.defaultView?.innerHeight || 800;
      const top = Math.max(12, Math.min(anchor.bottom + 4, height - Math.min(600, height - 24) - 12));
      root.style.left = `${Math.max(8, anchor.left)}px`;
      root.style.top = `${top}px`;
      root.style.width = `${Math.max(240, Math.min(anchor.width, (this.doc.defaultView?.innerWidth || anchor.right) - Math.max(8, anchor.left) - 8))}px`;
      root.style.maxHeight = `${height - top - 12}px`;
    }
  }

  /** Where a value came from — the rule of alias-settings.js, with this builder's card as its facts. */
  source(id) {
    const b = this.builder, held = b.held.params;
    return AliasSettings.source(id, { edits: b.edits, held, engine: b.runner, applied: held ? b.applySet(held) : null,
                                      named: (card) => LaunchCards.name(card, b) });
  }

  /** One alias's row (`row`, of the builder's `fields`: the alias, its command on the engine ID, its value, why it is not sent): the
   *  drawing of alias-settings.js, this step's hooks on it. A row is the alias's own, by its ID (`data-launch-field`): the command's words
   *  the preview says it wrote light it up (`commandHtml`). */
  field(row) {
    const b = this.builder, id = escapeHtml(row.id), label = String(row.alias?.name || row.id);
    return AliasSettings.field(row.alias, {
      command: row.command,
      value: row.value,
      source: this.source(row.id),
      placeholder: b.defaultWord(row.alias),
      row: `data-launch-field="${id}"`,
      control: `data-launch-value="${id}" data-t="machine-build-setting" data-t-id="${id}" aria-label="${escapeHtml(label)}"`,
      toggle: (word) => `data-launch-set="${id}" data-launch-word="${escapeHtml(word)}"`,
      remove: `data-launch-remove="${id}" aria-label="${escapeHtml(t("launchRemoveParameter", { name: label }))}"`,
      why: AliasSettings.why(row),
    });
  }

  html() {
    const b = this.builder, applied = b.application();
    if (b.read !== "read") return `<p>${escapeHtml(t(b.read === "failed" ? "machineBuildSetsUnread" : "machineBuildSetsReading"))}</p><button type="button" data-launch-retry>${escapeHtml(t("cloudTryAgain"))}</button>`;
    // The rows the step draws (MachineBuild.fields): a value not sent that has its row says why beside its field, and not again below.
    const rows = b.fields(applied), drawn = new Set(rows.map((row) => row.id));
    return `${b.assembly.fixed ? `<p class="launch-frozen-note">${escapeHtml(t("launchSafetyFrozen"))}</p>` : ""}<fieldset class="launch-edit-fields"${b.assembly.fixed ? " disabled" : ""}><div class="launch-body">${this.codeHtml()}<div class="launch-layout">${this.actionsHtml()}<div class="launch-carousel"><a class="launch-parameter-add" data-launch-catalog href="${escapeHtml(EngineGroups.href("parameters", b.runner))}" data-t="machine-build-parameter-catalog" aria-label="${escapeHtml(t("launchParamsPage"))}">${Icon.svg("plus")}</a><div class="launch-fields" role="group" aria-label="${escapeHtml(t("launchParamsPage"))}">${rows.length ? rows.map((row) => this.field(row)).join("") : `<p class="launch-fields-none" data-t="machine-build-values" data-t-state="none">${escapeHtml(t("pathParamsNone"))}</p>`}</div></div></div>`
      + `${b.preferences.state === "failed" ? `<p class="launch-warning" role="alert">${escapeHtml(t("launchPreferencesFailed"))}</p>` : ""}`
      + `${AliasSettings.skipped(applied, b.launchAliases()?.catalog || null).filter((row) => !drawn.has(row.id)).map((row) => `<p class="launch-warning">${escapeHtml(row.label)}: ${escapeHtml(row.value)} - ${escapeHtml(row.why)}</p>`).join("")}`
      + `${this.flagWarnings(applied)}${this.ceilingHtml()}`
      + `</div></fieldset>${this.commandWrap()}`;
  }

  /** What the Settings step says of the model's own Python code (issue #154, MachineBuild.code): that the model needs it and its start is
   *  refused until the assembly trusts it, with the trust offered beside the warning — a press of the operator's, never the page's own; that
   *  the assembly trusts it, so the code will run; or that nobody read whether the model needs it, never left unsaid as if it needed none.
   *  Nothing for an engine that carries no trust or a model that names no code. The offer writes the value of the alias that holds the trust
   *  on the launch's engine ID into the draft, as a value the operator sets does, so it stands among the settings under the alias's name,
   *  where it is turned off or taken out; where no alias holds the trust there, nothing is offered. */
  codeHtml() {
    const b = this.builder, code = b.code();
    if (!code.state) return "";
    const engine = EngineWords.label(b.row(b.runner), lang, t) || b.runner;
    const words = t({ needs: "launchCodeNeeds", trusted: "launchCodeTrusted", unknown: "launchCodeUnknown" }[code.state], { engine });
    const aliases = b.launchAliases();
    const holder = aliases ? AliasRoles.holderOf(aliases.catalog, aliases.number, AliasRoles.TRUST_MODEL_CODE) : null;
    const offer = code.state !== "trusted" && holder
      ? `<button type="button" data-launch-trust="${escapeHtml(holder.id)}" data-t="machine-build-trust-code">${Icon.svg("plus")}<span>${escapeHtml(t("pmTrustModelCode"))}</span></button>` : "";
    return `<div class="launch-code ${code.state === "needs" ? "launch-warning" : "launch-sub"}" data-t="machine-build-model-code" data-t-state="${code.state}"`
      + `${code.refused ? ' role="alert"' : ""}><p>${escapeHtml(words)}</p>${offer}</div>`;
  }

  actionsHtml() {
    return `<nav class="launch-actions" aria-label="${escapeHtml(t("launchParamsPage"))}">${this.deps.admin?.() ? `<button type="button" class="launch-action-primary" data-launch-save${Object.keys(this.builder.application().values).length ? "" : " disabled"}>${Icon.svg("save")}<span>${escapeHtml(t("save"))}</span></button>` : ""}`
      + `<button type="button" data-launch-add data-t="machine-build-add-parameter">${Icon.svg("plus")}<span>${escapeHtml(t("launchAddToRun"))}</span></button>${this.deps.admin?.() ? `<button type="button" data-launch-new>${Icon.svg("plus")}<span>${escapeHtml(t("launchNewSet"))}</span></button>` : ""}</nav>`;
  }

  /** What the machine's engine is asked to know: the flags of the values the launch sends — a value of nothing sends none (SetOnEngine.empty). */
  flagWarnings(applied) {
    const b = this.builder, report = b.flags?.[b.host]?.[b.runner];
    const known = report?.state === "read" ? report : b.row(b.runner)?.llamaConfig ? b.fallback : null;
    const flags = [...new Set(applied.applied.filter((row) => !SetOnEngine.empty(row.value)).flatMap((row) => AliasSettings.flags(row.command)))];
    if (!flags.length) return "";
    const missing = known ? flags.filter((flag) => !known.flags.includes(flag.split('=')[0])) : [];
    return `<p class="launch-sub">${escapeHtml(t(report?.state === "read" ? "launchFlagsHost" : known ? "launchFlagsFallback" : "launchFlagsUnread"))}</p>`
      + (missing.length ? `<p class="launch-warning">${escapeHtml(t("launchFlagsMissing", { flags: missing.join(", ") }))}</p>` : "");
  }

  /** The asking of this launch's ceiling — ram-plan.js's own, the one question `/api/cell-ram-plan` answers for the cell form's RAM
   *  scale too; made on first use (see the constructor), so no page ever reads the class before its module ran. */
  get ramAsk() { return this._ramAsk ??= new RamPlanAsk(); }

  /** One line of what the Settings step says of the memory ceiling: every state by its own word (`data-t-state` says which one it is),
   *  never a figure of nought and never silence. */
  ceilingRow(state, text, title = "") {
    return `<p class="launch-sub" data-t="machine-build-ceiling" data-t-state="${state}"${title ? ` title="${escapeHtml(title)}"` : ""}>${escapeHtml(text)}</p>`;
  }

  /** What the node «3 · Settings» says of the ceiling this launch's memory will be held to (issue #207): the very figure the cell form's
   *  RAM pool says, in its very words — `ceilingWords` is the one rule, the asking is ram-plan.js's, and the config is the one a start
   *  keeps, so the node cannot tell a number the start then sends otherwise. No arithmetic of the ceiling lives here. Each absence is
   *  said by name: no whole launch to ask of; the question still on its way; the engine weighing nothing of itself in the machine's
   *  memory; the machine not having spoken of its memory; the question not coming through. */
  ceilingHtml() {
    if (!this.builder.launch()) return this.ceilingRow("incomplete", t("launchCeilingIncomplete"));
    const asked = this.ceiling.key === JSON.stringify(this.builder.launch()) ? this.ceiling.state : "asking";
    if (asked === "fed") {
      // A promise the answer carried, and no ceiling with it, is the machine that never reported its memory — there is no share to count by.
      const line = this.ramAsk.ceilingLine();
      return this.ceilingRow(line.state, line.text, line.title);
    }
    if (asked === "failed") return this.ceilingRow("failed", t("launchCeilingFailed"));
    return this.ceilingRow("asking", t("launchCeilingAsking"));
  }

  cardHtml() {
    const b = this.builder, card = b.cards(this.kind).find((card) => card.key === this.card);
    if (!card) { this.card = ""; return ""; }
    const rows = this.kind === "params" ? LaunchCards.rows(card, b) : [];
    const admin = this.deps.admin?.();
    if (this.kind === "engine") return this.engineCard.html(card, { admin, pending: this.blocking.has(JSON.stringify([b.model, card.runner])), saved: !!b.inspected });
    return `<header><h3>${escapeHtml(LaunchCards.name(card, b))}</h3><button type="button" data-launch-close aria-label="${escapeHtml(t("close"))}">${CaravanIcon.html("close")}</button></header><div class="launch-body">`
      + `${rows.length ? `<dl>${rows.map((row) => `<dt${row.why ? ' class="is-off"' : ""}>${escapeHtml(row.label)}</dt><dd${row.why ? ' class="is-off"' : ""}>${escapeHtml(row.value)} <small>${escapeHtml(row.why || t("launchApplies"))}</small></dd>`).join("")}</dl>` : ""}`
      + `${card.detail ? `<p>${escapeHtml(card.detail)}</p>` : ""}${!card.ok && card.why ? `<p class="launch-warning">${escapeHtml(card.why)}</p>` : ""}${card.text ? `<details><summary>${escapeHtml(t("machineBuildMaker"))}</summary><p class="launch-maker-text">${escapeHtml(card.text)}</p></details>` : ""}`
      + `${card.edited ? `<p>${escapeHtml(t("launchMakerEdited", { date: card.editedAt }))}</p>` : ""}`
      + `${card.edited && b.makerNow[card.model] && JSON.stringify(card.seed) !== JSON.stringify(b.makerNow[card.model]) ? `<p class="launch-warning">${escapeHtml(t("launchMakerChanged"))}: ${escapeHtml(JSON.stringify(b.makerNow[card.model] || {}))}</p>` : ""}`
      // #651 step 5.4c: each flag of the maker's table no alias of the engine ID takes, in the words the form names an advice by.
      + `${card.source === "maker" ? (card.skipped || []).map((one) => `<p class="launch-warning">${escapeHtml(ModelAdvicePlaces.said(one, card.engineId))}</p>`).join("") : ""}`
      + `</div>${this.commandWrap(true)}<footer>`
      + `<button type="button" data-launch-rename>${escapeHtml(t("launchRename"))}</button>`
      + `${card.source === "draft" ? `<button type="button" data-launch-save>${escapeHtml(t("save"))}</button><button type="button" data-launch-discard>${escapeHtml(t("launchForgetDraft"))}</button>` : ""}`
      + `${admin && card.source === "owner" ? `<button type="button" data-launch-edit>${escapeHtml(t("launchEditSet"))}</button><button type="button" data-launch-delete>${escapeHtml(t("deleteAction"))}</button>` : ""}`
      + `${admin && card.source === "maker" ? `<button type="button" data-launch-edit>${escapeHtml(t(card.ok ? "launchEditSet" : "launchFillMaker"))}</button>${card.edited && b.makerNow[card.model] ? `<button type="button" data-launch-restore>${escapeHtml(t("launchRestoreMaker"))}</button>` : ""}` : ""}`
      + `${admin && card.source === "cell" ? `<button type="button" data-launch-save>${escapeHtml(t("launchSaveAs"))}</button>` : ""}</footer>`;
  }

  commandHtml() {
    if (!this.builder.launch()) return escapeHtml(t("machineBuildNeeds"));
    const { state, tokens, owners, aliases = null, error, refusal = null, skipped = [] } = this.commandState;
    // #651 step 5.4c: what the start of a launch on values does not send (launch-config.js LaunchValues), under its line — named whether
    // the line came or not: the save leaves it out all the same.
    const unsent = skipped.map((words) => `<p class="launch-warning" data-t="machine-build-not-sent">${escapeHtml(words)}</p>`).join("");
    // A refusal of the line is said at each drawing by the one rule of the line's blocks: its key in the reader's language (the review's
    // finding on !1149).
    const failed = () => (refusal ? BuildLineSources.refusalWords(refusal) : error || t("launchCommandFailed"));
    if (state !== "read") return escapeHtml(state === "failed" ? failed() : t("launchCommandReading")) + unsent;
    const linked = LaunchParameterShelf.tokenOwners(tokens, owners, aliases);
    return `<code>${tokens.map((token, at) => `<span data-launch-owner="${escapeHtml(linked[at])}">${escapeHtml(token)}</span>`).join(" ")}</code>${unsent}`;
  }

  commandWrap(named = false) {
    const current = named ? ` · ${LaunchCards.name(this.builder.held.params, this.builder) || t("launchNoSet")}` : "";
    return `<div class="launch-command-wrap"><div class="launch-command" data-t="machine-build-command" aria-label="${escapeHtml(t("launchCommand") + current)}" aria-live="polite">${this.commandHtml()}</div></div>`;
  }

  async readCommand() {
    const launch = this.builder.launch(), key = JSON.stringify(launch);
    if (!launch || key === this.commandKey) return;
    this.commandKey = key;
    const request = ++this.request;
    this.commandState = { state: "asking" };
    this.ceiling = { key, state: "asking" };
    const waiting = this.root?.querySelector('[data-t="machine-build-command"]');
    if (waiting) waiting.textContent = t("launchCommandReading");
    let filled = null, refusal = null;
    try {
      filled = await this.deps.config(launch);
      if (!filled) throw new Error(t("launchCommandFailed"));
      // The memory ceiling (issue #207) is asked of this same config — the one a start keeps and the line below draws its command from,
      // so the node cannot promise a figure the start then sends otherwise. The asking is ram-plan.js's own: the same question
      // `/api/cell-ram-plan` answers for the cell form's RAM scale, and the same rule words it. A window or a batch count changed
      // lands here through the changed launch, so the ceiling redraws with it.
      if (request === this.request) {
        // A launch on values says its roles in their words (`view`, main.js launchConfig): the window and the KV cache are values there.
        // The build says its values and the engine ID the window put it on beside them (`build`, RamPlanAsk.buildOf), as the cell window
        // does (#712): a running copy on another engine ID is another assembly (#724), a neighbour the plan does not set aside.
        this.ramAsk.planFor(filled.view || filled.config, () => this.paint(), launch.host, "",
          { values: filled.values, engineId: launch.engineId });
        this.ceiling = { key, state: "fed" };
      }
      // The line of a launch on values is the line of its values (#651 step 5.4c): the one its start sends. Asked with the engine ID the
      // window put it on and the machine it is built for, as the memory above: the controller shows that ID's line — of two IDs of one
      // engine, the one picked; its own line where it has one (#721) — run from the folder of its version on that machine, and says the
      // refusal its start would meet (the review of !1202, finding 2: the line went with neither, and was another ID's).
      const said = await this.deps.preview(filled.config, filled.values ?? null, launch.engineId, launch.host);
      if (!said?.ok) {
        // The controller's refusal, kept whole: its words are said where it is drawn (commandHtml).
        refusal = said?.ok === false ? said : null;
        throw new Error(String(said?.error || "") || t("launchCommandFailed"));
      }
      if (request !== this.request) return;
      this.commandState = { ...said, state: "read", skipped: filled.skipped || [] };
    } catch (error) {
      if (request !== this.request) return;
      this.commandState = { state: "failed", error: error.message, refusal, skipped: filled?.skipped || [] };
      // Only while nothing was fed for this launch: a command that did not come through is not the ceiling's question having failed.
      if (this.ceiling.key === key && this.ceiling.state === "asking") this.ceiling = { key, state: "failed" };
    }
    const into = this.root?.querySelector('[data-t="machine-build-command"]');
    if (into) into.innerHTML = this.commandHtml();
    this.shelf.highlight(true);
  }

  input(event) {
    const input = event.target;
    if (input?.matches?.("[data-launch-value]")) {
      const b = this.builder, alias = b.launchAliases()?.catalog.alias(input.dataset.launchValue);
      if (!alias) return;
      b.edit(alias.id, AliasSettings.value(alias, input.value, { llama: !!b.row(b.runner)?.llamaConfig }));
      input.closest("[data-launch-field]")?.setAttribute("title", t("launchDraft"));
      this.paint();
    }
  }

  clicked(event) {
    const target = event.target;
    const more = target?.closest?.("[data-launch-more]");
    if (more) { this.showCard(more.dataset.launchKind, more.dataset.launchMore); return true; }
    const action = target?.closest?.("[data-launch-retry], [data-launch-open], [data-launch-close], [data-launch-pick], [data-launch-set], [data-launch-reset], [data-launch-save], [data-launch-new], [data-launch-edit], [data-launch-delete], [data-launch-restore], [data-launch-warning], [data-launch-add], [data-launch-remove], [data-launch-rename], [data-launch-discard], [data-launch-trust]");
    if (!action) return false;
    const b = this.builder;
    if (action.hasAttribute("data-launch-retry")) this.reload();
    // The trust of the model's own code, offered beside its warning (`codeHtml`): turned on by this press alone, in the alias that holds it.
    if (action.hasAttribute("data-launch-trust")) b.edit(action.dataset.launchTrust, true);
    if (action.hasAttribute("data-launch-open")) this.open();
    if (action.hasAttribute("data-launch-close")) this.dismiss();
    if (action.hasAttribute("data-launch-pick") && this.kind === "engine" && b.put("engine", this.card)) this.close();
    if (action.hasAttribute("data-launch-set")) b.edit(action.dataset.launchSet, action.dataset.launchWord === "1");
    if (action.hasAttribute("data-launch-reset")) b.resetEdit(action.dataset.launchReset);
    if (action.hasAttribute("data-launch-remove")) this.confirmRemove(action.dataset.launchRemove);
    // «Add to this run» locks the aliases a row holds, and only those: a value no row holds is offered again (the review's Important F).
    if (action.hasAttribute("data-launch-add")) this.editor.choose({ runner: b.runner, values: Object.fromEntries(b.fields().map((row) => [row.id, row.value])),
      takes: (id) => Qwen4Build.takes(DefaultCard.catalog()?.alias(id)?.role || "", b.row(b.runner), b.picked.quant), apply: values => b.addParameters(values) });
    const card = this.card ? b.cards(this.kind).find((card) => card.key === this.card) : b.held.params;
    if (action.hasAttribute("data-launch-save")) {
      const model = b.model, runner = b.runner, held = this.card ? card : b.held.params;
      const snapshot = JSON.stringify(b.preferences.draft(model, runner));
      const base = b.sets.find(set => set.source === "owner" && set.id === (held?.baseId || (held?.source === "owner" ? held.id : "")));
      const values = held?.key === b.picked.params ? b.application().values : held?.values || {};
      this.editor.open({ values, runner, base, name: base?.name || "", omitted: held?.omitted || [], saved: () => {
        if (held?.source === "draft" && JSON.stringify(b.preferences.draft(model, runner)) === snapshot) b.preferences.forget(model, runner);
      } });
    }
    if (action.hasAttribute("data-launch-new")) this.editor.open({ runner: b.runner });
    if (action.hasAttribute("data-launch-rename")) this.editor.rename({ name: b.preferences.name(b.model, card?.key), apply: name => { b.preferences.rename(b.model, card.key, name); b.redraw(); } });
    if (action.hasAttribute("data-launch-discard")) { b.preferences.forget(b.model, b.runner); if (b.picked.params === "draft") b.unpick("params"); this.close(); b.redraw(); }
    if (action.hasAttribute("data-launch-edit")) this.editor.open({ set: card?.id ? card : null, values: card?.values || {}, maker: card?.source === "maker", model: b.model });
    if (action.hasAttribute("data-launch-delete")) this.editor.remove(card);
    if (action.hasAttribute("data-launch-restore")) this.editor.restore(card, b.makerNow[card.model]);
    if (action.hasAttribute("data-launch-warning")) { this.blockEngine(action); return true; }
    this.paint();
    return true;
  }

  async confirmRemove(id) {
    const b = this.builder, model = b.model, runner = b.runner, selection = b.picked.params;
    const alias = b.launchAliases()?.catalog.alias(id);
    if (!(await appConfirm(t("launchRemoveParameterConfirm", { name: String(alias?.name || id) })))) return;
    if (b.model === model && b.runner === runner && b.picked.params === selection) b.removeParameter(id);
  }

  async blockEngine(input) {
    if (!this.deps.admin() || input.disabled || this.builder.starting() || this.builder.warnings === null) return;
    const b = this.builder, model = b.model, runner = input.dataset.launchWarning;
    const key = JSON.stringify([model, runner]), blocked = !b.warnings[model]?.[runner];
    if (this.blocking.has(key)) return;
    this.blocking.add(key);
    input.disabled = true;
    this.paint();
    try {
      await this.deps.write("/api/model-runner-warning", { model, runner, unwanted: blocked });
      b.engineBlock(model, runner, blocked);
      await this.reload();
    } catch (error) {
      toast(error.message);
    } finally { this.blocking.delete(key); input.disabled = false; this.paint(); }
  }
}
