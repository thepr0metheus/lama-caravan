// The names of the pages' modules: what each reads, takes and gives. scripts/check_js_names.py judges them (issue #787).
//
// `node --expose-internals scripts/_js_names.mjs` reads the paths of the modules, a JSON list, from its standard input and writes for each
//   free:    the names it reads that nothing in it declares, with the first line of each;
//   gives:   the names it exports, with the line of each;
//   takes:   what it imports, as [the module as written, the name there, the line, the name it is called here]; "*" for all of it, as
//            `import("./x.js")` takes it; no name here where it is taken without one, by `import()` or to be given on;
//   inside:  the names of its own that it reads itself;
//   statics: the static members of its classes, as [class, member, line];
//   parents: its classes that extend a class of a name, with that name;
//   members: the members read through a name, or through `this` inside a class, as [that name or class, member]; "" for the class of an object
//            nobody names here, "*" for a member it computes.
//
// The parser is acorn, which node carries inside itself for its own prompt: no program is installed. A name is looked up as the language does
// it: through blocks, functions with their parameters, classes and catches, a `var` in its function and a function in its block.
import { createRequire } from "node:module";
import { readFileSync } from "node:fs";

const acorn = createRequire(import.meta.url)("internal/deps/acorn/acorn/dist/acorn");

class Scope {
  constructor(parent, ofFunction = false) {
    this.parent = parent;
    this.names = new Set();
    this.ofFunction = ofFunction || !parent;
  }

  /** The scope a `var` belongs to. */
  get home() { return this.ofFunction ? this : this.parent.home; }

  /** The scope that declares `name`, or null. */
  owner(name) { return this.names.has(name) ? this : this.parent?.owner(name) ?? null; }
}

class ModuleNames {
  constructor(source) {
    this.module = new Scope(null);
    this.read = [];
    this.gives = {};
    this.takes = [];
    this.calledHere = {};   // a name taken under another one: the one it is called here → the module's own
    this.statics = [];
    this.parents = {};
    this.members = new Map();
    this.classes = [];      // the names of the classes around the node looked at, the nearest last
    this.visit(acorn.parse(source, { ecmaVersion: "latest", sourceType: "module", locations: true }), this.module);
  }

  /** `typeof name` asks whether there is such a name, and is no reading. */
  facts() {
    const free = {}, inside = new Set();
    for (const { name, scope, line } of this.read) {
      const owner = scope.owner(name);
      if (!owner) free[name] ??= line;
      else if (owner === this.module) inside.add(name);
    }
    const { gives, takes, statics, parents } = this;
    return { free, gives, takes, inside: [...inside], statics, parents, members: [...this.members.values()] };
  }

  each(nodes, scope) { for (const node of nodes) if (node) this.visit(node, scope); }

  visit(node, scope) {
    const own = this[node.type];
    if (own) return own.call(this, node, scope);
    for (const part of Object.values(node)) {
      if (Array.isArray(part)) this.each(part.filter((one) => one?.type), scope);
      else if (part?.type) this.visit(part, scope);
    }
  }

  Identifier(node, scope) { this.read.push({ name: node.name, scope, line: node.loc.start.line }); }

  UnaryExpression(node, scope) {
    if (node.operator !== "typeof" || node.argument.type !== "Identifier") this.visit(node.argument, scope);
  }

  MetaProperty() {}
  BreakStatement() {}
  ContinueStatement() {}
  LabeledStatement(node, scope) { this.visit(node.body, scope); }

  // ---- members ---------------------------------------------------------------------------------------------------------------------

  /** The class a member of `object` is read through: its own name, or the class around for `this`; "" for the class of an object nobody names
   *  here (`builder.constructor`); null for what is no class. */
  through(object) {
    if (object.type === "Identifier") return this.calledHere[object.name] ?? object.name;
    if (object.type === "ThisExpression" || object.type === "Super") return this.classes.at(-1) ?? null;
    if (object.type !== "MemberExpression" || object.property.name !== "constructor") return null;
    return object.object.type === "ThisExpression" ? this.through(object.object) : "";
  }

  readMember(object, member) {
    const by = this.through(object);
    if (by !== null) this.members.set(`${by}.${member}`, [by, member]);
  }

  static key(node, name) { return node.computed && name.type !== "Literal" ? "*" : String(name.name ?? name.value); }

  MemberExpression(node, scope) {
    this.visit(node.object, scope);
    if (node.computed) this.visit(node.property, scope);
    this.readMember(node.object, ModuleNames.key(node, node.property));
  }

  Property(node, scope) {
    if (node.computed) this.visit(node.key, scope);
    this.visit(node.value, scope);
  }

  // ---- what declares ---------------------------------------------------------------------------------------------------------------

  /** Every name of a pattern declared in `home`; what the pattern computes on its way is read in `scope`. */
  declare(pattern, home, scope) {
    if (pattern.type === "Identifier") home.names.add(pattern.name);
    else if (pattern.type === "RestElement") this.declare(pattern.argument, home, scope);
    else if (pattern.type === "AssignmentPattern") { this.declare(pattern.left, home, scope); this.visit(pattern.right, scope); }
    else if (pattern.type === "ArrayPattern") for (const one of pattern.elements) { if (one) this.declare(one, home, scope); }
    else for (const one of pattern.properties) {
      if (one.computed) this.visit(one.key, scope);
      this.declare(one.type === "Property" ? one.value : one, home, scope);
    }
  }

  VariableDeclaration(node, scope) {
    for (const { id, init } of node.declarations) {
      this.declare(id, node.kind === "var" ? scope.home : scope, scope);
      if (!init) continue;
      this.visit(init, scope);
      if (id.type === "ObjectPattern") for (const one of id.properties) this.readMember(init, one.key ? ModuleNames.key(one, one.key) : "*");
    }
  }

  function(node, scope, named = null) {
    const inner = new Scope(scope, true);
    if (named) inner.names.add(named.name);
    if (node.type !== "ArrowFunctionExpression") inner.names.add("arguments");
    for (const parameter of node.params) this.declare(parameter, inner, inner);
    if (node.body.type === "BlockStatement") this.each(node.body.body, inner);
    else this.visit(node.body, inner);
  }

  FunctionDeclaration(node, scope) { if (node.id) scope.names.add(node.id.name); this.function(node, scope); }
  FunctionExpression(node, scope) { this.function(node, scope, node.id); }
  ArrowFunctionExpression(node, scope) { this.function(node, scope); }

  class(node, scope) {
    const inner = new Scope(scope), called = node.id?.name ?? "";
    if (called) inner.names.add(called);
    if (node.superClass) this.visit(node.superClass, scope);
    if (called && node.superClass?.type === "Identifier") this.parents[called] = this.through(node.superClass);
    this.classes.push(called);
    for (const part of node.body.body) {
      if (part.type === "StaticBlock") { this.each(part.body, new Scope(inner, true)); continue; }
      if (part.computed) this.visit(part.key, inner);
      else if (part.static && called && part.key.type !== "PrivateIdentifier") this.statics.push([called, String(part.key.name ?? part.key.value), part.loc.start.line]);
      if (part.value) this.visit(part.value, inner);
    }
    this.classes.pop();
  }

  ClassDeclaration(node, scope) { if (node.id) scope.names.add(node.id.name); this.class(node, scope); }
  ClassExpression(node, scope) { this.class(node, scope); }

  BlockStatement(node, scope) { this.each(node.body, new Scope(scope)); }

  loop(node, scope) { this.each([node.init, node.left, node.right, node.test, node.update, node.body], new Scope(scope)); }
  ForStatement(node, scope) { this.loop(node, scope); }
  ForInStatement(node, scope) { this.loop(node, scope); }
  ForOfStatement(node, scope) { this.loop(node, scope); }

  SwitchStatement(node, scope) {
    this.visit(node.discriminant, scope);
    const inner = new Scope(scope);
    for (const one of node.cases) this.each([one.test, ...one.consequent], inner);
  }

  CatchClause(node, scope) {
    const inner = new Scope(scope);
    if (node.param) this.declare(node.param, inner, inner);
    this.each(node.body.body, inner);
  }

  // ---- what a module takes and gives ----------------------------------------------------------------------------------------------

  take(source, name, node, here = null) { this.takes.push([source.value, name, node.loc.start.line, here]); }

  ImportDeclaration(node) {
    for (const one of node.specifiers) {
      const name = { ImportSpecifier: one.imported?.name, ImportDefaultSpecifier: "default" }[one.type] ?? "*";
      this.module.names.add(one.local.name);
      if (one.imported && name !== one.local.name) this.calledHere[one.local.name] = name;
      this.take(node.source, name, one, one.local.name);
    }
  }

  ExportAllDeclaration(node) { this.take(node.source, "*", node); }

  /** `import("./x.js")` while the page runs. A path put together (a dictionary's, by its language) names no module here. */
  ImportExpression(node, scope) {
    if (node.source.type === "Literal") this.take(node.source, "*", node);
    else this.visit(node.source, scope);
  }

  ExportDefaultDeclaration(node, scope) {
    this.gives.default = node.loc.start.line;
    this.visit(node.declaration, scope);
  }

  ExportNamedDeclaration(node, scope) {
    for (const one of node.specifiers) {
      this.gives[one.exported.name] = one.loc.start.line;
      if (node.source) this.take(node.source, one.local.name, one);
      else this.visit(one.local, scope);
    }
    if (!node.declaration) return;
    const made = new Scope(null);
    if (node.declaration.id) made.names.add(node.declaration.id.name);
    else for (const one of node.declaration.declarations) this.declare(one.id, made, new Scope(null));
    this.visit(node.declaration, scope);
    for (const name of made.names) this.gives[name] = node.loc.start.line;
  }
}

const said = {};
for (const path of JSON.parse(readFileSync(0, "utf8"))) {
  try { said[path] = new ModuleNames(readFileSync(path, "utf8")).facts(); }
  catch (error) { throw new Error(`${path}: ${error.message}`); }
}
process.stdout.write(JSON.stringify(said));
