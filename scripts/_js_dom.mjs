// A page small enough to read, for the snapshots that press what the code drew and look at what stayed where it was (test_js_on_demand.py,
// test_js_on_demand_talk.py, test_js_cell_chat.py, test_js_settings_step.py, test_js_cell_settings.py). It parses the markup the code writes, finds by the simple
// selectors the code asks with — a tag, `*`, `.class`, `#id`, `[attr]`, `[attr="value"]`, `[attr*="part"]`, `:not(…)` of one of them, several of them on one element,
// one inside another or right in it (`>`), a list, `:is(…)` standing alone, `:popover-open`, `:focus-visible` — and holds
// the keyboard as a browser does: an element thrown out of the page, or shut, has it no more. A selector it does not read is an error, never an
// empty answer: a press that finds nothing for that reason would pass as a press that did nothing.
// What a browser alone can say — sizes, sight, the caret under a real key — is the real browser's (test_js_page_chat_chrome.py).
const VOID = new Set(["input", "img", "br", "hr", "meta", "link"]);
const entity = (text) => String(text).replace(/&lt;/g, "<").replace(/&gt;/g, ">").replace(/&quot;/g, '"').replace(/&#39;/g, "'").replace(/&amp;/g, "&");
const camel = (name) => name.replace(/-(\w)/g, (_, c) => c.toUpperCase());
const dashed = (name) => name.replace(/[A-Z]/g, (c) => "-" + c.toLowerCase());

/** The markup as elements and texts, in their order. The line's end right after `<textarea>` is no part of its words, as in a browser. */
export const parse = (html, doc = null) => {
  const root = new El("template-content", {}, doc);
  let into = root;
  for (const m of String(html).matchAll(/<([a-z0-9]+)((?:\s+[\w-]+(?:="[^"]*")?)*)\s*(\/?)>|<\/([a-z0-9]+)>|([^<]+)/g)) {
    if (m[5] !== undefined) { into.appendChild(new Words(entity(into.tag === "textarea" ? m[5].replace(/^\n/, "") : m[5]))); continue; }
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

/** One compound of a selector — `tag.class#id[attr="value"]:not(…)` — as a test of an element. */
const compound = (sel) => {
  const parts = [...sel.matchAll(/^(?:[a-z0-9]+|\*)|[.#][\w-]+|\[[\w-]+(?:\*?=(?:"[^"]*"|'[^']*'))?\]|:not\([^()]+\)|:popover-open|:focus-visible/g)].map((m) => m[0]);
  if (!parts.length || parts.join("") !== sel) throw new Error(`the page of the snapshots reads a tag, .class, #id, [attr], [attr="value"], [attr*="part"] and :not(…), not ${sel}`);
  const asks = parts.map((part) => {
    const said = part.slice(1);
    if (part === ":popover-open") return (node) => !!node.onTop;
    if (part === ":focus-visible") return (node) => node.doc.keys && node.doc.activeElement === node;
    if (part[0] === ":") { const less = compound(part.slice(5, -1)); return (node) => !less(node); }
    if (part[0] === ".") return (node) => node.classes.includes(said);
    if (part[0] === "#") return (node) => node.id === said;
    if (part[0] !== "[") return (node) => part === "*" || node.tag === part;
    const [, name, some, , value] = /^\[([\w-]+)(?:(\*?)=(["'])(.*)\3)?\]$/.exec(part);
    return (node) => node.hasAttribute(name) && (value === undefined || (some ? node.getAttribute(name).includes(value) : node.getAttribute(name) === value));
  });
  return (node) => asks.every((ask) => ask(node));
};

/** A selector with each `:is(…)` that stands alone written out: one selector for each of what it takes. One joined to a tag or a class stays, and
 *  is not read. */
const spread = (selector) => {
  const at = /(?<=^|[\s,]):is\(([^()]*)\)(?=$|[\s,])/.exec(selector);
  return at ? at[1].split(",").flatMap((one) => spread(selector.slice(0, at.index) + one.trim() + selector.slice(at.index + at[0].length))) : [selector];
};

/** The compounds of each selector of a list, from the outermost: `{ is, right }`, `right` for one that stands right inside the one before it. A selector is
 *  read once: it is asked of every element of a page. */
const known = new Map();
const reads = (selector) => {
  const text = String(selector);
  if (!known.has(text)) {
    known.set(text, spread(text).join(",").split(",").map((one) => {
      const chain = [];
      let right = false;
      for (const word of one.trim().replace(/\s*>\s*(?![^[]*\])/g, " > ").split(/\s+(?![^[]*\])/)) {
        if (word !== ">") chain.push({ is: compound(word), right });
        right = word === ">";
      }
      return chain;
    }));
  }
  return known.get(text);
};

/** Whether `node` is what the chain says up to `at`, in what it says before it. */
const stands = (node, links, at = links.length - 1) => {
  if (!links[at].is(node)) return false;
  if (!at) return true;
  for (let one = node.parent; one; one = links[at].right ? null : one.parent) if (stands(one, links, at - 1)) return true;
  return false;
};

/** What an element and a text share: their place. */
class Placed {
  parent = null;
  get parentNode() { return this.parent; }
  get parentElement() { return this.parent; }
  get nextSibling() { return this.parent?.childNodes[this.parent.childNodes.indexOf(this) + 1] || null; }
  remove() { if (this.parent) this.parent.childNodes = this.parent.childNodes.filter((one) => one !== this); this.parent = null; }
  replaceWith(node) { this.parent.insertBefore(node, this); this.remove(); }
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
                          selectionDirection: "none", style: {} });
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
  get tagName() { return this.nodeName; }
  get ownerDocument() { return this.doc; }
  get classes() { return String(this.attrs.class || "").split(/\s+/).filter(Boolean); }
  get className() { return String(this.attrs.class || ""); }
  set className(words) { this.setAttribute("class", words); }
  /** The classes as the code changes them in place: one it does not have is written, one it has goes. */
  get classList() {
    const has = (name) => this.classes.includes(name), write = (names) => this.setAttribute("class", names.join(" "));
    const toggle = (name, on = !has(name)) => { if (on !== has(name)) write(on ? [...this.classes, name] : this.classes.filter((one) => one !== name)); return on; };
    return { contains: has, toggle, add: (name) => toggle(name, true), remove: (name) => toggle(name, false) };
  }
  get children() { return this.childNodes.filter((one) => one.nodeType === 1); }
  get firstChild() { return this.childNodes[0] || null; }
  get firstElementChild() { return this.children[0] || null; }
  get lastElementChild() { return this.children.at(-1) || null; }
  get nextElementSibling() { const beside = this.parent?.children || []; return beside[beside.indexOf(this) + 1] || null; }
  get previousElementSibling() { const beside = this.parent?.children || []; return beside[beside.indexOf(this) - 1] || null; }
  get disabled() { return this.hasAttribute("disabled"); }
  set disabled(shut) { if (shut) this.setAttribute("disabled", ""); else this.removeAttribute("disabled"); }
  get hidden() { return this.hasAttribute("hidden"); }
  set hidden(away) { if (away) this.setAttribute("hidden", ""); else this.removeAttribute("hidden"); }
  get id() { return this.getAttribute("id") ?? ""; }
  get isConnected() { return !!this.doc?.body.contains(this); }
  get type() { return this.getAttribute("type") ?? (this.tag === "input" ? "text" : this.tag === "button" ? "submit" : ""); }
  set type(kind) { this.setAttribute("type", kind); }
  get placeholder() { return this.getAttribute("placeholder") ?? ""; }
  set placeholder(words) { this.setAttribute("placeholder", words); }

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
  /** What the markup says a field holds, before anybody typed in it. */
  get defaultValue() { return this.tag === "textarea" ? this.textContent : this.getAttribute("value") ?? ""; }
  set defaultValue(text) { if (this.tag === "textarea") this.textContent = text; else this.setAttribute("value", text); }
  get value() { return this.typed ?? this.defaultValue; }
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
  /** Another element in its place, as the browser's: this one is on the page no more. */
  set outerHTML(markup) {
    for (const one of [...parse(markup, this.doc)]) this.parent.insertBefore(one, this);
    this.remove();
  }
  /** Another of its kind with its attributes, on no page and with nothing in it: the copy the code asks for. */
  cloneNode() { return new El(this.tag, this.attrs, this.doc); }
  appendChild(node) { return this.insertBefore(node, null); }
  /** Markup put at the end of what the element holds, or beside the element: the places the code asks for. */
  insertAdjacentHTML(place, markup) {
    const [into, before] = { beforebegin: [this.parent, this], beforeend: [this, null], afterend: [this.parent, this.nextSibling] }[place] || [];
    if (!into) throw new Error(`the page of the snapshots puts markup at the end of an element or beside it, not ${place}`);
    for (const one of [...parse(markup, this.doc)]) into.insertBefore(one, before);
  }
  insertBefore(node, before) {
    node.remove();
    const at = before ? this.childNodes.indexOf(before) : this.childNodes.length;
    if (at < 0) throw new Error("the node to insert before is not a child of this one");
    this.childNodes.splice(at, 0, node);
    node.parent = this;
    return node;
  }

  contains(node) { for (let one = node; one; one = one.parent) if (one === this) return true; return false; }
  matches(selector) { return reads(selector).some((links) => stands(this, links)); }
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

  /** The keyboard comes here, and the page hears whom it left and where it is, as in the browser. What is put away cannot take it, nor can a text that fits its place. */
  focus() {
    const left = this.doc.activeElement;
    if (this.disabled || left === this || this.closest("[hidden]") || (["p", "code", "div"].includes(this.tag) && this.scrollHeight <= this.clientHeight)) return;
    this.doc.holds = this;
    if (left !== this.doc.body) this.doc.fire("focusout", { target: left, relatedTarget: this });
    this.doc.fire("focusin", { target: this, relatedTarget: left });
  }
  /** What the code itself says of an element: heard by the page as a person's own. */
  dispatchEvent({ type }) { this.doc.fire(type, { target: this }); return true; }
  /** A window over the page hears its own events by itself (`Page.fire`). `more`: before the others that hear the same element, as a browser tells them. */
  addEventListener(type, heard, more = false) { const into = more ? "before" : "heard"; (this[into] ??= new Map()).set(type, [...(this[into].get(type) || []), heard]); }
  removeEventListener(type, heard, more = false) { const from = this[more ? "before" : "heard"]; from?.set(type, (from.get(type) || []).filter((one) => one !== heard)); }
  /** A window over the page takes the keyboard, as in the browser: its first control that can be pressed has it. When it closes it gives it back to what had it at the opening. */
  showModal() { this.open = true; this.left = this.doc.activeElement; [...this.querySelectorAll("button, input, select, textarea")].find((el) => !el.disabled && !el.closest("[hidden]"))?.focus(); }
  close() {
    if (!this.open) return;
    this.open = false;
    this.doc.holds = null;
    if (this.left?.isConnected) this.left.focus();
    this.dispatchEvent({ type: "close" });
  }
  /** A part over the page stands there until it is put away; drawn anew it is another element, and stands there no more. */
  get popover() { return this.getAttribute("popover"); }
  togglePopover(open) { this.onTop = open; }
  showPopover() { this.onTop = true; }
  hidePopover() { this.onTop = false; }
  select() { this.setSelectionRange(0, this.value.length); }
  setSelectionRange(start, end, direction = "none") { Object.assign(this, { selectionStart: start, selectionEnd: end, selectionDirection: direction }); }
  scrollIntoView() { this.doc.brought.push(this); }
  /** There is no layout here: a pin that needs one says where an element stands (`Page.placed`) and how wide it is (`Page.wide`). */
  getBoundingClientRect() { return { top: 0, bottom: 0, left: 0, right: 0, ...this.doc.placed?.(this) }; }
  /** Every element stands on one line here. */
  getClientRects() { return [this.getBoundingClientRect()]; }
  get offsetWidth() { return this.doc.wide?.(this) ?? 0; }
  get clientWidth() { return this.offsetWidth; }
}

/** A document over `markup`: what it says of the keyboard, what was brought into sight, and an event fired on what was drawn. */
export class Page {
  constructor(markup = "") {
    this.listeners = new Map();
    this.brought = [];
    this.hidden = false;
    this.body = new El("body", {}, this);
    this.body.innerHTML = markup;
    this.documentElement = { dataset: {}, style: {}, lang: "", clientWidth: 1280, clientHeight: 800 };
    this.holds = null;
    // Whether the person goes by the keyboard: then the browser shows where it is.
    this.keys = false;
  }
  /** What has the keyboard: a control that went, was shut or stands in a part put away has lost it to the page, as in the browser. */
  get activeElement() { return this.holds && this.body.contains(this.holds) && !this.holds.disabled && !this.holds.closest("[hidden]") ? this.holds : this.body; }
  contains(node) { return node === this || this.body.contains(node); }
  createElement(tag) { return new El(tag, {}, this); }
  querySelector(selector) { return this.body.querySelector(selector); }
  querySelectorAll(selector) { return this.body.querySelectorAll(selector); }
  getElementById(id) { return this.body.querySelectorAll("[id]").find((one) => one.id === String(id)) || null; }
  hit(selector) { return this.body.hit(selector); }
  /** `more`: how the browser is asked to listen. Who listens before the elements do (`capture`) is told first. */
  addEventListener(type, heard, more = false) {
    const kind = more === true || more?.capture ? `${type}, before the elements` : type;
    this.listeners.set(kind, [...(this.listeners.get(kind) || []), heard]);
  }
  removeEventListener(type, heard, more = false) {
    const kind = more === true || more?.capture ? `${type}, before the elements` : type;
    this.listeners.set(kind, (this.listeners.get(kind) || []).filter((one) => one !== heard));
  }
  /** An event as the page hears it, after the elements it stands in: what each listener of its kind answered. One an element keeps to itself (`stopPropagation`) goes
   *  no higher, and the page hears nothing of an element that stands on it no more. */
  fire(type, event = {}) { return this.told(type, event).answers; }
  told(type, event) {
    const { target } = event, way = [], answers = [], page = target instanceof El && !target.isConnected ? new Map() : this.listeners;
    for (let one = target; one instanceof El; one = one.parent) way.push([...(one.before?.get(type) || []), ...(one[`on${type}`] ? [one[`on${type}`]] : []), ...(one.heard?.get(type) || [])]);
    let kept = false, over = false;
    const said = { defaultPrevented: false, preventDefault() { said.defaultPrevented = true; }, stopPropagation() { kept = true; }, stopImmediatePropagation() { over = true; }, ...event };
    for (const heard of [page.get(`${type}, before the elements`) || [], ...way, page.get(type) || []]) {
      for (const one of kept ? [] : heard) if (!over) answers.push(one(said));
    }
    return { answers, prevented: said.defaultPrevented };
  }
  press(selector) { return this.fire("click", { target: this.hit(selector) }); }
  /** A key under the person's hand, as a browser answers it: the page hears it first, and what the page lets through does its own work — Enter presses the button that
   *  has the keyboard, Escape shuts the `<dialog>` on top, Tab carries the keyboard to the next stop of the page and round. `repeat`: the key is held down, and this is not
   *  its first press. */
  key(key, { repeat = false, shiftKey = false } = {}) {
    const target = this.activeElement;
    this.keys = true;
    if (this.told("keydown", { target, key, code: key, repeat, shiftKey }).prevented) return;
    if (key === "Enter" && target.tag === "button") this.fire("click", { target });
    const over = key === "Escape" && this.querySelectorAll("dialog").filter((one) => one.open).at(-1);
    if (over && !this.told("cancel", { target: over }).prevented) over.close();
    if (key !== "Tab") return;
    const stops = this.querySelectorAll("button, input, select, textarea").filter((el) => !el.disabled && !el.closest("[hidden]")), step = shiftKey ? -1 : 1, at = stops.indexOf(target);
    stops.at(at < 0 ? Math.min(step, 0) : (at + step) % stops.length)?.focus();
  }
  /** The person's own typing: what the box holds, the caret after it, and the event. */
  type(selector, text) {
    const box = this.hit(selector);
    box.focus();
    box.value = text;
    return this.fire("input", { target: box });
  }
  /** A finger, a pen or a mouse on the slider `selector` names, as the browser tells of it: put `down`, moved (`go`), `up` — or `taken`, where the browser scrolls by
   *  the gesture. `to`: where the slider goes with it, at the very touch already; nothing where it stays. */
  finger(selector, { pointerType = "touch", pointerId = 1, timeStamp = 1000 } = {}) {
    const range = this.hit(selector);
    const say = (type, x, y, to) => {
      this.fire(type, { type, target: range, pointerId, pointerType, timeStamp, clientX: 200 + x, clientY: 200 + y });
      if (to === undefined) return;
      range.value = to;
      this.fire("input", { target: range });
    };
    return { range, down: (to) => say("pointerdown", 0, 0, to), go: (x, y, to) => say("pointermove", x, y, to), up: () => say("pointerup", 0, 0), taken: () => say("pointercancel", 0, 0) };
  }
}

/** What a person sees in `el` — an element, a text or several of them: no word of what is hidden from the eye. */
export const seen = (el) => {
  // What an element holds stands apart from what is beside it; `<bdi>` only says which way it is read, and stands in the middle of a phrase.
  const words = (one) => (one.nodeType === 3 ? one.data : one.hasAttribute("hidden") || one.classes.includes("sr-only") ? "" : one.tag === "bdi" ? one.childNodes.map(words).join("")
    : ` ${one.childNodes.map(words).join("")} `);
  return (Array.isArray(el) ? el : [el]).filter(Boolean).map(words).join(" ").replace(/\s+/g, " ").trim();
};

/** The same of markup not on a page. */
export const seenIn = (html) => seen([...parse(html)]);
