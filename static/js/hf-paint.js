// A container of /hf drawn anew around a field that is being typed in.
//
// The page rewrites a container whenever its markup changed (HfPage.paint), and the dock's changes every poll of a running
// download, 600 ms apart. A field rewritten under the person typing in it loses what an element holds and the markup cannot: the
// caret, the selection, the undo history, the half-made word of an input method (Chinese is one of the page's languages). So a field
// that carries `data-hf-keep` and has the focus is not rewritten: the elements it sits in stay, each takes the attributes the new
// markup gives it, and everything beside them is the new markup — the progress beside a comment box moves on while it is typed in.
//
// No DOM of the page's own here: the container, the field and the document are handed in.

export class HfPaint {
  /** The attribute of a field the page keeps while it is typed in. */
  static KEEP = "data-hf-keep";

  /** Whether `node` is such a field. */
  static kept(node) {
    return !!(node && typeof node.hasAttribute === "function" && node.hasAttribute(HfPaint.KEEP));
  }

  /** Writes `html` into `el` around `keep`, a field inside it, found in the new markup by `selector`. True when it is written; false,
   *  and nothing written, when the new markup has no place for the field (its row has left) or puts it inside other elements than now:
   *  the caller then waits until the field is let go, rather than take it away from under the person typing. */
  static around(doc, el, html, keep, selector) {
    const fresh = doc.createElement("template");
    fresh.innerHTML = html;
    const twin = selector ? fresh.content.querySelector(selector) : null;
    const now = HfPaint.chain(keep, el);
    const next = twin ? HfPaint.chain(twin, fresh.content) : null;
    if (!now || !next || now.length !== next.length || now.some((node, i) => node.nodeName !== next[i].nodeName)) return false;
    let into = el;
    let from = fresh.content;
    now.forEach((stay, i) => {
      HfPaint.besides(into, stay, from, next[i]);
      HfPaint.attributes(next[i], stay);
      into = stay;
      from = next[i];
    });
    return true;
  }

  /** The elements from `root` (not counted) down to `node`, the outermost first; null when `node` is not inside `root`. */
  static chain(node, root) {
    const out = [];
    for (let at = node; at && at !== root; at = at.parentNode) out.unshift(at);
    return out.length && out[0].parentNode === root ? out : null;
  }

  /** In `into`, everything but `stay` goes, and the children of `from` but `twin` come in its place: those before `twin` before
   *  `stay`, those after it after, in their order. */
  static besides(into, stay, from, twin) {
    for (const node of [...into.childNodes]) if (node !== stay) into.removeChild(node);
    let before = true;
    for (const node of [...from.childNodes]) {
      if (node === twin) {
        before = false;
      } else if (before) {
        into.insertBefore(node, stay);
      } else {
        into.appendChild(node);
      }
    }
  }

  /** Gives `to` the attributes `from` has, and no others. A field's words are its value, not an attribute: they stay as typed. */
  static attributes(from, to) {
    for (const name of to.getAttributeNames()) if (!from.hasAttribute(name)) to.removeAttribute(name);
    for (const name of from.getAttributeNames()) {
      const value = from.getAttribute(name);
      if (to.getAttribute(name) !== value) to.setAttribute(name, value);
    }
  }
}
