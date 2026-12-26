"""Infer lock acquisition order from Rust source without building the programs.

A -> B means that a thread holding A may wait for B, possibly through calls.
Types come from fields, signatures, bindings and closure arguments. Trait calls
reach all implementations. A closure may run under the callee's lock. A spawned
thread starts with no inherited locks. Guard lifetimes include implicit Drop.
A Condvar queue is modelled by a guard whose Drop wakes waiters.
Store locks follow known App fields through receivers and typed parameters.
A Store of unknown origin can be any of those documents.

This is a heuristic, not a Rust parser or a proof. It does not expand macros,
resolve arbitrary types, follow callbacks stored in fields, or model thread
joins, network waits or Condvars without such a guard. A unique method name
can suggest a target (marked '?'). Ambiguous calls without a receiver type
are counted and skipped. Guards and fields of distinct instances can share a
name. Branches can be mutually exclusive. Single-lock reentry is out of scope.

blank and split are stateless text operations shared by parsing stages.
"""
import re
from bisect import bisect_left
from collections import defaultdict

WORD = re.compile(r"[A-Za-z_]\w*")
TOKENS = re.compile(r'//[^\n]*|/\*.*?\*/|\bb?r(#*)".*?"\1|b?"(?:\\.|[^"\\])*"|b?\'(?:\\(?:x[0-9a-fA-F]{2}|u\{[^}]*\}|.)|[^\\\'\n])\'', re.S)
WRAPS = set("Arc Rc Box Option Vec VecDeque Weak Cow Cell RefCell OnceLock OnceCell LazyLock HashSet BTreeSet Pin Result Peekable Reverse NonNull".split())
MAPS = {"HashMap", "BTreeMap", "IndexMap"}
GUARDS = {"MutexGuard", "RwLockReadGuard", "RwLockWriteGuard"}
KEYWORDS = set("if else match for while loop in let mut ref move return break continue unsafe async await fn pub use mod impl struct enum trait where as dyn const static type crate super true false".split())
SAME = set("""clone cloned copied as_ref as_mut as_deref as_deref_mut unwrap expect unwrap_or_default unwrap_or_else unwrap_or ok iter iter_mut into_iter values values_mut
get get_mut first last find filter next map_err ok_or_else ok_or to_owned borrow upgrade inspect inspect_err or_default or_insert_with or_insert entry take rev skip or or_else into nth
peekable by_ref chain max_by min_by max_by_key min_by_key pop pop_front pop_back remove insert into_values collect find_map_same get_or_insert_with get_or_init last_mut first_mut replace""".split())
MAPPING = {"map", "and_then", "then", "map_or", "map_or_else", "filter_map", "flat_map", "find_map", "then_some", "with"}
COMMON = SAME | MAPPING | set("""new default len is_empty push extend contains contains_key keys sort sort_by fold any all count sum min max join split trim lines to_string to_vec parse write read flush
send recv eq cmp fmt from try_from hash drop index deref is_some is_none is_ok is_err is_some_and is_none_or is_ok_and retain clear start_with starts_with ends_with set store load swap position zip enumerate
for_each as_str as_bytes as_object as_array as_object_mut as_array_mut as_f64 as_i64 as_u64 as_bool to_lowercase append truncate splice drain wait notify_all notify_one id name kind text key value""".split())


def blank(text):
    """Keep newlines so reported line numbers still refer to the original source."""
    return "\n" * text.count("\n")


class Source:
    """One file with comments, literals and tests masked, and delimiters paired."""

    def __init__(self, path, text):
        self.path = path
        text = TOKENS.sub(lambda m: blank(m.group()) if m.group()[0] == "/" else "0" if m.group()[-1] == "'" else '"' + blank(m.group()) + '"', text)
        self.t = self.without_tests(text)
        self.pair()

    @staticmethod
    def without_tests(t):
        for m in reversed(list(re.finditer(r"#\[cfg\((?:test|all\(test[^\]]*)\)\]", t))):
            j, depth, angle = m.end(), 0, 0
            while (a := re.match(r"\s*#\[[^\]]*\]", t[j:])):
                j += a.end()
            field = re.match(r"\s*(?:pub(?:\([^)]*\))?\s+)?\w+\s*:(?!:)", t[j:])
            while j < len(t):
                c = t[j]
                if c in "([{":
                    depth += 1
                elif c in ")]}":
                    if depth == 0:
                        break
                    depth -= 1
                    if depth == 0 and c == "}" and not re.match(r"\s*(?:\.|\?|else\b|;)", t[j + 1:j + 20]):
                        j += 1
                        break
                elif c == "<":
                    angle += 1
                elif c == ">" and t[j - 1] not in "-=":
                    angle -= 1
                elif depth == 0 and (c == ";" or (c == "," and field and angle <= 0)):
                    j += 1
                    break
                j += 1
            t = t[:m.start()] + blank(t[m.start():j]) + t[j:]
        return t

    def pair(self):
        self.mate, self.opens, self.up, stack = {}, [], {}, []
        for m in re.finditer(r"[()\[\]{}]", self.t):
            p, c = m.start(), m.group()
            if c in "([{":
                self.up[p] = stack[-1] if stack else None
                stack.append(p)
                self.opens.append(p)
            elif stack:
                o = stack.pop()
                self.mate[o] = p
        for o in stack:
            self.mate[o] = len(self.t)

    def around(self, p):
        """Delimiters around p, innermost first."""
        at = bisect_left(self.opens, p) - 1
        node = self.opens[at] if at >= 0 else None
        while node is not None:
            if self.mate[node] >= p:
                yield node
            node = self.up[node]

    def line(self, p):
        return self.t.count("\n", 0, p) + 1

    def ws(self, i):
        t, n = self.t, len(self.t)
        while i < n and t[i].isspace():
            i += 1
        return i

    def angle(self, i):
        """End of the angle brackets opened at i."""
        depth, t = 0, self.t
        while i < len(t):
            c = t[i]
            if c == "<":
                depth += 1
            elif c == ">" and t[i - 1] not in "-=":
                depth -= 1
                if depth == 0:
                    return i + 1
            elif c in "([{":
                i = self.mate[i]
            elif c in ";)]}":
                return i
            i += 1
        return i

    def end_of(self, i, stop=",;"):
        """End of the expression at i, ignoring nested delimiters."""
        t = self.t
        while i < len(t):
            c = t[i]
            if c in "([{":
                i = self.mate[i]
            elif c in ")]}" or c in stop:
                return i
            elif c == "<" and t[i - 2:i] == "::":
                i = self.angle(i)
                continue
            i += 1
        return i


def split(text, sep=","):
    out, depth, start = [], 0, 0
    for i, c in enumerate(text):
        if c in "([{<":
            depth += 1
        elif c in ")]}" or (c == ">" and text[i - 1] not in "-="):
            depth -= 1
        elif c == sep and depth == 0:
            out.append(text[start:i])
            start = i + 1
    out.append(text[start:])
    return [one.strip() for one in out if one.strip()]


class Fn:
    def __init__(self, src, me, name, at, params, ret, body, generics, trait):
        self.src, self.me, self.name, self.at, self.ret, self.body, self.generics, self.trait = src, me, name, at, ret, body, generics, trait
        self.params = params
        self.events, self.closures, self.memo, self.recv, self.vars = {}, [], {}, {}, {}
        self.runs = {p: {} for p, kind in params if self.is_closure(kind)}
        self.spawns = set()

    def is_closure(self, kind):
        if re.search(r"\bFn(?:Once|Mut)?\b", kind):
            return True
        one = re.match(r"&?\s*(?:mut\s+)?(\w+)$", kind.strip())
        return bool(one and re.search(r"\b" + one.group(1) + r"\s*:\s*[^,]*\bFn(?:Once|Mut)?\b", self.generics))

    def __repr__(self):
        me = self.me[0] if isinstance(self.me, tuple) else self.me
        return f"{me + '::' if me else ''}{self.name}"

    def where(self, p):
        return f"{self.src.path}:{self.src.line(p)}"


class Documents:
    """A Store lock carries its field of App or a formal parameter until a call supplies it."""

    ADMIN = "app.admin"
    NOMINATIONS = "app.nominations"

    @staticmethod
    def typed(ty, source):
        if ty and ty[0] == "T" and Graph.show(ty[1]) == "Store":
            return (*ty[:2], source)
        return ty

    @staticmethod
    def source(ty):
        return ty[2] if ty and ty[0] == "T" and len(ty) == 3 else ""

    @classmethod
    def field(cls, owner, name, got):
        path = (Graph.show(owner[1]), name)
        if path in (("App", "admin"), ("AdminStore", "store")):
            return cls.typed(got, cls.ADMIN)
        if path == ("App", "nominations"):
            return cls.typed(got, cls.NOMINATIONS)
        return got

    @classmethod
    def choices(cls, lock, separate):
        if not lock.startswith("Store."):
            return [(lock, "")]
        base, _, source = lock.partition("@")
        if not separate:
            return [(base, cls.ADMIN)]
        sources = (source,) if source in (cls.ADMIN, cls.NOMINATIONS) else (cls.ADMIN, cls.NOMINATIONS)
        return [(base if origin == cls.ADMIN else f"{base}@{origin}", origin) for origin in sources]


class Event:
    """A lock acquisition, function call or closure invocation inside a function."""

    def __init__(self, kind, at, op, close, what, sure=True):
        self.kind, self.at, self.op, self.close, self.what, self.sure = kind, at, op, close, what, sure
        self.end = None
        self.args = {}
        self.documents = {}
        self.waits = True     # try_lock and try_take can hold a lock without waiting for it.

    def bound(self, lock):
        """Substitute the actual Store in a lock from the callee's summary."""
        if not lock.startswith("Store."):
            return lock
        base, _, source = lock.partition("@")
        if source in (Documents.ADMIN, Documents.NOMINATIONS):
            return lock
        known = self.documents.get(source)
        return f"{base}@{known}" if known else base


class Closure:
    def __init__(self, start, params, body, end, block):
        self.start, self.params, self.body, self.end, self.block = start, params, body, end, block
        self.name = None      # Bound with let.
        self.apart = False    # Runs on another thread.


class Graph:
    def __init__(self, files):
        self.files = {path: Source(path, text) for path, text in files.items()}
        self.fields, self.types, self.alias, self.impls, self.statics = {}, defaultdict(list), {}, defaultdict(set), {}
        self.uses, self.fns, self.by, self.names = {}, [], defaultdict(list), defaultdict(set)
        self.missed = 0
        self.traits = set()
        for path, src in self.files.items():
            self.declare(path, src)
        for path, src in self.files.items():
            self.collect(path, src)
        for fn in self.fns:
            self.by[(fn.me, fn.name)].append(fn)
            self.names[fn.name].add(fn.me)
        self.separate = any(self.show(owner) == "App" and "nominations" in fields for owner, fields in self.fields.items())
        self.turnish = self.queues()
        self.guardish = {ty for ty, fields in self.fields.items() if any(re.search(r"\b(?:Mutex|RwLock\w*)Guard\b", kind) for kind in fields.values())}
        for fn in self.fns:
            if fn.body:
                self.closures(fn)
        for fn in self.fns:
            if fn.body:
                self.scan(fn)
        for fn in self.fns:
            if fn.body:
                self.lives(fn)
        self.solve()

    def queues(self):
        """Queue guards wake Condvar waiters in Drop, directly or via a method in this file."""
        wakes = lambda fn: re.search(r"\.notify_(?:all|one)\(", fn.src.t[fn.body[0]:fn.body[1]])  # noqa: E731
        out = set()
        for fn in self.fns:
            if fn.name == "drop" and fn.trait and fn.me and fn.body:
                said = set(re.findall(r"\.(\w+)\(", fn.src.t[fn.body[0]:fn.body[1]]))
                if wakes(fn) or any(one.src is fn.src and one.name in said and one.body and wakes(one) for one in self.fns):
                    out.add(fn.me)
        return out

    def queue(self, ident):
        return f"{self.shown(ident)} (queue)"

    def waits(self, fn):
        """Does taking a queue guard wait? A try_take need not wait."""
        if not fn.body:
            return False
        if re.search(r"\.wait(?:_while|_timeout\w*)?\(", fn.src.t[fn.body[0]:fn.body[1]]):
            return True
        self.scan(fn)
        return any(ev.kind == "lock" and ev.waits and any(name.endswith("(queue)") for name in ev.what) for ev in fn.events.values())

    # Declarations

    def declare(self, path, src):
        t = src.t
        self.uses[path] = " ".join(re.findall(r"\buse\s+([^;]*);", t))
        for m in re.finditer(r"\b(struct|enum|trait|union)\s+([A-Z]\w*)", t):
            name = m.group(2)
            ident = (name, path)
            if ident not in self.types[name]:
                self.types[name].append(ident)
            if m.group(1) == "trait":
                self.traits.add(ident)
            if m.group(1) != "struct":
                continue
            j = src.ws(m.end())
            if j < len(t) and t[j] == "<":
                j = src.ws(src.angle(j))
            if t.startswith("where", j):
                j = min((k for k in (t.find("{", j), t.find(";", j)) if k >= 0), default=j)
            made = {}
            if j < len(t) and t[j] == "{":
                for one in split(t[j + 1:src.mate[j]]):
                    f = re.match(r"(?:#\[[^\]]*\]\s*)*(?:pub(?:\([^)]*\))?\s+)?(\w+)\s*:\s*(.*)$", one, re.S)
                    if f:
                        made[f.group(1)] = f.group(2)
            elif j < len(t) and t[j] == "(":
                for n, one in enumerate(split(t[j + 1:src.mate[j]])):
                    made[str(n)] = re.sub(r"^(?:#\[[^\]]*\]\s*)*(?:pub(?:\([^)]*\))?\s+)?", "", one)
            self.fields[ident] = made
        for m in re.finditer(r"(?:^|\n)[ \t]*(?:pub(?:\([^)]*\))?\s+)?type\s+(\w+)(?:<[^=]*>)?\s*=\s*([^;]+);", t):
            self.alias.setdefault(m.group(1), (m.group(2), path))
        for m in re.finditer(r"\bstatic\s+(?:mut\s+)?([A-Z_][A-Z0-9_]*)\s*:\s*([^=;]+)", t):
            self.statics[m.group(1)] = (m.group(2), path)

    def pick(self, name, path, hint=None):
        """Resolve a repeated type name by file, use declaration or directory."""
        found = self.types.get(name)
        if not found:
            return None
        if len(found) == 1:
            return found[0]
        if hint is None:
            for ident in found:
                if ident[1] == path:
                    return ident
            m = re.search(r"(\w+)::(?:\{[^{}]*\b)?" + name + r"\b(?!\s*::)", self.uses.get(path, ""))
            hint = m.group(1) if m else None
        here = path[:-3].split("/")
        if here[-1] in ("mod", "lib"):
            here = here[:-1]

        def score(ident):
            there = ident[1][:-3].split("/")
            if there[-1] in ("mod", "lib"):
                there = there[:-1]
            same = 0
            for a, b in zip(here, there):
                if a != b:
                    break
                same += 1
            named = 50 if hint and there[-1] == hint else 0
            if hint in ("super", "self") and there == here[:-1]:
                named = 50
            return named + same - abs(len(here) - len(there)) * 0.1

        return max(found, key=score)

    def collect(self, path, src):
        t = src.t
        homes = {}
        for m in re.finditer(r"\b(impl|trait)\b", t):
            at, k = m.end(), m.start() - 1
            while k >= 0 and t[k].isspace():
                k -= 1
            if k >= 0 and t[k] not in ";{}])" and not re.search(r"\b(?:pub|unsafe)$", t[max(0, k - 8):k + 1]):
                continue
            j = src.ws(at)
            if m.group(1) == "impl" and t[j:j + 1] == "<":
                j = src.angle(j)
            k = j
            while k < len(t) and t[k] not in "{;":
                k = src.mate[k] + 1 if t[k] in "([" else k + 1
            if k >= len(t) or t[k] == ";":
                continue
            head = t[j:k]
            generics = t[at:j] + " " + (head.split(" where ")[1] if " where " in head else "")
            head = re.split(r"\bwhere\b", head)[0]
            if m.group(1) == "trait":
                name = WORD.search(head)
                homes[k] = (self.pick(name.group(), path, None) if name else None, None, generics)
                continue
            parts = re.split(r"\bfor\b", head)
            me = self.core(parts[-1], path, None)
            me = me[1] if me and me[0] == "T" else (WORD.findall(parts[-1])[-1:] or [None])[0]
            trait = None
            if len(parts) > 1:
                name = re.match(r"\s*(?:\w+::)*(\w+)", parts[0])
                trait = name and (self.pick(name.group(1), path) or name.group(1))
                self.impls[trait].add(me)
            homes[k] = (me, trait, generics)
        for m in re.finditer(r"\bfn\s+(\w+)", t):
            j, generics = src.ws(m.end()), ""
            if t[j:j + 1] == "<":
                e = src.angle(j)
                generics, j = t[j:e], src.ws(e)
            if t[j:j + 1] != "(":
                continue
            params, k = t[j + 1:src.mate[j]], src.mate[j] + 1
            b = k
            while b < len(t) and t[b] not in "{;":
                b = src.mate[b] + 1 if t[b] in "([" else b + 1
            sig = t[k:b]
            ret = re.match(r"\s*->\s*(.*?)(?:\bwhere\b|$)", sig, re.S)
            home = next((homes[o] for o in src.around(m.start()) if o in homes), (None, None, ""))
            pairs = []
            for one in split(params):
                p = re.match(r"(?:mut\s+)?(\w+)\s*:\s*(.*)$", one, re.S)
                if p:
                    pairs.append((p.group(1), p.group(2)))
                elif re.match(r"&?\s*(?:'\w+\s+)?(?:mut\s+)?self$", one):
                    pairs.append(("self", "Self"))
                else:
                    pairs.append(("_", one.split(":")[-1]))
            body = (b, src.mate[b]) if b < len(t) and t[b] == "{" else None
            where = sig.split("where", 1)[1] if "where" in sig else ""
            self.fns.append(Fn(src, home[0], m.group(1), m.start(), pairs, ret.group(1).strip() if ret else "", body, generics + " " + where + " " + home[2], home[1]))

    # Types

    def core(self, text, path, me, generics="", depth=0):
        """T denotes a type, L a lock, G a guard over one or more locks. None means unknown."""
        if depth > 12 or not text:
            return None
        s = text.strip()
        while (m := re.match(r"(?:&|\*|'\w+\b|mut\b|dyn\b|impl\b|const\b|ref\b|\+)\s*", s)):
            s = s[m.end():]
        if s.startswith("["):
            return self.core(s[1:].split(";")[0].rstrip("]"), path, me, generics, depth + 1)
        if s.startswith("(") or not s:
            inner = split(s[1:].rsplit(")", 1)[0]) if s else []
            return self.core(inner[0], path, me, generics, depth + 1) if len(inner) == 1 else None
        m = re.match(r"((?:\w+\s*::\s*)*)(\w+)\s*(<)?", s)
        if not m:
            return None
        name, args = m.group(2), []
        hint = WORD.findall(m.group(1))[-1:] if m.group(1) else None
        if m.group(3):
            level = 0
            for i in range(m.end() - 1, len(s)):
                if s[i] == "<":
                    level += 1
                elif s[i] == ">" and s[i - 1] not in "-=":
                    level -= 1
                    if level == 0:
                        args = [one for one in split(s[m.end():i]) if not one.startswith("'")]
                        break
        if name == "Self":
            return ("T", me) if me else None
        # A local type such as the scout's Cell has no inner type to unwrap.
        if name in WRAPS and not (name in self.types and not args):
            return self.core(args[0], path, me, generics, depth + 1) if args else None
        if name in MAPS:
            return self.core(args[-1], path, me, generics, depth + 1) if args else None
        if name in ("Mutex", "RwLock"):
            return ("L", None, args[0] if args else "", path)
        if name in GUARDS:
            return ("G", (), args[-1] if args else "", path)
        if name in ("Iterator", "IntoIterator", "DoubleEndedIterator", "ExactSizeIterator", "Deref", "DerefMut"):
            item = next((one.split("=", 1)[1] for one in args if re.match(r"(?:Item|Target)\s*=", one)), None)
            if name.startswith("Deref"):
                return ("G", (), item or "", path)
            return self.core(item, path, me, generics, depth + 1) if item else None
        if name in self.types:
            return ("T", self.pick(name, path, hint[0] if hint else None))
        if name in self.alias:
            return self.core(self.alias[name][0], self.alias[name][1], me, generics, depth + 1)
        bound = re.search(r"\b" + name + r"\s*:\s*([^,>]+)", generics or "")
        if bound and bound.group(1).strip() != text:
            return self.core(bound.group(1), path, me, "", depth + 1)
        return None

    @staticmethod
    def show(ident):
        return ident[0] if isinstance(ident, tuple) else str(ident)

    def shown(self, ident):
        """Include the file for ambiguous type names."""
        name = self.show(ident)
        return f"{name}@{ident[1].split('/')[-1][:-3]}" if isinstance(ident, tuple) and len(self.types.get(name, ())) > 1 else name

    def field(self, ty, name):
        ty = self.inner(ty)
        if not ty or ty[0] != "T":
            return None
        kind = self.fields.get(ty[1], {}).get(name)
        if kind is None:
            return None
        got = self.core(kind, ty[1][1] if isinstance(ty[1], tuple) else "", ty[1])
        if got and got[0] == "L":
            source = Documents.source(ty)
            lock = f"{self.shown(ty[1])}.{name}"
            return ("L", f"{lock}@{source}" if source else lock, got[2], got[3])
        return Documents.field(ty, name, got)

    def inner(self, ty):
        if ty and ty[0] == "G":
            got = self.core(ty[2], ty[3], None)
            return ("L", f"{'/'.join(ty[1])}[]", got[2], got[3]) if got and got[0] == "L" else got
        return ty

    def targets(self, ident, name):
        """Dispatch to methods, including all implementations of a trait."""
        found = [fn for fn in self.by.get((ident, name), ()) if fn.body]
        if ident in self.traits or not found:
            for me in self.impls.get(ident, ()):
                found += [fn for fn in self.by.get((me, name), ()) if fn.body]
        return found

    def returned(self, fn, name=None):
        got = self.core(fn.ret, fn.src.path, fn.me, fn.generics)
        if got and got[0] == "G" and "Deref" in fn.ret and not fn.body:
            return None
        if got and got[0] == "T" and got[1] in self.turnish:
            return ("G", (self.queue(got[1]),), self.show(got[1]), fn.src.path)
        if got and got[0] == "T" and got[1] in self.guardish:
            return ("G", ("?",), self.show(got[1]), fn.src.path)
        if got and got[0] == "L" and got[1] is None:
            return ("L", f"{self.shown(fn.me) if fn.me else ''}::{fn.name}()", got[2], got[3])
        return got

    # Closures

    def closures(self, fn):
        src, t = fn.src, fn.src.t
        a, b = fn.body
        fn.nested = [(m.start(), src.mate[k]) for m in re.finditer(r"\bfn\s+\w+", t[a:b]) for k in [t.find("{", a + m.start())] if k > 0]
        fn.nested = [(a + s, e) for s, e in fn.nested]
        for m in re.finditer(r"(?:[(,={;]|=>|\bmove|\breturn|&&|\|\|)\s*(?:move\s+)?(\|\||\|(?:[^|(){};]|\([^()]*\))*\|)", t[a:b]):
            start = a + m.start(1)
            if m.group(0).startswith("||") and m.group(1) == "||":
                continue
            params = split(m.group(1).strip("|"))
            j = src.ws(start + len(m.group(1)))
            if t.startswith("->", j):
                j = t.find("{", j)
            block = t[j] == "{"
            one = Closure(start, params, j, src.mate[j] if block else src.end_of(j), block)
            before = t[max(a, start - 90):start]
            named = re.search(r"\blet\s+(?:mut\s+)?(\w+)\s*(?::[^=;]*)?=\s*(?:move\s*)?$", before)
            one.name = named.group(1) if named else None
            fn.closures.append(one)

    def closure_at(self, fn, p):
        return [c for c in fn.closures if c.body <= p < c.end]

    # Expressions

    PREFIX = re.compile(r"[&*!]+|(?:mut|move|ref|return|unsafe)\b")
    AFTER_DOT = re.compile(r"\s*(\w+)")

    def expr(self, fn, i):
        """Infer the type of the expression starting at i."""
        src, t = fn.src, fn.src.t
        while True:
            i = src.ws(i)
            m = self.PREFIX.match(t, i)
            if not m:
                break
            i = m.end()
            if "*" in m.group():
                return self.inner(self.expr(fn, i))
        if t[i:i + 1] == "(":
            return self.chain(fn, i)[0]
        if t[i:i + 1] == "{":
            return self.tail(fn, i)
        m = WORD.match(t, i)
        if not m:
            return None
        if m.group() == "if":
            o = i
            while o < len(t) and t[o] != "{":
                o = src.mate[o] + 1 if t[o] in "([" else o + 1
            return self.tail(fn, o) if o < len(t) else None
        if m.group() in KEYWORDS - {"crate", "super"}:
            return None
        return self.chain(fn, i)[0]

    def tail(self, fn, o):
        """Infer the type of the last expression in a block."""
        s, e = (self.statements(fn, o) or [(o + 1, o + 1)])[-1]
        text = fn.src.t[s:e].strip()
        return None if not text or text.endswith(";") or text.startswith("let ") else self.expr(fn, s)

    def var(self, fn, name, p):
        """Look up a binding at p, including closure parameters, let, for and if let."""
        src, t = fn.src, fn.src.t
        if name == "self":
            return Documents.typed(("T", fn.me), "self") if fn.me else None
        for c in reversed(self.closure_at(fn, p)):
            for n, one in enumerate(c.params):
                m = re.match(r"(?:&|mut\s+|ref\s+)*(\w+)\s*(?::\s*(.*))?$", one, re.S)
                if m and m.group(1) == name:
                    return self.core(m.group(2), src.path, fn.me, fn.generics) if m.group(2) else self.handed(fn, c, n)
                if not m and re.search(r"\b" + name + r"\b", one):
                    return None
        if not fn.vars:
            self.bindings(fn)
        if name not in fn.vars:
            fn.vars[name] = []
        found = [one for one in fn.vars[name] if one[0] < p]
        while found:
            at, kind, what = found.pop()
            block = next((o for o in src.around(at) if t[o] == "{"), None)
            if block is not None and src.mate[block] < p and not re.match(r"let\s+(?:Some|Ok)|for\b", t[at:at + 12]):
                continue
            if kind == "kind":
                return self.core(what, src.path, fn.me, fn.generics)
            return self.expr(fn, what)
        for one, kind in fn.params:
            if one == name:
                return Documents.typed(self.core(kind, src.path, fn.me, fn.generics), name)
        return None

    LETS = re.compile(r"\blet\s+(?:mut\s+|ref\s+)*([a-z_]\w*)\b\s*(:[^=;]+)?=(?!=)|\blet\s+(?:Some|Ok)\(\s*(?:mut\s+|ref\s+|&)*(\w+)\s*\)\s*=(?!=)|\bfor\s+(?:&|mut\s+)*(\w+)\s+in\b")
    ARMS = re.compile(r"\b(?:Some|Ok)\(\s*(?:mut\s+|ref\s+|&)*(\w+)\s*\)\s*(?:if\b[^=]*)?=>")
    PAIRS = re.compile(r"\blet\s*\(([^()]*)\)\s*(?::[^=;]+)?=\s*\(")

    def bindings(self, fn):
        """Index binding sites and values in one pass."""
        src, t = fn.src, fn.src.t
        a, b = fn.body
        binds = defaultdict(list)
        for m in self.LETS.finditer(t, a, b):
            name = m.group(1) or m.group(3) or m.group(4)
            binds[name].append((m.start(), "kind" if m.group(2) else "expr", m.group(2)[1:] if m.group(2) else m.end()))
        for m in self.ARMS.finditer(t, a, b):
            o = next(src.around(m.start()), None)
            k = max(t.rfind("match ", a, o or a), a)
            if o and t.startswith("match ", k):
                binds[m.group(1)].append((m.start(), "expr", k + 6))
        for m in self.PAIRS.finditer(t, a, b):
            k = m.end()
            for one in split(m.group(1)):
                binds[re.sub(r"^(?:mut|ref)\s+", "", one)].append((m.start(), "expr", k))
                k = src.end_of(k, ",") + 1
        fn.vars = {name: sorted(rows, key=lambda one: one[0]) for name, rows in binds.items()} or {"": []}

    def handed(self, fn, c, n):
        """Infer the arguments passed to a closure."""
        op = next((o for o in fn.src.around(c.start) if fn.src.t[o] == "("), None)
        got = fn.recv.get(op)
        if not got:
            return None
        ty, targets, args = got
        for callee in targets:
            place = next((k for k, (s, e) in enumerate(args) if s <= c.start < e), None)
            kinds = [kind for name, kind in callee.params if name != "self"] if callee.params[:1] == [("self", "Self")] else [kind for _, kind in callee.params]
            if place is None or place >= len(kinds):
                continue
            kind = kinds[place]
            one = re.match(r"(\w+)$", kind.strip())
            if one:
                bound = re.search(r"\b" + one.group(1) + r"\s*:\s*([^{]*)", callee.generics)
                kind = bound.group(1) if bound else kind
            m = re.search(r"Fn(?:Once|Mut)?\s*\(", kind)
            if m:
                depth, k = 0, m.end() - 1
                for k in range(m.end() - 1, len(kind)):
                    depth += (kind[k] == "(") - (kind[k] == ")")
                    if depth == 0:
                        break
                given = split(kind[m.end():k])
                if n < len(given):
                    return self.core(given[n], callee.src.path, callee.me, callee.generics)
        return self.inner(ty) if not targets else None

    def args(self, src, op):
        out, i = [], op + 1
        while i < src.mate[op]:
            e = src.end_of(i, ",")
            out.append((i, e))
            i = e + 1
        return out

    def given(self, fn, op):
        """Infer the return type of a closure passed to a call."""
        for s, e in reversed(self.args(fn.src, op)):
            for c in fn.closures:
                if s <= c.start < e and not any(x is not c and x.body <= c.start < x.end and s <= x.start for x in fn.closures):
                    return self.tail(fn, c.body) if c.block else self.expr(fn, c.body)
        return None

    def chain(self, fn, i):
        """Follow a field and method chain from i, recording events. Return its type and end."""
        if i in fn.memo:
            return fn.memo[i]
        fn.memo[i] = (None, i)
        src, t = fn.src, fn.src.t
        if t[i] == "(":
            ty, j = self.expr(fn, i + 1), src.mate[i] + 1
        else:
            m = WORD.match(t, i)
            segs, j = [m.group()], m.end()
            while True:
                k = src.ws(j)
                if not t.startswith("::", k):
                    break
                k = src.ws(k + 2)
                if t[k:k + 1] == "<":
                    j = src.angle(k)
                    continue
                m = WORD.match(t, k)
                if not m:
                    break
                segs.append(m.group())
                j = m.end()
            k = src.ws(j)
            if t[k:k + 1] == "(":
                ty, j = self.called(fn, segs, i, k), src.mate[k] + 1
            elif t[k:k + 1] == "!" and t[k + 1:k + 2] != "=":
                o = src.ws(k + 1)
                ty, j = None, (src.mate[o] + 1 if t[o:o + 1] in ("(", "[", "{") else o)
            elif t[k:k + 1] == "{" and segs[-1][0].isupper() and not self.heads(fn, i):
                ty, j = self.named(fn, segs), src.mate[k] + 1
            elif len(segs) == 1:
                ty = self.statics.get(segs[0]) and self.core(*self.statics[segs[0]], None)
                ty = ("L", segs[0], ty[2], ty[3]) if ty and ty[0] == "L" else ty or self.var(fn, segs[0], i)
            else:
                ty = None
                if segs[-1][0].islower() and segs[-2][0].isupper():
                    self.pathed(fn, segs, i, j)
        while True:
            k = src.ws(j)
            c = t[k:k + 1]
            if c == "?":
                j = k + 1
            elif c == "[":
                j = src.mate[k] + 1
            elif c == "." and t[k + 1:k + 2] != ".":
                m = self.AFTER_DOT.match(t, k + 1)
                if not m:
                    break
                q = src.ws(m.end())
                if t.startswith("::", q):
                    q = src.ws(src.angle(src.ws(q + 2)))
                if t[q:q + 1] == "(":
                    ty, j = self.method(fn, ty, m.group(1), m.start(1), q, i), src.mate[q] + 1
                else:
                    ty, j = self.field(ty, m.group(1)), m.end()
            else:
                break
        fn.memo[i] = (ty, j)
        return fn.memo[i]

    def heads(self, fn, i):
        """A brace after a match, if or for head opens a body, not a struct literal."""
        before = fn.src.t[max(fn.body[0], i - 160):i]
        cut = max(before.rfind(c) for c in ";{}")
        return bool(re.search(r"\b(?:if|while|match|in)\b[^;{}]*$", before[cut + 1:]))

    def named(self, fn, segs):
        name = segs[-1]
        if name == "Self":
            return ("T", fn.me) if fn.me else None
        if name not in self.types and len(segs) > 1:
            segs = segs[:-1]
            name = segs[-1]
            if name == "Self":
                return ("T", fn.me) if fn.me else None
        ident = self.pick(name, fn.src.path, segs[-2] if len(segs) > 1 else None)
        return ("T", ident) if ident else None

    def add(self, fn, kind, at, op, what, sure=True):
        if op not in fn.events:
            fn.events[op] = Event(kind, at, op, fn.src.mate.get(op, op), what, sure)
        return fn.events[op]

    def pathed(self, fn, segs, i, j):
        """Function passed by name, e.g. .map(Self::kept)."""
        me = ("T", fn.me) if segs[-2] == "Self" else self.named(fn, segs[:-1])
        found = self.targets(me[1], segs[-1]) if me else []
        if found:
            self.add(fn, "call", i, j - 1, found)

    def called(self, fn, segs, i, op):
        """Named call, including constructors, closure parameters and local closures."""
        src = fn.src
        name = segs[-1]
        args = self.args(src, op)
        if len(segs) == 1:
            if name in ("Some", "Ok", "Box", "Err"):
                return self.expr(fn, args[0][0]) if args and name != "Err" else None
            if name == "drop":
                self.add(fn, "drop", i, op, src.t[args[0][0]:args[0][1]].strip() if args else "")
                return None
            if name in fn.runs:
                self.add(fn, "param", i, op, name)
                return None
            local = [c for c in fn.closures if c.name == name and c.start < i]
            if local:
                self.add(fn, "closure", i, op, local[-1])
                return None
            found = [one for one in self.by.get((None, name), ()) if one.body]
            near = [one for one in found if one.src is src]
            found = near or (found if len(found) == 1 else [])
        else:
            if segs[-2] in ("Arc", "Rc", "Box", "Cow", "Weak") and name in ("new", "clone", "from", "downgrade"):
                return self.expr(fn, args[0][0]) if args else None
            me = ("T", fn.me) if segs[-2] == "Self" else self.named(fn, segs[:-1]) if segs[-2][0].isupper() else None
            if me and me[1]:
                found = self.targets(me[1], name) or [one for one in self.by.get((me[1], name), ())]
            elif segs[-2][0].isupper():
                found = []
            else:
                found = [one for one in self.by.get((None, name), ()) if one.body]
                near = [one for one in found if one.src.path[:-3].split("/")[-1] == segs[-2]]
                found = near or (found if len(found) == 1 else [])
            if not found and me and me[1] and name in ("new", "default", "of", "open", "from"):
                return me
        fn.recv[op] = (None, found, args)
        if name == "spawn" and not found:
            self.apart(fn, args)
        return self.result(fn, found, i, op) if found else None

    def result(self, fn, found, at, op, sure=True):
        """A call returning a guard acquires its lock at the call site."""
        got = self.returned(found[0])
        if got and got[0] == "G" and found[0].body and "".join(got[1]).endswith("(queue)"):
            ev = self.add(fn, "lock", at, op, got[1], sure)
            ev.waits = self.waits(found[0])
            ev.queue = next((ident for ident in self.turnish if self.queue(ident) == got[1][0]), None)
            self.add(fn, "call", at, -op - 2, found, sure)
            return got
        if got and got[0] == "G" and found[0].body:
            names = self.handed_out(found[0])
            if names:
                ev = self.add(fn, "lock", at, op, names, sure)
                self.bind_documents(fn, ev, found)
                ev.what = tuple(ev.bound(lock) for lock in names)
                return ("G", ev.what, got[2], got[3])
        ev = self.add(fn, "call", at, op, found, sure)
        self.bind_documents(fn, ev, found)
        if got and got[0] == "T" and (got[1], "drop") in self.by:
            fn.events[op].born = got[1]
        return got

    def bind_documents(self, fn, ev, found):
        receiver, _, args = fn.recv[ev.op]
        source = Documents.source(receiver)
        if source:
            ev.documents["self"] = source
        for callee in found:
            params = callee.params[1:] if receiver else callee.params
            for (name, kind), (start, _) in zip(params, args):
                if "Store" in kind and re.search(r"\bStore\b", kind):
                    ev.documents[name] = Documents.source(self.expr(fn, start))

    def handed_out(self, fn):
        """A guard may carry any lock acquired in its constructor, including a temporary one."""
        self.scan(fn)
        return tuple(sorted({n for e in fn.events.values() if e.kind == "lock" for n in e.what}))

    def apart(self, fn, args):
        for s, e in args:
            for c in fn.closures:
                if s <= c.start < e:
                    c.apart = True
            word = fn.src.t[s:e].strip()
            if word in fn.runs:
                fn.spawns.add(word)
            for c in fn.closures:
                if c.name == word:
                    c.apart = True

    def method(self, fn, ty, name, at, op, root):
        src = fn.src
        args = self.args(src, op)
        if name == "spawn" and not (ty and ty[0] == "T" and self.targets(ty[1], name)):
            self.apart(fn, args)
            return None
        if ty and ty[0] == "L":
            if name in ("lock", "read", "write", "try_lock", "try_read", "try_write"):
                self.add(fn, "lock", at, op, (ty[1] or "?",)).waits = not name.startswith("try_")
                return ("G", (ty[1] or "?",), ty[2], ty[3])
            if name in MAPPING:
                fn.recv[op] = (ty, [], args)
                return self.given(fn, op) or ty
            return self.core(ty[2], ty[3], None) if name in ("get_mut", "into_inner") else ty
        if ty and ty[0] == "G":
            if name in ("unwrap", "expect", "unwrap_or_else", "ok", "map_err", "as_mut", "as_ref"):
                return ty
            if name in ("wait", "wait_while", "wait_timeout_while"):
                return ty
            ty = self.inner(ty)
            if ty and ty[0] == "L":
                return ty if name in SAME else self.method(fn, ty, name, at, op, root)
        if ty and ty[0] == "T" and ty[1]:
            found = self.targets(ty[1], name)
            if not found and (ty[1], name) in self.by:
                found = self.by[(ty[1], name)]
            if found:
                fn.recv[op] = (ty, found, args)
                return self.result(fn, found, at, op)
            fn.recv[op] = (ty, [], args)
            if name in MAPPING:
                got = self.given(fn, op)
                return got if got or name not in ("map", "and_then") else None
            return ty if name in SAME else None
        fn.recv[op] = (None, [], args)
        if name in MAPPING:
            return self.given(fn, op)
        if name == "lock" and not args:
            text = re.sub(r"\s+", "", src.t[root:at - 1])
            self.add(fn, "lock", at, op, (f"?{text}@{src.path.split('/')[-1]}",), False)
            return ("G", (f"?{text}@{src.path.split('/')[-1]}",), "", src.path)
        homes = self.names.get(name, ())
        if len(homes) == 1 and name not in COMMON:
            found = self.targets(next(iter(homes)), name)
            if found:
                fn.recv[op] = (None, found, args)
                return self.result(fn, found, at, op, False)
        elif homes and name not in COMMON:
            self.missed += 1
        return None

    def scan(self, fn):
        if getattr(fn, "scanned", False):
            return
        fn.scanned = True
        src, t = fn.src, fn.src.t
        a, b = fn.body
        for m in re.finditer(r"[A-Za-z_]\w*|\(", t[a:b]):
            p = a + m.start()
            if any(s < p < e for s, e in fn.nested):
                continue
            before = t[:p].rstrip()[-2:] if t[p - 1].isspace() else t[p - 2:p]
            if before[-1:] == "." and before != ".." or before == "::":
                continue
            if m.group() == "(":
                if before[-1:].isalnum() or before[-1:] in "_>!":
                    continue
            elif m.group() in KEYWORDS - {"crate", "super"} or before[-1:] == "'":
                continue
            self.chain(fn, p)
        for c in fn.closures:
            # An external iterator invokes a named closure passed to it, e.g. .map(told).
            for m in re.finditer(r"[(,]\s*(?:&\s*(?:mut\s+)?)?(" + c.name + r")\s*(?=[,)])", t[c.end:b]) if c.name and not c.apart else ():
                p = c.end + m.start(1)
                call = fn.events.get(next(src.around(p), -1))
                if not call or call.kind != "call":
                    self.add(fn, "closure", p, p, c)

    # Guard lifetimes

    def statements(self, fn, o):
        src, t = fn.src, fn.src.t
        made = getattr(fn, "stmts", None)
        if made is None:
            made = fn.stmts = {}
        if o in made:
            return made[o]
        out, i, end = [], o + 1, src.mate[o]
        while True:
            i = src.ws(i)
            if i >= end:
                break
            s, block = i, re.match(r"(?:'\w+\s*:\s*)?(?:if|match|for|while|loop|unsafe)\b|\{", t[i:i + 40])
            while i < end:
                c = t[i]
                if c in "([{":
                    closed = src.mate[i]
                    i = closed + 1
                    if c == "{" and block and not re.match(r"\s*(?:\.|\?|else\b|as\b|[-+*/=<>&|]{1,2}\s)", t[i:i + 24]):
                        break
                    continue
                i += 1
                if c == ";":
                    break
            out.append((s, min(i, end)))
        made[o] = out
        return out

    def life(self, fn, p, names):
        """End of the lifetime of the guard acquired at p."""
        src, t = fn.src, fn.src.t
        while True:
            holder = next(reversed(self.closure_at(fn, p)), None)
            for o in src.around(p):
                if holder and not holder.block and holder.body > o:
                    break
                if t[o] != "{":
                    continue
                head = t[max(fn.body[0], o - 200):o].rstrip()
                if re.search(r"(?:^|[^\w])[A-Z]\w*(?:::\w+)*$", head) and not re.search(r"\b(?:if|while|match|in)\b[^;{}=]*$|->\s*[^;{}]*$", head) and o != fn.body[0]:
                    continue
                if self.is_match(fn, o):
                    arrow, end = self.arm(fn, o, p)
                    if p < arrow:
                        return p, arrow
                    got = self.expr(fn, arrow)
                    if got and got[0] == "G" and set(names) & set(got[1]):
                        p = t.rfind("match", fn.body[0], o)
                        break
                    return p, end
                s, e = next(((s, e) for s, e in self.statements(fn, o) if s <= p < e), (p, src.mate[o]))
                text = t[s:e]
                if (m := re.match(r"let\b[^=;]*?(?<![=!<>])=(?!=)", text)) and not re.match(r"let\s+(?:Some|Ok)\b", text):
                    got = self.expr(fn, s + m.end())
                    if got and got[0] == "G" and set(names) & set(got[1]):
                        name = re.match(r"let\s+(?:mut\s+)?(\w+)", text)
                        stop = src.mate[o]
                        for ev in fn.events.values():
                            if name and ev.kind == "drop" and ev.what == name.group(1) and e <= ev.at < stop and next(src.around(ev.at)) == o:
                                stop = ev.at
                        return e, stop
                    return p, e
                m = re.match(r"(?:'\w+\s*:\s*)?(if|while)\b", text)
                if m:
                    k = p
                    while k < e and t[k] != "{":
                        k = src.mate[k] + 1 if t[k] in "([" else k + 1
                    if not re.search(r"\blet\b", t[s:p]):
                        return p, k
                    return p, src.mate.get(k, e)
                got = self.tail(fn, o) if e >= src.mate[o] - 1 and o != fn.body[0] and not text.rstrip().endswith(";") else None
                return p, e
            else:
                return p, fn.body[1]
            if holder and not holder.block and holder.body <= p < holder.end:
                got = self.expr(fn, holder.body)
                if got and got[0] == "G" and set(names) & set(got[1]) and not holder.name:
                    p = holder.start - 1
                    continue
                return p, holder.end

    def is_match(self, fn, o):
        made = getattr(fn, "matches", None)
        if made is None:
            made = fn.matches = set()
            t = fn.src.t
            for m in re.finditer(r"\bmatch\b", t[fn.body[0]:fn.body[1]]):
                k = fn.body[0] + m.end()
                while k < fn.body[1] and t[k] != "{":
                    k = fn.src.mate[k] + 1 if t[k] in "([" else k + 1
                made.add(k)
        return o in made

    def arm(self, fn, o, p):
        src, t, i, start = fn.src, fn.src.t, o + 1, o + 1
        while i < src.mate[o]:
            if t.startswith("=>", i):
                body = src.ws(i + 2)
                end = src.mate[body] + 1 if t[body] == "{" else src.end_of(body, ",")
                if p < end:
                    return (i, end) if p < i else (body, end)
                i = end
                continue
            i = src.mate[i] + 1 if t[i] in "([{" else i + 1
        return start, src.mate[o]

    def lives(self, fn):
        for ev in list(fn.events.values()):
            if ev.kind == "lock":
                ev.start, ev.end = self.life(fn, ev.at, ev.what)
                gone = [one for one in self.by[(getattr(ev, "queue", None), "drop")] if one.body]
                if gone and ev.end > ev.start:
                    self.add(fn, "call", ev.end - 1, -ev.op - 1, gone)
            elif getattr(ev, "born", None):
                o = next((o for o in fn.src.around(ev.at) if fn.src.t[o] == "{"), fn.body[0])
                s, e = next(((s, e) for s, e in self.statements(fn, o) if s <= ev.at < e), (ev.at, ev.at + 1))
                kept = re.match(r"let\s+(?:mut\s+)?(\w+)\s*=", fn.src.t[s:e])
                moved = kept and re.search(r"[(,{:]\s*" + kept.group(1) + r"\s*[,)}]|\breturn\s+" + kept.group(1) + r"\b|\b" + kept.group(1) + r"\s*\}?\s*$", fn.src.t[e:fn.src.mate[o]])
                if fn.src.t[s:e].rstrip().endswith(";") and not moved and not fn.src.t[s:e].startswith("return"):
                    at = fn.src.mate[o] - 1 if kept else e - 1
                    gone = [one for one in self.by[(ev.born, "drop")] if one.body]
                    if gone:
                        self.add(fn, "call", at, -ev.op - 1, gone)

    # Lock graph

    def part(self, fn, p):
        """A closure that runs elsewhere, on another thread or through a binding."""
        return next((c for c in reversed(self.closure_at(fn, p)) if c.apart or c.name), None)

    def solve(self):
        self.units = []
        for fn in self.fns:
            if not fn.body:
                continue
            groups = defaultdict(list)
            for ev in fn.events.values():
                groups[self.part(fn, ev.at)].append(ev)
            for c in fn.closures:
                if c.name or c.apart:
                    groups.setdefault(c, [])
            groups.setdefault(None, [])
            for c, evs in groups.items():
                self.units.append((fn, c, sorted(evs, key=lambda e: e.at)))
        for fn, c, evs in self.units:
            for ev in evs:
                self.hand(fn, ev)
        self.takes = {(id(fn), id(c) if c else 0): {} for fn, c, _ in self.units}
        callers, queue = defaultdict(list), []
        for fn, c, evs in self.units:
            mine = (id(fn), id(c) if c else 0)
            for ev in evs:
                if ev.kind == "lock":
                    for name in ev.what if ev.waits else ():
                        if name not in self.takes[mine]:
                            self.takes[mine][name] = (ev, None)
                            queue.append((mine, name))
                elif ev.kind == "call":
                    for callee in ev.what:
                        callers[(id(callee), 0)].append((mine, ev, callee))
                elif ev.kind == "closure":
                    callers[(id(fn), id(ev.what))].append((mine, ev, ev.what))
        while queue:
            done, lock = queue.pop()
            for mine, ev, how in callers[done]:
                bound = ev.bound(lock) if ev.kind == "call" else lock
                if bound not in self.takes[mine]:
                    self.takes[mine][bound] = (ev, how)
                    queue.append((mine, bound))
        changed = True
        while changed:
            changed = False
            for fn, c, evs in self.units:
                for ev in evs if fn.runs else ():
                    names = [ev.what] if ev.kind == "param" else []
                    names += [word for word in ev.args.values() if isinstance(word, str)]
                    for word in names:
                        held = dict(self.held(fn, c, evs, ev))
                        if ev.kind == "call":
                            for k, one in ev.args.items():
                                if one == word:
                                    held.update(self.under(ev, k))
                        for lock, why in held.items():
                            if word in fn.runs and lock not in fn.runs[word]:
                                fn.runs[word][lock] = why
                                changed = True
        self.edges = defaultdict(list)
        for fn, c, evs in self.units:
            holds = any(ev.kind == "lock" or any(isinstance(x, Closure) for x in ev.args.values()) for ev in evs)
            for ev in evs if holds else ():
                locks = list(self.reach(fn, ev))
                held = self.held(fn, c, evs, ev) if locks else {}
                for lock, how in locks:
                    for first, why in held.items():
                        self.edge(first, lock, why, self.path(fn, ev, lock))
                if ev.kind == "call":
                    for k, one in ev.args.items():
                        if isinstance(one, Closure) and (one.name or one.apart):
                            for first, why in self.under(ev, k).items():
                                for lock in self.takes[(id(fn), id(one))]:
                                    self.edge(first, lock, why, self.inside(fn, one, lock))

    def edge(self, first, lock, why, how):
        # Two fields of the same receiver still belong to one document.
        same = first.startswith("Store.") and lock.startswith("Store.") and "@" in first and first.partition("@")[2] == lock.partition("@")[2]
        for held, a in Documents.choices(first, self.separate):
            for waited, b in Documents.choices(lock, self.separate):
                if not same or a == b:
                    self.edges[(held, waited)].append((why.replace(first, held), how))

    def hand(self, fn, ev):
        """Index closure arguments by position."""
        if ev.kind != "call" or ev.op < 0:
            return
        for k, (s, e) in enumerate(self.args(fn.src, ev.op) if fn.src.t[ev.op:ev.op + 1] == "(" else []):
            word = re.sub(r"^(?:&\s*(?:mut\s+)?)", "", fn.src.t[s:e].strip())
            inline = next((c for c in fn.closures if s <= c.start < e and fn.src.t[s:c.start].strip() in ("", "move", "&", "&mut")), None)
            if inline:
                ev.args[k] = inline
            elif word in fn.runs:
                ev.args[k] = word
            else:
                local = [c for c in fn.closures if c.name == word and c.start < ev.at]
                if local:
                    ev.args[k] = local[-1]
        for callee in ev.what:
            for k, one in ev.args.items():
                name = self.param(callee, k)
                if name in callee.spawns and isinstance(one, Closure):
                    one.apart = True

    @staticmethod
    def param(callee, k):
        names = [name for name, _ in callee.params]
        if names[:1] == ["self"]:
            names = names[1:]
        return names[k] if k < len(names) else None

    def under(self, ev, k):
        """Locks held by the callee while it invokes argument k."""
        out = {}
        for callee in ev.what:
            name = self.param(callee, k)
            for lock, why in callee.runs.get(name, {}).items():
                bound = ev.bound(lock)
                out.setdefault(bound, why.replace(lock, bound))
        return out

    def held(self, fn, c, evs, ev):
        """Map each lock held at the event to its acquisition site."""
        out = {}
        if not hasattr(fn, "holders"):
            fn.holders = {}
        key = id(c) if c else 0
        if key not in fn.holders:
            fn.holders[key] = [one for one in evs if one.kind == "lock" or one.args]
        evs = fn.holders[key]
        for one in evs:
            if one.kind == "lock" and one is not ev:
                inside = one.start <= ev.at < one.end
                wraps = ev.op >= 0 and ev.op < one.at < ev.close and not any(ev.op < x.start and x.body <= one.at < x.end for x in fn.closures) and ev.at >= (c.body if c else 0)
                if inside or wraps:
                    for name in one.what:
                        out.setdefault(name, f"{fn!r} takes {name} ({fn.where(one.at)})")
        for one in evs:
            if one.kind == "call" and one.op < ev.at < one.close:
                for k, x in one.args.items():
                    if isinstance(x, Closure) and x.body <= ev.at < x.end and not (x.name or x.apart):
                        for lock, why in self.under(one, k).items():
                            out.setdefault(lock, f"{why} and invokes the closure from {fn!r} ({fn.where(one.at)})")
        return out

    def reach(self, fn, ev):
        if ev.kind == "lock":
            for name in ev.what if ev.waits else ():
                yield name, None
        elif ev.kind == "call":
            for callee in ev.what:
                for lock in list(self.takes.get((id(callee), 0), ())):
                    yield ev.bound(lock), callee
        elif ev.kind == "closure":
            for lock in list(self.takes.get((id(fn), id(ev.what)), ())):
                yield lock, ev.what

    def path(self, fn, ev, lock, seen=()):
        here = f"{fn!r} ({fn.where(ev.at)})" + ("" if ev.sure else "?")
        if ev.kind == "lock" and lock in ev.what:
            return here
        if ev.kind == "closure":
            return here + " → " + self.inside(fn, ev.what, lock, seen)
        for callee in ev.what if ev.kind == "call" else ():
            if id(callee) in seen:
                continue
            taken = self.takes.get((id(callee), 0), {})
            candidates = taken if lock.startswith("Store.") else (lock,) if lock in taken else ()
            for raw in candidates:
                if ev.bound(raw) == lock:
                    got = taken[raw]
                    return here + " → " + self.path(callee, got[0], raw, (*seen, id(callee)))
        return here

    def inside(self, fn, c, lock, seen=()):
        got = self.takes[(id(fn), id(c))].get(lock)
        return self.path(fn, got[0], lock, seen) if got and len(seen) < 40 else f"{fn!r}"

    def rings(self):
        """Strongly connected components of two or more distinct locks."""
        g = defaultdict(set)
        for a, b in self.edges:
            if a != b:
                g[a].add(b)
        index, low, stack, on, out = {}, {}, [], set(), []

        def visit(v):
            index[v] = low[v] = len(index)
            stack.append(v)
            on.add(v)
            for w in g[v]:
                if w not in index:
                    visit(w)
                    low[v] = min(low[v], low[w])
                elif w in on:
                    low[v] = min(low[v], index[w])
            if low[v] == index[v]:
                part = []
                while True:
                    w = stack.pop()
                    on.discard(w)
                    part.append(w)
                    if w == v:
                        break
                if len(part) > 1:
                    out.append(sorted(part))

        for v in sorted(g):
            if v not in index:
                visit(v)
        return out
