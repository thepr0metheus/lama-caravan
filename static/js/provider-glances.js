import { CaravanIcon } from "./caravan-icons.js";
// The cloud providers on the main board (the owner, 2026-10-12): under the machines, each provider a
// block of its accounts — ChatGPT subscriptions, OpenRouter, the OpenAI API… "＋ Add cloud provider"
// puts an empty provider here (the picker, cloud.js); the "＋" at the foot of its block adds an
// account to it — a subscription goes straight to its sign-in code, a key provider asks for the key —
// and the same sign-in may be added again. An empty provider is taken off by its ✕. Which account
// stands under which provider is the controller's word (`boardProviders`,
// rust/crates/admin/src/cloud/board_providers.rs): the board works none of it out.
//
// An account is one row: its name, whether it can serve, a subscription's windows as last read with
// the small "↺ N" that opens the window of saved resets, an API key's spend through the caravan and, when
// its operator typed one, the credit left (credit-left.js), a tripped endpoint; ⚙ opens its window, where
// the rest of it stands. Never its models: those are Routing's (pool-board.js), where a pool's rows are
// cabled to them.
//
// Routing's card on this board is cabled to the machines and the accounts its pools lead to
// (`PoolReach`, cables.js): a cable says requests can go there.
import {
  CLOUD_PICKER_META,
  cloudApiIssuesHtml,
  cloudPickerTileIcon,
  cloudProviderName,
  connectAccount,
  openCloudAccountModal,
  openCloudPicker,
  removeBoardProvider,
  retryCloudApi,
} from "./cloud.js";
import { CreditLeft } from "./credit-left.js";
import { t } from "./i18n.js";
import { LimitWindow } from "./limit-window.js";
import { PoolCards } from "./pools.js";
import { topology } from "./state.js";
import { SubscriptionResetCards } from "./subscription-resets.js";
import { machineAt } from "./topology-nodes.js";
import {
  READING_LANDED,
  fetchProxySpend,
  fetchSubscriptionUsage,
  proxySpendData,
  proxySpendHtml,
  refreshUsageReading,
  subscriptionUsageHtml,
  subscriptionVerdict,
  toggleSubBanner,
} from "./usage-stats.js";
import { UnreadLists } from "./unread-lists.js";
import { escapeHtml } from "./utils.js";

// Where Routing's pools lead: the accounts their rows call, and the machines whose models they
// call. A row of a local model names its output ("mm:<hash>" a machine's model, "eng:<id>" an engine's); the router's outputs say
// where that output answers, and machineAt(that address) names the machine — the rule Routing's
// machine rows go by. A row switched off leads nowhere, and neither does a row whose output is gone:
// no request can go there, so no cable says one can.
export class PoolReach {
  static of(top = topology, machineOf = (address) => machineAt(address)?.key) {
    const standsOn = PoolReach.machines(top, machineOf);
    const accounts = [];
    const machines = new Map();
    for (const pool of top?.pools || []) {
      for (const row of pool?.steps || []) {
        if (!row || row.enabled === false) continue;
        if (row.kind === "account" && row.accountId) {
          if (!accounts.includes(row.accountId)) accounts.push(row.accountId);
        } else if (row.kind === "output" && row.output) {
          const key = standsOn.get(String(row.output));
          if (key === undefined) continue;
          if (!machines.has(key)) machines.set(key, []);
          if (!machines.get(key).includes(row.output)) machines.get(key).push(row.output);
        }
      }
    }
    return { accounts, machines: [...machines].map(([key, outs]) => ({ key, outputs: outs })) };
  }

  // The machine each output of Routing's card stands on, by the output's id: a pool's row and a request's leg (`routedOutputId`) are
  // told their machine by this one rule. A cloud's output stands on none, an output whose machine the board does not know stands on
  // none either (no guess), and an id Routing does not hold is not here at all.
  static machines(top = topology, machineOf = (address) => machineAt(address)?.key) {
    const standsOn = new Map();
    for (const router of top?.routers || []) {
      for (const out of router?.outputs || []) {
        if (!out?.id || standsOn.has(String(out.id)) || String(out.upstreamType || "llama") === "cloud") continue;
        const key = machineOf(out.upstreamHost || "127.0.0.1");
        if (key !== undefined && key !== null && key !== "") standsOn.set(String(out.id), String(key));
      }
    }
    return standsOn;
  }
}

export class ProviderGlances {
  // The provider a ChatGPT subscription stands under (BoardProviders.SUBSCRIPTION): its block says
  // "subscriptions", and its "＋" signs one in.
  static SUBSCRIPTION = "openai-subscription";

  constructor({ readUsage = (owner) => Promise.resolve(fetchSubscriptionUsage(owner)).catch(() => {}),
    readSpend = () => Promise.resolve(fetchProxySpend()).catch(() => {}),
    credit = (account) => CreditLeft.html(account, proxySpendData),
    verdict = (owner) => subscriptionVerdict(owner), fold = (owner) => toggleSubBanner(owner),
    edit = null, add = () => openCloudPicker(), connect = null, remove = null, retry = null,
    resets = null, landed = null } = {}) {
    this.readUsage = readUsage;
    this.readSpend = readSpend;
    this.credit = credit;     // the credit left of a key account, when its operator typed one (credit-left.js)
    this.verdict = verdict;   // whether a subscription's requests can go now, by its last reading (usage-stats.js SubscriptionVerdict)
    this.fold = fold;         // the plan-limit banner's fold, per account (usage-stats.js toggleSubBanner)
    this.add = add;           // "＋ Add cloud provider": the picker
    // What the block hands to cloud.js — the account's window, "＋" of a block, ✕ of an empty provider, «Retry» of a tripped endpoint, the page's one set of
    // readings that landed, the window of saved resets. Each is kept as it was handed in (`given`), and the page's own is asked
    // for through the accessors below, at the moment a click or a drawing needs it — never while this class is built.
    // `PROVIDER_GLANCES` is built as its module evaluates, and every name below stands across the import ring that leads back
    // into it (`usage-stats.js`, `cloud.js`): read here, it is a read of a binding the ring has entered but not finished, and the
    // module that entered the ring first dies with "Cannot access 'READING_LANDED' before initialization" — the trap that killed
    // the board on 2026-11-20 (93d2bcae, issue #206).
    this.given = { edit, connect, remove, retry, landed, resets };
    // The saved resets of the subscriptions: the small "↺ N" on a row opens their window (the owner,
    // 2026-10-12: the button on the board's card, the rest in the account's window).
    this._resets = null;
    this.top = null;            // the topology the last drawing read
    this.container = null;      // the column's cards (index.html #boardProviderCards)
    this.after = () => {};      // what follows a drawing: the cables, whose ends may have moved
    this.listening = false;
  }

  /// What the block does on a click, and what it listens to: each the one the page named (or a test handed in), asked for when a
  /// click or a drawing needs it. None of them changes its meaning with time — `cloud.js` and `usage-stats.js` say them once —
  /// so the late answer is the object the early one would have been.
  get edit() { return this.given.edit ?? openCloudAccountModal; }

  get connect() { return this.given.connect ?? connectAccount; }

  get remove() { return this.given.remove ?? removeBoardProvider; }

  get retry() { return this.given.retry ?? retryCloudApi; }

  /// The page's one set of "a reading landed" (usage-stats.js READING_LANDED): the board starts listening to it on mount, and the
  /// set is one for the whole page — asked for late, it is the very set usage-stats.js notifies, not a copy of it.
  get landed() { return this.given.landed ?? READING_LANDED; }

  /// The window of saved resets (subscription-resets.js): the one handed in, else made on first use and kept — it counts each
  /// account's resets and remembers what it asked for, so a second one would forget the first's counting.
  get resets() { return this._resets ??= this.given.resets || new SubscriptionResetCards({ redraw: () => this.redraw(), refreshed: (id) => refreshUsageReading("subscription", id) }); }

  // The cards drawn into `container`; the column around it keeps the listeners, bound once, and a
  // reading that lands draws the cards again (a subscription's windows, an API key's spend:
  // usage-stats.js READING_LANDED) — and then `after`, since a card that grew moved the cables' ends.
  mount(container, top = topology, { after = null } = {}) {
    if (!container) return;
    this.container = container;
    if (after) this.after = after;
    this.bind(container.parentElement);
    if (!this.listening) {
      this.listening = true;
      this.landed.add(() => { if (this.redraw()) this.after(); });
    }
    this.redraw(top);
  }

  // True when there was a column to draw into.
  redraw(top = topology) {
    if (!this.container || this.container.isConnected === false) return false;
    this.container.innerHTML = this.html(top);
    return true;
  }

  // Every provider on the board in the operator's order, each with its accounts; none — the line
  // that says so and what ＋ does, not an empty column. The accounts stand in the pools' file, their keys in one more:
  // a file the caravan has not read is said over them (unread-lists.js).
  html(top = topology) {
    this.top = top || {};
    const providers = this.top.boardProviders || [], accounts = new Map((this.top.cloudAccounts || []).map((a) => [a.id, a]));
    const drawn = providers.map((provider) => this.groupHtml(provider, accounts)).join("")
      || `<article class="topology-card provider-none" data-t="provider-none"><div class="topology-muted">${escapeHtml(t("boardProvidersNone"))}</div></article>`;
    const unread = new UnreadLists(this.top);
    return unread.html("keys") + unread.over("pools", drawn);
  }

  account(id) {
    return (this.top?.cloudAccounts || []).find((a) => a.id === id) || null;
  }

  // One provider: its sign and name, its accounts as rows, and the "＋" that adds one more. With no
  // account it says so, and its ✕ takes it off the board; a provider with accounts has no ✕ — they go
  // first, each by Delete in its window. The list and the accounts are read a moment apart: an id
  // the accounts lack (one deleted in between) draws no row, and the next drawing has neither.
  groupHtml(provider, accounts) {
    const kind = String(provider.kind || "");
    const id = escapeHtml(kind);
    const subscription = kind === ProviderGlances.SUBSCRIPTION;
    const rows = (provider.accounts || []).map((accountId) => accounts.get(accountId)).filter((a) => a);
    const name = escapeHtml(subscription ? t("providerGroupSubscriptions") : cloudProviderName(kind));
    const accent = escapeHtml((CLOUD_PICKER_META[kind] || {}).color || "#94a3b8");
    const add = t(subscription ? "providerAddSubscription" : kind === "custom" ? "providerAddEndpoint" : "providerAddKey");
    const remove = rows.length ? "" : `<button class="provider-group-remove" type="button" data-provider-remove="${id}" data-t="provider-group-remove" data-t-id="${id}"
        title="${escapeHtml(t("providerRemove"))}" aria-label="${escapeHtml(t("providerRemove"))}">${CaravanIcon.html("close")}</button>`;
    return `
      <section class="node-card provider-group" data-provider-group="${id}" data-t="provider-group" data-t-id="${id}" style="--provider-accent:${accent}"
               role="group" aria-label="${name}">
        <header class="provider-group-head">
          <span class="provider-group-icon" aria-hidden="true">${cloudPickerTileIcon(kind)}</span>
          <strong>${name}</strong>
          ${rows.length > 1 ? `<span class="provider-group-count">${rows.length}</span>` : ""}
          ${remove}
        </header>
        ${rows.map((account) => this.rowHtml(account)).join("")
          || `<p class="provider-group-empty" data-t="provider-group-empty">${escapeHtml(t("providerEmpty"))}</p>`}
        <button class="provider-group-add" type="button" data-provider-group-add="${id}" data-t="provider-group-add" data-t-id="${id}">${CaravanIcon.html("add")} ${escapeHtml(add)}</button>
      </section>`;
  }

  // Whether an account can serve now, as its row's status says it: signed in or not — and for a subscription, whether
  // OpenAI takes its requests. "Connected" said the sign-in while OpenAI refused every request (429) until 17 Nov (issue
  // #80): a refusal by the last reading says "Limit until <moment>". A reading not landed yet keeps the sign-in's word.
  stateOf(account, owner) {
    const subscription = PoolCards.subscription(account);
    if (!account.hasCredential) return { words: PoolCards.unsigned(account), look: "waiting", title: "" };
    const verdict = subscription ? this.verdict(owner) : null;
    if (verdict?.refused) {
      const words = verdict.until ? t("cloudLimitUntil", { reset: LimitWindow.moment(verdict.until) }) : t("cloudLimitReached");
      return { words, look: "limited", title: t("cloudLimitTitle") };
    }
    return { words: t("cloudConnected"), look: "ready", title: "" };
  }

  // One account: its name, whether it can serve, a subscription's "↺ N" and ⚙ in its head; then a
  // subscription's windows as last read (the account's: its models share them) or an API key's spend
  // through the caravan; a faulted endpoint is said on it, as in Routing.
  rowHtml(account) {
    const id = escapeHtml(String(account.id));
    const name = escapeHtml(String(account.name || account.id));
    const subscription = PoolCards.subscription(account);
    // A test alias reads its original's limits and resets (CloudSources.quota_owner).
    const owner = String(account.testAliasOf || account.id);
    const ready = !!account.hasCredential;
    let body = "";
    let resets = "";
    if (subscription && ready) {
      this.readUsage(owner);
      this.resets.read(account);
      resets = this.resets.chipHtml(account);
      // The status says until when OpenAI refuses: the banner over the bars does not say it again (issue #80).
      body = subscriptionUsageHtml(owner, { dated: false });
    } else if (ready) {
      this.readSpend();
      // A flat monthly price covers it: the sum at API prices is no money spent, as on a subscription.
      body = proxySpendHtml(account.id, { zero: true, subscription: !!account.plan }) + this.credit(account);
    }
    const state = this.stateOf(account, owner);
    const issues = cloudApiIssuesHtml(account, subscription);
    return `
        <div class="provider-glance provider-account${ready ? " online" : " offline"}" data-board-provider="${id}" data-t="provider-glance" data-t-id="${id}">
          <div class="node-head provider-head">
            <strong title="${name}">${name}</strong>
            <span class="provider-state${state.look === "ready" ? "" : " warn"}" data-t="provider-state" data-t-state="${state.look}"${state.title ? ` title="${escapeHtml(state.title)}"` : ""}>${escapeHtml(state.words)}</span>
            <span class="provider-tools">${resets}<button class="icon-action compact provider-edit" type="button" data-provider-edit="${escapeHtml(owner)}" data-t="provider-edit"
              title="${escapeHtml(t("clTitleEditAccount"))}" aria-label="${escapeHtml(t("clTitleEditAccount"))}">${CaravanIcon.html("settings")}</button></span>
          </div>
          ${issues ? `<div class="provider-issues">${issues}</div>` : ""}
          ${body ? `<div class="provider-body">${body}</div>` : ""}
        </div>`;
  }

  // ⚙, the "＋"s, ✕, "↺ N", «Retry» and the plan-limit banner's fold, delegated from the column, which outlives every drawing. The
  // banner's ▸ did nothing on this board: no listener here knew it (issue #80). Neither did «Retry» (issue #772).
  bind(column) {
    if (!column || column.dataset.providersBound) return;
    column.dataset.providersBound = "1";
    column.addEventListener("click", (event) => {
      const el = event.target.closest?.("[data-provider-edit],[data-provider-add],[data-provider-group-add],[data-provider-remove],[data-pool-resets],[data-sub-banner-fold],[data-api-retry]");
      if (!el) return;
      event.stopPropagation();
      if (el.hasAttribute("data-sub-banner-fold")) {
        this.fold(el.dataset.subBannerFold);
        if (this.redraw()) this.after();
        return;
      }
      if (el.hasAttribute("data-api-retry")) this.again(el);
      else if (el.hasAttribute("data-provider-add")) this.add();
      else if (el.hasAttribute("data-provider-group-add")) this.connect(el.dataset.providerGroupAdd);
      else if (el.hasAttribute("data-provider-remove")) this.remove(el.dataset.providerRemove);
      else if (el.hasAttribute("data-pool-resets")) this.resets.choose(this.account(el.dataset.poolResets) || { id: el.dataset.poolResets });
      else this.edit(el.dataset.providerEdit);
    });
  }

  // One press asks once: the button waits for the answer, which draws the blocks anew without it, or for a refusal.
  async again(button) {
    button.disabled = true;
    await this.retry(button.dataset.apiRetry);
    button.disabled = false;
  }
}

export const PROVIDER_GLANCES = new ProviderGlances();
