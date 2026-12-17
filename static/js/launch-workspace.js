import { CaravanIcon } from "./caravan-icons.js";
import { t } from "./i18n.js";
import { escapeHtml } from "./utils.js";
import { EngineNote } from "./engine-note.js";
import { ModelSources } from "./model-sources.js";

/** What the machine page's launch block says of a model: its three texts and the engine's note, each with its absence named, the pair of
 *  jump links, the how-to of a launch. The stage of the launch path shows them (issue #276, the owner's variant 1: the texts are the Model
 *  node's list of rows — an empty one a single line with its press, a written one the width of the stage; issue #104 had made them three
 *  columns, and two empty cards took two thirds of the block to say nothing), for the assembly being built (launch-stage.js) and for a saved
 *  one (launch-cell-stage.js) alike. */
export class LaunchWorkspace {
  /** The three texts the owner keeps on a model (models-page.js NOTE_FIELDS), all shown for the model picked
   *  (issue #12, the owner: "когда выбрал модель - у нас же 3 вида коментов к модели вроде - их надо все тут в этом
   *  состоянии выводить"). `from` names the map the page read each from (/api/model-notes: notes, params, comments); `word`, `mark` and `empty`
   *  are what its row is headed with and what it says when it holds nothing.
   *
   *  All three are written here (issue #276: «Все три текста пишутся здесь, тем же полем, которое Comment уже открывает» — issue #186 had
   *  asked for the comment alone). `hint` is the same word models-page.js NOTE_FIELDS keeps its editor with — one key for one field, so the
   *  two pages cannot say different things of one text. The press that adds a text is one word for all three (`ADD`): the row's own head
   *  already names the text, so the button says only what it does, where /models' button carries the name itself. The words `save`, `cancel`
   *  and `edit` are the page's own generic ones, so this asks for no new word of its own. */
  static FIELDS = [
    { id: "note", from: "texts", word: "launchTabNote", mark: CaravanIcon.html("note"), empty: "launchDescriptionEmpty", hint: "mdlNotePlaceholder" },
    { id: "params", from: "params", word: "launchTabParams", mark: CaravanIcon.html("build"), empty: "launchParamsEmpty", hint: "mdlParamsPlaceholder" },
    { id: "comment", from: "comments", word: "launchTabComment", mark: CaravanIcon.html("comment"), empty: "launchCommentEmpty", hint: "mdlCommentPlaceholder" },
  ];

  /** The one word the press that adds a text says (issue #276's mockup: «＋ Add» on every empty row). */
  static ADD = "launchTextAdd";

  /** The texts as the Model node of the launch path lays them (issue #276, the owner's variant 1 «Список вместо трёх колонок»): three rows
   *  one under another, each its mark and word at the start, its text the width of the stage, its press at the end — an empty one a single
   *  line, never a card of 150 px saying nothing. Each names its own absence (`fieldPanel`) — dim when it is empty, so a row that says
   *  nothing reads as nothing said, not as a text. Notes not read yet are a reading, never empty texts. */
  static rows(name, notes) {
    const said = notes || { texts: null, params: null, comments: null, unread: false };
    return `<div class="launch-texts" data-t="machine-build-texts" data-t-id="${escapeHtml(name)}">${LaunchWorkspace.FIELDS.map((f) => {
      const panel = LaunchWorkspace.fieldPanel(name, said, f);
      return `<section class="launch-text${panel.empty ? " is-empty" : ""}" data-t="machine-build-text" data-t-id="${f.id}" data-t-state="${panel.state}">`
        + `<b class="launch-text-name"><span aria-hidden="true">${f.mark}</span> ${escapeHtml(t(f.word))}</b>${panel.html}</section>`;
    }).join("")}</div>`;
  }

  /** One model text as its panel body, with the absence named (issue #41): unread, still reading, empty and said are four
   *  different answers (`state`), never one drawn as another. `empty` says whether its row should dim.
   *
   *  Every text is written here (issue #276), so each has two answers more: the box open (`editing`) and a save on its way (`saving`). The
   *  order of the questions is the order of what the page knows: a text not read yet (unread) or not read for this model (reading) offers
   *  nothing to write — a box over a text the page has not read would save over it, the same rule hf-comments.js states for /hf — and only a
   *  read text is empty or said. The empty place is its absence in words and the press that opens the box, never a field of its own: the box
   *  stands only where the operator pressed, and goes when the words are saved, so an empty place after a save is a place with nothing said,
   *  not a field (issue #186, the owner: «пустое место после сохранения не остаётся полем ввода»). */
  static fieldPanel(name, notes, f) {
    const attrs = `data-t="machine-model-said" data-t-id="${escapeHtml(name)}"`;
    if (notes.unread) return { html: `<p class="launch-description-status" ${attrs} data-t-state="unread">${escapeHtml(t("launchDescriptionUnread"))}</p>`, empty: false, state: "unread" };
    if (notes[f.from] == null) return { html: `<p class="launch-description-status" ${attrs} data-t-state="reading">${escapeHtml(t("launchDescriptionReading"))}</p>`, empty: false, state: "reading" };
    if (LaunchWorkspace.boxOpen(notes, name, f.id)) return LaunchWorkspace.editPanel(name, notes, f);
    const text = String((notes[f.from] || {})[name] ?? "").trim();
    if (!text) {
      return { html: `<p class="launch-description-status" data-t-state="empty">${escapeHtml(t(f.empty))}</p>${LaunchWorkspace.openHtml(name, f, "add")}`,
               empty: true, state: "empty" };
    }
    const prose = `<div class="launch-text-prose">${text.split(/\n+/).filter((part) => part.trim()).map((part) => `<p>${escapeHtml(part.trim())}</p>`).join("")}</div>`;
    return { html: `${prose}${LaunchWorkspace.openHtml(name, f, "edit")}`, empty: false, state: "said" };
  }

  /** Whether the box of text `field` stands for model `name`: it stands for the one model and the one text the page is writing, so a box opened
   *  for one model is never drawn on another one's row, and its words wait there for the operator to come back (only a save or Escape lets
   *  them go). */
  static boxOpen(notes, name, field) {
    return !!notes.editing && notes.editing.model === name && notes.editing.field === field;
  }

  /** The press that makes an absence a box: the one word that adds a text with none (`ADD` — the row's head already names the text), or the
   *  ✎ over the words there already (`edit`) — the same mark /models opens its editor with, under the same word. */
  static openHtml(name, f, which) {
    const who = LaunchWorkspace.who(name, f);
    if (which === "add") {
      return `<button type="button" class="launch-text-btn" data-model-text="edit" ${who} data-t="machine-build-text-add" data-t-id="${f.id}">`
        + `${CaravanIcon.html("add")} ${escapeHtml(t(LaunchWorkspace.ADD))}</button>`;
    }
    return `<button type="button" class="launch-text-btn is-mark" data-model-text="edit" ${who} data-t="machine-build-text-edit" data-t-id="${f.id}"`
      + ` title="${escapeHtml(t("edit"))}" aria-label="${escapeHtml(t("edit"))}">${CaravanIcon.html("edit")}</button>`;
  }

  /** The box's words for the page's presses: which model's text this is (the model's folder, the one key /models keeps the same text under, so
   *  all its quants share it) and which of the three texts. */
  static who(name, f) {
    return `data-model-text-for="${escapeHtml(name)}" data-model-text-field="${f.id}"`;
  }

  /** The box itself: what was typed, the press that saves it, the press that lets it go, and the longest the controller keeps (it said so:
   *  /api/model-notes `limits`). A save on its way is its own state — the box stays with its words, its press is shut, so the same words are
   *  not sent twice — and a refusal leaves the words where they are (the page says why in a word of its own). */
  static editPanel(name, notes, f) {
    const edit = notes.editing;
    const who = LaunchWorkspace.who(name, f);
    const most = Number(notes.limits?.[f.id]) || 0;
    const state = edit.saving ? "saving" : "editing";
    return {
      html: `<div class="launch-text-box" data-t="machine-build-text-box" data-t-id="${f.id}" data-t-state="${state}">`
        + `<textarea class="launch-text-input" data-model-text-input ${who} data-t="machine-build-text-input" data-t-id="${f.id}" rows="3"`
        + `${most ? ` maxlength="${most}"` : ""} placeholder="${escapeHtml(t(f.hint))}" aria-label="${escapeHtml(t(f.word))}">${escapeHtml(edit.draft)}</textarea>`
        + `<span class="launch-text-actions"><button type="button" class="launch-text-btn" data-model-text="save" ${who}`
        + ` data-t="machine-build-text-save" data-t-id="${f.id}"${edit.saving ? " disabled" : ""}>${escapeHtml(t("save"))}</button>`
        + `<button type="button" class="launch-text-btn" data-model-text="cancel" ${who}`
        + ` data-t="machine-build-text-cancel" data-t-id="${f.id}">${escapeHtml(t("cancel"))}</button></span></div>`,
      empty: false,
      state,
    };
  }

  /** The box being typed in, wherever the page has one: its model, its text, and where the caret stood. A drawing replaces the block — the
   *  page whole (machine-head.js `MachinePanes.replace`) or the stage alone (machine-models.js `patchBuild`) — and a box replaced under the
   *  keyboard loses its caret, so both ask this and give the answer back (`LaunchWorkspace.resume`). The words are not asked here: every
   *  drawing writes them out of the page's own draft (MachineModelsChoice.editing), so they cannot be lost, only the caret can. */
  static typedIn(doc) {
    const box = doc?.activeElement;
    if (!box?.matches?.("[data-model-text-input]")) return null;
    return { model: String(box.dataset.modelTextFor ?? ""), field: String(box.dataset.modelTextField ?? ""),
             start: Number(box.selectionStart) || 0, end: Number(box.selectionEnd) || 0 };
  }

  /** The keyboard given back to the box `typed` names: true when the box is there to take it. Looked for by what it says of itself, as the
   *  page's other typed boxes are (machine-head.js `MachinePanes.resume`): a model's name is no place for a selector. */
  static resume(root, typed) {
    if (!typed?.model || !typed?.field) return false;
    const box = [...(root?.querySelectorAll?.("[data-model-text-input]") || [])]
      .find((el) => el.dataset.modelTextFor === typed.model && el.dataset.modelTextField === typed.field);
    if (!box) return false;
    box.focus?.();
    box.setSelectionRange?.(typed.start, typed.end);
    return true;
  }

  /** The engine's note as its panel body (issue #53), with the absence named: the owner's description of the runner the assembly runs
    *  on, the same text the engine editor keeps (issue #52). The note is read from the one store — the /api/model-notes "runners"
    *  rows the engine-icon rows already carry — by the engine's Permanent ID, never a second copy. Until the owner writes one, the
    *  engine's own description stands there (issue #143, `default`: InferSSD's — what it takes and what to expect). A reading not made
    *  yet says so; a read engine with neither says so in its own words, never invented text. `empty` says the panel holds nothing.
    *
    *  The note is written here too (issue #279, the owner's variant 3: «заметка — одной строкой с кнопкой»), by the same box the model's
    *  texts open (`editPanel`): the absence is one line with its press (`＋ Add note`), a note already kept wears the ✎ that opens the box
    *  over it. `notes` carries the page's open box and the lengths the controller keeps; the engine's note shares the owner-note limit
    *  the model's comment has (notes.rs: one limit for both, issue #52). The press names the engine by its Permanent ID and the field
    *  `engineNote`, so the page's one text handler (machine-models.js) answers it as it answers a model's text. */
  static ENGINE_FIELD = { id: "engineNote", word: "engineGroupNote", hint: "engineGroupNotePlaceholder" };

  static enginePanel(id, rows, notes = null) {
    const attrs = `data-t="cell-engine-note" data-t-id="${escapeHtml(id)}"`;
    if (!Array.isArray(rows)) return { html: `<p class="cw-empty" ${attrs} data-t-state="reading">${escapeHtml(t("cwEngineNoteReading"))}</p>`, empty: false };
    const f = LaunchWorkspace.ENGINE_FIELD;
    if (notes && LaunchWorkspace.boxOpen(notes, id, f.id)) {
      const limits = { ...(notes.limits || {}), engineNote: notes.limits?.comment };
      return LaunchWorkspace.editPanel(id, { ...notes, limits }, f);
    }
    const own = EngineNote.noteOf(rows, id);
    const note = own ?? EngineNote.ownWords(EngineNote.rowOf(rows, id), t);
    const press = LaunchWorkspace.engineOpenHtml(id, own === null ? "add" : "edit");
    if (note === null) return { html: `<p class="cw-empty" ${attrs} data-t-state="empty">${escapeHtml(t("cwEngineNoteEmpty"))}</p>${press}`, empty: true };
    const prose = note.split(/\n+/).filter((part) => part.trim()).map((part) => `<p>${escapeHtml(part.trim())}</p>`).join("");
    return { html: `<div class="launch-text-prose" ${attrs} data-t-state="${own === null ? "default" : "said"}">${prose}</div>${press}`, empty: false };
  }

  /** The press that writes the engine's note (issue #279): the one word that adds a note with none (`launchEngineNoteAdd` — the line has no
    *  head naming the text, so the button carries the name), or the ✎ over a note already kept — the same mark the model's texts and /models
    *  open their editor with. It names the engine and the field `engineNote`, the hooks the page's one text handler answers. */
  static engineOpenHtml(id, which) {
    const who = `data-model-text-for="${escapeHtml(id)}" data-model-text-field="engineNote"`;
    if (which === "add") {
      return `<button type="button" class="launch-text-btn" data-model-text="edit" ${who} data-t="machine-build-engine-note-add" data-t-id="${escapeHtml(id)}">`
        + `${CaravanIcon.html("add")} ${escapeHtml(t("launchEngineNoteAdd"))}</button>`;
    }
    return `<button type="button" class="launch-text-btn is-mark" data-model-text="edit" ${who} data-t="machine-build-engine-note-edit" data-t-id="${escapeHtml(id)}"`
      + ` title="${escapeHtml(t("edit"))}" aria-label="${escapeHtml(t("edit"))}">${CaravanIcon.html("edit")}</button>`;
  }

  /** Jump links from the selected model to the two pages that already take ?q= (issue #18, the owner: "чтобы вот я выбрал
   *  к примеру какую то модель - и есть кнопка перехода в /models и /hf где эта модель будет уже введена или выделена").
   *  /models is asked by the model's folder (its row, every quant of it); /hf by its repository (vendor/model) — and of a model whose
   *  files come from several authors, by its name, which is how /hf lists every author's build: the link shows which there are instead
   *  of choosing one of them and calling it the model's (#165). A model with no repository to open and no name /hf can be asked by
   *  gives no /hf link; absence is "" — no button to nowhere. They open in a NEW tab and stand in the facts' row, each with its mark
   *  (issue #32, the owner: «в другой вкладке… убери эти кнопки в ряд с "💬 LLM 🎓 1049k 112.4 GB" и добавь им эмодзи: 🤗 📦»):
   *  the machine's page stays where it was. */
  static jumps(line) {
    const name = String(line?.name || "").trim();
    const repo = ModelSources.hf(line?.sources, name);
    const models = name ? `/models?q=${encodeURIComponent(name)}` : "";
    const hf = repo ? `/hf?q=${encodeURIComponent(repo)}` : "";
    if (!models && !hf) return "";
    const link = (href, word, hook, mark) => href
      ? `<a class="launch-model-jump" href="${href}" target="_blank" rel="noopener" data-t="${hook}" data-t-id="${escapeHtml(name)}"><span aria-hidden="true">${mark}</span>${escapeHtml(t(word))}</a>` : "";
    return `<nav class="launch-model-jumps" aria-label="${escapeHtml(t("launchJumpsLabel"))}">${link(models, "launchJumpModels", "machine-model-jump-models", CaravanIcon.html("models"))}${link(hf, "launchJumpHf", "machine-model-jump-hf", CaravanIcon.html("hf"))}</nav>`;
  }

  /** The three steps of a launch, each with what to do and a hint under it, in the order they are taken. */
  static HOW = [["machineBuildHowPick", "machineBuildHowPickHint"], ["machineBuildHowParts", "machineBuildHowPartsHint"], ["machineBuildHowPlace", "machineBuildHowPlaceHint"]];

  /** How a launch is made while no model is picked (issue #86, the owner's variant В of 2026-11-14): three steps with a hint under each,
   *  in the stage of the launch path, which keeps its height — it keeps the page from jumping when a model is picked. The third step names
   *  the power switch by its own label (launch-switch-state.js), so the two never say two words for one switch. */
  static howHtml() {
    const power = t("launchSafetyPower");
    return `<ol class="launch-workspace-how" data-t="machine-build-how" aria-label="${escapeHtml(t("machineBuildTitle"))}">`
      + LaunchWorkspace.HOW.map(([what, hint], at) => `<li class="launch-workspace-how-step" data-t="machine-build-how-step" data-t-id="${at + 1}">`
        + `<span class="launch-workspace-how-mark" aria-hidden="true">${at + 1}</span><strong>${escapeHtml(t(what, { power }))}</strong>`
        + `<span>${escapeHtml(t(hint))}</span></li>`).join("")
      + "</ol>";
  }
}
