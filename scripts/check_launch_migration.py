#!/usr/bin/env python3
"""Keep old field builders out of assembly paths (#651). Run with python3 scripts/check_launch_migration.py."""
import hashlib
import re
from pathlib import Path


class LaunchMigration:
    """The migration reads the old line. Only SystemRoutes.config writes the local controller file."""

    ROOT = Path(__file__).resolve().parents[1] / "rust/crates/admin/src"
    BEFORE = "fleet/launch/migration.rs"
    MOVING = "fleet/launch_lines/moving.rs"
    CALLS = {
        r"LegacyFields\s*::\s*(?:favorites|favorite_field)": {"domain/param_favorites.rs"},
        r"LegacyFields\s*::\s*preset": {"domain/launch_sets_migration.rs"},
        r"LegacyFields\s*::\s*comparison_kinds": {"domain/runner/start_line/migration/on_fields.rs"},
        r"LegacyFields\s*::\s*pairs": {"domain/aliases/migration/fields_to_values.rs", "domain/aliases/holders.rs",
                                      "domain/aliases/migrate_row.rs"},
        r"(?:\.|::)\s*legacy_embedding": {"fleet/engine_trials/model_work.rs"},
        r"\b(?:runner|runners\.for_config\([^;]*?\))\s*\.\s*(?:command|prepare)": {BEFORE},
        r"BuildRoles\s*::\s*before": {"domain/runner/basalt.rs", "domain/runner/strata/migration/line.rs",
                                    "domain/runner/strata/on_values.rs", "domain/runner/strata_ds/migration.rs", "domain/runner/strata_ds.rs"},
        r"LlamaArgs\s*::\s*build(?:_with|_laid)?|(?:\.|::)\s*(?:local_command|local_laid|command_cell_laid|remote_args|command_cell_script|shell_line_among|before_shell_line)": {BEFORE},
        r"(?:\.|::)\s*(?:before_script|render_laid)": {BEFORE, "fleet/launch_lines.rs"},
        r"(?:\.|::)\s*linked_translation": {MOVING},
        r"FieldsToValues\s*::\s*new": {MOVING, "domain/aliases/migration/line_check.rs"},
        r"(?:\.|::)\s*(?:command_with|before_command)": {"domain/runner/strata.rs", "domain/runner/strata_ds.rs", "domain/runner/vllm.rs"},
        r"(?:\.|::)\s*write_controller": {"routes/system.rs"},
    }

    @staticmethod
    def production(text):
        # A test module can be followed by production methods. Skip only its own body.
        text = re.sub(r'(?ms)^#\[cfg\(test\)\]\s*(?:pub\(crate\)\s+)?mod \w+\s*\{.*?^\}', '', text)
        return re.sub(r'(?m)^\s*//.*$', '', text)

    def errors(self):
        # 0558c3771 admin/tests/tables/engine_rows.json, each engine ID, param_carriers[].id and its fields,
        # in source order, tab-separated with LF. Retire this pin with the migration.
        pairs = "legacy_0558c3771.tsv"
        data = self.ROOT.parents[3] / "contract/migration" / pairs
        if hashlib.sha256(data.read_bytes()).hexdigest() != "9b0dd98bfd80163cbb54fe7fd6a5c64b144bd8c2dc4519cce27ff02765bdd51e":
            yield "изменились пары переноса с 0558c3771"
        for path in self.ROOT.rglob("*.rs"):
            name = path.relative_to(self.ROOT).as_posix()
            if "tests" in path.parts or path.stem == "tests" or path.stem.endswith("_tests"):
                continue
            source = self.production(path.read_text(encoding="utf-8"))
            if pairs in source and name != "domain/aliases/migration/legacy.rs":
                yield f"{name}: чтение таблицы вне переноса"
            if re.search(r'"/api/(?:param-entries/|param-usage"|engines/use")|\b(?:ParamDictionary|SetFields|ParamCarrier)\b', source):
                yield f"{name}: возвращён снятый маршрут или словарь"
            # Old slot thread placement and metadata of engines with their own lines are separate readers.
            if name not in {"config/threads.rs", "common/model_jobs.rs"} and "/migration" not in name:
                if re.search(r"\bLlamaRoleFields\s*::\s*words\b", source):
                    yield f"{name}: чтение старых ролей вне переноса"
            if name == "fleet/launch/preview.rs":
                # Custom command normalizes an optional leading exec before showing the line.
                source = source.replace("runner.prepare(&mut merged, &self.defaults())?", "custom_prepare", 1)
            for pattern, allowed in self.CALLS.items():
                if name not in allowed and re.search(rf"(?:{pattern})\s*\(", source):
                    yield f"{name}: вызов построителя полей вне переноса"
            if name == "routes/system.rs":
                calls = list(re.finditer(r"(?:\.|::)\s*write_controller\s*\(", source))
                if len(calls) != 1 or re.findall(r"\bfn\s+(\w+)", source[:calls[0].start()])[-1:] != ["config"]:
                    yield "только SystemRoutes::config пишет файл контроллера, ровно один раз"


if __name__ == "__main__":
    errors = list(LaunchMigration().errors())
    if errors:
        raise SystemExit("\n".join(errors))
    print("launch migration: ok")
