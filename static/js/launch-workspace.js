import { CaravanIcon } from "./caravan-icons.js";
import { t } from "./i18n.js";
import { escapeHtml } from "./utils.js";
import { EngineNote } from "./engine-note.js";
import { ModelSources } from "./model-sources.js";
import { MODEL_TEXT } from "./model-text.js";
import { StageParts } from "./stage-parts.js";

/** What the machine page's launch block says of a model: its three texts and the engine's note, each with its absence named, the pair of
 *  jump links, the how-to of a launch. The stage of the launch path shows them (issue #747, the owner's «2 · Одна карточка»: the texts are the
 *  parts of one card, one under another, an empty one a single line with its press by its words; a list of three framed rows until then,
 *  issue #276), for the assembly being built (launch-stage.js) and for a saved one (launch-cell-stage.js) alike. */
export class LaunchWorkspace {
  /** The three texts the owner keeps on a model (models-page.js NOTE_FIELDS), all shown for the model picked
   *  (issue #12, the owner: "когда выбрал модель - у нас же 3 вида коментов к модели вроде - их надо все тут в этом
   *  состоянии выводить"). `from` names the map the page read each from (/api/model-notes: notes, params, comments); `word`, `mark` and `none`
   *  are what its part is headed with and what it says when it holds nothing.
   *
   *  All three are written here (issue #276: «Все три текста пишутся здесь, тем же полем, которое Comment уже открывает» — issue #186 had
   *  asked for the comment alone). `hint` is the same word models-page.js NOTE_FIELDS keeps its editor with — one key for one field, so the
   *  two pages cannot say different things of one text. The press that adds a text is one word for all three (`ADD`): the row's own head
   *  already names the text, so the button says only what it does, where /models' button carries the name itself. The words `save`, `cancel`
   *  and `edit` are the page's own generic ones, so this asks for no new word of its own. */
  static FIELDS = [
    { id: "note", from: "texts", word: "launchTabNote", mark: CaravanIcon.html("note"), none: "launchDescriptionNone", hint: "mdlNotePlaceholder" },
    { id: "params", from: "params", word: "launchTabParams", mark: CaravanIcon.html("build"), none: "launchParamsNone", hint: "mdlParamsPlaceholder" },
    { id: "comment", from: "comments", word: "launchTabComment", mark: CaravanIcon.html("comment"), none: "launchCommentNone", hint: "mdlCommentPlaceholder" },
  ];

  /** The one word the press that adds a text says (issue #276's mockup: «＋ Add» on every empty row). */
  static ADD = "launchTextAdd";

  /** The texts as the Model node of the launch path lays them (issue #747): the parts of one card (stage-parts.js), each its mark and its word
   *  over its text with the pencil beside them — an empty one a single line, its absence and the press by it. Each names its own absence
   *  (`fieldPanel`). Notes not read yet are a reading, never empty texts. */
  static rows(name, notes) {
    const said = notes || { texts: null, params: null, comments: null, unread: false };
    return StageParts.cardHtml(LaunchWorkspace.FIELDS.map((f) => {
      const { state, beside, body } = LaunchWorkspace.fieldPanel(name, said, f);
      return { mark: f.mark, word: t(f.word), beside, body, quiet: state === "empty", attrs: `data-t="machine-build-text" data-t-id="${f.id}" data-t-state="${state}"` };
    }), `data-t="machine-build-texts" data-t-id="${escapeHtml(name)}"`);
  }

  /** One model text as its part of the card — what stands beside its name (`beside`) and under it (`body`) —, with the absence named (issue
   *  #41): unread, still reading, empty and said are four different answers (`state`), never one drawn as another.
   *
   *  Every text is written here (issue #276), so each has two answers more: the box open (`editing`) and a save on its way (`saving`), in the
   *  place of the text (issue #747). The order of the questions is the order of what the page knows: a text not read yet (unread) or not read
   *  for this model (reading) offers nothing to write — a box over a text the page has not read would save over it, the same rule
   *  hf-comments.js states for /hf — and only a read text is empty or said. The empty place is its absence in words and the press that opens
   *  the box, never a field of its own: the box stands only where the operator pressed, and goes when the words are saved, so an empty place
   *  after a save is a place with nothing said, not a field (issue #186, the owner: «пустое место после сохранения не остаётся полем ввода»). */
  static fieldPanel(name, notes, f) {
    const absent = (state, word, press = "") => ({ state, body: "",
      beside: `<span data-t="machine-model-said" data-t-id="${escapeHtml(name)}" data-t-state="${state}">${escapeHtml(t(word))}</span>${press}` });
    if (notes.unread) return absent("unread", "launchDescriptionUnread");
    if (notes[f.from] == null) return absent("reading", "launchDescriptionReading");
    if (LaunchWorkspace.boxOpen(notes, name, f.id)) {
      const { state, html } = LaunchWorkspace.editPanel(name, notes, f);
      return { state, beside: "", body: html };
    }
    const text = String((notes[f.from] || {})[name] ?? "").trim();
    if (!text) return absent("empty", f.none, LaunchWorkspace.openHtml(name, f, "add"));
    return { state: "said", beside: LaunchWorkspace.openHtml(name, f, "edit"), body: MODEL_TEXT.html(name, f.id, text) };
  }

  /** Whether the box of text `field` stands for model `name`: it stands for the one model and the one text the page is writing, so a box opened
   *  for one model is never drawn on another one's row, and its words wait there for the operator to come back (only a save or Escape lets
   *  them go). */
  static boxOpen(notes, name, field) {
    return !!notes.editing && notes.editing.model === name && notes.editing.field === field;
  }

  /** The press that makes an absence a box: the one word that adds a text with none (`ADD`), or the pencil over the words there already
   *  (`edit`) — the same mark /models opens its editor with, under the same word. Three parts have the same presses, so each says to a screen
   *  reader which text is its own; the pencil says it in its hover too. `adds`: the word that adds where the part is not headed with the name of
   *  the text (the engine's own description, `enginePart`). */
  static openHtml(name, f, which, adds = LaunchWorkspace.ADD) {
    const add = which === "add", word = t(add ? adds : "edit"), said = escapeHtml(`${t(f.word)}: ${word}`);
    const hook = add ? 'data-t="machine-build-text-add"' : 'data-t="machine-build-text-edit"';
    return `<button type="button" class="stage-press${add ? "" : " is-mark"}" data-model-text="edit" ${LaunchWorkspace.who(name, f)}`
      + ` ${hook} data-t-id="${f.id}" aria-label="${said}"${add ? "" : ` title="${said}"`}>`
      + `${CaravanIcon.html(which)}${add ? escapeHtml(word) : ""}</button>`;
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
   *  page's other typed boxes are (machine-head.js `MachinePanes.resume`): a model's name is no place for a selector. A box saved or let go
   *  gives the keyboard to the press that opens it again. */
  static resume(root, typed) {
    if (!typed?.model || !typed?.field) return false;
    const own = (what) => [...(root?.querySelectorAll?.(what) || [])]
      .find((el) => el.dataset.modelTextFor === typed.model && el.dataset.modelTextField === typed.field);
    const box = own("[data-model-text-input]");
    if (!box) own('[data-model-text="edit"]')?.focus?.({ preventScroll: true });
    if (!box) return false;
    box.focus?.();
    box.setSelectionRange?.(typed.start, typed.end);
    return true;
  }

  /** The engine's note as a part of its step's card (issue #53, drawn as the model's texts are since #748): the owner's text on the engine the
    *  build runs on, the same one the engine editor keeps (issue #52), one for all the versions of the engine. It is read from the one store — the
    *  /api/model-notes "runners" rows — by the engine's Permanent ID, never a second copy. Until the owner writes one, the engine's own
    *  description stands there under its own name (issue #143: InferSSD's — what it takes and what to expect), with the press that adds a note. A
    *  reading not made yet, or one that failed, says so and offers nothing to write (`EngineNote.unread`: `rows` or the engines' `catalog` is not read;
    *  `failed` is that of the catalog, issue #772); a read engine with neither says that none was added, never invented text.
    *
    *  It is written here too (issue #279), by the same box the model's texts open (`editPanel`), by an administrator (`editable`): the press names
    *  the engine by its Permanent ID and the field `engineNote`, so the page's one text handler (machine-models.js) answers it as it answers a
    *  model's text. `notes` carries the page's open box and the lengths the controller keeps: the engine's note shares the limit of the model's
    *  comment (notes.rs, issue #52). */
  static ENGINE_FIELD = { id: "engineNote", word: "engineNoteTitle", hint: "engineNoteHint" };

  /** `line`: the part keeps to one line (the build window's, over its tiles, which nothing moves but the person's own press): what is written is
   *  cut there, with the press that shows it whole; `open` is whether it was pressed — the page keeps that (build-id-grid.js `openNote`). */
  static enginePart(id, rows, notes, { editable = false, line = null, catalog = null, failed = false } = {}) {
    const f = LaunchWorkspace.ENGINE_FIELD;
    const part = (state, over) => ({ mark: CaravanIcon.html("note"), word: t(f.word), ...over, attrs: `data-t="machine-build-engine-note" data-t-id="${escapeHtml(id)}" data-t-state="${state}"` });
    if (EngineNote.unread(rows, catalog, id)) {
      const state = (Array.isArray(rows) ? failed : notes?.unread) ? "unread" : "reading";
      return part(state, { beside: `<span data-t-state="${state}">${escapeHtml(t(state === "unread" ? "cwEngineNoteUnread" : "cwEngineNoteReading"))}</span>` });
    }
    if (notes && LaunchWorkspace.boxOpen(notes, id, f.id)) {
      const { state, html } = LaunchWorkspace.editPanel(id, { ...notes, limits: { ...(notes.limits || {}), engineNote: notes.limits?.comment } }, f);
      return part(state, { body: html });
    }
    const press = (which, adds) => (editable ? LaunchWorkspace.openHtml(id, f, which, adds) : "");
    const own = EngineNote.noteOf(rows, id), text = own ?? EngineNote.ownWords(EngineNote.rowOf(rows, id), t);
    if (text === null) return part("empty", { beside: `<span data-t-state="empty">${escapeHtml(t("engineNoteNone"))}</span>${press("add")}`, quiet: true });
    const said = text.split(/\n+/).map((words) => words.trim()).filter(Boolean).map(escapeHtml);
    const head = own === null ? { word: t("engineAboutTitle") } : {}, change = own === null ? press("add", "launchEngineNoteAdd") : press("edit");
    const whole = line ? `<button type="button" class="stage-press" data-engine-note-open="${escapeHtml(id)}" data-t="machine-build-engine-note-open" data-t-id="${escapeHtml(id)}" aria-expanded="${!!line.open}">${escapeHtml(t(line.open ? "collapse" : "mdlShowAll"))}</button>` : "";
    return part(own === null ? "default" : "said", line && !line.open ? { ...head, quiet: true, beside: `<span class="stage-part-cut">${said.join(" ")}</span>${whole}${own === null ? "" : change}` }
      : { ...head, beside: change + whole, body: said.map((words) => `<p>${words}</p>`).join("") });
  }

  /** Jump links from the selected model to the two pages that already take ?q= (issue #18, the owner: "чтобы вот я выбрал
   *  к примеру какую то модель - и есть кнопка перехода в /models и /hf где эта модель будет уже введена или выделена").
   *  /models is asked by the model's folder (its row, every quant of it); /hf by its repository (vendor/model) — and of a model whose
   *  files come from several authors, by its name, which is how /hf lists every author's build: the link shows which there are instead
   *  of choosing one of them and calling it the model's (#165). A model with no repository to open and no name /hf can be asked by
   *  gives no /hf link; absence is "" — no button to nowhere. They open in a NEW tab and stand at the end of the facts' row, each with its mark
   *  (issue #32, the owner: «в другой вкладке… убери эти кнопки в ряд с "💬 LLM 🎓 1049k 112.4 GB" и добавь им эмодзи: 🤗 📦»):
   *  the machine's page stays where it was. */
  static jumps(line) {
    const name = String(line?.name || "").trim();
    const repo = ModelSources.hf(line?.sources, name);
    const models = name ? `/models?q=${encodeURIComponent(name)}` : "";
    const hf = repo ? `/hf?q=${encodeURIComponent(repo)}` : "";
    if (!models && !hf) return "";
    const link = (href, word, hook, mark) => href
      ? `<a class="stage-link" href="${href}" target="_blank" rel="noopener" data-t="${hook}" data-t-id="${escapeHtml(name)}"><span aria-hidden="true">${mark}</span>${escapeHtml(t(word))}</a>` : "";
    return `<nav aria-label="${escapeHtml(t("launchJumpsLabel"))}">${link(models, "launchJumpModels", "machine-model-jump-models", CaravanIcon.html("models"))}${link(hf, "launchJumpHf", "machine-model-jump-hf", CaravanIcon.html("hf"))}</nav>`;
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
