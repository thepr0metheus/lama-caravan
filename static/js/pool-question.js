// The controller owns the list, its order and the effects on pools. Only indices are written to the controls.
import { appConfirm } from "./dialogs.js";
import { t } from "./i18n.js";
import { IsolatedWords } from "./isolated-words.js";
import { api, escapeHtml } from "./utils.js";

export class PoolQuestion {
  static read(cellIds, files) {
    return api("/api/pools/replacements", { method: "POST", body: { cellIds, files } });
  }

  static async assembly(cell, from) {
    from = from?.closest?.("[data-cell-details-live]")?.querySelector("[data-cell-window-more]") || from;
    const preview = await PoolQuestion.read([cell.cellId]);
    const title = cell.deleteQuestion();
    if (!preview.models?.length) {
      const message = preview.unknown ? title + "\n" + t("poolUnreadHint") : title;
      return await appConfirm(message, { from, confirmLabel: t("deleteAction") }) ? {} : null;
    }
    return new PoolQuestion(preview.models).ask(title, t("deleteAction"), from);
  }

  constructor(models, files = null) {
    this.files = files;
    this.models = models;
    this.action = models.some(m => m.choices.some(c => c.similar)) ? "replace" : "later";
  }

  static select(model, later = false, selected = null) {
    const groups = [t("poolHere"), t("poolElsewhere"), t("poolAccountsGroup")];
    const best = selected ?? model.choices.findIndex(c => c.similar);
    const options = groups.map((label, group) => {
      const items = model.choices.map((c, index) => c.group === group
        ? `<option value="${index}"${index === best ? " selected" : ""}>${escapeHtml(c.name)} · ${escapeHtml(c.place)}</option>` : "").join("");
      return items ? `<optgroup label="${escapeHtml(label)}">${items}</optgroup>` : "";
    }).join("");
    return `<select class="pool-replacement" data-t="pool-replacement" aria-label="${escapeHtml(t("poolOther") + " · " + model.name)}">`
      + (later ? `<option value="-1">${escapeHtml(t("poolLater"))}</option>` : "") + options + "</select>";
  }

  static where(model) {
    return t("poolAffected", { n: model.pools.length, names: model.pools.join(", ") });
  }

  markup(title, confirm) {
    const can = this.models.some(m => m.choices.length);
    const many = this.models.length > 1;
    const heading = this.files ? t("poolFilesTitle") : t("poolAskTitle");
    const intro = this.files ? [this.files.head, ...this.files.lines].filter(Boolean).join("\n")
      : title + "\n" + PoolQuestion.where(this.models[0]);
    const paths = this.files ? `<details><summary>${escapeHtml(this.files.paths[0])}${this.files.paths.length > 1 ? " (+" + (this.files.paths.length - 1) + ")" : ""}</summary><p>${escapeHtml(this.files.paths.join("\n"))}</p></details>` : "";
    const rows = this.models.map(model => {
      const text = this.files ? `<div><strong>${escapeHtml(model.name)}</strong> <small title="${escapeHtml(model.pools.join(", "))}">${escapeHtml(t("poolIn", { n: model.pools.length }))}</small></div>` : "";
      return `<div class="pool-pick">${text}${PoolQuestion.select(model, many)}</div>`;
    }).join("");
    const labels = [["replace", t(many ? "poolOtherMany" : "poolOther")], ["later", t("poolLater")], ["remove", t(many ? "poolCutMany" : "poolRemoveRows")]];
    const radios = labels.map(([value, label]) => `<label><input type="radio" name="pool-answer" data-t="pool-answer" data-t-id="${value}" value="${value}"`
      + (this.action === value ? " checked" : "") + (value === "replace" && !can ? " disabled" : "") + `><span>${escapeHtml(label)}</span></label>`).join("");
    return `<form method="dialog"><h3 id="pool-question-title">${escapeHtml(heading)}</h3>
      <p>${escapeHtml(intro)}</p>${paths}
      <fieldset><legend>${escapeHtml(t(many ? "poolAskMany" : "poolAsk"))}</legend><div>${radios}</div></fieldset>
      <div class="pool-picks">${rows}</div>
      <p class="pool-consequence" aria-live="polite"></p>
      <footer><button type="button" data-t="pool-cancel" autofocus>${escapeHtml(t("cancel"))}</button>
      <button type="submit" data-t="pool-confirm" value="yes">${escapeHtml(confirm)}</button></footer></form>`;
  }

  answers() {
    return this.models.map(({ output, choices }, index) => {
      const picked = choices[this.dialog.querySelectorAll("select")[index].value];
      if (this.action === "replace" && picked) return { output, action: "replace", target: picked.target };
      return { output, action: this.action === "remove" ? "remove" : "later" };
    });
  }

  paint() {
    this.action = this.dialog.querySelector("input:checked").value;
    const replacing = this.action === "replace";
    this.dialog.querySelector(".pool-picks").hidden = !replacing && !this.files;
    this.dialog.querySelectorAll("select").forEach(select => { select.hidden = !replacing; });
    const answers = this.answers();
    const filled = new Set(this.models.flatMap((m, i) => answers[i].target ? m.enabledPools : []));
    const empty = [...new Set(this.models.flatMap(m => m.empty))].filter(name => !filled.has(name));
    const hint = this.consequence(answers);
    const warning = empty.length ? IsolatedWords.text("poolLeft", { names: empty.map(name => t("poolNamed", { name })) }, { n: empty.length }) : "";
    this.dialog.querySelector(".pool-consequence").textContent = [hint, warning].filter(Boolean).join(" ");
  }

  consequence(answers) {
    if (this.action === "remove") return t("poolCutHint", { n: this.models.reduce((n, model) => n + model.rows, 0) });
    if (this.models.length > 1) {
      const kept = answers.filter(a => !a.target).length;
      if (kept && kept < answers.length) return t("poolMixedHint", { later: t("poolLater") });
      return t(kept ? "poolRememberMany" : "poolReplaceManyHint");
    }
    if (!answers[0].target) return t("poolRememberHint");
    const model = this.models[0], n = model.pools.length;
    const { already } = model.choices.find(c => c.target === answers[0].target);
    if (!already) return t("poolReplaceHint", { n });
    const placed = n > already ? t("poolReplaceSome", { n: n - already }) : "";
    return [placed, t("poolAlready", { n: already })].filter(Boolean).join(" ");
  }

  // The same native modal on pages with and without confirmOverlay. Keep the footer reachable in a short viewport.
  ask(title, confirm, from) {
    const dialog = this.dialog = document.createElement("dialog");
    dialog.className = "pool-question";
    dialog.setAttribute("aria-labelledby", "pool-question-title");
    dialog.innerHTML = this.markup(title, confirm);
    dialog.addEventListener("change", () => this.paint());
    dialog.querySelector("button").onclick = () => dialog.close();
    dialog.addEventListener("click", e => { if (e.target === dialog) dialog.close(); });
    dialog.addEventListener("keydown", e => {
      e.stopPropagation();
      // Chrome can submit the dialog on Enter while the person is still choosing a replacement.
      if (e.key === "Enter" && (e.target.type === "radio" || e.target.type === "select-one")) e.preventDefault();
      if (e.key !== "Tab") return;
      const first = dialog.querySelector("summary, input:checked"), last = dialog.querySelector("[type=submit]");
      if (e.shiftKey ? e.target === first : e.target === last) {
        e.preventDefault();
        (e.shiftKey ? last : first).focus();
      }
    });
    this.paint();
    document.body.append(dialog);
    dialog.showModal();
    return new Promise(resolve => dialog.addEventListener("close", () => {
      const answer = dialog.returnValue === "yes" ? { poolChoices: this.answers() } : null;
      dialog.remove();
      // A resize or a machine report can redraw the button while the question is open.
      const menu = from?.dataset?.cellWindowMore;
      const button = menu ? document.querySelector(`[data-cell-window-more="${CSS.escape(menu)}"]`) : from;
      button?.focus({ preventScroll: true });
      resolve(answer);
    }, { once: true }));
  }
}
