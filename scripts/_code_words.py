"""The words of a program's text that are code: what its string literals hold and its identifiers, each with its line; comments and
docstrings left out. A guard that looks for a name in code reads it here, so that prose about a thing (a comment, a docstring) is not
taken for the thing, and a name inside a string is not missed because it is not an identifier.

One reader per language the caravan's trees are written in. Each is a small lexer, not a parser: it knows where a comment, a string and
an identifier begin and end, which is all a search for a name needs, and it needs no tool the guards' host may lack (node, cargo).
"""
import io
import re
import tokenize
from typing import NamedTuple


class Word(NamedTuple):
    """One piece of code. `kind` is "text" (what a string literal, a regular expression or a shell word holds), "name" (an identifier)
    or "call" (an identifier written before a `(`: a function called or defined, which names code, not data)."""

    kind: str
    text: str
    line: int


class Escapes:
    """A string's escapes read as what they stand for, closely enough for a search of words: `\\n` and its kin are a space, so that
    `"a\\nvllm"` holds the word `vllm`. A backslash before a line's end leaves the line's end in place: a word's line stays the line
    it is written on."""

    ESCAPE = re.compile(r"\\(?:\n[ \t]*|.)", re.S)

    @classmethod
    def read(cls, body):
        return cls.ESCAPE.sub(cls.one, body)

    @staticmethod
    def one(found):
        said = found.group()
        if said.startswith("\\\n"):
            return "\n"
        return " " if said[1] in "ntr0" else said[1]


class Follows:
    """Whether an identifier ending at `end` is called: the next thing after it, past spaces, is a `(`."""

    @staticmethod
    def call(text, end):
        found = re.match(r"[ \t]*\(", text[end:end + 40])
        return found is not None


class RustWords:
    """Rust: `//` comments (doc comments among them) and `/* */` ones, nested as Rust nests them; strings plain, raw (`r#"…"#`), byte and
    C; a `'` is a char literal or a lifetime, and only the literal is skipped."""

    CHAR = re.compile(r"'(?:\\(?:u\{[0-9a-fA-F]+\}|x[0-9a-fA-F]{2}|.)|[^\\'\n])'")
    RAW = re.compile(r'(?:br|cr|r)(#*)"')
    IDENT = re.compile(r"[A-Za-z_][A-Za-z0-9_]*")
    NUMBER = re.compile(r"[0-9][0-9A-Za-z_]*(?:\.[0-9][0-9A-Za-z_]*)?")
    #: A run of what begins nothing: no line's end, quote, slash, letter or digit.
    PLAIN = re.compile(r"[^\n\"'/A-Za-z0-9_]+")
    DIGITS = "0123456789"

    def __init__(self, text):
        self.text, self.at, self.line, self.words = text, 0, 1, []

    @classmethod
    def of(cls, text):
        reader = cls(text)
        reader.read()
        return reader.words

    def skip_to(self, stop):
        self.line += self.text.count("\n", self.at, stop)
        self.at = stop

    def read(self):
        text, size = self.text, len(self.text)
        while self.at < size:
            letter = text[self.at]
            if letter == "\n":
                self.line += 1
                self.at += 1
            elif letter == "/" and text.startswith("//", self.at):
                stop = text.find("\n", self.at)
                self.at = size if stop < 0 else stop
            elif letter == "/" and text.startswith("/*", self.at):
                self.block_comment()
            elif letter in "rbc" and self.prefixed_string():
                continue
            elif letter == '"':
                self.string(self.at)
            elif letter == "'":
                found = self.CHAR.match(text, self.at)
                self.at = found.end() if found else self.at + 1
            elif letter in self.DIGITS:
                self.at = self.NUMBER.match(text, self.at).end()
            elif found := self.IDENT.match(text, self.at):
                self.words.append(Word("call" if Follows.call(text, found.end()) else "name", found.group(), self.line))
                self.at = found.end()
            else:
                plain = self.PLAIN.match(text, self.at)
                self.at = plain.end() if plain else self.at + 1

    def block_comment(self):
        depth, stop, text = 1, self.at + 2, self.text
        while stop < len(text) and depth:
            if text.startswith("/*", stop):
                depth, stop = depth + 1, stop + 2
            elif text.startswith("*/", stop):
                depth, stop = depth - 1, stop + 2
            else:
                stop += 1
        self.skip_to(stop)

    def prefixed_string(self):
        """A raw, byte or C string starting here: read it and say so. A letter inside an identifier starts nothing."""
        text = self.text
        if self.at and (text[self.at - 1].isalnum() or text[self.at - 1] == "_"):
            return False
        raw = self.RAW.match(text, self.at)
        if raw:
            close = '"' + raw.group(1)
            stop = text.find(close, raw.end())
            stop = len(text) if stop < 0 else stop
            self.words.append(Word("text", text[raw.end():stop], self.line))
            self.skip_to(min(stop + len(close), len(text)))
            return True
        if text.startswith(('b"', 'c"'), self.at):
            self.string(self.at + 1)
            return True
        if text.startswith("b'", self.at):
            found = self.CHAR.match(text, self.at + 1)
            self.skip_to(found.end() if found else self.at + 2)
            return True
        return False

    def string(self, start):
        text, stop = self.text, start + 1
        while stop < len(text) and text[stop] != '"':
            stop += 2 if text[stop] == "\\" else 1
        self.skip_to(start)
        self.words.append(Word("text", Escapes.read(text[start + 1:stop]), self.line))
        self.skip_to(min(stop + 1, len(text)))


class ScriptWords:
    """JavaScript: `//` and `/* */` comments; strings in quotes; template literals, whose `${…}` is code read as code; regular
    expression literals, told from a division by what stands before the `/`, as JS itself tells them."""

    IDENT = re.compile(r"[A-Za-z_$][A-Za-z0-9_$]*")
    NUMBER = re.compile(r"[0-9][0-9A-Za-z_]*(?:\.[0-9][0-9A-Za-z_]*)?")
    #: After these words a `/` begins a regular expression; after any other word, a number, a string or a closing bracket, a division.
    BEFORE_REGEX = {"return", "typeof", "case", "do", "else", "in", "of", "new", "delete", "void", "throw", "instanceof", "yield", "await"}
    #: A run of spaces and of marks that begin nothing and close nothing.
    PLAIN = re.compile(r"[^\n'\"`/A-Za-z0-9_$(){}\[\]]+")

    def __init__(self, text):
        self.text, self.at, self.line, self.words = text, 0, 1, []
        #: What came last: "" (nothing yet), "value" (a word, number, string or closing bracket a division may follow), "word:<w>", or a
        #: punctuation mark.
        self.last = ""

    @classmethod
    def of(cls, text):
        reader = cls(text)
        reader.code(inside_template=False)
        return reader.words

    def code(self, inside_template):
        """Code up to the end, or, inside a template's `${`, up to the `}` that closes it."""
        depth, text = 0, self.text
        while self.at < len(text):
            letter, two = text[self.at], text[self.at:self.at + 2]
            if letter == "\n":
                self.line += 1
                self.at += 1
            elif run := self.PLAIN.match(text, self.at):
                marks = run.group().rstrip(" \t\r")
                self.last = marks[-1] if marks else self.last
                self.at = run.end()
            elif two == "//":
                stop = text.find("\n", self.at)
                self.at = len(text) if stop < 0 else stop
            elif two == "/*":
                stop = text.find("*/", self.at + 2)
                stop = len(text) if stop < 0 else stop + 2
                self.line += text.count("\n", self.at, stop)
                self.at = stop
            elif letter in "'\"":
                self.quoted(letter)
            elif letter == "`":
                self.template()
            elif letter == "/" and self.regex_may_start():
                self.regex()
            elif letter in RustWords.DIGITS:
                self.at = self.NUMBER.match(text, self.at).end()
                self.last = "value"
            elif found := self.IDENT.match(text, self.at):
                self.words.append(Word("call" if Follows.call(text, found.end()) else "name", found.group(), self.line))
                self.at = found.end()
                self.last = "word:" + found.group()
            else:
                if letter == "{":
                    depth += 1
                elif letter == "}":
                    if inside_template and depth == 0:
                        self.at += 1
                        return
                    depth -= 1
                self.last = "value" if letter in ")]}" else letter
                self.at += 1

    def regex_may_start(self):
        if self.last.startswith("word:"):
            return self.last[5:] in self.BEFORE_REGEX
        return self.last != "value"

    def quoted(self, quote):
        text, stop = self.text, self.at + 1
        while stop < len(text) and text[stop] != quote and text[stop] != "\n":
            stop += 2 if text[stop] == "\\" else 1
        self.words.append(Word("text", Escapes.read(text[self.at + 1:stop]), self.line))
        self.at = stop + 1
        self.last = "value"

    def regex(self):
        text, stop, in_class = self.text, self.at + 1, False
        while stop < len(text) and text[stop] != "\n":
            if text[stop] == "\\":
                stop += 2
                continue
            if text[stop] == "[":
                in_class = True
            elif text[stop] == "]":
                in_class = False
            elif text[stop] == "/" and not in_class:
                break
            stop += 1
        self.words.append(Word("text", text[self.at + 1:stop], self.line))
        stop += 1
        while stop < len(text) and text[stop].isalpha():
            stop += 1
        self.at = stop
        self.last = "value"

    def template(self):
        text, piece, start = self.text, [], self.line
        self.at += 1
        while self.at < len(text):
            letter = text[self.at]
            if letter == "\\":
                piece.append(text[self.at:self.at + 2])
                self.at += 2
            elif letter == "`":
                self.at += 1
                break
            elif text.startswith("${", self.at):
                self.words.append(Word("text", Escapes.read("".join(piece)), start))
                piece = []
                self.at += 2
                self.last = "("
                self.code(inside_template=True)
                start = self.line
            else:
                if letter == "\n":
                    self.line += 1
                piece.append(letter)
                self.at += 1
        self.words.append(Word("text", Escapes.read("".join(piece)), start))
        self.last = "value"


class PythonWords:
    """Python, through its own tokenizer: names and strings; comments dropped, and so is a string that stands alone as a statement — a
    docstring is prose."""

    STATEMENT_START = {tokenize.NEWLINE, tokenize.NL, tokenize.INDENT, tokenize.DEDENT, tokenize.ENCODING}
    QUOTES = re.compile(r"^[A-Za-z]*('''|\"\"\"|'|\")|('''|\"\"\"|'|\")$")

    @classmethod
    def of(cls, text):
        try:
            tokens = list(tokenize.generate_tokens(io.StringIO(text).readline))
        except tokenize.TokenError as refusal:
            raise ValueError(f"Python's tokenizer: {refusal}") from refusal
        words = []
        for at, token in enumerate(tokens):
            if token.type == tokenize.NAME:
                after = tokens[at + 1] if at + 1 < len(tokens) else None
                called = after is not None and after.type == tokenize.OP and after.string == "("
                words.append(Word("call" if called else "name", token.string, token.start[0]))
            elif token.type == tokenize.STRING and not cls.docstring(tokens, at):
                words.append(Word("text", Escapes.read(cls.QUOTES.sub("", token.string)), token.start[0]))
            elif token.type == getattr(tokenize, "FSTRING_MIDDLE", None):
                words.append(Word("text", token.string, token.start[0]))
        return words

    @classmethod
    def docstring(cls, tokens, at):
        before = next((token for token in reversed(tokens[:at]) if token.type != tokenize.COMMENT), None)
        after = tokens[at + 1] if at + 1 < len(tokens) else None
        return (before is None or before.type in cls.STATEMENT_START) and after is not None and after.type in (tokenize.NEWLINE,
                                                                                                             tokenize.ENDMARKER)


class ShellWords:
    """A shell script: every word of it is text (a command, an argument, a path), a `#` that begins a word begins a comment, and what a
    here-document holds is text too — a launcher's embedded Python among it."""

    HEREDOC = re.compile(r"<<-?\s*['\"]?([A-Za-z_][A-Za-z0-9_]*)['\"]?")

    @classmethod
    def of(cls, text):
        words, ending = [], None
        for number, raw in enumerate(text.split("\n"), 1):
            if ending is not None:
                if raw.strip() == ending:
                    ending = None
                else:
                    words.append(Word("text", raw, number))
                continue
            line = cls.uncommented(raw)
            heredoc = cls.HEREDOC.search(line)
            if heredoc:
                ending = heredoc.group(1)
            words.append(Word("text", line, number))
        return words

    @staticmethod
    def uncommented(raw):
        kept, at, quote = [], 0, None
        while at < len(raw):
            letter = raw[at]
            if quote:
                if letter == "\\" and quote == '"':
                    kept.append(raw[at:at + 2])
                    at += 2
                    continue
                quote = None if letter == quote else quote
            elif letter in "'\"":
                quote = letter
            elif letter == "\\":
                kept.append(raw[at:at + 2])
                at += 2
                continue
            elif letter == "#" and (at == 0 or raw[at - 1] in " \t;|&("):
                break
            kept.append(letter)
            at += 1
        return "".join(kept)


class JsonWords:
    """JSON: every key and every value that is a string; nothing else in JSON holds a word."""

    STRING = re.compile(r'"((?:[^"\\\n]|\\.)*)"')

    @classmethod
    def of(cls, text):
        words, line, counted = [], 1, 0
        for found in cls.STRING.finditer(text):
            line += text.count("\n", counted, found.start())
            counted = found.start()
            words.append(Word("text", Escapes.read(found.group(1)), line))
        return words


class PlainWords:
    """A file with no code to tell from prose (a page's markup, a manifest, C read for its strings): each line is text."""

    @classmethod
    def of(cls, text):
        return [Word("text", line, number) for number, line in enumerate(text.split("\n"), 1)]


class CodeWords:
    """The reader of a file by its kind; a kind with no reader is said, not skipped."""

    BY_SUFFIX = {".rs": RustWords, ".js": ScriptWords, ".mjs": ScriptWords, ".py": PythonWords, ".sh": ShellWords, ".json": JsonWords,
                 ".html": PlainWords, ".toml": PlainWords, ".lock": PlainWords, ".c": PlainWords}

    @classmethod
    def reads(cls, path):
        return path.suffix in cls.BY_SUFFIX

    @classmethod
    def of(cls, path, text):
        return cls.BY_SUFFIX[path.suffix].of(text)
