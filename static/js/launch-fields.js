// The launch builder's field chrome and controls (the new-cell wizard that shared them is gone, issue #11); each caller supplies its own state and event hooks.
import { Seg, Switch } from "./ui-parts.js";
import { escapeHtml } from "./utils.js";
import { t } from "./i18n.js";

export class LaunchFields {
  static field(title, env, body, hint = "", tone = "", tip = "") {
    return `<div class="am-field"><div class="am-field-top"><b${tip ? ` title="${escapeHtml(tip)}" data-t="alias-comment-tooltip" tabindex="0"` : ""}>${escapeHtml(title)}</b><code>${escapeHtml(env)}</code></div>${body}`
      + `${hint ? `<span class="am-hint${tone ? ` ${tone}` : ""}" title="${escapeHtml(hint)}">${escapeHtml(hint)}</span>` : ""}</div>`;
  }

  static segments({ label, options, current, attrs }) {
    return new Seg({ label, options: options.map((option) => ({ text: option.label, count: option.tag || "", on: String(option.value) === String(current), attrs: attrs(option.value) })) }).html();
  }

  static switch({ on, label, attrs }) {
    return `<span class="am-switch">${new Switch({ on, label, attrs }).html()}<span>${escapeHtml(t(on ? "enabled" : "disabled"))}</span></span>`;
  }

  static input({ value, attrs = "", placeholder = "", numeric = false }) {
    return `<input type="text" class="am-input" value="${escapeHtml(String(value ?? ""))}" placeholder="${escapeHtml(placeholder)}" autocomplete="off" spellcheck="false"${numeric ? ' inputmode="decimal"' : ""} ${attrs}>`;
  }
}
