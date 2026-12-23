// The launch builder's field chrome and controls (the new-cell wizard that shared them is gone, issue #11); each caller supplies its own state and event hooks.
import { Seg } from "./ui-parts.js";
import { escapeHtml } from "./utils.js";

export class LaunchFields {
  static segments({ label, options, current, attrs }) {
    return new Seg({ label, options: options.map((option) => ({ text: option.label, count: option.tag || "", on: String(option.value) === String(current), attrs: attrs(option.value) })) }).html();
  }

  static input({ value, attrs = "", placeholder = "", numeric = false }) {
    return `<input type="text" class="am-input" value="${escapeHtml(String(value ?? ""))}" placeholder="${escapeHtml(placeholder)}" autocomplete="off" spellcheck="false"${numeric ? ' inputmode="decimal"' : ""} ${attrs}>`;
  }
}
