#!/usr/bin/env python3
"""CI guard: the maker's numbers are held to the sentence the maker said them in.

`modelParams` is prose for a person. 28 of the 59 cards name a value twice — once for the mode with reasoning,
once without, or once as the model's trained context and once as an example in a command — so a number read out of
prose is a choice, not a fact: whoever reads it picks which of the two to believe. Only a value a card states ONCE
can become a build's advice, and a sentence that names a mode states its value for that mode.

So `contract/model_defaults.json` holds the sentence, `rust/crates/admin/src/models/defaults.rs` holds the numbers
as llama.cpp's flags (#651, plan B7: an advice goes to the alias whose command writes its flag), and this guard holds
them to each other:

  1. every number in the program's table must be readable back out of its own sentence;
  2. the sentence must name the flag the way the program names it (`--top-p` as top_p or top-p);
  3. a sentence may name a mode only when it also says the value holds for all of them; a use word counts as a mode
     word ("для текста" states its value for text), and it is read at the start of a word, so that "Контекст" is not
     a sentence about a use;
  4. every flag is held to the list the table keeps (`flags`), to the help of the checked llama.cpp build
     (`contract/llama-server-help.txt`) and to a ready alias whose llama.cpp command writes it
     (`contract/ready_aliases.json`): an advice no alias of a new caravan takes is never written, so a penalty, which
     the caravan has no alias for, cannot be a row.

Output is Russian on purpose: it is read by the operator running the guards.

Run: python3 scripts/check_model_defaults.py
"""
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT))

from _contract import Contract  # noqa: E402
from _rust_source import RustSource  # noqa: E402

TABLE = "model_defaults"
ROW = re.compile(r'\(\s*"([^"]+)",\s*&\[([^\]]*)\]')
PAIR = re.compile(r'\("(--[a-z0-9][a-z0-9-]*)", "([^"]+)"\)')
NUMBER = re.compile(r"\d+(?:\.\d+)?")
HELP = ROOT / "contract" / "llama-server-help.txt"
KNOWN = re.compile(r"(?<![\w-])(--[a-z0-9][a-z0-9-]*)")
ENGINE = "llama-server"


def known_flags():
    """The flags the checked llama.cpp build knows: nothing when its help is not there."""
    return set(KNOWN.findall(HELP.read_text(encoding="utf-8", errors="replace"))) if HELP.is_file() else set()


def alias_flags():
    """The flags the ready aliases' llama.cpp commands begin with: what a new caravan's llama.cpp ID can take an advice in."""
    out = set()
    for alias in Contract.table("ready_aliases")["aliases"]:
        command = alias.get("commands", {}).get(ENGINE) or {}
        for words in (command.get("words"), command.get("on"), command.get("off")):
            out.update(word for word in words or [] if word.startswith("--"))
    return out


def main():
    table = Contract.table(TABLE)
    flags, mode_words, for_all = table["flags"], table["modeWords"], table["forAll"]
    known, taken = known_flags(), alias_flags()
    if not known:
        print(f"{TABLE}: FAILED — {HELP.relative_to(ROOT)} не даёт ни одного флага: охрана смотрит мимо сборки")
        return 1
    if not taken:
        print(f"{TABLE}: FAILED — contract/ready_aliases.json не даёт ни одного флага llama.cpp: охрана смотрит мимо алиасов")
        return 1

    rows = {}
    # The rows are read as the program writes them, not as a copy: rustfmt may wrap a long row over two lines,
    # so the table is read as one text, not line by line.
    code = " ".join(RustSource.code_lines((ROOT / "rust/crates/admin/src/models/defaults.rs").read_text(encoding="utf-8")))
    for model, body in ROW.findall(code):
        rows.setdefault(model, []).append(dict(PAIR.findall(body)))
    if not rows:
        print(f"{TABLE}: FAILED — rust/crates/admin/src/models/defaults.rs не даёт ни строки: охрана смотрит мимо таблицы")
        return 1

    problems = []
    if not flags:
        problems.append("`flags` не называет ни флага: охранке не на что смотреть")
    for flag in flags:
        # A flag the table has the right to hold must be one a build can say: the checked llama.cpp knows it, and a
        # ready alias writes it. This is why a penalty is not here: the cards name one, the caravan has no alias for it.
        if flag not in known:
            problems.append(f"`flags`: {flag} — проверенная сборка llama.cpp не знает такого флага")
        elif flag not in taken:
            problems.append(f"`flags`: {flag} — ни один готовый алиас не пишет его на llama.cpp, совет никуда не ляжет")

    named = {row["model"] for row in table["rows"]}
    for model in rows:
        if model not in named:
            problems.append(f"{model} — программа называет папку, которой нет в таблице: число без предложения")

    for row in table["rows"]:
        model, said = row["model"], row["said"]
        where = f"{model}: {said[:60]}"
        held = rows.get(model)
        if not held:
            problems.append(f"{where} — программы с этим папкой нет")
            continue
        if len(held) > 1:
            problems.append(f"{where} — программа называет эту папку дважды")
            continue
        held = held[0]
        for flag, value in row["flags"].items():
            if flag not in flags:
                problems.append(f"{where} — {flag} не входит в `flags`")
                continue
            if value != held.get(flag):
                problems.append(f"{where} — {flag}: программа говорит {held.get(flag)}, таблица говорит {value}")
                continue
            if not NUMBER.fullmatch(value):
                problems.append(f"{where} — {flag}: {value} — не число")
                continue
            if flag.strip("-").replace("-", "_") not in said.replace("-", "_"):
                problems.append(f"{where} — {flag}: предложение не называет его так, как программа")
            if value not in said:
                problems.append(f"{where} — {flag}: {value} нет в предложении, откуда оно взято")
            named_modes = [word for word in mode_words
                           if re.search(rf"(?<![a-zа-ё]){re.escape(word.lower())}", said.lower())]
            if named_modes and not any(phrase in said.lower() for phrase in for_all):
                problems.append(f"{where} — предложение называет режим ({', '.join(named_modes)}), значит значение — выбор")

    if problems:
        print(f"{TABLE}: FAILED — число не держится предложением, которое его сказало")
        for problem in problems:
            print("  - " + problem)
        return 1

    values = sum(len(row["flags"]) for row in table["rows"])
    print(f"{TABLE} OK: {len(table['rows'])} строк, {values} значений, каждое читается обратно из своего предложения")
    return 0


if __name__ == "__main__":
    sys.exit(main())
