#!/usr/bin/env python3
"""The GC keeps the files a runner declares, and keeps that rule in one place.

A cell's model files are named by its runner's declaration (`RunnerRow::model_files`).
The GC used to collect references by a list of its own — three fields for every runner —
and knew nothing of the declaration. A strata-ds set is five files the library keeps apart;
the Engram (103 GiB) and the meta a live cell reads looked unused, and the operator was
offered to delete what a running assembly needs (issue #215). One fact in two places, and
one of them incomplete; the price here is data.

So the rule lives in the runner's declaration and the GC reads it. This guard holds that:
  * the GC (`models/gc.rs`) reads `model_files` — a guard looking at nothing is a failure;
  * no file under `models/` keeps a second copy of the rule: an array of the declared
    model-file fields is the GC deciding for itself which fields name files, the defect back;
  * every declaration names real config fields — a field that does not exist is a lie.

What counts as a model-file field is read from the declarations themselves (their union),
not a list of this guard's own: a runner that declares a new field is known here at once.
The start path's own legacy field list (`config/builder.rs`) is a different concern (where a
file is located, not which files a runner reads) and is not this rule; it is out of scope.
"""
import re
import sys
import tomllib
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from _rust_source import RustSource  # noqa: E402

CONFIG_FIELDS = set(RustSource.config_fields())
GC = "rust/crates/admin/src/models/gc.rs"
# A flat array of quoted words: the shape a list of field names takes, const or inline.
ARRAY = re.compile(r"\[([^\[\]]*)\]")
WORD = re.compile(r'"([^"]*)"')
DECLARATION = re.compile(r"model_files:\s*&\[([^\]]*)\]")
#: The engines' catalog: a package declares its runner's files as `models.model_files` (docs/engine-packages.md).
PACKAGES = Path(__file__).resolve().parent.parent / "engines"


class GcRunnerFilesGuard:
    def check(self):
        errors = []
        # The model-file fields are what the runners declare: one fact, read here, not a list of this guard's own.
        declared = set()
        for rel, lines in RustSource.files("admin/src/domain/runner"):
            for number, line in enumerate(lines, 1):
                for body in DECLARATION.findall(line):
                    for word in WORD.findall(body):
                        declared.add(word)
                        if word not in CONFIG_FIELDS:
                            errors.append(f"{rel}:{number} declares model_files field {word}, which is not a CONFIG_FIELDS entry")
        # A runner whose row is its package's declares its files there (engines/<id>/engine.toml, `models.model_files`).
        for package in sorted(PACKAGES.glob("*/engine.toml")):
            rel = package.relative_to(PACKAGES.parent).as_posix()
            for word in tomllib.loads(package.read_text(encoding="utf-8")).get("models", {}).get("model_files", []):
                declared.add(word)
                if word not in CONFIG_FIELDS:
                    errors.append(f"{rel} declares model_files field {word}, which is not a CONFIG_FIELDS entry")
        if not declared:
            return errors + ["no runner declares model_files: this guard is looking at nothing"]
        gc_lines = dict(RustSource.files("admin/src/models")).get(GC)
        if gc_lines is None:
            return errors + [f"{GC} is not there: this guard is looking at nothing"]
        # The GC must read the declaration. Without this it has stopped looking at the rule.
        if not any(".model_files" in line for line in gc_lines):
            errors.append(f"{GC} no longer reads the runner's model_files: the GC is keeping files by some other rule")
        # No second copy under models/: an array whose every word is a declared model-file field is the GC's own list back.
        for rel, lines in RustSource.files("admin/src/models"):
            for number, line in enumerate(lines, 1):
                for body in ARRAY.findall(line):
                    words = WORD.findall(body)
                    if words and all(word in declared for word in words):
                        errors.append(
                            f"{rel}:{number} keeps a list of model-file fields ({', '.join(words)}) — the GC must read the "
                            f"runner's model_files, not decide for itself which fields name files (issue #215)")
        return errors


if __name__ == "__main__":
    errors = GcRunnerFilesGuard().check()
    print("GC runner files: " + ("FAILED: " + "; ".join(errors) if errors else "OK"))
    sys.exit(bool(errors))