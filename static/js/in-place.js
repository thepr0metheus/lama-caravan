// Markup written over an element of the page where it stands: what is the same in both stays the very same element (issue #746).
//
// A part of the page that moves while a person looks at it — a message that waits, with its seconds and its strip — cannot be written by
// `outerHTML`: every element in it would be another one each time. The keyboard would fall to the page's body, the caret and the selection
// would go, the history would jump to its top, its pictures would be decoded anew. So the new markup is laid over the old element: attributes
// are set where they differ, a text is written where it differs, a child the old one has not is put in, and one the new one has not goes.
// Nothing is moved: the children keep their order in both, which is what a drawing of one state after another gives.
//
// No page of its own here: the element is handed in. What a field holds is its value and not its markup — the drawing's owner says it. Of a text area the words
// in the markup are what the last drawing said: one that says others is writing them anew, and one that says the same knows nothing of what was typed since.
import { HfPaint } from "./hf-paint.js";
import { PathLine } from "./launch-path-line.js";

export class InPlace {
  /** Writes `html`, the markup of one element, over `el`. */
  static write(el, html) {
    const template = el.ownerDocument.createElement("template");
    template.innerHTML = html;
    InPlace.match(el, template.content.firstElementChild);
  }

  static match(el, next) {
    // A room another hand fills: its element is the drawing's, what stands in it is not.
    if (el.hasAttribute("data-in-place-kept")) {
      HfPaint.attributes(next, el);
      return;
    }
    if (el.nodeName === "TEXTAREA") {
      // The height a person pulled the field to is an attribute of it that no drawing knows.
      const pulled = el.getAttribute("style");
      HfPaint.attributes(next, el);
      if (pulled !== null) el.setAttribute("style", pulled);
      if (el.defaultValue === next.defaultValue) return;
      el.defaultValue = next.defaultValue;
      if (el.value !== next.defaultValue) el.value = next.defaultValue;
      return;
    }
    // A name that goes under the mouse: how far and how fast it goes was measured on the page, and no drawing knows it.
    if (el.matches(PathLine.LINE) && el.textContent === next.textContent) return;
    HfPaint.attributes(next, el);
    let at = el.firstChild;
    for (const want of [...next.childNodes]) {
      let same = at;
      while (same && InPlace.key(same) !== InPlace.key(want)) same = same.nextSibling;
      if (!same) {
        el.insertBefore(want, at);
        continue;
      }
      while (at !== same) at = InPlace.past(at);
      at = same.nextSibling;
      if (same.nodeType === 1) InPlace.match(same, want);
      else if (same.data !== want.data) same.data = want.data;
    }
    while (at) at = InPlace.past(at);
  }

  /** Takes `node` away; what stood after it. */
  static past(node) {
    const after = node.nextSibling;
    node.remove();
    return after;
  }

  /** What makes two elements one and the same of two drawings: the name the drawing gives it — a row among rows of one look has one, or the row under it
   *  would take its place when it goes —, else the tag, the name the tests know it by with the id of what it shows, and its first class. */
  static key(node) {
    if (node.nodeType !== 1) return node.nodeName;
    if (node.hasAttribute("data-in-place")) return `${node.nodeName} = ${node.getAttribute("data-in-place")}`;
    return [node.nodeName, node.getAttribute("data-t"), node.getAttribute("data-t-id"), String(node.getAttribute("class") || "").split(" ")[0]].join(" ");
  }
}
