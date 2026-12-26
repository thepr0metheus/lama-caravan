// What a person wrote of a model, as the Model step of the launch block shows it (issue #747, step 3; the owner's choice of 2026-12-22, «2 · Одна
// карточка»): in a line «name (explanation): value» of the recommended parameters the name is bold and the explanation quiet, a number stands with
// its name where the text has it, a command stands on a plate with a press that copies it (launch-command.js), and more than four lines are three
// and a press for the rest. An address is a link in every one of the three texts. Only the showing changes: the text kept and the field that writes
// it stay as they are, the words and the numbers are read in the order they were written in, and what no rule here knows stays plain words.
import { CaravanIcon } from "./caravan-icons.js";
import { t } from "./i18n.js";
import { LaunchCommand } from "./launch-command.js";
import { copyText, escapeHtml } from "./utils.js";

export class ModelText {
  /** A text of more lines than `LONG` is shown by its first `SHORT`. */
  static LONG = 4;
  static SHORT = 3;

  /** A line of a text; a command broken over several by `\` at their ends is one. */
  static ROW = /(?:\\[\s\S]|[^\n])+/g;
  /** «Name (explanation): value». The name is one phrase: a colon in an address or in a time names nothing, nor does one after a whole sentence. */
  static NAMED = /^((?:(?![.;!?]\s)[^:("{}<>=`]){2,60}?)(?:\s*\(([^()]*)\))?:\s+(\S[\s\S]*)$/;

  /** Where a marked word may begin: at the text's own beginning, or after one of these. */
  static BEFORE = /[\s([,;:"'«„“‘—–]/;
  /** An address. The sign or the bracket after it is not of it; a bracket is, with its pair. */
  static LINK = {
    is: /https?:\/\/(?:[^\s<>"«»`()[\]]|\([^\s()]*\)|\[[^\s[\]]*\])*(?:[^\s<>"«»`()[\].,;:!?'…]|\([^\s()]*\)|\[[^\s[\]]*\])/y,
    html: ([url]) => {
      const address = escapeHtml(url);
      return `<a class="stage-text-link" href="${address}" target="_blank" rel="noopener" title="${address}" data-t="machine-build-text-link" data-t-id="${address}">`
        + `${address.replace(/^https?:\/\/(?:www\.)?/, "")}</a>`;
    },
  };
  /** A sign of the text the eye is spared: it takes no room, and stands in the text for whoever takes it with the mouse, or `temperature=0.7` is copied without its «=» (#772). */
  static unseen(sign) { return `<span class="model-text-unseen">${sign}</span>`; }

  /** A number with the name of its parameter: `temperature 0.7`, `top_p=0.95`. One of a range, of a pair or of a version is not one number. */
  static NUMBER = {
    is: /([Tt]emperature|temp|[a-z][a-z0-9]*(?:_[a-z0-9]+)+)(\s*=\s*|\s+)(-?\d+(?:[.,]\d+)?)(?![\w%]|[.,]?\d|\s*[–/-]\s*\d)/y,
    html: ([, name, sign, number]) => `<span class="model-text-number">${name}${sign.includes("=") ? ModelText.unseen(sign) : " "}<b>${number}</b></span>`,
  };
  /** A word of a program, whole: a flag with its number, `$NAME`, `{…}`, `<…>`, a file, a parameter's name. A short one is not broken. */
  static CODE = {
    is: new RegExp(String.raw`(?:${[
      String.raw`--?[A-Za-z][\w-]*(?:/--?[A-Za-z][\w-]*)*(?:[ =](?:-?\d+(?:\.\d+)?(?!,\d)|on|off|auto))?`,
      String.raw`\$[A-Z_][A-Z0-9_]*`,
      String.raw`\{(?:[^{}]|\{[^{}]*\})*\}`,
      String.raw`<[^<>\s]+>(?:[^\s<>]*<[^<>\s]+>)*`,
      String.raw`(?:[\w.-]+/)*[\w.-]+\.(?:gguf|safetensors|json|jinja|py|sh)`,
      String.raw`(?:[a-z][a-z0-9]*(?:_[a-z0-9]+)+|[A-Z][A-Z0-9]*(?:_[A-Z0-9]+)+)(?:=(?:"[^"\s]*"|[\w+-]+(?:\.[\w+-]+)*))?`,
    ].join("|")})(?=$|[\s)\]»"'”’,;:!?…]|\.(?:\s|$))`, "y"),
    html: ([word]) => `<code${word.length > 40 ? "" : ' class="is-whole"'}>${escapeHtml(word)}</code>`,
  };

  /** `text` with what `kinds` know marked where it stands, and the rest of it words. */
  static shown(text, kinds) {
    let html = "", from = 0;
    for (let at = 0; at < text.length; at += 1) {
      if (at && !ModelText.BEFORE.test(text[at - 1])) continue;
      for (const { is, html: said } of kinds) {
        is.lastIndex = at;
        const found = is.exec(text);
        if (!found) continue;
        html += escapeHtml(text.slice(from, at)) + said(found);
        from = at + found[0].length;
        at = from - 1;
        break;
      }
    }
    return html + escapeHtml(text.slice(from));
  }

  /** Words: their addresses are links. */
  static linked(text) {
    return ModelText.shown(text, [ModelText.LINK]);
  }

  /** Words of parameters. Numbers one after another stand apart by themselves: the comma between two and the full stop after the last are not drawn. */
  static marked(text) {
    return ModelText.shown(text, [ModelText.LINK, ModelText.NUMBER, ModelText.CODE])
      .replace(/<\/b><\/span>,(?=\s*<span class="model-text-number">)/g, `</b></span>${ModelText.unseen(",")}`).replace(/<\/b><\/span>\.$/, `</b></span>${ModelText.unseen(".")}`);
  }

  /** Line number `at` of the parameters; in a shortened text (`short`) its command keeps to one line. */
  static lineHtml(line, at, short) {
    const [, name, note, value] = ModelText.NAMED.exec(line) || [];
    if (!name) return `<div class="model-text-line">${ModelText.marked(line)}</div>`;
    const command = LaunchCommand.at(value);
    const { unseen } = ModelText;
    return `<div class="model-text-line"><b>${escapeHtml(name)}</b>${note ? ` ${unseen("(")}<i>${ModelText.linked(note)}</i>${unseen("):")} ` : `${unseen(":")} `}`
      + `${command ? ModelText.plateHtml(command.text, name, at, short) + ModelText.marked(command.after) : ModelText.marked(value)}</div>`;
  }

  /** A command on its plate: a flag is not parted from its value where the line ends, and the words of the plate are the command as it is kept,
   *  letter for letter — what the press copies. The press names the line the command is of. */
  static plateHtml(command, name, at, short) {
    const words = command.split(/(\s+)(?=--?[A-Za-z])/).map((part, i) => i % 2 ? part : `<span>${escapeHtml(part)}</span>`).join("");
    const said = escapeHtml(`${name}: ${t("copyCommand")}`);
    return `<div class="model-text-command${short ? " is-one" : ""}"><code data-t="machine-build-text-command" data-t-id="${at}">${words}</code>`
      + `<button type="button" class="stage-press is-mark" data-model-text-copy data-t="machine-build-text-copy" data-t-id="${at}" aria-label="${said}" title="${said}">`
      + `${CaravanIcon.html("copy")}</button></div>`;
  }

  /** The lines of a text; an empty one is none. */
  static lines(text) { return (String(text ?? "").match(ModelText.ROW) || []).map((line) => line.trim()).filter(Boolean); }

  /** The parameters with every line whole, for a window of their own (maker-text.js). */
  static wholeHtml(text) { return ModelText.lines(text).map((line, i) => ModelText.lineHtml(line, i + 1, false)).join(""); }

  /** The models whose parameters are shown whole. Kept by the page, not by the block: the block is written again with every change of a model that
   *  starts, and a text opened stays open until the person folds it or loads the page again. */
  whole = new Set();

  /** What `text` of model `name` is shown as: its parameters line by line, the other two texts (launch-workspace.js FIELDS) by paragraphs. */
  html(name, field, text) {
    const lines = ModelText.lines(text);
    if (field !== "params") return lines.map((line) => `<p>${ModelText.linked(line)}</p>`).join("");
    const long = lines.length > ModelText.LONG, short = long && !this.whole.has(name);
    const more = escapeHtml(short ? t("launchTextMore", { n: lines.length - ModelText.SHORT }) : t("collapse"));
    return (short ? lines.slice(0, ModelText.SHORT) : lines).map((line, i) => ModelText.lineHtml(line, i + 1, short)).join("")
      + (long ? `<button type="button" class="stage-press model-text-more" data-model-text-more="${escapeHtml(name)}" data-t="machine-build-text-more" data-t-id="${field}" aria-expanded="${!short}">${more}</button>` : "");
  }

  /** The presses of a shown text, for the page. `bring` puts the press in sight in the block's own scroll: a text folded under the hand is shorter
   *  than what was scrolled past. */
  bind(doc, { redraw, notify, bring, copy = copyText }) {
    doc.addEventListener("click", (e) => {
      const more = e.target.closest?.("[data-model-text-more]")?.dataset.modelTextMore, copies = e.target.closest?.("[data-model-text-copy]");
      if (more != null) {
        if (!this.whole.delete(more)) this.whole.add(more);
        redraw();
        const press = [...doc.querySelectorAll("[data-model-text-more]")].find((one) => one.dataset.modelTextMore === more);
        if (press && !this.whole.has(more)) bring(press.closest("[data-build-stage]"), press);
      }
      if (copies) this.copied(copies, copy).then((ok) => notify(t(ok ? "cwCopied" : "cwCopyFailed")));
    });
  }

  async copied(press, copy) {
    const doc = press.ownerDocument, held = doc.activeElement === press;
    const ok = await copy(press.parentElement.querySelector("code").textContent);
    // On a page without HTTPS the words are copied out of a field of their own (utils.js `copyText`), which takes the keyboard with it.
    if (held && doc.activeElement === doc.body) press.focus({ preventScroll: true });
    return ok;
  }
}

export const MODEL_TEXT = new ModelText();
