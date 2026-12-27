// Styled in-app replacements for window.confirm()/window.prompt(): Promise
// wrappers over the shared #confirmOverlay dialog. Native dialogs block the
// renderer and look foreign — nothing in the app should call them directly.
import { CopyOut } from "./copy-out.js";
import { ui } from "./state.js";
import { t } from "./i18n.js";
import { QuestionKeys } from "./question-keys.js";
import { $, escapeHtml } from "./utils.js";

let _resolve = null;
let _mode = "confirm";
// The pressed choice of a "confirm-choice" dialog. Every dialog that opens
// resets it — also one opened over a dialog that never settled — and only a
// "confirm-choice" settle reads it.
let _choice = null;
// The ticks of a "confirm-checks" dialog: the "all" box, and the values ticked,
// in the order the dialog lists them. Reset by every dialog that opens, read
// only by a "confirm-checks" settle — as _choice is.
let _checks = null;
// The boxes of a "confirm-fields" dialog, by key, or null for any other dialog: reset by every dialog that opens, read only by a
// "confirm-fields" settle — as _choice is.
let _fields = null;
// The words a "confirm-typed" dialog waits for, or null for any other dialog. Reset by every dialog that
// opens, read by the box's typing, by Enter and by the settle itself: the gate is in one place, so a click, a key
// or a call of `ui.pendingConfirm` cannot get past it.
let _must = null;
// The gate of a prompt (PromptGate) or null for a prompt with none and for any other dialog: reset by every dialog that opens, read by the
// box's typing, by Enter and by the settle itself — as _must is — so a click, a key or a call of `ui.pendingConfirm` cannot get past it.
let _gate = null;
// What a "copies" dialog gives away (CopyOut) or null for any other dialog: reset by every dialog that opens, read by the settle itself — as _gate is.
let _copies = null;

// The keyboard of the window, while it is open and after it.
const KEYS = new QuestionKeys(() => document).bind();

const typedMatches = (value) => _must !== null && String(value).trim() === _must;

// A prompt whose box may not go back empty, or whose words its caller asks about before the dialog settles (issue #119: an empty box went
// on, the placeholder read as the path chosen, and that the folder was not there came only after the last question). Its state is its own,
// and the dialog writes it on the page (syncGate): the confirm button off while the box cannot go back, the box read-only while its words
// are asked about, and a line beside the box that says why.
class PromptGate {
  /** opts.needed: why the box may not go back empty, said beside it while it is. opts.check(value): what the caller says of the words before
   *  the dialog settles — {ok: true} lets them go; {ok: false, words, detail} keeps the dialog open, the words beside the box until they
   *  change and the detail in their hover (a rename's refusal: the server's own sentence, with the names it gives). opts.checking: what
   *  stands there while the caller is asked. */
  constructor(opts) {
    this.needed = String(opts.needed || "");
    this.check = typeof opts.check === "function" ? opts.check : null;
    this.checking = String(opts.checking || "");
    this.asking = false;
    this.passed = null;
    this.refused = { value: null, words: "", detail: "" };
  }

  /** The gate a prompt's options ask for, or null when they ask for none. */
  static of(opts) {
    return opts.needed || typeof opts.check === "function" ? new PromptGate(opts) : null;
  }

  /** Whether the box's words cannot go back now: empty while they are needed, or while the caller is asked about them. */
  holds(value) {
    return this.asking || (!!this.needed && !String(value).trim());
  }

  /** Whether the caller is to be asked about these words before they go back: it was not, or it was about others. */
  asks(value) {
    return !!this.check && this.passed !== value;
  }

  /** What stands beside the box, its tone and its hover: the check under way, why the box cannot go back empty, the caller's refusal of
   *  these words with its detail, or nothing. */
  line(value) {
    if (this.asking) return { words: this.checking, tone: "checking", detail: "" };
    if (this.needed && !String(value).trim()) return { words: this.needed, tone: "needed", detail: "" };
    if (this.refused.value === value && this.refused.words) return { words: this.refused.words, tone: "refused", detail: this.refused.detail };
    return { words: "", tone: "", detail: "" };
  }
}

// The gate on the page: the confirm button, the box and the line beside it. With no gate the line is hidden, the box can be typed in, and
// the button is left to its dialog.
function syncGate() {
  const why = $("confirmInputWhy");
  const input = $("confirmInput");
  if (!_gate) {
    if (why) { why.hidden = true; why.textContent = ""; why.title = ""; }
    input.readOnly = false;
    return;
  }
  $("confirmDelete").disabled = _gate.holds(input.value);
  input.readOnly = _gate.asking;
  const line = _gate.line(input.value);
  if (why) { why.textContent = line.words; why.hidden = !line.words; why.dataset.tone = line.tone; why.title = line.detail; }
}

// The caller asked about the box's words: the dialog settles when it lets them go, and stays open with its words when it does not. An answer
// that comes after the dialog closed, or after another one opened, is about a dialog that is gone, and is dropped.
function askGate(value) {
  const gate = _gate;
  gate.asking = true;
  syncGate();
  const answered = (said) => {
    if (_gate !== gate) return;
    gate.asking = false;
    if (said?.ok === true) {
      gate.passed = value;
      settleAppConfirm(true);
      return;
    }
    gate.refused = { value, words: String(said?.words || ""), detail: String(said?.detail || "") };
    syncGate();
  };
  Promise.resolve().then(() => gate.check(value)).then(answered, (error) => answered({ ok: false, words: String(error?.message || error || "") }));
}

function openDialog(message, opts, mode) {
  return new Promise((resolve) => {
    KEYS.spend();
    KEYS.take();
    _resolve = resolve;
    _mode = mode;
    _choice = null;
    _checks = null;
    _fields = null;
    _copies?.close();
    _copies = mode === "copies" ? new CopyOut(opts) : null;
    _must = mode === "confirm-typed" ? String(opts.must ?? "") : null;
    // A prompt asks for text; a "confirm-choice" offers choices instead.
    const asks = mode === "prompt";
    _gate = asks ? PromptGate.of(opts) : null;
    const dlg = $("confirmOverlay").querySelector(".modal");
    dlg.dataset.tone = asks || opts.danger === false ? "ask" : "danger";
    // Scene hint for the animated llama (dialog-llamas.js); falls back by tone.
    if (opts.scene) $("confirmOverlay").dataset.dlgScene = opts.scene;
    else delete $("confirmOverlay").dataset.dlgScene;
    $("confirmTitle").textContent = opts.title || (asks ? message : t("confirmActionTitle"));
    $("confirmText").textContent = asks ? (opts.text || "") : message;
    const meta = $("confirmMeta");
    if (meta) { meta.hidden = true; meta.innerHTML = ""; }
    if (meta && mode === "confirm-choice") renderChoices(meta, opts);
    if (meta && mode === "confirm-checks") renderChecks(meta, opts);
    if (meta && mode === "confirm-fields") renderFields(meta, opts);
    const path = $("confirmPath");
    if (path) path.textContent = opts.detail || "";
    const input = $("confirmInput");
    const btn = $("confirmDelete");
    btn.disabled = false;
    input.hidden = !(asks || _must !== null);
    const hint = $("confirmInputHint");
    if (hint) hint.hidden = true;
    // The line beside the box and the box's read-only state, for every dialog: one opened over a prompt that was being checked takes neither.
    syncGate();
    if (_must !== null) {
      // Not a password, and no suggestion to Tab into: the words are TYPED. They stand above the box (opts.detail,
      // set by the caller); the box asks for them, and the confirm button stays off until they are there.
      input.type = "text";
      input.autocomplete = "off";
      input.value = "";
      input.placeholder = opts.placeholder || t("confirmTypeName");
      const sync = () => { btn.disabled = !typedMatches(input.value); };
      input.oninput = sync;
      input.onkeydown = (e) => {
        if (e.key === "Enter") { e.preventDefault(); if (typedMatches(input.value)) settleAppConfirm(true); }
      };
      sync();
    } else if (asks) {
      // A passphrase must not sit in plain sight, and must not be offered to a
      // password manager as a new credential — this box is a key someone else
      // chose, not an account being created.
      input.type = opts.password ? "password" : "text";
      input.autocomplete = opts.password ? "off" : "";
      input.value = opts.value == null ? "" : String(opts.value);
      input.placeholder = opts.placeholder || "";
      // The placeholder is a suggestion, and Tab takes it: an empty box (or a
      // typed prefix of the suggestion) fills with it and keeps the caret; a box
      // that already holds it, or something else, tabs on as usual. The keycap
      // under the box shows only while the suggestion is on offer. opts.example
      // says the placeholder is only an example ("/Volumes/…"): nothing to take,
      // and no keycap — a path taken from a placeholder read as the path chosen
      // (issue #119).
      const offered = () => !opts.example && !!input.placeholder && input.value !== input.placeholder
        && input.placeholder.startsWith(input.value);
      const syncHint = () => { if (hint) { hint.hidden = !offered(); hint.title = t("promptTabHint"); } syncGate(); };
      input.oninput = syncHint;
      input.onkeydown = (e) => {
        if (e.key === "Enter") { e.preventDefault(); settleAppConfirm(true); return; }
        if (e.key === "Tab" && !e.shiftKey && offered()) {
          e.preventDefault();
          input.value = input.placeholder;
          if (typeof input.setSelectionRange === "function") input.setSelectionRange(input.value.length, input.value.length);
          syncHint();
        }
      };
      syncHint();
    }
    // The markup carries data-i18n="deleteAction", but this line overwrites the
    // text on every open — so the translated default never survived to be seen.
    // Most callers pass nothing, which is exactly when it mattered.
    btn.textContent = confirmWords(opts);
    btn.classList.toggle("danger", !asks && opts.danger !== false);
    // "Cancel", unless the dialog says what not answering means ("Not now").
    $("confirmCancel").textContent = opts.cancelLabel || t("cancel");
    // opts.notice: words to read, with nothing to answer — the one button closes them (#762).
    $("confirmCancel").hidden = opts.notice === true;
    ui.pendingConfirm = () => settleAppConfirm(true);
    $("confirmOverlay").hidden = false;
    $("confirmText").scrollTop = 0; // Each warning starts with its own first line (#733).
    // Move focus into the dialog: the input for prompts, Cancel for dangerous
    // confirms (safe default), the confirm button otherwise. A prompt's
    // opts.select ([start, end]) chooses part of its words instead of all of
    // them: a rename's box chooses the last name, so typing over it keeps the
    // folders and the file's ending.
    const range = asks && Array.isArray(opts.select) ? opts.select : null;
    requestAnimationFrame(() => {
      const field = _fields ? Object.values(_fields)[0] : null;
      if (field) field.focus();
      else if (asks || _must !== null) {
        input.focus();
        if (range && typeof input.setSelectionRange === "function") input.setSelectionRange(range[0], range[1]);
        else input.select();
      }
      else if (dlg.dataset.tone === "danger") $("confirmCancel").focus();
      else btn.focus();
    });
  });
}

// The words of the confirm button: it says what it will do. A choice that does something else than the dialog says names it
// itself (`confirmLabel`), and the button says so while that one is pressed (#772).
function confirmWords(opts) {
  const pressed = _choice === null ? null : (opts.choices || []).find((c) => String(c.value) === _choice);
  return pressed?.confirmLabel || opts.confirmLabel || t("okAction");
}

// The choices of a "confirm-choice" dialog: one pressed at
// a time, as radio buttons are; opts.choice is pressed first, else the first
// one. opts.list lays a long list out as a column that scrolls.
function renderChoices(meta, opts) {
  const choices = Array.isArray(opts.choices) ? opts.choices : [];
  if (!choices.length) return;
  const first = choices.some((c) => String(c.value) === String(opts.choice)) ? String(opts.choice) : String(choices[0].value);
  _choice = first;
  meta.hidden = false;
  meta.innerHTML = `<div class="dlg-choices${opts.list ? " dlg-choices-list" : ""}" role="radiogroup" aria-label="${escapeHtml(opts.choiceLabel || "")}">`
    + (opts.choiceLabel ? `<span class="dlg-choices-label">${escapeHtml(opts.choiceLabel)}</span>` : "")
    + choices.map((c) => `<button type="button" class="dlg-choice" role="radio" data-t="confirm-choice"
        data-t-id="${escapeHtml(String(c.value))}" data-choice="${escapeHtml(String(c.value))}"
        aria-checked="${String(c.value) === first}">${escapeHtml(c.label)}</button>`).join("")
    + "</div>";
  const buttons = [...meta.querySelectorAll("[data-choice]")];
  buttons.forEach((b) => {
    b.onclick = () => {
      _choice = b.dataset.choice;
      buttons.forEach((x) => x.setAttribute("aria-checked", String(x === b)));
      $("confirmDelete").textContent = confirmWords(opts);
    };
  });
}

// The boxes of a "confirm-checks" dialog: any number ticked. opts.allLabel puts a first
// box that stands for all of them, the ones added later too; ticked, it greys the others
// out. opts.checked is "all" or the values ticked first; opts.emptyLabel says what an
// empty list means, so a dialog with nothing to tick does not look broken.
function renderChecks(meta, opts) {
  const choices = Array.isArray(opts.choices) ? opts.choices : [];
  const first = opts.checked === "all" ? [] : (Array.isArray(opts.checked) ? opts.checked : []).map(String);
  _checks = { all: opts.checked === "all" && !!opts.allLabel, picked: new Set(first), order: choices.map((c) => String(c.value)) };
  meta.hidden = false;
  const box = (attrs, label, on, off) => `<label class="dlg-check"><input type="checkbox" ${attrs}${on ? " checked" : ""}${off ? " disabled" : ""}><span>${escapeHtml(label)}</span></label>`;
  meta.innerHTML = `<div class="dlg-checks" role="group" aria-label="${escapeHtml(opts.choiceLabel || "")}">`
    + (opts.choiceLabel ? `<span class="dlg-choices-label">${escapeHtml(opts.choiceLabel)}</span>` : "")
    + (opts.allLabel ? box(`data-check-all data-t="confirm-check-all"`, opts.allLabel, _checks.all, false) : "")
    + choices.map((c) => box(`data-check="${escapeHtml(String(c.value))}" data-t="confirm-check" data-t-id="${escapeHtml(String(c.value))}"`,
      c.label, _checks.all || _checks.picked.has(String(c.value)), _checks.all)).join("")
    + (choices.length ? "" : `<span class="dlg-checks-empty">${escapeHtml(opts.emptyLabel || "")}</span>`)
    + "</div>";
  const all = meta.querySelector("[data-check-all]");
  const each = [...meta.querySelectorAll("[data-check]")];
  if (all) {
    all.onchange = () => {
      _checks.all = all.checked;
      each.forEach((b) => { b.disabled = all.checked; b.checked = all.checked || _checks.picked.has(b.dataset.check); });
    };
  }
  each.forEach((b) => {
    b.onchange = () => { if (b.checked) _checks.picked.add(b.dataset.check); else _checks.picked.delete(b.dataset.check); };
  });
}

// The boxes of a "confirm-fields" dialog: a few words or numbers asked with the question, each under its label — where a machine's cache
// is to be and how much it keeps, asked with the question that turns it on (the owner, 2026-11-03: "show such a window when turning on,
// and let the folder and the limits be set in it"). opts.fields: [{key, label, value, placeholder, kind: "text" | "number", suffix}].
// Enter in a box confirms, as it does in a prompt.
function renderFields(meta, opts) {
  const fields = (Array.isArray(opts.fields) ? opts.fields : []).filter((f) => f && f.key);
  if (!fields.length) return;
  meta.hidden = false;
  meta.innerHTML = `<div class="dlg-fields">${fields.map((f) => {
    const key = escapeHtml(String(f.key));
    const number = f.kind === "number";
    return `<label class="dlg-field"><span class="dlg-field-label">${escapeHtml(f.label || "")}</span>`
      + `<span class="dlg-field-box"><input type="${number ? "number" : "text"}"${number ? ' min="1" step="1" inputmode="numeric"' : ' spellcheck="false" autocomplete="off"'}`
      + ` data-field="${key}" data-t="confirm-field" data-t-id="${key}" value="${escapeHtml(String(f.value ?? ""))}" placeholder="${escapeHtml(f.placeholder || "")}">`
      + `${f.suffix ? `<span class="dlg-field-suffix">${escapeHtml(f.suffix)}</span>` : ""}</span></label>`;
  }).join("")}</div>`;
  _fields = Object.fromEntries([...meta.querySelectorAll("[data-field]")].map((box) => [box.dataset.field, box]));
  Object.values(_fields).forEach((box) => {
    box.onkeydown = (e) => { if (e.key === "Enter") { e.preventDefault(); settleAppConfirm(true); } };
  });
}

// The boxes' words as the dialog settles them, by key, trimmed.
function fieldsValue() {
  return Object.fromEntries(Object.entries(_fields || {}).map(([key, box]) => [key, String(box.value ?? "").trim()]));
}

// The ticks as the dialog settles them: "all", or the values ticked in the dialog's order.
function checksValue() {
  if (!_checks) return [];
  return _checks.all ? "all" : _checks.order.filter((v) => _checks.picked.has(v));
}

export function appConfirm(message, opts = {}) {
  return openDialog(message, opts, "confirm");
}

// A confirm that cannot be answered by a click: the dialog shows a box, and its confirm button stays off until what
// is typed in it is `phrase` (trimmed, exactly). For what the board cannot take back — a machine let go of, rebooted,
// switched off: a click is a reflex, a name typed is a decision, and typing it makes the operator read which machine
// it is (the owner, 2026-10-14: "just pressing the button is not enough — the machine's name must be typed").
// opts.detail puts the phrase above the box (the caller names it there); opts.placeholder is the box's own words.
// Resolves true or false, as appConfirm does.
export function appConfirmTyped(message, phrase, opts = {}) {
  return openDialog(message, { ...opts, must: phrase }, "confirm-typed");
}

// A confirm that asks which of several things are meant — the pools a consumer may call.
// opts.choices: [{value, label}], opts.checked: "all" or the values ticked first,
// opts.allLabel: the box for all of them, opts.emptyLabel: what an empty list means.
// Resolves "all", the ticked values as an array (maybe empty), or null on cancel.
export function appConfirmChecks(message, opts = {}) {
  return openDialog(message, opts, "confirm-checks");
}

// (A mode whose answer is one of several buttons — appChoose — served one
// question: where a controller cell's start reads its model from. The question
// went with the controller's cells in step 6.9, and the mode with it. A prompt
// that also offered choices — appPromptChoice — served an engine model's load,
// and went when the board stopped loading engine models itself: a model is
// reached through a cell in its engine (2026-09-26). The choices of
// appConfirmChoice, below, are choices inside the dialog, not answers that
// close it.)

// window.prompt() replacement: resolves the entered string, or null on cancel.
// The message becomes the dialog title (native prompts have no separate body);
// opts.value prefills the input, opts.placeholder/text are optional extras.
// opts.example: the placeholder is an example, which Tab does not take.
// opts.needed: the confirm stays off while the box is empty, these words beside it.
// opts.check(value) → {ok, words}: asked before the dialog settles, opts.checking
// beside the box meanwhile; a "no" keeps it open with its words (PromptGate).
export function appPrompt(message, opts = {}) {
  return openDialog(message, opts, "prompt");
}

// A confirm that also asks one of several choices — where a new cell runs, and
// for an engine the model it holds (docs/foreign-engines.md, cells in engines).
// opts.choices: [{value, label, confirmLabel}], opts.choice: pressed first, opts.choiceLabel:
// what they choose, opts.list: a long list as a scrolling column. confirmLabel: what the confirm button says while
// that choice is pressed, where it does not do what opts.confirmLabel says. Resolves the
// pressed choice's value as a string, or null on cancel.
export function appConfirmChoice(message, opts = {}) {
  return openDialog(message, opts, "confirm-choice");
}

// A confirm that asks a few words or numbers with it (renderFields): opts.fields. Resolves {key: words} — each box's words, trimmed — or
// null on cancel.
export function appConfirmFields(message, opts = {}) {
  return openDialog(message, opts, "confirm-fields");
}

// Words to take away, shown once: a client's key, and the setting of its program (#786). Each of opts.copies — [{label, text, said}], the main button's first — copies
// its text by opts.copy and leaves the dialog, which says `said` then; opts.note is a line under the buttons. Only the cancel button and Escape close it, not a press
// beside it: what it shows is shown nowhere again. Resolves when it is closed.
export function appCopies(message, opts) {
  return openDialog(message, { ...opts, danger: false, confirmLabel: opts.copies[0].label }, "copies");
}

// Resolve the pending dialog (ok=true → confirmed / input submitted). Returns
// whether one was pending — closeConfirmModal calls this first so Cancel/
// Escape/overlay-click resolve the promise instead of leaving it hanging.
export function settleAppConfirm(ok) {
  KEYS.spend();
  // A confirm that waits for typed words is not confirmed by anything else: the call comes back as "a dialog is
  // pending" and the dialog stays open.
  if (ok && _must !== null && _resolve && !typedMatches($("confirmInput").value)) return true;
  // A prompt's gate, the same way: an empty box that is needed, or words being asked about, stay; words not asked about yet are asked first,
  // and the answer settles the dialog or keeps it open.
  if (ok && _gate && _resolve && _mode === "prompt") {
    const typed = $("confirmInput").value;
    if (_gate.holds(typed)) return true;
    if (_gate.asks(typed)) { askGate(typed); return true; }
  }
  // The main button of a "copies" dialog copies, as its other ones do, and the dialog stays.
  if (ok && _copies && _resolve) { _copies.take(0); return true; }
  const resolve = _resolve;
  _resolve = null;
  const value = _mode === "prompt" ? (ok ? $("confirmInput").value : null)
      : _mode === "confirm-choice" ? (ok ? _choice : null)
      : _mode === "confirm-checks" ? (ok ? checksValue() : null)
      : _mode === "confirm-fields" ? (ok ? fieldsValue() : null)
      : !!ok;
  _mode = "confirm";
  _must = null;
  _fields = null;
  _gate = null;
  _copies?.close();
  _copies = null;
  syncGate();
  $("confirmOverlay").hidden = true;
  $("confirmInput").hidden = true;
  $("confirmDelete").disabled = false;
  const hint = $("confirmInputHint");
  if (hint) hint.hidden = true;
  const meta = $("confirmMeta");
  if (meta) { meta.hidden = true; meta.innerHTML = ""; }
  $("confirmDelete").classList.remove("danger");
  // Legacy openers write the fields but not this caption: it goes back, and so does the button a notice does without.
  $("confirmCancel").textContent = t("cancel");
  $("confirmCancel").hidden = false;
  // Legacy openers (service action, save/restart) write the
  // dialog fields directly and expect the destructive look.
  $("confirmOverlay").querySelector(".modal").dataset.tone = "danger";
  ui.pendingConfirm = null;
  KEYS.give();
  if (!resolve) return false;
  resolve(value);
  return true;
}
