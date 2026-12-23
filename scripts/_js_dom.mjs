// A page small enough to read, for the snapshots that press what the code drew and look at what stayed where it was (test_js_on_demand.py,
// test_js_on_demand_talk.py, test_js_cell_chat.py). It parses the markup the code writes, finds by the simple selectors the code asks with —
// a tag, `.class`, `[attr]`, `[attr="value"]`, several of them on one element, one inside another (`>` — right inside), a list, `:is(…)` standing
// alone — and holds the keyboard as a browser does: an element thrown out of the page, or shut, has it no more. A selector it does not read is an
// error, never an empty answer: a press that finds nothing for that reason would pass as a press that did nothing.
// What a browser alone can say — sizes, sight, the caret under a real key — is the real browser's (test_js_page_chat_chrome.py).
const VOID = new Set(["input", "img", "br", "hr", "meta", "link"]);
const entity = (text) => String(text).replace(/&lt;/g, "<").replace(/&gt;/g, ">").replace(/&quot;/g, '"').replace(/&#39;/g, "'").replace(/&amp;/g, "&");
const camel = (name) => name.replace(/-(\w)/g, (_, c) => c.toUpperCase());
const dashed = (name) => name.replace(/[A-Z]/g, (c) => "-" + c.toLowerCase());

/** The markup as elements and texts, in their order. */
export const parse = (html, doc = null) => {
  const root = new El("template-content", {}, doc);
  let into = root;
  for (const m of String(html).matchAll(/<([a-z0-9]+)((?:\s+[\w-]+(?:="[^"]*")?)*)\s*(\/?)>|<\/([a-z0-9]+)>|([^<]+)/g)) {
    if (m[5] !== undefined) { into.appendChild(new Words(entity(m[5]))); continue; }
    if (m[4]) {
      for (let one = into; one !== root; one = one.parent) if (one.tag === m[4]) { into = one.parent; break; }
      continue;
    }
    const one = new El(m[1], {}, doc);
    for (const [, name, value] of m[2].matchAll(/([\w-]+)(?:="([^"]*)")?/g)) one.setAttribute(name, value === undefined ? "" : entity(value));
    into.appendChild(one);
    if (m[3] !== "/" && !VOID.has(m[1])) into = one;
  }
  return root.childNodes;
};

/** One compound of a selector — `tag.class[attr="value"]` — as a test of an element. */
const compound = (sel) => {
  const parts = [...sel.matchAll(/^[a-z0-9]+|\.[\w-]+|\[[\w-]+(?:="[^"]*")?\]/g)].map((m) => m[0]);
  if (!parts.length || parts.join("") !== sel) throw new Error(`the page of the snapshots reads a tag, .class, [attr] and [attr="value"], not ${sel}`);
  return (node) => parts.every((part) => {
    if (part[0] === ".") return node.classes.includes(part.slice(1));
    if (part[0] !== "[") return node.tag === part;
    const [, name, value] = /^\[([\w-]+)(?:="([^"]*)")?\]$/.exec(part);
    return node.hasAttribute(name) && (value === undefined || node.getAttribute(name) === value);
  });
};

/** A selector with each `:is(…)` that stands alone written out: one selector for each of what it takes. One joined to a tag or a class stays, and
 *  is not read. */
const spread = (selector) => {
  const at = /(?<=^|[\s,]):is\(([^()]*)\)(?=$|[\s,])/.exec(selector);
  return at ? at[1].split(",").flatMap((one) => spread(selector.slice(0, at.index) + one.trim() + selector.slice(at.index + at[0].length))) : [selector];
};

/** A selector as its steps: a compound each, and whether it stands right inside the one before (`>`). */
const reads = (selector) => spread(String(selector)).join(",").split(",").map((one) => one.trim().replace(/\s*>\s*(?![^[]*\])/g, " >").split(/\s+(?![^[]*\])/)
  .map((step) => ({ test: compound(step.replace(/^>/, "")), inside: step[0] === ">" })));

/** What an element and a text share: their place. */
class Placed {
  parent = null;
  get parentNode() { return this.parent; }
  get nextSibling() { return this.parent?.childNodes[this.parent.childNodes.indexOf(this) + 1] || null; }
  remove() { if (this.parent) this.parent.childNodes = this.parent.childNodes.filter((one) => one !== this); this.parent = null; }
}

class Words extends Placed {
  nodeType = 3;
  nodeName = "#text";
  constructor(data) { super(); this.data = data; }
  get textContent() { return this.data; }
}

export class El extends Placed {
  nodeType = 1;

  constructor(tag = "div", attrs = {}, doc = null) {
    super();
    Object.assign(this, { tag, attrs: {}, doc, childNodes: [], scrollTop: 0, scrollHeight: 640, clientHeight: 300, selectionStart: 0, selectionEnd: 0,
                          selectionDirection: "none" });
    this.dataset = new Proxy({}, {
      get: (_, name) => (typeof name === "string" ? this.getAttribute("data-" + dashed(name)) ?? undefined : undefined),
      set: (_, name, value) => { this.setAttribute("data-" + dashed(name), value); return true; },
      has: (_, name) => this.hasAttribute("data-" + dashed(name)),
      deleteProperty: (_, name) => { this.removeAttribute("data-" + dashed(name)); return true; },
      ownKeys: () => Object.keys(this.attrs).filter((name) => name.startsWith("data-")).map((name) => camel(name.slice(5))),
      getOwnPropertyDescriptor: () => ({ enumerable: true, configurable: true }),
    });
    for (const [name, value] of Object.entries(attrs)) this.setAttribute(name, value);
  }

  get nodeName() { return this.tag.toUpperCase(); }
  get ownerDocument() { return this.doc; }
  get classes() { return String(this.attrs.class || "").split(/\s+/).filter(Boolean); }
  get children() { return this.childNodes.filter((one) => one.nodeType === 1); }
  get firstChild() { return this.childNodes[0] || null; }
  get firstElementChild() { return this.children[0] || null; }
  get lastElementChild() { return this.children.at(-1) || null; }
  get disabled() { return this.hasAttribute("disabled"); }
  set disabled(shut) { if (shut) this.setAttribute("disabled", ""); else this.removeAttribute("disabled"); }

  hasAttribute(name) { return Object.hasOwn(this.attrs, name); }
  getAttribute(name) { return this.hasAttribute(name) ? this.attrs[name] : null; }
  getAttributeNames() { return Object.keys(this.attrs); }
  setAttribute(name, value) { this.attrs[name] = String(value); }
  removeAttribute(name) { delete this.attrs[name]; }

  /** The words in it, as written: a box typed in keeps what is typed apart (`value`). */
  get textContent() { return this.childNodes.map((one) => one.textContent).join(""); }
  set textContent(text) { this.empty(); if (String(text)) this.appendChild(new Words(String(text))); }
  /** What was in it is on the page no more, the keyboard with it. */
  empty() { for (const one of this.childNodes) one.parent = null; this.childNodes = []; }
  get value() { return this.typed ?? (this.tag === "textarea" ? this.textContent : this.getAttribute("value") ?? ""); }
  set value(text) { this.typed = String(text); this.selectionStart = this.selectionEnd = this.typed.length; }

  /** A template keeps what is written in it apart from the page, as the browser's. */
  get content() { return this._content ??= new El("template-content", {}, this.doc); }
  set innerHTML(markup) {
    const into = this.tag === "template" ? this.content : this;
    this.markup = String(markup);
    into.empty();
    for (const one of [...parse(markup, this.doc)]) into.appendChild(one);
  }
  get innerHTML() { return this.markup ?? ""; }
  appendChild(node) { return this.insertBefore(node, null); }
  insertBefore(node, before) {
    node.remove();
    const at = before ? this.childNodes.indexOf(before) : this.childNodes.length;
    if (at < 0) throw new Error("the node to insert before is not a child of this one");
    this.childNodes.splice(at, 0, node);
    node.parent = this;
    return node;
  }

  contains(node) { for (let one = node; one; one = one.parent) if (one === this) return true; return false; }
  matches(selector) {
    return reads(selector).some((chain) => {
      if (!chain.at(-1).test(this)) return false;
      let one = this;
      for (let i = chain.length - 2; i >= 0; i -= 1) {
        one = one.parent;
        while (one && !chain[i].test(one)) one = chain[i + 1].inside ? null : one.parent;
        if (!one) return false;
      }
      return true;
    });
  }
  // Up the tree the element stands in, as the browser's: a handler that looks for an attribute the markup does not carry finds nothing here
  // either, which is the whole point of pressing what was drawn.
  closest(selector) { for (let one = this; one; one = one.parent) if (one.matches(selector)) return one; return null; }
  querySelectorAll(selector) {
    const found = [];
    const walk = (node) => { for (const child of node.children) { if (child.matches(selector)) found.push(child); walk(child); } };
    walk(this);
    return found;
  }
  querySelector(selector) { return this.querySelectorAll(selector)[0] || null; }
  /** The element `selector` names; none is the snapshot's failure: a press happens on what the code drew. */
  hit(selector) { const one = this.querySelector(selector); if (!one) throw new Error(`the page draws no ${selector} to press`); return one; }

  focus() { if (!this.disabled) this.doc.holds = this; }
  setSelectionRange(start, end, direction = "none") { Object.assign(this, { selectionStart: start, selectionEnd: end, selectionDirection: direction }); }
  scrollIntoView() { this.doc.brought.push(this); }
  /** There is no layout here: a pin that needs one says where an element stands (`Page.placed`). */
  getBoundingClientRect() { return { top: 0, bottom: 0, left: 0, right: 0, ...this.doc.placed?.(this) }; }
}

/** A document over `markup`: what it says of the keyboard, what was brought into sight, and an event fired on what was drawn. */
export class Page {
  constructor(markup = "") {
    this.listeners = new Map();
    this.brought = [];
    this.hidden = false;
    this.body = new El("body", {}, this);
    this.body.innerHTML = markup;
    this.holds = null;
  }
  get activeElement() { return this.holds && this.body.contains(this.holds) && !this.holds.disabled ? this.holds : this.body; }
  createElement(tag) { return new El(tag, {}, this); }
  querySelector(selector) { return this.body.querySelector(selector); }
  querySelectorAll(selector) { return this.body.querySelectorAll(selector); }
  hit(selector) { return this.body.hit(selector); }
  addEventListener(type, heard) { this.listeners.set(type, [...(this.listeners.get(type) || []), heard]); }
  /** An event as the page hears it: what each listener of its kind answered. */
  fire(type, event = {}) { return (this.listeners.get(type) || []).map((heard) => heard({ preventDefault() {}, ...event })); }
  press(selector) { return this.fire("click", { target: this.hit(selector) }); }
  /** The person's own typing: what the box holds, the caret after it, and the event. */
  type(selector, text) {
    const box = this.hit(selector);
    box.focus();
    box.value = text;
    return this.fire("input", { target: box });
  }
}

/** What a person sees in `el` — an element, a text or several of them: no word of what is hidden from the eye. */
export const seen = (el) => {
  const words = (one) => (one.nodeType === 3 ? one.data : one.hasAttribute("hidden") || one.classes.includes("sr-only") ? "" : ` ${one.childNodes.map(words).join("")} `);
  return (Array.isArray(el) ? el : [el]).filter(Boolean).map(words).join(" ").replace(/\s+/g, " ").trim();
};

/** The same of markup not on a page. */
export const seenIn = (html) => seen([...parse(html)]);
