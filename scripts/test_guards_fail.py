#!/usr/bin/env python3
"""Every guard must be able to fail.

Two guards were found in one day that could not. The runner-panel check passed
while the panel it guards was deleted, because the panel's name appears
elsewhere in the same file. The cell-health check passed while a required field
was deleted, because every cell server documents its own payload in a docstring
and the check was grepping the promise instead of the code.

A guard that cannot fail is worse than no guard: it reports green, so the thing
it was written to catch goes uncaught AND unlooked-for. Both of those were found
by hand, by breaking the tree on purpose and watching. This does that on
purpose, every time.

Each guard gets a breakage aimed at the exact thing it exists to catch, applied
to a COPY of the tree. Two assertions per guard: green before the breakage, red
after. The first half matters as much as the second — a guard that fails on
everything would otherwise "pass" its own negative test.

When a breakage no longer applies — the anchor text moved — that is reported as
a failure, not skipped. A silently inapplicable breakage is how this test would
itself become a guard that cannot fail.

One thing IS skipped, loudly and counted separately: a guard whose tooling the
host does not have. check_messages_i18n shells out to node, which the controller
has no reason to install. "Cannot run here" is not "cannot fail", and printing
it as a failure would teach the reader to scroll past a red line that sometimes
means something real.

A guard that starts the caravan's Rust programs (scripts/check_ci_program_scripts.py finds them: the boot smoke) is not run here
at all, for in the `checks` job there is no program and its breakages would only be skipped there (#370): it is named as run
elsewhere, and the job that has the programs runs it by name, `--only <guard>`. A guard asked for by name must run: a tool it
lacks is then a failure, not a skip. The programs a CARAVAN_RUST_*_BIN names are the tree's own builds, so a path relative to the
directory this starts in is made absolute before the guard runs in the copy, where no build is.

The starts run side by side, `--jobs` of them at a time (#526): one after another they took 353–446 s of the 472–568 s of the
`checks` job, on a machine with 8 cores. Each worker has a copy of the tree of its own, made once: a breakage edits files, so two
starts never stand in one copy at the same time. A guard is started on the intact tree first, and only when it is green do its
breakages go to the workers, each start in whichever copy is free, for every start leaves its copy as it found it. A guard that
starts many processes of its own (Jobs.HEAVY) has at most two starts running at a time. The lines are printed in the guards' order
and not in the order the starts end, so the log and its last line read the same from run to run. `--jobs 1` is the path this
test always had: one copy, one start after another, in the guards' order.

Run: python3 scripts/test_guards_fail.py [--only guard[,guard…]] [--jobs N]
"""
import argparse
import atexit
import bisect
import os
import re
import shutil
import subprocess
import sys
import tempfile
import threading
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent

sys.path.insert(0, str(Path(__file__).resolve().parent))
from check_ci_program_scripts import ProgramScripts  # noqa: E402
from check_proxy_id_namespace import NAMESPACE as PROXY_NAMESPACE  # noqa: E402
from test_js_boot import entries as swept  # noqa: E402

#: The programs a guard may be told of: built in the tree, read from the copy by an absolute path.
PROGRAM_PATHS = {name: str(Path(value).resolve()) for name, value in os.environ.items()
                 if name.startswith("CARAVAN_RUST_") and name.endswith("_BIN") and value}
MR_REPORT_ARGS = ["--notes-file", "scripts/fixtures/mr-report-notes.json",
                  "--changed-paths-file", "scripts/fixtures/mr-report-paths.txt"]
#: A release MR (issue #658): no file added in changelog.d/, its entry the new section of CHANGELOG.md.
MR_RELEASE_ARGS = ["--notes-file", "scripts/fixtures/mr-report-notes.json",
                   "--changed-paths-file", "scripts/fixtures/mr-report-release-paths.txt",
                   "--changelog-base", "scripts/fixtures/mr-report-changelog-base.md",
                   "--changelog-head", "scripts/fixtures/mr-report-changelog-head.md"]


def _missing_tool(output):
    """The name of an executable the guard needed and the host does not have.

    Two shapes, because a guard may either crash on the missing binary or —
    better — notice and stand aside. The second one exits 0, so this has to
    recognise it BEFORE the caller concludes the guard "did not notice" its
    breakage: a clean skip that reads as a silent pass is the failure mode this
    whole test exists to prevent.
    """
    m = re.search(r"No such file or directory: '([^']+)'", output or "")
    if m:
        return m.group(1)
    m = re.search(r"SKIPPED[^\n]*нет (\w+)", output or "")
    return m.group(1) if m else ""


class AllowedEdits(list):
    """A control for a breakage: the same change where the guard must allow it."""


class JsLength:
    """The edits that put a module of static/js at a length (#677), made from the file as it stands now, so no anchor goes stale when the
    file changes: a line is added after the first one, or the leading `//` block is taken away."""

    @staticmethod
    def lines(rel):
        text = (ROOT / rel).read_text(encoding="utf-8")
        return text.count("\n") + (0 if text.endswith("\n") else 1)

    @staticmethod
    def to(rel, length):
        """Edit of `rel` that leaves it exactly `length` lines long (it must be shorter now)."""
        return (rel, "\n", "\n" + "//\n" * (length - JsLength.lines(rel)))

    @staticmethod
    def without_header(rel):
        """Edit of `rel` that takes its first block of `//` lines away: shorter, and still a module of the same kind."""
        head = []
        for line in (ROOT / rel).read_text(encoding="utf-8").splitlines(keepends=True):
            if not line.startswith("//"):
                break
            head.append(line)
        return (rel, "".join(head), "")


class SyncList:
    """The edit that empties a list of checks in scripts/sync-public.sh, `for <name> in …; do`, made from the file as it stands now, so a
    check added to the list or taken out of it leaves no stale anchor (#711)."""

    FILE = "scripts/sync-public.sh"

    @classmethod
    def emptied(cls, name):
        listed = re.search(rf"    for {name} in .*?; do\n", (ROOT / cls.FILE).read_text(encoding="utf-8"), re.S)
        return cls.FILE, listed.group(0) if listed else f"for {name} in", f"    for {name} in ; do\n"


# guard → (args, file to break, find, replace)
# The breakage is chosen to be the failure the guard is FOR, not any old syntax
# error: anything can be broken by deleting a brace.
class EngineNamesBase:
    """The guard's lists as they stood before the board's engine words moved to `BoardEngines` (#687): the exception of
    `topology-nodes.js` still there, and no `was`. A base like that holds the carried pair of a `was` to its old file: a self-test of
    the `was` rule that holds the guard to the guard of the tree has the new file's pair in the base already, and fails of another cause
    (a new exception) when the rule is broken, so it cannot say the rule is whole. Written once from the guard of the tree, to a file the
    run removes."""

    MOVES = (
        ('StillNamed("static/js/board-engines.js", "llama-server prism seamless translate vllm", Why.NODE, was="static/js/topology-nodes.js")',
         'StillNamed("static/js/topology-nodes.js", "llama-server prism seamless translate vllm", Why.NODE)'),
        ('Homonym("static/js/cell-chips.js", "translate", JOB, at=(\'translate: "cell-job-translate"\',), was="static/js/topology-nodes.js")',
         'Homonym("static/js/topology-nodes.js", "translate", JOB, at=(\'translate: "cell-job-translate"\',))'),
    )
    _path = None

    @classmethod
    def path(cls):
        if cls._path is None:
            text = (ROOT / "scripts" / "check_engine_names.py").read_text(encoding="utf-8")
            for after, before in cls.MOVES:
                if after not in text:
                    raise SystemExit(f"test_guards_fail: the guard no longer holds the entry {after[:60]!r} — update EngineNamesBase.MOVES")
                text = text.replace(after, before, 1)
            folder = Path(tempfile.mkdtemp(prefix="caravan-engine-names-base-"))
            atexit.register(shutil.rmtree, folder, ignore_errors=True)
            (folder / "check_engine_names.py").write_text(text, encoding="utf-8")
            cls._path = str(folder / "check_engine_names.py")
        return cls._path


BREAKAGES = {
    "check_lock_order": [
        # Move only the demand read under the document lock (#772). MissingFiles reads the document itself and stays outside.
        # The other direction lives in PageMessages.
        ([], "rust/crates/admin/src/fleet/on_demand.rs",
         "let demand = demand::ProxyDemand::of(self.app).read();\n"
         "        let missing = verdicts::MissingFiles::of(self.app, &group.host);\n"
         "        let shown = self.app.admin.read(|doc| {",
         "let missing = verdicts::MissingFiles::of(self.app, &group.host);\n"
         "        let shown = self.app.admin.read(|doc| {\n"
         "            let demand = demand::ProxyDemand::of(self.app).read();"),
    ],
    "test_js_machine_edge_tabs": [
        ([], "static/js/machine-head.js", "body: `${grid}${drawer.html()}`", "body: grid"),
        ([], "static/js/machine-drawer.js", 'if (e.target.closest("#confirmOverlay")) return;', ''),
        ([], "static/js/machine-drawer.js", "el.dataset.odListPress === focus.action && ", ""),
        # The tab's box belongs to the board alone (the owner, 2026-12-05: «сделай как на нём»): a narrower label here is the
        # same fact in two places, and the two drawers drift apart again.
        ([], "static/css/machine.css", ".machine-drawer .edge-tab { position: static; }",
         ".machine-drawer .edge-label { width: 24px; min-width: 24px; padding-inline: 0; }\n"
         ".machine-drawer .edge-tab { position: static; }"),
        ([], "static/css/machine.css", "  scrollbar-width: thin;\n}\n.machine-drawer .edge-tab:not",
         "  right: 24px;\n  scrollbar-width: thin;\n}\n.machine-drawer .edge-tab:not"),
    ],
    "test_machine_page_fit_css": [
        ([], "static/css/machine.css", ".machine-dragging .machine-top { min-height: 100dvh; }",
         ".machine-dragging .machine-top { min-height: 0; }"),
        ([], "static/css/machine.css",
         ".machine-top { display: grid; grid-template-columns: minmax(0, 1fr);",
         ".machine-top { display: grid; grid-template-columns: minmax(0, 1fr) 430px;"),
        # The blocks must reach the window's bottom (the owner, 2026-12-05: «верхние блоки до низа то надо было продолжить»):
        # a grid that keeps its content's height puts the room the window leaves back under them as an empty field.
        ([], "static/css/machine.css", ".machine-grid { flex: 1 1 auto; grid-template-rows: 1fr; }", ".machine-grid { flex: none; grid-template-rows: 1fr; }"),
        ([], "static/css/machine.css", "grid-template-columns: minmax(0, 1fr); grid-template-rows: auto 1fr;",
         "grid-template-columns: minmax(0, 1fr); grid-template-rows: auto auto;"),
        # The floor of the launch block is a floor only while nothing inside it sizes the block (issue #27).
        ([], "static/css/launch-path.css",
         "  overflow: auto; overscroll-behavior: contain; scrollbar-width: thin; background: var(--ui-surface); color: var(--ui-text); font: var(--ui-fs-body)/1.45 var(--ui-font);\n  contain: size; }",
         "  overflow: auto; overscroll-behavior: contain; scrollbar-width: thin; background: var(--ui-surface); color: var(--ui-text); font: var(--ui-fs-body)/1.45 var(--ui-font); }"),
    ],
    "test_js_llama_edit": [
        # A GGUF declaration hides that same file from the generic GGUF reader (#484).
        ([], "static/js/llama-edit.js",
         "  if (artifact.declaredBy(runner)) return { ok: true, preferred: true };",
         '  if (artifact.declaredBy(runner)) return { ok: true, preferred: true };\n'
         '  if (kind === "llm-gguf" && runnerRegistry().some((row) => artifact.declaredBy(row))) return { ok: false };'),
        # A newly declared checkpoint architecture hides that same file from vLLM.
        ([], "static/js/llama-edit.js",
         "  if (artifact.declaredBy(runner)) return { ok: true, preferred: true };",
         '  if (artifact.declaredBy(runner)) return { ok: true, preferred: true };\n'
         '  if (kind === "safetensors" && runnerRegistry().some((row) => artifact.declaredBy(row))) return { ok: false };'),
    ],
    "check_heartbeat_fields": [
        ([], "rust/crates/scout/src/report.rs", "ScoutTarget::CHECKS,", ""),
        ([], "rust/crates/scout/src/report.rs",
         'out.insert("service".to_string(), json!("caravan-scout"));',
         'out.insert("service".to_string(), json!("caravan-scout"));\n        out.insert("newPublicField".to_string(), json!(true));'),
        # A field put into the report by the method of its own that says the runs and the cards (#751).
        ([], "rust/crates/scout/src/report.rs",
         'out.insert("gpusReadAt".to_string(), json!(look.at as i64));',
         'out.insert("gpusReadAt".to_string(), json!(look.at as i64));\n        out.insert("newPublicField".to_string(), json!(true));'),
        # A field the report says and the heartbeat does not carry: the group would go by the time the report came.
        ([], "rust/crates/scout/src/report.rs", '"gpusReadAt",', ""),
    ],
    # What a request carries, named in one place (docs/vision-describe.md). Each breakage is the defect the guard is for.
    "check_media_parts": [
        # The vocabulary written a second time with no reason: a word added here and not to `MediaParts::WORDS` is the defect back.
        ([], "rust/crates/admin/src/common/model_kinds.rs",
         "const INPUTS: [&'static str; 3] = MediaParts::WORDS;",
         "const INPUTS: [&'static str; 3] = [\"text\", \"image\", \"audio\"];"),
        # The journal counting parts on its own, in the file that was supposed to read the fact.
        ([], "rust/crates/rules/src/summaries.rs",
         'summary.insert("imageParts".into(), json!(carried.count("image")));',
         'summary.insert("imageParts".into(), json!(fold.image_parts));'),
        # The classifier matching a name loosely instead of the exact name first: `image_text` stops being a picture.
        ([], "rust/crates/rules/src/media_parts.rs",
         "if Self::TEXT.contains(&said.as_str()) {",
         'if said.contains("text") {'),
        # The entry refusing nothing: a picture no row can take would go to the provider unanswered.
        ([], "rust/crates/rules/src/media_reader.rs",
         "MayRead::Cannot => EntryRefusal::media(&pool.name, &carried.verdict(serving, &reading_wired))\n"
         "                .map_or(MediaAnswer::Goes, MediaAnswer::Refused),",
         "MayRead::Cannot => MediaAnswer::Goes,"),
        # The entry reading the part by its word instead of asking the classifier: `image_text` stops being a picture.
        ([], "rust/crates/rules/src/media_reader.rs",
         "MayRead::Cannot => EntryRefusal::media(&pool.name, &carried.verdict(serving, &reading_wired))\n"
         "                .map_or(MediaAnswer::Goes, MediaAnswer::Refused),",
         'MayRead::Cannot => EntryRefusal::media(&pool.name, &carried.parts.iter().find(|part| part.word == Some("image"))?)\n'
         "                .map_or(MediaAnswer::Goes, MediaAnswer::Refused),"),
        # One kind of row asking the media rule while the other passes it over: the defect the pool fix is for.
        ([], "rust/crates/proxy/src/pool_steps/rows.rs",
         "        }\n        let row = match self.sight(ask, step, asked.carried) {\n            Sight::Blind(reason) => return row.unfit(reason),\n            Sight::ReadFirst => row.read_for(),\n            Sight::Sees => row,\n        };\n        self.by_account(",
         "        }\n        let row = row;\n        self.by_account("),
        # Every row said it cannot read the word, and the pool answers "takes": an absence drawn as a promise.
        ([], "rust/crates/rules/src/model_kind.rs",
         "        } else {\n            MayRead::Cannot\n        }",
         "        } else {\n            MayRead::Takes\n        }"),
        # The pool's cases not run: the guard would then be reading its own copy of the rule.
        ([], "rust/crates/rules/tests/contract.rs",
         'rows(&table("model_kind"), "pool")',
         'rows(&table("model_kind"), "serves")'),
        # A pool case with no `why`: the table would hold the rule and not the reason.
        ([], "contract/model_kind.json",
         '"why": "the negative case: a text row takes text, and the rule must not refuse the work the row exists for"',
         '"rule": "the negative case"'),
        # A state missing from the pool's table: no row may serve, drawn as "unsaid".
        ([], "contract/model_kind.json",
         '"answer": "no row"',
         '"answer": "unsaid"'),
        # A table the program is not held to: the guard would then be reading its own copy of the rule.
        ([], "rust/crates/rules/tests/contract.rs",
         'let data = table("media_parts");',
         'let data = table("summaries");'),
        # A case with no `why`: the table would hold the rule and not the reason, and the negative case would be unreadable.
        ([], "contract/media_parts.json",
         '"word": "text", "why": "the name that means text, read as itself"',
         '"word": "text"'),
    ],
    # What a wired reader is, said in one place (docs/vision-describe.md). A reader guessed from a name is the defect.
    "check_media_reader": [
        # A capability read out of a name: `qwen3-vl-8b-instruct` whose facts say `text` becomes a reader.
        ([], "rust/crates/rules/src/media_reader.rs",
         "        if !known {\n            return Self::Unknown(name.to_string());\n        }",
         '        if name.contains("vl") {\n            return Self::Named(MediaReader::new(name, Self::PROMPT_VERSION), None);\n        }\n'
         "        if !known {\n            return Self::Unknown(name.to_string());\n        }"),
        # An absence of a promise drawn as a promise that the model cannot read: the two answers become one.
        ([], "rust/crates/rules/src/media_reader.rs",
         "                None => Reader::NotSaid(reader.model().to_string()),",
         '                None => Reader::CannotTake(reader.model().to_string(), word.to_string()),'),
        # A caption whose text can end the envelope early: the escape for `"` goes, and a reader's words become an instruction.
        ([], "rust/crates/rules/src/media_reader.rs",
         '                \'\\\'\' => out.push_str("&apos;"),',
         '                \'\\\'\' => out.push(\'\\\'\'),'),
        # The wiring built somewhere else: the promise filled by hand instead of from `ModelKind`.
        ([], "rust/crates/proxy/src/pool_steps/rows.rs",
         "carried.verdict(kind.takes(), &Wired::Nothing)",
         'carried.verdict(kind.takes(), &Wired::Named(MediaReader::new("qwen-vl", "v1"), Some(vec!["image".to_string()])))'),
        # The words built by asking the wiring a second time, instead of reading the answer the rule gave.
        ([], "rust/crates/rules/src/entry_refusal.rs",
         "        let word = part.says();",
         '        let word = Wired::Nothing.promise("image").word();'),
        # The answer that reads is refused as if it were an absence.
        ([], "rust/crates/rules/src/entry_refusal.rs",
         "            Reader::Reads => return None,",
         "            Reader::Reads => (\"media_reader_cannot\", \"entry:media-reader-cannot\", String::new()),"),
        # A caption shape said a second time, outside the file that holds it.
        ([], "rust/crates/rules/src/summaries.rs",
         'summary.insert("imageParts".into(), json!(carried.count("image")));',
         'summary.insert("imageParts".into(), json!(carried.count("image")));\n        summary.insert("caption".into(), json!("<caravan-caption prompt_version=\\"v1\\">"));'),
        # The table not run by the program: the guard would be reading its own copy of the rule.
        ([], "rust/crates/rules/tests/contract.rs",
         'let data = table("media_reader");',
         'let data = table("summaries");'),
        # A case with no `why`: the table holds the rule, not the reason.
        ([], "contract/media_reader.json",
         '"answer": "nothing", "why": "the absence of the operator\'s decision, said as an absence: a wiring that names nothing is not a reader that reads nothing"',
         '"answer": "nothing"'),
        # The case the guard exists for goes: no row where the name says vision and the promise says otherwise.
        ([], "contract/media_reader.json",
         '"takes": ["text"]}, "word": "image", "answer": {"cannot take": "qwen3-vl-8b-instruct", "word": "image"}',
         '"takes": ["image"]}, "word": "image", "answer": "reads"'),
        # Two answers share one code: the table stops telling which absence the refusal was.
        ([], "contract/media_reader.json",
         '"code": "media_reader_unverified"',
         '"code": "media_reader_cannot"'),
        # The wiring that reads is put in the refused column: a table of only refusals cannot tell a rule from a guess.
        ([], "contract/media_reader.json",
         '"refused": false, "why": "the negative case: a wiring that reads the word is not refused, and the refusal function answers `None` for it. A table of only refusals cannot tell a rule from a guess"',
         '"refused": true, "why": "the negative case: a wiring that reads the word is not refused, and the refusal function answers `None` for it. A table of only refusals cannot tell a rule from a guess"'),
        # The row that reads the picture itself is refused as if it needed a caption.
        ([], "contract/media_reader.json",
         '"refused": false, "why": "the negative case for the row: a row that reads the picture is never given a caption, and the part goes to it as it came"',
         '"refused": true, "why": "the negative case for the row: a row that reads the picture is never given a caption, and the part goes to it as it came"'),
        # What the board may write as a reader is said by the answer, not by the page: `Reads` writes and `Nothing` writes,
        # because writing nothing is clearing a wiring. Take `Nothing` away and the click that removes a reader is refused by
        # the rule written to let it through.
        ([], "rust/crates/rules/src/media_reader.rs",
         "        matches!(self, Self::Reads | Self::Nothing)",
         "        matches!(self, Self::Reads)"),
        # The word of an answer, said once, is what the block draws. A function that returns an optional word is the same word
        # in two shapes, and the page has to decide which shape it was.
        ([], "rust/crates/rules/src/media_reader.rs",
         "    pub fn word(&self) -> String {",
         "    pub fn word(&self) -> Option<String> {"),
        # A wiring that names the pool it is wired for answers as itself, before its promise is read. Without that arm the
        # self-naming row answers as a reader that reads, and a caption is written for the row that cannot read the part.
        ([], "rust/crates/rules/src/media_reader.rs",
         "            Self::Named(reader, _) if reader.is_itself() => Reader::Itself(reader.model().to_string()),",
         ""),
        # The save asks the rule before it writes. A save that decides for itself — a name is a name, whatever the answer says
        # — writes what the same rule refuses to a request, in different words.
        ([], "rust/crates/rules/src/media_reader.rs",
         "        if answer.writes() {\n            return None;\n        }",
         "        if !reader.is_empty() {\n            return None;\n        }"),
        ([], "rust/crates/admin/src/cloud/pool_state.rs",
         "                if let Some(refusal) = self.cloud().board_names(data)?.can_write(&named) {\n"
         "                    return Err(AppError::with_status(refusal.error.message, refusal.error.status));\n                }",
         "                if named.is_empty() {\n                    return Err(AppError::new(\"the reader is not named\"));\n                }"),
        # The word a reader is wired for is named once: `audio` is not this rule's, and `text` needs no reader.
        ([], "rust/crates/rules/src/media_reader.rs",
         "    pub const READER_WORD: &'static str = \"image\";",
         "    pub const READER_WORD: &'static str = \"audio\";"),
        # The promise is what a model's facts name. A promise filled from what a name looks like is the defect back, at the
        # one place the promise is filled.
        ([], "rust/crates/rules/src/media_reader.rs",
         "        Wired::of(name, found.is_some(), promise, for_pool)",
         "        Wired::of(name, found.is_some(), name.contains(\"vl\").then(|| vec![\"image\".to_string()]), for_pool)"),
        # The board draws the word the rule answered. A word written by hand here is the fact read a second way: the board
        # says "reads" while the entry refuses the same pool with `media_reader_cannot`.
        ([], "rust/crates/admin/src/cloud/pool_state.rs",
         '        json!({"name": named.reader(), "answer": answer.word(), "bypass": named.reader_bypass()})',
         '        json!({"name": named.reader(), "answer": "reads", "bypass": named.reader_bypass()})'),
        # Rule 7: the reading the rule is asked from. A reading built from the pools alone, with no routers and no keys,
        # answered `media_reader_unknown` for every model name on the live board on 2026-11-06 — a fact about the reading.
        ([], "rust/crates/admin/src/cloud/data/reading.rs",
         "        EntryModels::read(routers, Some(data), &Credentials::read(Some(&self.secrets())), ModelCatalogue::default())",
         "        EntryModels::read(None, Some(data), &Credentials::default(), ModelCatalogue::default())"),
        # Rule 7: the same reading while nobody has read the clients' file or the sign-ins (#769). It would hold no model of
        # a machine and no sign-in, so every such name would be `media_reader_unknown` again.
        ([], "rust/crates/admin/src/cloud/data/reading.rs",
         "        Self::judged_by([self.app.proxies.look(), self.app.secrets_file.look()])?;\n", ""),
        # Rule 7: what the board knows and what a key can call this second are two questions, so the set is held open to the
        # flag. A model the board knows and cannot call still has facts to read against; answering `pick` makes it `unknown`.
        ([], "rust/crates/rules/src/media_reader.rs",
         "        let found = self.known_name(deny, name);",
         "        let found = self.pick(deny, name);"),
        ([], "rust/crates/rules/src/entry_models.rs",
         "        self.open_to(deny, false).into_iter().find(|pool| pool.name == wanted)",
         "        self.open_to(deny, true).into_iter().find(|pool| pool.name == wanted)"),
        # The `names` group not run by the program: the guard would then be reading its own copy of the reading.
        ([], "rust/crates/rules/tests/contract.rs",
         'rows(&data, "names")',
         'rows(&data, "caption")'),
        # A `names` case that says `unknown` for a name its reading holds: the table would then hold the defect and could not
        # tell a name the caravan does not know from a reading that looks at the pools alone.
        ([], "contract/media_reader.json",
         '"wanted": "gpt-9-mira", "board": {"outputs": [],',
         '"wanted": "gpt-9-mira", "board": {"outputs": [{"id": "mm:1", "upstreamModel": "gpt-9-mira"}],'),
        # A `names` group with nothing where a name writes: `Reader::writes` has an arm for the name that reads, and a group of
        # only refusals cannot say which name the reading reads.
        ([], "contract/media_reader.json",
         '"refused": false, "why": "the door checks a name against the facts',
         '"refused": true, "why": "the door checks a name against the facts'),
        # The other arm: the absence writes, because writing nothing is clearing a wiring. Without its own case the group says
        # one fact of `Reader::writes` and not the other.
        ([], "contract/media_reader.json",
         '"refused": false, "why": "the absence named at the door',
         '"refused": true, "why": "the absence named at the door'),
    ],
    # Routing's reader block: it says the answer the rule gave and never names a state of its own (docs/vision-describe.md).
    "check_media_reading": [
        # A link read as a picture inside the request: the caravan would hand the reader an address to fetch on a client's word.
        ([], "rust/crates/rules/src/media_reading.rs",
         'url.get(..5).is_some_and(|scheme| scheme.eq_ignore_ascii_case("data:"))',
         '!url.is_empty()'),
        # A reading that failed turned into words: the row would be sent a caption of nothing as if the picture were read.
        ([], "rust/crates/proxy/src/exchange/reading.rs",
         "let words = self.ask_reader(&reading, picture)?;",
         "let words = self.ask_reader(&reading, picture).unwrap_or_default();"),
        # Every row that cannot read a picture read for, with no reader named: a picture no row can take would be sent on.
        ([], "rust/crates/proxy/src/pool_steps/rows.rs",
         'if ask.reads { Sight::ReadFirst } else { Sight::Blind("media_unsupported") }',
         "Sight::ReadFirst"),
        # The table's negative case for the rewrite gone: it could not say what a picture left without words comes to.
        ([], "contract/media_reading.json",
         '"captions": [],\n   "rewritten": null,',
         '"captions": [],\n   "rewritten": {},'),
    ],
    "check_media_reader_board": [
        # A state the rule does not answer, named on the page: the block's table and the rule's arms stop being one fact.
        ([], "static/js/reader-block.js",
          '    "reads": "pbReaderReads",',
          '    "vision": "pbReaderReads",'),
        # A state worked out of a name — `qwen3-vl-8b-instruct` says vision in its name and `text` in its facts. This is the
        # defect the guard was written for: the board draws "reads" on a pool whose reader cannot take the picture.
        ([], "static/js/reader-block.js",
          '      state: word == null ? "" : String(word),',
          '      state: word == null ? (String(pool?.reader || "").includes("vl") ? "reads" : "") : String(word),'),
        # The same, by a word the page chose for an answer: a row that says a state the rule does not have.
        ([], "static/js/reader-block.js",
          '      state: word == null ? "" : String(word),',
          '      state: word == null ? "" : "reads",'),
        # A word missing in one language: the block falls back for one operator and not for another.
        ([], "static/js/i18n/ru.js",
          '  pbReaderReads: "читает картинку",',
          '  pbReaderReadsOld: "читает картинку",'),
        # A colour for a state the rule does not have, and none for one it does: the operator reads an answer as an ordinary
        # row.
        ([], "static/css/pool-board.css",
          '.pb .pb-reader-row[data-t-state="reads"] .pb-reader-answer { color: var(--good); }',
          '.pb .pb-reader-row[data-t-state="vision"] .pb-reader-answer { color: var(--good); }'),
        # A row read twice: the facts worked out again in the markup instead of read once in `rowFacts`, so the drawing and
        # the test that reads it can disagree about what a row says.
        ([], "static/js/reader-block.js",
          "    const facts = ReaderBlock.rowFacts(reader);",
          '    const facts = { named: reader?.name || "", shown: reader?.name || "", '
          'state: String(reader?.answer ?? ""), answer: String(reader?.answer ?? "") };'),
        # An input dot drawn on a reader row — the absence named in the module, in the table and in the pin. A reader is the
        # wiring the operator named, not a path a request runs through, so a cable pulled INTO the block goes the wrong way.
        ([], "static/js/reader-block.js",
          "      + `${ReaderBlock.dotHtml()}</li>`;",
          "      + `${ReaderBlock.dotHtml()}<span class=\"pb-dot in\" data-pb-in=\"${ReaderBlock.PREFIX}\"></span></li>`;"),
        # A reader row lit because its cable is drawn — a blink the board invented. Only what the request names lights it.
        ([], "static/js/pool-flow.js",
          "    const read = item?.readerName ? [ReaderBlock.key()] : [];",
          "    const read = pools.has(pool) ? [ReaderBlock.key()] : [];"),
        # The key said in two places: the prefix lives once in `ReaderBlock.PREFIX`.
        ([], "static/js/pool-flow.js",
          "    const read = item?.readerName ? [ReaderBlock.key()] : [];",
          "    const read = item?.readerName ? [`reader:${pool}`] : [];"),
        # The reader's own request lighting its client's cable: a request the client never sent, drawn on the board.
        ([], "static/js/pool-flow.js",
          "    if (item?.readerFor) return [ReaderBlock.key()];",
          "    if (item?.readerFor) return [`client:${id}/${pool}`, ReaderBlock.key()];"),
        # A key with a pool after it, held by the test: one board has one reader, so a key per pool names one cable per pool
        # for one fact — and the pin goes green while the module answers a different key.
        ([], "scripts/test_js_cable_flow.py",
          '"client:c23001/P", "reader", "row:P/sub-1"',
          '"client:c23001/P", "reader:P", "row:P/sub-1"'),
        # A name the page can emit that the doc no longer publishes: a suite looks for the hook and reads an empty result as
        # a broken application.
        ([], "scripts/testability_names.py",
          '    "pb-reader-block": "reader-block.js: ReaderBlock.HOOKS.block",\n',
          ""),
        # A snapshot that no longer reads the table it was written to run: the guard would be holding its own copy of the rule.
        ([], "scripts/test_js_reader_block.py",
          'TABLE = Contract.table("media_reader_board")',
          'TABLE = Contract.table("media_parts")'),
        # The negative case goes: a table with a key for every word it names cannot say what it does when the rule answers a
        # word it was not built for.
        ([], "contract/media_reader_board.json",
          '"answer": "banana", "key": null',
          '"answer": "banana", "key": "pbReaderBanana"'),
        # A negative case that names facts is no longer a negative case: the program can answer it, so the word is not the
        # word the table cannot say.
        ([], "contract/media_reader_board.json",
          '{"asked": "image", "answer": "banana", "key": null',
          '{"reader": {"name": "banana", "known": true, "takes": null}, "for_pool": null, "asked": "image", "answer": "banana", "key": null'),
        # The program stops being held to the table: the guard would be reading its own copy of the rule.
        ([], "rust/crates/rules/tests/contract.rs",
          'let data = table("media_reader_board");\n    for row in rows(&data, "answers") {',
          'let data = table("media_reader_board");\n    for row in rows(&data, "caption") {'),
        # An answer the program decides is not said to be writable or not: the save has nothing to ask.
        ([], "contract/media_reader_board.json",
          '"answer": "cannot take", "writes": false',
          '"answer": "cannot take"'),
        # A snapshot that reads a copy of the page instead of running the module: the guard would be holding the page's own
        # idea of the rule.
        ([], "scripts/test_js_reader_block.py",
          'pathToFileURL(process.env.JS_ROOT + "/reader-block.js")',
          'pathToFileURL(process.env.JS_ROOT + "/utils.js")'),
        # A row that says a word the table does not hold for its answer: the same answer read two ways, in the row and in the
        # module, which is how the board and the journal start disagreeing.
        ([], "contract/media_reader_board.json",
          '"answer": "reads", "says": {"named": "qwen-vl", "shown": "qwen-vl", "answer": "pbReaderReads", "state": "reads"}',
          '"answer": "reads", "says": {"named": "qwen-vl", "shown": "qwen-vl", "answer": "pbReaderNothing", "state": "reads"}'),
        # The order of the column, put in the CSS instead of being said once in `poolsHtml`: Direct pins itself, and the table
        # cannot see a part that holds itself in view. This is what the owner stopped on 2026-11-06.
        ([], "static/css/pool-board.css",
          '.pb-direct {\n  margin: 0 0 12px;',
          '.pb-direct {\n  position: sticky; top: 0; margin: 0 0 12px;'),
        # The same order said a second way, in the drawing: the reader block put before Direct.
        ([], "static/js/pool-board.js",
          'return PoolBoard.column("pools", head, [direct, block, proxy, empty, cards].join(""));',
          'return PoolBoard.column("pools", head, [block, direct, proxy, empty, cards].join(""));'),
        # The pin that runs the table's `column` goes: the order becomes a habit of the drawing, with nothing to hold it.
        ([], "scripts/test_js_pool_board.py",
          '("the_reader_block_sits_below_direct",',
          '("the_reading_order_of_the_column",'),
        # The pin reads a group of its own instead of the table's `save`: the guard would be holding the code to a shape no test runs.
        ([], "scripts/test_js_pool_board.py",
          'SAVE = Contract.table("media_reader_board")["save"]',
          'SAVE = Contract.table("media_reader_board")["shapes"]'),
        # The save body built by hand, and not through `PoolCards.body`: the shape of what the door takes is then said twice,
        # and the board sends a field without the pool around it — `unknown pool: None` on the live board, 2026-11-06.
        ([], "static/js/pool-board.js",
          'ReaderBlock.body(to.entry || PoolBoard.key(to.target))',
          '{ reader: to.entry || PoolBoard.key(to.target) }'),
        # The shape said in the page that calls the door, instead of in the place the page names it.
        ([], "static/js/pools.js",
          'PoolEdits.from(pool, PoolCards.body(PoolCards.payload(next)))',
          'PoolEdits.from(pool, { pool: PoolCards.payload(next) })'),
        # The board's answer stops carrying the reader: the block draws "not named" whatever the operator saved, and the
        # page's pins, fed `top.reader` by hand, stay green — what shipped on 2026-11-06.
        ([], "rust/crates/admin/src/topology/mod.rs",
          '"reader": live.map(PoolDesk::reader),',
          '"readerUnused": json!(null),'),
        # The door reads the body somewhere else: the page and the door part, and neither can be held to the other.
        ([], "rust/crates/admin/src/routes/pools.rs",
          'body.get("pool")',
          'body.get("id")'),
        # The door reads the name under a word of its own: the page and the door part, and the cable names nothing.
        ([], "rust/crates/admin/src/cloud/pool_state.rs",
          'if let Some(name) = supplied.get(EntryModels::READER_FIELD) {',
          'if let Some(name) = supplied.get("name") {'),
        # The door writes the name when the body does not name it: the bypass switch, pressed, clears the reader (issue #772).
        ([], "rust/crates/admin/src/cloud/pool_state.rs",
          'if let Some(name) = supplied.get(EntryModels::READER_FIELD) {',
          'if let Some(name) = supplied.get(EntryModels::READER_FIELD).or(Some(&Value::Null)) {'),
        # The negative case says the reader is cut by a body that does not name it: an absence and a cut become one thing.
        ([], "contract/media_reader_board.json",
          '"through": null, "body": {}, "holds": {"reader": "gpt-6-nova"',
          '"through": null, "body": {}, "holds": {"reader": null'),
        # The door's own test stops running the table: the page is held to a table the door never reads.
        ([], "rust/crates/admin/src/cloud/pool_edits/tests.rs",
          'let cases = table["save"].as_array().unwrap();',
          'let cases = table["bypass"].as_array().unwrap();'),
        # The bypass worked out of the answer on the page (issue #283): the toggle would say one thing while the entry,
        # gating by the board's fact, does another — the defect the switch exists to stop, moved to the page.
        ([], "static/js/reader-block.js",
          "    return reader?.bypass !== false;",
          '    return reader?.answer === "reads";'),
        # The name's body carries the switch too: a cable cut would reset the operator's decision.
        ([], "static/js/reader-block.js",
          "    return { reader: reader ?? null };",
          "    return { reader: reader ?? null, readerBypass: true };"),
        # The switch's body names it a key of its own: the door reads the rule's word and writes nothing — the switch never
        # moves while the page draws it flipped (the live stand of 2026-11-28).
        ([], "static/js/reader-block.js",
          "    return { readerBypass: on };",
          "    return { bypass: on };"),
        # The switch sends the name the page had read beside itself: a reader another window has changed since comes back (issue #772).
        ([], "static/js/pool-board.js",
          "ReaderBlock.switched(!ReaderBlock.bypassOn(this.top?.reader))",
          "{ ...ReaderBlock.body(this.top?.reader?.name), ...ReaderBlock.switched(!ReaderBlock.bypassOn(this.top?.reader)) }"),
        # The table stops holding the switch saved alone: the body that keeps the name while it stops the reading is not held.
        ([], "contract/media_reader_board.json",
          '"through": "switched", "body": {"readerBypass": false}',
          '"through": "switched", "body": {"reader": "gpt-6-nova", "readerBypass": false}'),
        # The door writes the switch without asking whether the body named it as a boolean: a cut resets the switch.
        ([], "rust/crates/admin/src/cloud/pool_state.rs",
          "supplied.get(EntryModels::READER_BYPASS_FIELD).and_then(Value::as_bool)",
          'supplied.get(EntryModels::READER_BYPASS_FIELD)'),
        # The board's row stops carrying the bypass: the page draws the toggle from a guess, and the toggle and the entry part.
        ([], "rust/crates/admin/src/cloud/pool_state.rs",
          '"answer": answer.word(), "bypass": named.reader_bypass()',
          '"answer": answer.word()'),
        # The entry stops gating the reading by the bypass: with the switch off a picture is still captioned.
        ([], "rust/crates/rules/src/media_reader.rs",
          "if self.reader_bypass() { wired.clone() } else { Wired::Nothing }",
          "wired.clone()"),
        # The file drops a switch off as an absence: every restart turns the bypass back on.
        ([], "rust/crates/admin/src/common/misc.rs",
          "matches!(shape, Shape::Flag) || Coerce::truthy(Some(*said))",
          "Coerce::truthy(Some(*said))"),
        # The table stops holding the switch off: the decision the feature exists for is not held.
        ([], "contract/media_reader_board.json",
          '"reader": {"name": "qwen-vl", "bypass": false}, "on": false',
          '"reader": {"name": "qwen-vl", "bypass": false}, "on": true'),
        # The save pin builds the bodies by hand: the module's own two are held only by the guard.
        ([], "scripts/test_js_pool_board.py",
          "ReaderBlock[c.through](Object.values(c.build)[0])",
          "c.body"),
    ],
    # What a diagram in diagrams/ says about a rule, and the guard it still points at. A diagram the README does not
    # name is a diagram nobody reads; a number that is not the number the guard checks the rule at is the defect the
    # guard's own numbering is for; and a diagram pointing at a list the guard no longer has points at nothing while
    # looking like a rule. Each case below is the only place its check can go red — except rule 2, where one number is
    # said in three places (file, title, README), so a disagreeing number is also a rule left without its diagram.
    "check_diagrams": [
        # Rule 1: the folder has a diagram the README does not name.
        ([], "diagrams/README.md",
         "| `media-reader-02-may-not.md` | правило 2: что файл не может сказать | список MAY_NOT |\n",
         ""),
        # Rule 1, the other way: a row promises a diagram the folder does not have.
        ([], "diagrams/README.md",
         "один раз, и что нельзя сказать второй раз.",
         "один раз, и что нельзя сказать второй раз.\n| `media-reader-08-no-such.md` | правило 8 | проверка READING |"),
        # Rule 1: the number a row names is not the number of the diagram it lists.
        ([], "diagrams/README.md",
         "| `media-reader-05-one-answer-one-code.md` | правило 5:",
         "| `media-reader-05-one-answer-one-code.md` | правило 3:"),
        # Rule 1: a row that names a diagram and says no fact about it.
        ([], "diagrams/README.md",
         "| правило 1: словарь и те, кто его читает | список READERS |",
         "| правило 1: словарь и те, кто его читает | |"),
        # Rule 2: a number the guard does not check the rule at — it checks seven, not eight.
        ([], "diagrams/media-reader-07-the-reading.md",
         "# Правило 7: чтение, из которого спрашивается правило",
         "# Правило 8: чтение, из которого спрашивается правило"),
        # Rule 2: the same number said twice, in the file name and in the title, and twice differently.
        ([], "diagrams/media-reader-04-where-a-wiring-is-built.md",
         "# Правило 4: где строится проводка",
         "# Правило 5: где строится проводка"),
        # Rule 3: the diagram points at a guard that is not there.
        ([], "diagrams/media-reader-05-one-answer-one-code.md",
         "Проверяет: `scripts/check_media_reader.py`, список CODES",
         "Проверяет: `scripts/check_no_such_guard.py`, список CODES"),
        # Rule 3: the line is there and names no guard — it checks nothing.
        ([], "diagrams/media-reader-01-vocabulary.md",
         "Проверяет: `scripts/check_media_reader.py`, список READERS.",
         "Проверяет: список READERS."),
        # Rule 3: the line itself is gone.
        ([], "diagrams/media-reader-01-vocabulary.md",
         "Проверяет: `scripts/check_media_reader.py`, список READERS. Отрицательный тест —\n"
         "`scripts/test_guards_fail.py`.\n",
         ""),
        # Rule 3: the guard has stopped holding the list the diagram points at.
        ([], "diagrams/media-reader-02-may-not.md",
         "Проверяет: `scripts/check_media_reader.py`, список MAY_NOT.",
         "Проверяет: `scripts/check_media_reader.py`, список MAY_NOT_OLD."),
        # Rule 4: the general view drops one of the rules it says it holds.
        ([], "diagrams/media-reader.md",
         'READ["Чтение борда — правило 7: CloudData::board_names, роутеры и ключи"]',
         'READ["Чтение борда: CloudData::board_names, роутеры и ключи"]'),
        # Rule 5: prose with no block is not a diagram, and the README cannot promise one.
        ([], "diagrams/media-reader-03-caption-and-key.md",
         "```mermaid",
         "```text"),
        # Rule 6: the legend describes a shape no diagram draws.
        ([], "diagrams/media-reader-02-may-not.md",
         "    classDef absence stroke-dasharray: 4 4;\n    class B,C,E absence;\n",
         ""),
        # Rule 6: a shape the diagrams draw is not in the legend.
        ([], "diagrams/README.md",
         " Штриховая рамка — отсутствие, названное как отсутствие.",
         ""),
        # Rule 6: the dashed frame says an absence, and the diagram that draws it stops naming that absence.
        ([], "diagrams/media-reader-02-may-not.md",
         "Отсутствие, превращённое в значение",
         "Нечто, превращённое в значение"),
    ],
    # The rules of the caravan's Rust: each breakage is a defect it exists to catch, in code that looks ordinary (docs/rust-code.md).
    "check_alias_roles": [
        # Table and rules::AliasRole drift apart.
        ([], "contract/alias_roles.json", '"id": "embedding-mode"', '"id": "invented-role"'),
        # A role loses its description in a UI language.
        ([], "static/js/i18n/en.js", '"aliasRoles.context.does":', '"aliasRoles.context.missing":'),
        # Code outside AliasRoles names a role ID as a raw string literal.
        ([], "rust/crates/admin/src/routes/aliases.rs",
         "    fn list(app: &App, h: &mut Exchange<'_>) -> Result<(), AppError> {",
         "    fn list(app: &App, h: &mut Exchange<'_>) -> Result<(), AppError> {\n        let _ = \"context\";"),
        # A page script outside AliasRoles names a role ID again (#650 step F5 melted the last such lookup; since #651 step 5.4c a card
        # reads the trained window by the role of its value's alias).
        ([], "static/js/launch-cards.js", "alias?.role === AliasRoles.CONTEXT", "alias?.role === \"context\""),
    ],
    # A field of a cell's config is read by the name of a string (#678): the count of each file is held where it was on the day the rule came
    # in, and only the readings that were there stay. Each breakage is one more way to name a field by a string; the controls are what the
    # guard must let by (a name that is no field, the words of an environment, a constant of a class).
    "check_field_names": [
        # The server reads a field by `.get` in a file that read none.
        ([], "rust/crates/admin/src/routes/aliases.rs",
         "    fn list(app: &App, h: &mut Exchange<'_>) -> Result<(), AppError> {",
         "    fn list(app: &App, h: &mut Exchange<'_>) -> Result<(), AppError> {\n        let _ = app.config.get(\"CTX_SIZE\");"),
        # …by an index.
        ([], "rust/crates/admin/src/routes/aliases.rs",
         "    fn list(app: &App, h: &mut Exchange<'_>) -> Result<(), AppError> {",
         "    fn list(app: &App, h: &mut Exchange<'_>) -> Result<(), AppError> {\n        let _ = app.config[\"CTX_SIZE\"];"),
        # …by the reader of the rules crate, which takes the name as an argument.
        ([], "rust/crates/admin/src/routes/aliases.rs",
         "    fn list(app: &App, h: &mut Exchange<'_>) -> Result<(), AppError> {",
         "    fn list(app: &App, h: &mut Exchange<'_>) -> Result<(), AppError> {\n        let _ = ConfigField::word(&app.config, \"CTX_SIZE\");"),
        # …by one of the named readers of `BuildFields`, in a file that read none: the name in a string is the read, whoever gives it.
        ([], "rust/crates/admin/src/fleet/engine_cells.rs",
         "let model = Coerce::stripped(Field::ENGINE_MODEL.in_value(config));",
         'let model = Coerce::stripped(Field::ENGINE_MODEL.in_value(config)); let _ = fields.get_named("CTX_SIZE");'),
        # The page reads a field by a property, by a string key, and in a file that read none.
        ([], "static/js/launch-cards.js", "alias?.role === AliasRoles.CONTEXT", "alias?.role === AliasRoles.CONTEXT && config.CTX_SIZE"),
        ([], "static/js/launch-cards.js", "alias?.role === AliasRoles.CONTEXT", 'alias?.role === AliasRoles.CONTEXT && fields["CTX_SIZE"]'),
        # The page reads one more in a file that reads some already.
        ([], "static/js/cell-config.js", "return String(config.LLAMA_MODELS_DIR ||", "return String(config.LLAMA_MODELS_DIR || config.MODEL_FILE ||"),
        # A page reading goes and its record stays: three could be added in the same file without a red.
        ([], "static/js/cell-config.js", "return String(config.LLAMA_MODELS_DIR ||", 'return String("" ||'),
        # A record for a file that no longer reads: the list lies, and the file is free to read again.
        ([], "scripts/check_field_names.py", "SERVER_READS = {\n", 'SERVER_READS = {\n    "rust/crates/admin/src/routes/aliases.rs": 1,\n'),
        # A record for a file that is not there.
        ([], "scripts/check_field_names.py", "SERVER_READS = {\n", 'SERVER_READS = {\n    "rust/crates/admin/src/no_such_file.rs": 1,\n'),
        # The controls. A word of an environment is no field of the config: nothing counts it.
        ([], AllowedEdits([("rust/crates/admin/src/routes/aliases.rs",
                            "    fn list(app: &App, h: &mut Exchange<'_>) -> Result<(), AppError> {",
                            "    fn list(app: &App, h: &mut Exchange<'_>) -> Result<(), AppError> {\n        let _ = env.get(\"LLAMA_HOME\");")])),
        # The typed way is no read by a name: a `Field` is a constant of the program, and a misspelt one does not compile.
        ([], AllowedEdits([("rust/crates/admin/src/fleet/engine_cells.rs",
                            "let model = Coerce::stripped(Field::ENGINE_MODEL.in_value(config));",
                            "let model = Coerce::stripped(Field::ENGINE_MODEL.in_value(config)); let _ = Field::PORT.in_value(config);")])),
        # A constant of a class has the shape of a property and is not a read of a config.
        ([], AllowedEdits([("static/js/launch-cards.js", "alias?.role === AliasRoles.CONTEXT", "alias?.role === AliasRoles.CTX_SIZE")])),
    ],
    # The controller's tests are built in two halves (#759). Each breakage is one more way for a test to leave both of them, or to be paid for
    # twice; the controls are what the guard must let by.
    "check_test_halves": [
        # A new file of tests, or a new block, whose module has no mark: it is in both halves.
        ([], "rust/crates/admin/src/cloud/pool_edits.rs", '#[cfg(not(feature = "half_two"))]\n#[cfg(test)]\nmod tests;\n', "#[cfg(test)]\nmod tests;\n"),
        ([], "rust/crates/admin/src/fleet/terminal.rs", '#[cfg(not(feature = "half_one"))]\n#[cfg(test)]\nmod tests {\n', "#[cfg(test)]\nmod tests {\n"),
        # The mark of the other half.
        ([], "rust/crates/admin/src/fleet/terminal.rs", '#[cfg(not(feature = "half_one"))]\n#[cfg(test)]\nmod tests {\n',
         '#[cfg(not(feature = "half_two"))]\n#[cfg(test)]\nmod tests {\n'),
        # Both marks on one module: neither half has it.
        ([], "rust/crates/admin/src/cloud/pool_edits.rs", '#[cfg(not(feature = "half_two"))]\n#[cfg(test)]\nmod tests;\n',
         '#[cfg(not(feature = "half_one"))]\n#[cfg(not(feature = "half_two"))]\n#[cfg(test)]\nmod tests;\n'),
        # The mark in another form, in a misspelt one, under `#[cfg(test)]`, and turned over: then only a build with the feature has the tests.
        ([], "rust/crates/admin/src/cloud/pool_edits.rs", '#[cfg(not(feature = "half_two"))]\n#[cfg(test)]\nmod tests;\n',
         '#[cfg(all(test, not(feature = "half_two")))]\nmod tests;\n'),
        ([], "rust/crates/admin/src/cloud/pool_edits.rs", '#[cfg(not(feature = "half_two"))]\n#[cfg(test)]\nmod tests;\n',
         '#[cfg(not(feature = "half_tow"))]\n#[cfg(test)]\nmod tests;\n'),
        ([], "rust/crates/admin/src/cloud/pool_edits.rs", '#[cfg(not(feature = "half_two"))]\n#[cfg(test)]\nmod tests;\n',
         '#[cfg(test)]\n#[cfg(not(feature = "half_two"))]\nmod tests;\n'),
        ([], "rust/crates/admin/src/cloud/pool_edits.rs", '#[cfg(not(feature = "half_two"))]\n#[cfg(test)]\nmod tests;\n',
         '#[cfg(feature = "half_two")]\n#[cfg(test)]\nmod tests;\n'),
        # A mark inside a module of tests: the file is in the first half, the test only in the second, and no half has both.
        ([], "rust/crates/admin/src/cloud/pool_edits/tests.rs", "#[test]\n", '#[cfg(not(feature = "half_one"))]\n#[test]\n'),
        # A mark on the program itself: a half of the tests would be run against another program.
        ([], "rust/crates/admin/src/cloud/pool_edits.rs", "mod accounts;\n", '#[cfg(not(feature = "half_two"))]\nmod accounts;\n'),
        # A helper that both halves call: with a mark one half does not compile; a test in it with no mark runs in both.
        ([], "rust/crates/admin/src/fleet/server_cells.rs", "#[cfg(test)]\nmod fixtures;\n",
         '#[cfg(not(feature = "half_one"))]\n#[cfg(test)]\nmod fixtures;\n'),
        ([], "rust/crates/admin/src/domain/runner/linked.rs", '    #[cfg(not(feature = "half_two"))]\n    #[test]\n', "    #[test]\n"),
        # The list of those helpers names one that is not there.
        ([], "scripts/check_test_halves.py", "    BOTH = {\n", '    BOTH = {\n        "cloud/pool_edits.rs::fixtures": "gone",\n'),
        # A file of tests that no `mod` names is never compiled.
        ([], "rust/crates/admin/src/cloud/pool_edits.rs", '#[cfg(not(feature = "half_two"))]\n#[cfg(test)]\nmod tests;\n', ""),
        # A mark in the folder of the tests that only the first half builds: the test under it is in neither.
        ([], "rust/crates/admin/tests/contract.rs", "#[test]\n", '#[cfg(not(feature = "half_one"))]\n#[test]\n'),
        # A module of one half leads by `#[path]` to a file of the other, whose own module has the mark of its folder: every mark is as the rule
        # says it, and neither half has those tests.
        ([], [("rust/crates/admin/src/routes/journal.rs",
               '#[cfg(not(feature = "half_one"))]\n#[cfg(test)]\n#[path = "journal_tests.rs"]\nmod tests;\n', ""),
              ("rust/crates/admin/src/lib.rs", "pub mod app;\n",
               '#[cfg(not(feature = "half_two"))]\n#[cfg(test)]\n#[path = "routes/journal_tests.rs"]\nmod journal_tests;\npub mod app;\n')]),
        # The same by main.rs: the second half is the library's tests, and the program is not in it.
        ([], [("rust/crates/admin/src/fleet/mod.rs", "pub mod clients;\n", ""),
              ("rust/crates/admin/src/main.rs", "use admin::app::{App, Outside};\n", '#[path = "fleet/clients.rs"]\nmod clients;\nuse admin::app::{App, Outside};\n')]),
        # Tests that both halves run: a module whose `#[cfg(…)]` takes several lines, and a test right in a file of the program.
        ([], "rust/crates/admin/src/cloud/pool_edits.rs", "mod accounts;\n",
         'mod accounts;\n#[cfg(all(\n    test,\n    target_os = "linux"\n))]\nmod more_tests {\n}\n'),
        ([], "rust/crates/admin/src/cloud/pool_edits.rs", "mod accounts;\n", "mod accounts;\n#[test]\nfn one_more() {}\n"),
        ([], "rust/crates/admin/src/cloud/pool_edits.rs", "mod accounts;\n", "mod accounts;\n#[test] // why\nfn one_more() {}\n"),
        # What compiles in each half and not in a build of both: a helper's file that a module of each half opens, an `impl` in the code of one half
        # for a type of both, and a trait of both for a type that is nobody's.
        ([], "rust/crates/admin/src/fleet/on_demand/tests.rs", "use super::*;\n",
         'use super::*;\n#[path = "../../models/moves/tests.rs"]\nmod moves_tests;\n'),
        ([], "rust/crates/admin/src/cloud/pool_edits/tests.rs", "use super::*;\n",
         "use super::*;\nimpl TestFolder {\n    fn one_more(&self) {}\n}\n"),
        ([], "rust/crates/admin/src/fleet/on_demand/tests.rs", "use super::*;\n",
         "use super::*;\nimpl<T> From<T>\n    for TestFolder\nwhere\n    T: Into<String>,\n{\n}\n"),
        ([], "rust/crates/admin/src/fleet/on_demand/tests.rs", "use super::*;\n",
         "use super::*;\nimpl crate::store::base::Follower for u8 {}\n"),
        # A module that does not end as `cargo fmt` writes it: what stands under its mark is not known.
        ([], "rust/crates/admin/src/cloud/pool_edits.rs", "mod accounts;\n",
         'mod accounts;\n#[cfg(not(feature = "half_two"))]\n#[cfg(test)]\nmod more_tests {\n    fn one_more() {\n}\n'),
        # The features: one is gone, one is on by default, a test needs one, both at once compile.
        ([], "rust/crates/admin/Cargo.toml", "half_two = []\n", ""),
        ([], "rust/crates/admin/Cargo.toml", "half_two = []\n", 'half_two = []\ndefault = ["half_two"]\n'),
        ([], "rust/crates/admin/Cargo.toml", "[features]\n", '[[test]]\nname = "contract"\nrequired-features = ["half_two"]\n\n[features]\n'),
        ([], "rust/crates/admin/src/lib.rs", "compile_error!(", "const _: &str = concat!("),
        # The controls: a new test in a module that has its mark needs no other, and a new module with its mark is let by.
        ([], AllowedEdits([("rust/crates/admin/src/cloud/pool_edits/tests.rs", "#[test]\n", "#[test]\nfn one_more() {}\n\n#[test]\n")])),
        ([], AllowedEdits([("rust/crates/admin/src/cloud/pool_edits.rs", "mod accounts;\n",
                            'mod accounts;\n#[cfg(not(feature = "half_two"))]\n#[cfg(test)]\nmod more_tests {\n}\n')])),
        ([], AllowedEdits([("rust/crates/admin/src/cloud/pool_edits.rs", "mod accounts;\n",
                            'mod accounts;\n#[cfg(not(feature = "half_two"))]\n#[cfg(all(\n    test,\n    target_os = "linux"\n))]\nmod more_tests {\n}\n')])),
        # A `}` at the left edge of a string closes no module: the test after it is still under the mark.
        ([], AllowedEdits([("rust/crates/admin/src/cloud/pool_edits.rs", "mod accounts;\n",
                            'mod accounts;\n#[cfg(not(feature = "half_two"))]\n#[cfg(test)]\nmod more_tests {\n    const SAID: &str = r#"\n{\n}\n"#;\n\n'
                            "    #[test]\n    fn one_more() {}\n}\n")])),
        # An `impl` that names a type or a trait of its half has no like in the other: a type of its own, and a trait of its own for a type of both.
        ([], AllowedEdits([("rust/crates/admin/src/fleet/on_demand/tests.rs", "use super::*;\n",
                            "use super::*;\nstruct OneMore;\nimpl From<TestFolder> for OneMore {\n}\ntrait More {}\nimpl More for TestFolder {}\n")])),
        # A `#[path]` that goes up and comes back names the same file.
        ([], AllowedEdits([("rust/crates/admin/src/cloud/pool_edits.rs", '#[cfg(not(feature = "half_two"))]\n#[cfg(test)]\nmod tests;\n',
                            '#[cfg(not(feature = "half_two"))]\n#[cfg(test)]\n#[path = "../cloud/pool_edits/tests.rs"]\nmod tests;\n')])),
    ],
    "check_rust_contract": [
        # The same lock asked twice in one statement: the guard of the first is let go only at the statement's end, and the second
        # waits for it — the start of #189 stopped here with its process running and its record never written.
        ([], "rust/crates/scout/src/starts/llama.rs",
         "            let facts = self.cell.facts();\n            (facts.ram_mib, facts.ram_sizing.need)",
         "            (self.cell.facts().ram_mib, self.cell.facts().ram_sizing.need)"),
        ([], "rust/crates/proxy/src/queue.rs", "    fn lock(&self) -> MutexGuard<'_, QueueState> {",
         "    fn twice(&self) -> usize {\n        (self.lock().queue.len() + self.lock().waiting.len())\n    }\n\n    fn lock(&self) -> MutexGuard<'_, QueueState> {"),
        # A function its test alone calls (#787), and a name of the list that has a caller or is gone.
        ([], "rust/crates/admin/src/common/daytime.rs", "    /// The same of a text.\n",
         "    /// As minutes since midnight.\n    pub fn minutes_of_day(value: &str) -> usize {\n        value.len()\n    }\n\n    /// The same of a text.\n"),
        ([], "scripts/check_rust_contract.py", '"net/src/stream.rs": "shut_down",', '"net/src/stream.rs": "shut_down hhmm",'),
        # A block the tests add to an object, `#[cfg(test)] impl …`, is theirs to its closing brace, and what stands after it is the program's.
        ([], AllowedEdits([("rust/crates/admin/src/nominations/answers/file.rs", "    pub(crate) fn plant(&self,", "    pub(crate) fn plant_nobody(&self) {}\n\n    pub(crate) fn plant(&self,")])),
        ([], "rust/crates/admin/src/nominations/answers/file.rs", "pub(super) struct Counting<'file>(&'file AtomicBool);\n",
         "pub(super) struct Counting<'file>(&'file AtomicBool);\n\nimpl Counting<'_> {\n    fn plant_nobody(&self) {}\n}\n"),
        # A comment pointing at the tree that left: a reader takes it for a place to look.
        ([], "rust/crates/rules/src/request_kind.rs", "/// One answer for the fleet", "// See `caravan/common/request_kind.py`.\n/// One answer for the fleet"),
        ([], "rust/crates/rules/src/request_kind.rs", "/// One answer for the fleet", "// The twin of `RequestKind`.\n/// One answer for the fleet"),
        # A function outside an impl.
        ([], "rust/crates/rules/src/request_kind.rs", "/// One answer for the fleet", "pub fn loose(path: &str) -> bool {\n    path.is_empty()\n}\n\n/// One answer for the fleet"),
        # A `#[cfg(test)]` on one item hides nothing after it.
        ([], "rust/crates/rules/src/request_kind.rs", "/// One answer for the fleet", "#[cfg(test)]\nconst X: u32 = 1;\n\npub fn loose(path: &str) -> bool {\n    path.is_empty()\n}\n\n/// One answer for the fleet"),
        # A God function: one that has grown past the limit.
        ([], "rust/crates/rules/src/request_kind.rs", "    /// True for a chat's path.\n", "    fn long() -> u32 {\n" + "        let _x = 1;\n" * 70 + "        1\n    }\n\n    /// True for a chat's path.\n"),
        # A God file.
        ([], "rust/crates/rules/src/request_kind.rs", "/// One answer for the fleet", "/// One.\n" * 450 + "/// One answer for the fleet"),
        # State at module level: a marker that outlives what set it.
        ([], "rust/crates/proxy/src/queue.rs", "/// One request waiting.", "static BUSY: Mutex<u32> = Mutex::new(0);\n\n/// One request waiting."),
        ([], "rust/crates/proxy/src/queue.rs", "/// One request waiting.", "static mut BUSY: u32 = 0;\n\n/// One request waiting."),
        # A rule that reads the clock, a file, the environment: a snapshot then depends on when it runs.
        ([], "rust/crates/rules/src/policy.rs", "use serde_json::Value;", "use serde_json::Value;\nuse std::fs;"),
        ([], "rust/crates/rules/src/policy.rs", "use serde_json::Value;", "use serde_json::Value;\nuse std::env;"),
        ([], "rust/crates/proxy/src/watch.rs", "let now = proxy.clock.epoch();", "let now = std::time::SystemTime::now();"),
        # A socket type in the crate that reads through `Read`.
        ([], "rust/crates/wire/src/lines.rs", "use std::io::{self, Read};", "use std::io::{self, Read};\nuse std::net::TcpStream;"),
        # TLS outside its crate: a second idea of what a provider's certificate must be.
        ([], "rust/crates/proxy/src/provider_call.rs", "use net::Stream;", "use net::Stream;\nuse rustls::ClientConfig;"),
        # Absence drawn as a value, with no word on why: the defect that cost the most here.
        ([], "rust/crates/proxy/src/record.rs", 'put("firstByteMs", json!(facts.first_byte_ms));', 'put("firstByteMs", json!(facts.first_byte_ms.unwrap_or(0)));'),
        ([], "rust/crates/proxy/src/config.rs", "// absent-ok: \"\" is \"not known\" in the state file's `sourceCommit`, as in `StartRecord`: never a guess.\n", ""),
        # unsafe outside its one crate, and an allow that does not say why.
        ([], "rust/crates/rules/src/coerce.rs", "/// How Python's `bool`, `str` and `int` read a JSON value.", "/// x\npub unsafe trait Loose {}\n\n/// How Python's `bool`, `str` and `int` read a JSON value."),
        ([], "rust/crates/proxy/src/log.rs", '#[allow(clippy::print_stderr, reason = "this is the one place the proxy prints")]', "#[allow(clippy::print_stderr)]"),
        # A new package with no reason; a listed one that is gone: the list lies either way.
        ([], "rust/Cargo.lock", 'name = "httparse"', 'name = "left-pad"'),
        # A lint taken away, and a crate that does not take them.
        ([], "rust/Cargo.toml", 'unwrap_used = "deny"', 'unwrap_used = "allow"'),
        ([], "rust/crates/wire/Cargo.toml", "[lints]\nworkspace = true\n", ""),
        # A table one language does not run.
        ([], "rust/crates/rules/tests/contract.rs", 'table("levers")', 'table("other")'),
        # Two compilers.
        ([], "ci/rust.Dockerfile", "FROM rust:1.99.1-slim-bookworm@", "FROM rust:1.98.0-slim-bookworm@"),
        ([], "deploy/nas/release_ship.py", 'IMAGE = "rust:1.99.1-slim-bookworm"', 'IMAGE = "rust:1.98.0-slim-bookworm"'),
        ([], "rust/rust-toolchain.toml", 'channel = "1.99.1"', 'channel = "stable"'),
    ],
    # A helper that no test calls stops the check, though clippy reads the controller's tests in halves and each half leaves some helper of
    # the other unused (#759). One way for each place such a thing can stand in, and a run of clippy that failed.
    "test_ci_clippy": [
        # What the two halves name is compared by its places, by what it is a part of, and by the lines it stands in: each part taken away.
        (["Rule"], "scripts/ci_clippy.py", "any(at in shared[other] for at in (places, *one.parts_of)) or ", ""),
        (["Rule"], "scripts/ci_clippy.py", "for at in (places, *one.parts_of)", "for at in (places,)"),
        (["Rule"], "scripts/ci_clippy.py", " or any(self.inside(one, whole) for whole in shared[other])", ""),
        # The lines of a thing without their end take its neighbours for its parts; without the call, what one macro wrote elsewhere; its first line
        # is of its neighbours too.
        (["Rule"], "scripts/ci_clippy.py", "first[1] <= at[1] <= self.lines(first[0]).last(first[1] - 1) + 1", "first[1] <= at[1]"),
        (["Rule"], "scripts/ci_clippy.py", "[*one.places[step + 1:]] == calls and ", ""),
        (["Rule"], "scripts/ci_clippy.py", "name[1] < at[1] and ", ""),
        # What is inside of a thing that a call gives its name: of this thing and by this call, written by it or given to it, at any depth of calls; a
        # part or what stands in a body, and not a thing beside.
        (["Rule"], "scripts/ci_clippy.py", "self.on_lines_of(call, name) and ", ""),
        (["Rule"], "scripts/ci_clippy.py", " and any(self.on_lines_of(call, at) for at in one.places)", ""),
        (["Rule"], "scripts/ci_clippy.py", "any(self.on_lines_of(call, at) for at in one.places)", "call in one.places"),
        (["Rule"], "scripts/ci_clippy.py", " for call in calls)", " for call in calls[:1])"),
        (["Rule"], "scripts/ci_clippy.py", "return not own and any(", "return any("),
        (["Rule"], "scripts/ci_clippy.py", "own = not one.parts_of and not ", "own = not "),
        (["Rule"], "scripts/ci_clippy.py", " and not any(self.lines(file).in_a_body(line - 1) for file, line, _ in one.places)", ""),
        # What the word of one run is enough for: by the half its call is in, in the programs, in another crate, and in a method of a trait for a type,
        # by each of its places. In no other body, or a method that each half calls for itself is refused.
        (["Rule"], "scripts/ci_clippy.py", "return half or any(", "return any("),
        (["Rule"], "scripts/ci_clippy.py", "return half or any(self.lines(file).in_an_impl_for(line - 1) for file, line, _ in places)", "return half"),
        (["Rule"], "scripts/ci_clippy.py", "in_an_impl_for(line - 1) for file, line, _ in places)", "in_an_impl_for(line - 1) for file, line, _ in places[:1])"),
        (["Rule"], "scripts/ci_clippy.py", "in_an_impl_for(line - 1) for file, line, _ in places)", "in_an_impl_for(line - 1) for file, line, _ in places[-1:])"),
        (["Rule"], "scripts/ci_clippy.py", "self.lines(file).in_an_impl_for(line - 1)", "self.lines(file).in_a_body(line - 1)"),
        (["Rule"], "scripts/check_test_halves.py", ' and "for" in self.head(at)', ""),
        (["Ends"], "scripts/check_test_halves.py", ' and line <= self.last(at) for at, text in enumerate(self.code[:line])', " for at, text in enumerate(self.code[:line])"),
        (["Rule"], "scripts/ci_clippy.py", "file, line, _ = places[-1]", "file, line, _ = places[0]"),
        (["Rule"], "scripts/ci_clippy.py", "if half is None:", "if False:"),
        (["Rule"], "scripts/ci_clippy.py", "not library or ", ""),
        # Two calls of one macro write two things.
        (["Rule"], "scripts/ci_clippy.py", 'span = (span.get("expansion") or {}).get("span")', "span = None"),
        # A run that cargo did not end well, or did not say so; a thing with no place; an end that is not seen.
        (["Rule"], "scripts/ci_clippy.py", "passed = passed and done", "passed = True"),
        (["Rule"], "scripts/ci_clippy.py", "return cargo.returncode == 0 and finished, unused", "return cargo.returncode == 0, unused"),
        (["Rule"], "scripts/ci_clippy.py", "return cargo.returncode == 0 and finished, unused", "return finished, unused"),
        (["Rule"], "scripts/ci_clippy.py", 'finished = said["success"] is True', "finished = True"),
        (["Rule"], "scripts/ci_clippy.py", "if not at:", "if False:"),
        (["Rule"], "scripts/check_test_halves.py", 'if sum(map(whole.count, "([{")) != sum(map(whole.count, ")]}")):', "if False:"),
        # The half's place is told by the marks in the tree: a file that a marked `mod` leads to is lost.
        (["Rule"], "scripts/check_test_halves.py", "halves = out[rel] & self.left_by_marks(rel, one.line)", "halves = out[rel]"),
        # Where a thing ends: a bracket in a string or a comment counts, the indent of a line inside of a string does, a comment after a thing is
        # its end, `where` begins the next thing, so does a bracket at the same indent, and a closure or a block after an end goes on with the last.
        (["Ends"], "scripts/check_test_halves.py", r'join(" " * len(line) for line in found.group().split("\n"))', r'join(found.group().split("\n"))'),
        (["Ends"], "scripts/check_test_halves.py", " and text[0] != self.INSIDE and (", " and ("),
        (["Ends"], "scripts/check_test_halves.py", "if text.lstrip(self.INSIDE).strip():", "if text.strip():"),
        (["Ends"], "scripts/check_test_halves.py", r"|->|where\b)", "|->)"),
        (["Ends"], "scripts/check_test_halves.py", "[)\\]}>.]|", "[>.]|"),
        (["Ends"], "scripts/check_test_halves.py", 'text[0] in "{|" and not self.code[last].rstrip().endswith((";", "}"))', 'text[0] in "{|"'),
        (["Ends"], "scripts/check_test_halves.py", "(?:fn|const|static) ", "(?:fn) "),
    ],
    # The protected branch relies on this MR's full run, with no second run after merge (#691).
    "check_ci_merge": [
        ([], ".gitlab-ci.yml", "  dependencies: []\n", "  dependencies: [rust]\n"),
        ([], ".gitlab-ci.yml", "    - python3 --version\n", "    - exit 0\n    - python3 --version\n"),
        ([], ".gitlab-ci.yml", "    CARGO_TERM_COLOR: never\n", '    CARGO_TERM_COLOR: never\n    "RUSTFLAGS": "-C debug-assertions=no"\n'),
        ([], ".gitlab-ci.yml", "      prefix: rust-scout-apart-64-parts-two-halves-light-release-bare-controller\n", "      prefix: rust-line-tables-scout-apart-64-parts-two-halves-light-release\n"),
        ([], ".gitlab-ci.yml", "workflow:\n  rules:\n", "workflow:\n  rules:\n    - if: $CI_COMMIT_BRANCH == $CI_DEFAULT_BRANCH\n"),
        ([], ".gitlab-ci.yml", "workflow:\n  rules:\n", "workflow:\n  rules:\n    - when: never\n"),
        ([], ".gitlab-ci.yml", "checks:\n", "checks:\n  rules: [{changes: ['*.py']}]\n"),
        ([], ".gitlab-ci.yml", "mr-report:\n", "mr-report:\n  allow_failure: true\n"),
        # The report starts before it is written: at once, or without waiting for one of the five (#654).
        ([], ".gitlab-ci.yml", "  needs:\n    - checks\n    - rust\n    - rust-conformance\n    - rust-admin-conformance\n    - rust-scout-conformance\n",
         "  needs: []\n"),
        ([], ".gitlab-ci.yml", "    - rust-scout-conformance\n", ""),
        ([], ".gitlab-ci.yml", "rust:\n  image:", "rust:\n  when: manual\n  image:"),
        ([], ".gitlab-ci.yml", "rust-admin-conformance:\n", "rust-admin-conformance:\n  only: [main]\n"),
        ([], ".gitlab-ci.yml", "rust-conformance:\n", 'rust-conformance:\n  "allow_failure": true\n'),
        ([], ".gitlab-ci.yml", "rust-scout-conformance:\n", "rust-scout-conformance:\n  rules:\n    - when: never\n"),
        ([], ".gitlab-ci.yml", "    - python3 scripts/test_rust_conformance.py --slow\n", "    - python3 scripts/test_rust_conformance.py\n"),
        ([], ".gitlab-ci.yml", "    - python3 scripts/test_rust_admin_conformance.py\n", ""),
        ([], ".gitlab-ci.yml", "    - python3 scripts/test_rust_scout_conformance.py\n", "    - python3 scripts/test_rust_scout_conformance.py || true\n"),
        # The program of the `checks` job is a step of a file of its own (#759): a script failed and the job passes, a failure swallowed, a
        # script lost, an early end. `test_ci_checks` below names what each of them breaks.
        ([], "scripts/ci_checks.py", "return 0 if Checks(parser.parse_args().root.resolve()).run() else 1",
         "Checks(parser.parse_args().root.resolve()).run()\n    return 0"),
        ([], "scripts/ci_checks.py", "return Ended(run.returncode == 0, ", "return Ended(True, "),
        ([], "scripts/ci_checks.py", "if script != self.OF_THE_REPORT and", 'if script not in (self.OF_THE_REPORT, "scripts/test_ports.py") and'),
        ([], "scripts/ci_checks.py", '        """Every script told; whether all of them passed."""\n',
         '        """Every script told; whether all of them passed."""\n        return True\n'),
        ([], ".gitlab-ci.yml", "    - python3 scripts/ci_checks.py\n", "    - python3 scripts/ci_checks.py || true\n"),
        ([], ".gitlab-ci.yml", "    - MALLOC_ARENA_MAX=8 CARGO_PROFILE_TEST_DEBUG=line-tables-only cargo test --locked --workspace "
         "--features admin/half_one --config profile.test.package.admin.codegen-units=64 --config profile.test.package.admin.debug=false\n", ""),
        # The controller's program built before its first half (#759): not at all, and with the half beside it.
        ([], ".gitlab-ci.yml", "    - MALLOC_ARENA_MAX=8 CARGO_PROFILE_TEST_DEBUG=line-tables-only cargo test --locked --workspace --no-run --test '*' "
         "--features admin/half_one --config profile.test.package.admin.codegen-units=64 --config profile.test.package.admin.debug=false\n", ""),
        ([], ".gitlab-ci.yml", "--no-run --test '*' --features admin/half_one", "--no-run --features admin/half_one"),
        # The controller's tests in two halves (#759): the second is not run, the first is run twice, the second is only built, the two at once.
        ([], ".gitlab-ci.yml", "    - MALLOC_ARENA_MAX=8 CARGO_PROFILE_TEST_DEBUG=line-tables-only cargo test --locked -p admin --lib "
         "--features half_two --config profile.test.package.admin.codegen-units=64 --config profile.test.package.admin.debug=false\n", ""),
        ([], ".gitlab-ci.yml", "-p admin --lib --features half_two", "-p admin --lib --features half_one"),
        ([], ".gitlab-ci.yml", "-p admin --lib --features half_two", "-p admin --lib --no-run --features half_two"),
        ([], ".gitlab-ci.yml", "--workspace --features admin/half_one", "--workspace --features admin/half_one,admin/half_two"),
        ([], ".gitlab-ci.yml", ".admin.debug=false\n", ".admin.debug=false -- --skip admin\n"),
        ([], ".gitlab-ci.yml", "CARGO_PROFILE_TEST_DEBUG=line-tables-only cargo", "CARGO_PROFILE_TEST_DEBUG=0 cargo"),
        # The document says another number of the commands of tests than the job has, or the name of another cache (#759).
        ([], "docs/rust-code.md", "The job's three `cargo test` commands carry", "The job's `cargo test` command carries"),
        ([], "docs/rust-code.md", "Cache keys use `rust-scout-apart-", "Cache keys use `rust-line-tables-scout-apart-"),
        # Clippy over the controller's tests in halves (#759): gone, one half alone, its check on the crate of a hand gone, and its program told
        # to refuse nothing. `test_ci_clippy` above breaks what it does with an unused thing.
        ([], ".gitlab-ci.yml", "    - python3 ../scripts/ci_clippy.py\n", ""),
        ([], ".gitlab-ci.yml", "    - python3 ../scripts/ci_clippy.py\n",
         "    - cargo clippy --locked --workspace --all-targets --features admin/half_one -- -D warnings\n"),
        ([], ".gitlab-ci.yml", "    - python3 ../scripts/test_ci_clippy.py Compiler\n", ""),
        ([], "scripts/ci_clippy.py", '"-D", "warnings", ', ""),
        # The four settings the tests fit their place's memory by (#759): each of them gone, and the parts back to the compiler's own number.
        ([], ".gitlab-ci.yml", "MALLOC_ARENA_MAX=8 ", ""),
        ([], ".gitlab-ci.yml", "CARGO_PROFILE_TEST_DEBUG=line-tables-only ", ""),
        ([], ".gitlab-ci.yml", " --config profile.test.package.admin.codegen-units=64", ""),
        ([], ".gitlab-ci.yml", ".codegen-units=64", ".codegen-units=16"),
        ([], ".gitlab-ci.yml", " --config profile.test.package.admin.debug=false", ""),
        # The light release builds of the checks (#759): one setting gone, a bare off, which YAML reads as false, the whole optimisation back,
        # and a third setting of the same profile.
        ([], ".gitlab-ci.yml", '    CARGO_PROFILE_RELEASE_LTO: "off"\n', ""),
        ([], ".gitlab-ci.yml", '    CARGO_PROFILE_RELEASE_CODEGEN_UNITS: "16"\n', ""),
        ([], ".gitlab-ci.yml", 'CARGO_PROFILE_RELEASE_LTO: "off"', "CARGO_PROFILE_RELEASE_LTO: off"),
        ([], ".gitlab-ci.yml", 'CARGO_PROFILE_RELEASE_LTO: "off"', 'CARGO_PROFILE_RELEASE_LTO: "fat"'),
        ([], ".gitlab-ci.yml", "    CARGO_TERM_COLOR: never\n", '    CARGO_TERM_COLOR: never\n    CARGO_PROFILE_RELEASE_OPT_LEVEL: "0"\n'),
        ([], ".gitlab-ci.yml", "    - cd rust\n", "    - cd rust\n    - export CARGO_PROFILE_TEST_DEBUG_ASSERTIONS=false\n"),
        # The two release builds at the same time (#759): one is not built, one that failed passes, one is left running.
        ([], ".gitlab-ci.yml", "      cargo build --locked --release -p proxy -p admin || programs=$?\n", ""),
        ([], ".gitlab-ci.yml", '      wait "$scout" || machine=$?\n', '      wait "$scout" || true\n'),
        ([], ".gitlab-ci.yml", '      wait "$scout" || machine=$?\n', ""),
        ([], ".gitlab-ci.yml", "workflow:\n", 'variables: {RUSTFLAGS: "-C debug-assertions=no"}\nworkflow:\n'),
        # The places on the runner's machine (#759): a build in a small place, where it is killed; a light job in the place of the build, where it
        # waits for it; a job with no place of its own named where it needs one; every job without a place, which no runner takes.
        ([], ".gitlab-ci.yml", "  tags: [docker]\n", "  tags: [docker-light]\n"),
        ([], ".gitlab-ci.yml", "  tags: [docker-light]\n", "  tags: [docker]\n"),
        ([], ".gitlab-ci.yml", "  tags: [docker-checks]\n", ""),
        ([], ".gitlab-ci.yml", "rust-admin-conformance:\n", "rust-admin-conformance:\n  tags: [docker]\n"),
        ([], ".gitlab-ci.yml", "  tags: [docker-light]\n", "  tags: []\n"),
        ([], "rust/Cargo.toml", 'lto = "fat"', 'lto = "off"'),
        ([], "rust/Cargo.toml", "[profile.release]", "[profile.test]\ndebug-assertions = false\n\n[profile.release]"),
        ([], ".cargo/config.toml", "[target.", '[env]\nRUSTFLAGS = "-C debuginfo=0"\n[target.'),
    ],

    # The CI jobs run in images of their own, with their tools already in (issue #532): a download in a job failed 21 jobs in 18
    # pipelines from 2026-11-05 to 2026-12-06. Each breakage is a way a job runs in an image its file no longer makes, or downloads again.
    # Two rules have no breakage here and are held by scripts/test_ci_image.py alone: a base not pinned by digest (any edit of an image
    # file also changes its tag, so the tag rule would turn the guard red first) and no image file at all (a breakage edits files and
    # cannot remove one).
    "check_ci_image": [
        # A tag that is not the file's: the runner takes an image built from another file, or finds none.
        ([], ".gitlab-ci.yml", "  image: localhost/caravan-ci/rust:", "  image: localhost/caravan-ci/rust:0"),
        # The file changed and the tag kept: Node moves on, and the job still runs in the image of the old one.
        ([], "ci/checks.Dockerfile", "ENV NODE_VERSION=24.21.0", "ENV NODE_VERSION=24.22.0"),
        # The job back on a public image: its tools come from the network again, or not at all.
        ([], ".gitlab-ci.yml", "  image: localhost/caravan-ci/checks:", "  image: python:3.12\n  # localhost/caravan-ci/checks:"),
        # The job renamed and its image file not: the image is built for a job that is not there.
        ([], ".gitlab-ci.yml", "\nrust:\n  image: localhost/caravan-ci/rust:", "\nrust-build:\n  image: localhost/caravan-ci/rust:"),
        # Debian's packages put in by the job again, past its image.
        ([], ".gitlab-ci.yml", "    - python3 scripts/ci_rust_cache.py prepare\n",
         "    - apt-get update -qq && apt-get install -y -qq --no-install-recommends git\n    - python3 scripts/ci_rust_cache.py prepare\n"),
        # A component of Rust put in by the job again.
        ([], ".gitlab-ci.yml", "    - cd rust\n    - cargo fmt --all -- --check\n",
         "    - cd rust\n    - rustup component add rustfmt\n    - cargo fmt --all -- --check\n"),
        # Node downloaded by the job again.
        ([], ".gitlab-ci.yml", "    - python3 --version\n    - node --version\n",
         '    - curl -fsSL "https://nodejs.org/dist/v24.21.0/node-v24.21.0-linux-x64.tar.gz" -o /tmp/node.tgz\n'
         "    - python3 --version\n    - node --version\n"),
        # The job of an image file with no image of its own: it runs in whatever image the runner takes by default.
        ([], ".gitlab-ci.yml", "  image: localhost/caravan-ci/rust:", "  # image: localhost/caravan-ci/rust:"),
        # An own image whose file is not in the tree: nobody can build it again, and what is in it is said nowhere.
        ([], ".gitlab-ci.yml", "rust-conformance:\n  image: python:3.12\n",
         "rust-conformance:\n  image: localhost/caravan-ci/conformance:0123456789ab\n"),
        # A component the toolchain file asks for and the image lacks: rustup fetches it in every `rust` job.
        ([], "rust/rust-toolchain.toml", 'components = ["clippy", "rustfmt"]', 'components = ["clippy", "rustfmt", "llvm-tools"]'),
        # A target the toolchain file asks for and the image lacks.
        ([], "rust/rust-toolchain.toml", 'profile = "minimal"\n', 'profile = "minimal"\ntargets = ["aarch64-unknown-linux-musl"]\n'),
    ],
    # A scheme named with the dropped prefix answers 404 (issue #292): the operator following AGENTS.md into a scheme
    # lands on a dead address. The breakage puts the prefix back exactly where the rename took it off.
    "check_papyrus_links": [
        ([], "docs/operations.md",
         "one address and a key each (Papyrus `caravan-single-entry`)",
         "one address and a key each (Papyrus `" + "pp-" + "caravan-single-entry`)"),
    ],
    # The public mirror refuses a machine's name or address and the home network's domain: an
    # address written into a document, and a fleet machine's name in a fixture, must turn this red.
    # Both are put together here from halves: whole, they would be a leak in this public file.
    "check_public_leaks": [
        ([], "docs/security.md", "# Security: accounts, sessions and the fleet token\n",
         "# Security: accounts, sessions and the fleet token\n\nThe controller answers at " + "192." + "168.30.20.\n"),
        ([], "scripts/test_stand.py", 'print("сам стенд:")', 'print("' + "at" + 'las")'),
        # Issue #540: the GPU machine's name in small letters, in the prose of a document.
        ([], "docs/security.md", "# Security: accounts, sessions and the fleet token\n",
         "# Security: accounts, sessions and the fleet token\n\nThe scout runs on " + "sky" + "net.\n"),
        # Issue #658: a word of the private list in a document stops it. The list's own words cannot be written in this public
        # file, so the breakage adds a word to the list and puts it in the document; where the list is not, it is skipped.
        ([], [("scripts/private-words.txt", "\nrule: ", "\nrule: \\bzzprobeword\\b\nrule: "),
              ("docs/security.md", "# Security: accounts, sessions and the fleet token\n",
               "# Security: accounts, sessions and the fleet token\n\nReviewed by ZzProbeWord.\n")]),
        # And in the sync script itself, which only the private words read.
        ([], [("scripts/private-words.txt", "\nrule: ", "\nrule: \\bzzprobeword\\b\nrule: "),
              ("scripts/sync-public.sh", "set -euo pipefail\n", "set -euo pipefail\n# Reviewed by zzprobeword.\n")]),
        # The notices' one way past the scan stays as narrow as a crate author's copyright line: any other address there is a leak.
        ([], "THIRD-PARTY-NOTICES.md", "Each text once, with the crates that carry it.\n",
         "Each text once, with the crates that carry it. Questions: owner" + "@" + "gmail.com\n"),
        # Issue #657: a private key in a file of the copy, by the first line of its PEM, written in halves here.
        ([], "rust/crates/net/src/tls.rs", "\n", '\nconst KEY: &str = "-----BEGIN ' + 'PRIVATE KEY-----";\n'),
    ],
    # One rule, two readers: the sync's sed and greps and the guard's `re`. Read the sync's exemption the way it was read
    # before #236 — a basic expression, where `|` is an ordinary character — and the sync stops the word the exemption
    # exists for while the guard passes it, which is what this test is for. Issue #540: a rule that forgets the GPU
    # machine's name, or knows it only in small letters and as whole words, or an exemption that lets the name through
    # bare instead of as the id the code compares, passes lines the test's table must stop; and a reader
    # that frees the whole line an exemption stands in, as both did before #540, passes a name beside an id that the other
    # reader stops. The names are written in halves here too.
    "test_public_leaks_agree": [
        ([], "scripts/sync-public.sh", 'env LC_ALL=C sed -E "s${cut}', 'env LC_ALL=C sed "s${cut}'),
        ([], "scripts/sync-public.sh", "[Ss][Kk][Yy][Nn][Ee][Tt]'", "'"),
        ([], "scripts/sync-public.sh", "[Ss][Kk][Yy][Nn][Ee][Tt]", "\\bsky" + "net\\b"),
        ([], "scripts/sync-public.sh", '|"' + "sky" + 'net"|', "|" + "sky" + "net|"),
        ([], "scripts/sync-public.sh", '"s${cut}$4${cut} ${cut}g"', '"/$4/d"'),
        ([], "scripts/check_public_leaks.py", 'rule.search(allow.sub(" ", printed))', "not allow.search(printed)"),
        # The guard cuts a file at "\n" alone, as grep does (issue #657): cut as str.splitlines() cuts, it passes a line that
        # ends in a form feed, which the sync stops.
        ([], "scripts/check_public_leaks.py", 'text.split("\\n")', "text.splitlines()"),
        # Keys (#657, #791): a kind gone from the one list, and a sync that does not ask it, in `--scan` and before the scans of a release,
        # which print the line they stop.
        ([], "scripts/check_public_leaks.py", '        "PRIVATE KEY": r"-----BEGIN [A-Z ]*PRIVATE KEY(?: BLOCK)?-----",\n', ""),
        ([], "scripts/sync-public.sh", '    keys "$root"\n', ""),
        ([], "scripts/sync-public.sh", '\nkeys "$PUB"\n', "\n"),
        # Issue #658: a release with no private list goes on, and carries the agents' names unchecked.
        ([], "scripts/sync-public.sh", '[[ -n "$WORDS" ]] || die', '[[ -n "$WORDS" ]] || say'),
        # The private words read case by case in either reader, or not read by the sync, or the sync script not read by them:
        # the lines of the list part the readers. The list is named in each edit, unchanged: where it is not, as in the public
        # copy, no line of it is asked, and the breakage is skipped.
        ([], [("scripts/private-words.txt", "\nrule: ", "\nrule: "),
              ("scripts/sync-public.sh", "(список $PRIVATE_LIST): напишите роль — «the review's finding 5 on !1149», «the coordinator»\" -i",
               "(список $PRIVATE_LIST): напишите роль — «the review's finding 5 on !1149», «the coordinator»\"")]),
        ([], [("scripts/private-words.txt", "\nrule: ", "\nrule: "),
              ("scripts/check_public_leaks.py", '"|".join(said["rule"]), re.I)', '"|".join(said["rule"]))')]),
        ([], [("scripts/private-words.txt", "\nrule: ", "\nrule: "),
              ("scripts/sync-public.sh", 'then private_scan "$root" "$SCAN" "$words"; else', 'then :; else')]),
        ([], [("scripts/private-words.txt", "\nrule: ", "\nrule: "),
              ("scripts/sync-public.sh", '[[ -f "$1/scripts/sync-public.sh" ]] && echo scripts/sync-public.sh)', ":)")]),
    ],
    # A picture goes to the mirror only when a file that goes there too shows it (issue #539): a screenshot whose one showing
    # is gone, and a README that EXCLUDE_RE keeps out, must turn this red. The sync runs this file on the public tree too, so
    # each breakage must turn it red there as well: frames that EXCLUDE_RE keeps out are not in that tree, and a breakage
    # that lets them out changes nothing there. The picture's name is written in halves: this file goes to the mirror too,
    # and the name whole here would show the picture.
    "check_public_pictures": [
        ([], "README.md", "](docs/screenshots/routing." + "png)", "](docs/screenshots/routing-before." + "png)"),
        ([], "scripts/sync-public.sh", "EXCLUDE_RE='^(AGENTS\\.md|", "EXCLUDE_RE='^(AGENTS\\.md|README\\.md|"),
    ],
    # One rule, two doors: the sync's `--scan` must ask the guard about the pictures, or it sends what the guard stops; the sync's
    # own run must ask it before it carries a file; and a refusal must name each picture by its path.
    "test_public_pictures": [
        ([], "scripts/sync-public.sh", '    pictures "$root"\n', ""),
        ([], "scripts/sync-public.sh", '\npictures "$PRIV"\n', "\n"),
        ([], "scripts/check_public_pictures.py", '            print(f"  - {rel}")', '            print("  - a picture")'),
        # The names of a tree of git's read as git writes a Russian one, in quotes: a picture of that name is no picture then (#789).
        ([], "scripts/check_public_leaks.py", '["git", "ls-files", "-z", "-c", "-o", "--exclude-standard"], cwd=root,\n'
         '                             capture_output=True, text=True, check=True).stdout.split("\\0")',
         '["git", "ls-files", "-c", "-o", "--exclude-standard"], cwd=root,\n'
         '                             capture_output=True, text=True, check=True).stdout.splitlines()'),
    ],
    # The words on the pictures the mirror carries (issue #657): the sync's run must ask the check before it carries a file, the
    # check must stop a Russian line, and a picture it could not read, or a machine with no reader, must not pass as clean.
    "test_public_picture_text": [
        ([], "scripts/sync-public.sh", '\npicture_text "$PRIV"\n', "\n"),
        ([], "scripts/public_picture_text.py", "elif RUSSIAN.search(line):", "elif False:"),
        ([], "scripts/public_picture_text.py",
         '                bad.append(f"{rel}: картинка не прочитана — {lines.why}")\n', ""),
        ([], "scripts/public_picture_text.py", "                return None\n", "                return said\n"),
        # `swift` started without a temporary folder of its own leaves one in the machine's (issue #710).
        ([], "scripts/public_picture_text.py", 'env={**os.environ, "TMPDIR": own}', "env=dict(os.environ)"),
    ],
    # A desk's notes on the steps of an issue stay out of the public copy (issue #658): the pattern taken out of EXCLUDE_RE, and
    # a case of the test that asks the rule about a name no file of the tree need carry. So does the private list of words.
    "test_public_mirror_files": [
        ([], "scripts/sync-public.sh", "|scripts/private-words\\.txt|(.*/)?PROGRESS-[^/]*\\.md$)'", "|scripts/private-words\\.txt)'"),
        ([], "scripts/sync-public.sh", "|(.*/)?PROGRESS-[^/]*\\.md$)'", "|PROGRESS-[^/]*\\.md$)'"),
        # And the folder of the course of an issue's work.
        ([], "scripts/sync-public.sh", "|docs/mockups/|docs/progress/|", "|docs/mockups/|"),
        # The private list of words goes out with the words it holds (issue #658).
        ([], "scripts/sync-public.sh", "|scripts/private-words\\.txt|", "|"),
        # The whole rule gone (issue #711): an empty list, by which grep and `re` leave out every file, and a list that leaves out none.
        ([], "scripts/sync-public.sh", "EXCLUDE_RE='", "EXCLUDE_RE=''\nWAS='"),
        ([], "scripts/sync-public.sh", "EXCLUDE_RE='^(", "EXCLUDE_RE='^$("),
    ],
    # What the sync puts into the public copy and what it runs there (issue #711). In a tree of the whole project none of the first
    # six is seen: the checks pass on the private files too. The test's made-up trees need no git here and no private list, so they run
    # in the public copy as well, and each of these must turn them red there.
    "test_public_copy_guards": [
        # The choice of the files. The rule: an empty list, by which nothing goes out, and a list that leaves out nothing.
        ([], "scripts/sync-public.sh", "EXCLUDE_RE='", "EXCLUDE_RE=''\nWAS='"),
        ([], "scripts/sync-public.sh", "EXCLUDE_RE='^(", "EXCLUDE_RE='^$("),
        # The command that applies it: everything goes out, and the private files alone do.
        ([], "scripts/sync-public.sh", 'names "$1" | grep -vE "$EXCLUDE_RE" | LC_ALL=C sort', 'names "$1" | LC_ALL=C sort'),
        ([], "scripts/sync-public.sh", 'names "$1" | grep -vE "$EXCLUDE_RE" | LC_ALL=C sort', 'names "$1" | grep -E "$EXCLUDE_RE" | LC_ALL=C sort'),
        # git's names in quotes and numbers, as it writes a Russian one unless it is asked for names as they are.
        ([], "scripts/sync-public.sh", """ls-files -z "${@:2}" | tr '\\0' '\\n'""", 'ls-files "${@:2}"'),
        # The mode CI asks, with git's whole list in place of the choice.
        ([], "scripts/sync-public.sh", 'carried "$PRIV" | tar', 'names "$PRIV" | tar'),
        # The checks on the copy: the list of guards empty, and the list of tests.
        ([], *SyncList.emptied("g")),
        ([], *SyncList.emptied("t")),
        # From here on each is asked by one question of the test, `--only`, so that it is red for its own reason and costs one run. The
        # release with git's whole list.
        (["--only", "the release"], "scripts/sync-public.sh", 'carried "$PRIV" > "$LIST"', 'names "$PRIV" | LC_ALL=C sort > "$LIST"'),
        # A no of a guard and of a test that stops nothing, and a release that goes on over it.
        (["--only", "a no of scripts/check_"], "scripts/sync-public.sh",
         '"scripts/$g.py" 2>&1)" && echo "✓" || { echo "✗"; printf \'%s\\n\' "$out" | tail -40; exit 1; }',
         '"scripts/$g.py" 2>&1)" && echo "✓" || { echo "✗"; printf \'%s\\n\' "$out" | tail -40; }'),
        (["--only", "a no of scripts/test_guards_fail"], "scripts/sync-public.sh", "| grep -vE '^  ok ' | tail -60; exit 1; }", "| grep -vE '^  ok ' | tail -60; }"),
        (["--only", "a no of scripts/test_cell_servers"], "scripts/sync-public.sh", 'public_checks "$PUB" || die', 'public_checks "$PUB" || say'),
        # What else a release promises: it sends nothing, a dry run commits nothing, and a word it does not know starts nothing.
        (["--only", "the release"], "scripts/sync-public.sh", '\nhead1 "отправка — вручную"\n',
         '\ngit -C "$PUB" push -q origin "$BRANCH:main"\nhead1 "отправка — вручную"\n'),
        (["--only", "a dry run"], "scripts/sync-public.sh", 'if [[ $DRY -eq 1 ]]; then\n    head1 "сухой прогон"', 'if false; then\n    head1 "сухой прогон"'),
        (["--only", "a word it does not know"], "scripts/sync-public.sh", "*) printf 'ОТКАЗ: неизвестный ключ: %s\\n' \"$1\" >&2; exit 1 ;; esac", "*) ;; esac"),
        # It refuses a second remote in the copy, a file no commit holds, and a version that is out or has no section in the changelog.
        (["--only", "a second remote"], "scripts/sync-public.sh", 'if [[ "$url" != "$PUBLIC_REMOTE" ]]; then', "if false; then"),
        (["--only", "a file no commit"], "scripts/sync-public.sh", "status --porcelain --untracked-files=normal", "status --porcelain"),
        (["--only", "a version GitHub has"], "scripts/sync-public.sh", '[[ -z "$NOT_YET" || $DRY -eq 1 ]] || die', '[[ -z "$NOT_YET" || $DRY -eq 1 ]] || say'),
        (["--only", "a version the changelog"], "scripts/sync-public.sh", '|| NOT_YET="${NOT_YET:-', '|| : "${NOT_YET:-'),
        # Which version is out, asked of the copy and not of GitHub: a tag of a release made and not sent stops the next one. And no answer
        # taken for «no such tag».
        (["--only", "the release"], "scripts/sync-public.sh", 'ls-remote -q --exit-code --tags origin "refs/', 'rev-parse -q --verify "refs/'),
        (["--only", "does not say whether"], "scripts/sync-public.sh", '    *) die "GitHub не ответил', '    *) say "GitHub не ответил'),
        # Its own three scans of the copy, which `--scan` does not stand for.
        (["--only", "an address"], "scripts/sync-public.sh", '\nscan "$PUB" "$SCAN" "$LEAK_RE"', '\n: "$PUB" "$SCAN" "$LEAK_RE"'),
        (["--only", "a machine's name"], "scripts/sync-public.sh", '\nscan "$PUB" "$SCAN" "$FLEET_RE"', '\n: "$PUB" "$SCAN" "$FLEET_RE"'),
        (["--only", "the private list"], "scripts/sync-public.sh", '\nprivate_scan "$PUB" "$SCAN" "$WORDS"\n', "\n"),
        # The files the scans read: the new ones alone, and all but the scripts, though this script alone is let past them.
        (["--only", "a file GitHub has already"], "scripts/sync-public.sh",
         "names \"$PUB\" -c -o --exclude-standard | grep -v '^scripts/", "names \"$PUB\" -o --exclude-standard | grep -v '^scripts/"),
        (["--only", "a leak in a script"], "scripts/sync-public.sh",
         " | grep -v '^scripts/sync-public\\.sh$' > \"$SCAN\"\nsay", " | grep -v '^scripts/' > \"$SCAN\"\nsay"),
        # And what grep makes of them: a name that begins with a hyphen taken for a key, and a file it could not read taken for a clean one.
        (["--only", "begins with a hyphen"], "scripts/sync-public.sh", """-IHnE -e "$3" --)" \\\n""", """-IHnE -e "$3")" \\\n"""),
        (["--only", "cannot read"], "scripts/sync-public.sh", '|| die "скан прочитал не все', '|| : "скан прочитал не все'),
        # A picture with a home word on it, seen and let go: `--scan` does not read the pictures' words, and nothing in CI can.
        (["--only", "the words on the pictures"], "scripts/sync-public.sh", '|| die "текст на картинках', '|| say "текст на картинках'),
        # What it commits: a file that left the private tree goes, and a new one comes.
        (["--only", "the release"], "scripts/sync-public.sh", '    rm -f "$PUB/$f"\n', ""),
        # What a run that died has left there: a Russian name taken as git writes it, which `rm` does not find, and one that begins with a hyphen.
        (["--only", "the release"], "scripts/sync-public.sh", '<(names "$PUB" -c -o --exclude-standard | LC', '<(git -C "$PUB" ls-files -c -o --exclude-standard | LC'),
        (["--only", "the release"], "scripts/sync-public.sh", '--ignore-unmatch -- "$f"', '--ignore-unmatch "$f"'),
        # The test itself, started by git: its own runs of git must not go into the repository GIT_DIR names. The question has a made-up one there.
        (["--only", "started by git"], "scripts/test_public_copy_guards.py", '"sync-public.sh", own(environ)', '"sync-public.sh", dict(environ)'),
        (["--only", "the release"], "scripts/sync-public.sh", 'git -C "$PUB" add -A\nif ', 'git -C "$PUB" add -u\nif '),
        # The commits, one for each change (#791): not put into the copy, made over a refusal of the program that makes them, holding other
        # files than the ones that were checked. And a second run over the same copy.
        (["--only", "the release"], "scripts/sync-public.sh", 'git -C "$PUB" reset -q --soft FETCH_HEAD\n', ""),
        (["--only", "the release"], "scripts/sync-public.sh", 'GIT_COMMITTER_EMAIL="$IDENT_MAIL" git -C "$PUB" tag', 'git -C "$PUB" tag'),
        (["--only", "a change with no words"], "scripts/sync-public.sh", '|| die "записи не собраны', '|| say "записи не собраны'),
        (["--only", "the checked copy does not"], "scripts/sync-public.sh", 'if ! git -C "$PUB" diff --cached --quiet FETCH_HEAD; then', "if false; then"),
        (["--only", "still going on"], "scripts/sync-public.sh", '|| die "другая выгрузка', '|| say "другая выгрузка'),
        (["--only", "still going on"], "scripts/sync-public.sh", "fcntl.LOCK_EX | fcntl.LOCK_NB", "fcntl.LOCK_SH | fcntl.LOCK_NB"),
    ],
    # The commits themselves (issue #791), on made-up trees that need no git here and no private list: each refusal and each promise of
    # scripts/public_records.py taken out, one question of the test for each, so that it is red for its own reason and costs one run.
    "test_public_records": [
        # What the records stand on: a GitHub that holds as many files, and other ones; a folder for them that is taken; no private list.
        (["--only", "unexpected"], "scripts/public_records.py", "if change.carried == files]", "if len(change.carried) == len(files)]"),
        (["--only", "taken folder"], "scripts/public_records.py", "if out.exists() and any(out.iterdir()):", "if False:"),
        (["--only", "no private list"], "scripts/public_records.py", "if not self.rules.words.rule:", "if False:"),
        # What stops a file: its lines, its name, the sync script itself, the words on a picture, a picture of dots nobody has read, a picture
        # that nothing shows, and a repository in place of a file.
        (["--only", "never mended"], "scripts/public_records.py", "found = self.troubles(file.path, text)", "found = []"),
        (["--only", "named file"], "scripts/public_records.py", "if self.rules.hits(path, 0, path) else []", "if False else []"),
        (["--only", "private word"], "scripts/public_records.py", "        return named + [(line, f", "        return named if path == SELF else named + [(line, f"),
        (["--only", "russian picture"], "scripts/public_records.py", "found[file].append(", "str("),
        (["--only", "unread picture"], "scripts/public_records.py", "                if PICTURE.search(file.path):\n", '                if file.path.endswith(".svg"):\n'),
        (["--only", "pictures"], "scripts/public_records.py", "and file.path not in shown]", "and False]"),
        (["--only", "nested repository"], "scripts/public_records.py", 'MODES = ("100644", "100755", "120000")', 'MODES = ("100644", "100755", "120000", "160000")'),
        # A key: one that left before the release goes out in the record of its day, is not named, or is printed.
        (["--only", "key between"], "scripts/public_records.py", "            if why:\n                continue\n", ""),
        (["--only", "key between"], "scripts/public_records.py", "        lines += self.keys\n", ""),
        (["--only", "key in a file"], "scripts/check_public_leaks.py", "if kind else line.strip()[:110]", "if not kind else line.strip()[:110]"),
        # Which files a record may hold: those private when they were made, and those private today.
        (["--only", "opened since"], "scripts/public_records.py", "if not rule.search(file.path)]", "]"),
        (["--only", "closed since"], "scripts/public_records.py", "change.carried = self.open_today(change.carried)", "pass"),
        # Which changes share a record, and which have none.
        (["--only", "mended"], "scripts/public_records.py", "            if why:\n                continue\n", ""),
        (["--only", "undone"], "scripts/public_records.py", "if change.carried == held:", "if False:"),
        (["--only", "only private"], "scripts/public_records.py", "change.seen, held = change.carried != held, change.carried", "held = change.carried"),
        # Whose words are whose: none, two sections of one name, two sections of one change, two merges of one branch, a merge by its number,
        # words of what came inside and of what never came.
        (["--only", "no words"], "scripts/public_records.py", "        if silent:\n", "        if False:\n"),
        (["--only", "words twice"], "scripts/public_records.py", "if len(where) > 1]", "if len(where) > 2]"),
        (["--only", "both names"], "scripts/public_records.py", "elif own and own[0].section and own[0].section.name != section.name:", "elif False:"),
        (["--only", "one name"], "scripts/public_records.py", "if len(own) > 1:", "if len(own) > 2:"),
        (["--only", "late words"], "scripts/public_records.py", "change.number.startswith(section.name)]", "False]"),
        (["--only", "no merge"], "scripts/public_records.py", "if merged else number[:10]", 'if merged else ""'),
        (["--only", "came inside"], "scripts/public_records.py", "came[section.name].inside.append(section)", "pass"),
        (["--only", "came inside"], "scripts/public_records.py", "        if inside:\n", "        if False:\n"),
        (["--only", "lost words"], "scripts/public_records.py", "            elif section.name in came:\n", "            elif False:\n"),
        # What may not stand in the words, those of a change that came inside another too: Russian, a link of GitHub's own, a model, a private
        # word, the number of a private commit, a subject too long, a subject with nothing under it.
        (["--only", "inner trouble"], "scripts/public_records.py", "for section in (change.section, *change.inside) if section\n",
         "for section in (change.section,) if section\n"),
        (["--only", "wrong words"], "scripts/public_records.py", "self.CYRILLIC.findall(self.text)[:1]", "()"),
        (["--only", "wrong words"], "scripts/public_records.py", "self.LINK.findall(self.text)", "()"),
        (["--only", "wrong words"], "scripts/public_records.py", "self.MODEL.finditer(self.text)", "()"),
        (["--only", "wrong words"], "scripts/public_records.py", "rules.found(self.where, self.text)", "()"),
        (["--only", "wrong words"], "scripts/public_records.py", "known(self.NUMBER.findall(self.text))", "()"),
        (["--only", "wrong words"], "scripts/public_records.py", "if len(subject) > self.SUBJECT:", "if False:"),
        (["--only", "wrong words"], "scripts/public_records.py", r'if not re.match(r"\n\S", rest):', "if False:"),
        # What GitHub shows of a file already, a line, its name or the whole picture, is no news in the same file, and stops the last change all the
        # same. A name GitHub does not show is news.
        (["--only", "stricter"], "scripts/public_records.py", "if what not in self.shown_of(file.path)]", "]"),
        (["--only", "stricter"], "scripts/public_records.py", "for what in (path, *data", "for what in (None, *data"),
        (["--only", "stricter"], "scripts/public_records.py", "(self.stopped,) if self.is_out(file) else (self.stopped, self.news):", "(self.stopped, self.news):"),
        (["--only", "undone"], "scripts/public_records.py", "if what not in self.shown_of(file.path)]", "if what not in {file.path} | self.shown_of(file.path)]"),
        (["--only", "stricter"], "scripts/public_records.py", "if path in self.github else [])", "if path in self.github else self.github.values())"),
        (["--only", "stricter to the end"], "scripts/public_records.py", "(self.stopped if last else self.news)[file]]", "self.news[file]]"),
        # A file nobody has read: in UTF-16, in another alphabet, in no alphabet at all. The version GitHub has already stops nothing, another one
        # does. And the repository git names to what it starts.
        (["--only", "each change"], "scripts/public_records.py", "self.is_out(file) or ", ""),
        (["--only", "odd files"], "scripts/public_records.py", "return self.github.get(file.path) == file.blob", "return file.path in self.github"),
        (["--only", "odd files"], "scripts/public_records.py", 'return "\\0" not in data.decode("utf-8")', 'return data.decode("utf-8") is not None'),
        (["--only", "odd files"], "scripts/public_records.py", "        except UnicodeDecodeError:\n            return False", "        except UnicodeDecodeError:\n            return True"),
        (["--only", "led astray"], "scripts/public_records.py", 'if not name.startswith("GIT_") or', "if True or"),
        # The words the last release sent, given again to a new change from a branch of the same name, and the words of an earlier change taken
        # for its own in its merge request.
        (["--only", "gone out"], "scripts/public_records.py", "if section.text and section.text in sent:", "if False:"),
        (["--only", "old section"], "scripts/check_public_words.py", ".get(branch) == own:", ".get(branch) is own:"),
        # The commits: the publisher's name on both sides, the day of the change, one on top of another, and a folder that leads nowhere.
        (["--only", "each change"], "scripts/public_records.py", 'for role in ("AUTHOR", "COMMITTER")', 'for role in ("AUTHOR",)'),
        (["--only", "each change"], "scripts/public_records.py", '("DATE", group[-1].date)', '("DATE", "")'),
        (["--only", "each change"], "scripts/public_records.py", "tip = self.record(git,", "last = self.record(git,"),
        (["--only", "each change"], "scripts/public_records.py", "            borrowed.unlink()\n", ""),
        # It reads the two repositories, and leaves nothing in them.
        (["--only", "leaves alone"], "scripts/public_records.py", '            git("update-ref", "refs/heads/main", tip)\n',
         '            git("update-ref", "refs/heads/main", tip)\n            self.main.git("update-ref", "refs/heads/sent", "HEAD")\n'),
    ],
    # The words of the records in the tree itself: the copy of the project on GitHub has none, and these two are skipped there.
    "check_public_words": [
        ([], "docs/public-records/2.3.0.md", "## 722-ext\n", "## 722-ext\nДать администратору назвать окончания\n"),
        ([], "docs/public-records/2.3.0.md", "## 722-front\n", "## 722-ext\n"),
        (["--branch", "722-front"], "docs/public-records/2.3.0.md", "## 722-front\n", "## 722-back\n"),
    ],
    # The number a delivery gives the board (issue #658): the code's version is the base, and a board below it takes the base, not its
    # own next patch — or the board goes on counting 2.1.x after the code named 2.2.0.
    "test_release_ship_scout": [
        ([], "deploy/nas/release_ship.py", "        base = CodeVersion.of(commit)\n", '        base = "2.1.0"\n'),
        ([], "deploy/nas/release_ship.py", "        return max(self.bump_patch(said or base, base), base,",
         "        return min(self.bump_patch(said or base, base), base,"),
        # The base read from the tree the delivery runs in, and not from the commit it carries: a tree behind origin/main names
        # the board's number (the review of !1182).
        ([], "deploy/nas/release_ship.py", "        base = CodeVersion.of(commit)\n",
         '        base = CodeVersion.LINE.search((ROOT / CodeVersion.PATH).read_text(encoding="utf-8")).group(1)\n'),
    ],
    # README's install step tells a new release's start as «Deployment Rule» does (issue #709): the old promise of a restart put back.
    "test_readme_deployment_rule": [
        ([], "README.md", "A new release does not wait for\n   that restart:", "A new release relies on that\n   restart:"),
        ([], "README.md", "as [Deployment Rule](#deployment-rule) tells.", "as the section below tells."),
    ],
    # Every program the controller runs needs a container decision, and a
    # module running a machine program must ask first: a new program without a
    # decision, and a module that stopped asking, must turn this red.
    "check_container_answers": [
        ([], "rust/crates/admin/src/fleet/host_power.rs", "use ", 'const _DISKS: fn() = || drop(std::process::Command::new("lsblk"));\nuse '),
        ([], "scripts/check_container_answers.py", '    "status.rs": "git over the checkout', '    "fleet/host_power.rs": "named here and running nothing",\n    "status.rs": "git over the checkout'),
    ],
    # The image must carry what the running code reads: a folder the COPY list
    # leaves out, or that .dockerignore drops, must turn this red.
    "check_image_contents": [
        ([], "deploy/nas/release_ship.py", 'FILES = ("static", "cells", "VERSION",', 'FILES = ("static", "VERSION",'),
        ([], "deploy/nas/release_ship.py", 'FILES = ("static", "cells", "VERSION",', 'FILES = ("cells", "VERSION",'),
        # The list stays whole, and the release takes its files past it: the guard would watch a list nobody reads.
        ([], "deploy/nas/release_ship.py", "stdin=commit.archive(*self.FILES))", 'stdin=commit.archive("static", "VERSION"))'),
        ([], "Dockerfile", "COPY cells/ cells/\n", ""),
        ([], "Dockerfile", "COPY VERSION ./\n", ""),
        # The programs leave without the notices of the code in them (issue #233): no feature fails, so only the list would see it.
        ([], "Dockerfile", "COPY THIRD-PARTY-NOTICES.md ./\n", ""),
        ([], "deploy/nas/release_ship.py", '"LICENSE", "THIRD-PARTY-NOTICES.md")', '"LICENSE")'),
    ],
    # The firewall is the operator's (one rule for the proxy range): a ufw call
    # in either shape — an argv list, a command string — must turn this red.
    "check_firewall_untouched": [
        ([], "rust/crates/admin/src/proxies/config.rs", "    const OWNED_FIELDS", '    const DOOR: [&str; 2] = ["sudo", "ufw"];\n\n    const OWNED_FIELDS'),
        ([], "rust/crates/admin/src/proxies/config.rs", "    const OWNED_FIELDS", '    const DOOR: &str = "sudo -n ufw allow 23001";\n\n    const OWNED_FIELDS'),
    ],
    "check_subscription_resets": [
        ([], "rust/crates/admin/src/routes/system.rs", "    /// The API document the controller serves", '    fn spend(app: &App) { drop(SubscriptionResetDesk::of(app).consume("a", "credit", "key", true)); }\n\n    /// The API document the controller serves'),
        ([], "static/js/pools.js", 'import { t } from "./i18n.js";', 'const _automaticReset = "/api/cloud-accounts/subscription-reset";\nimport { t } from "./i18n.js";'),
    ],
    "check_oauth_owner": [
        ([], "rust/crates/proxy/src/connection.rs", "/// A client's connection.", 'const _DUPLICATE: [(&str, &str); 1] = [("grant_type", "refresh_token")];\n\n/// A client\'s connection.'),
        ([], "rust/crates/admin/src/cloud/data.rs", "        &self.app.vault", '        drop(std::fs::write(&self.app.paths.provider_secrets_file, "{}"));\n        &self.app.vault'),
        # A vault of a second maker knows nothing of a sign-in the first could not write (issue #772).
        ([], "rust/crates/admin/src/cloud/data.rs", "        &self.app.vault", "        drop(CredentialVault::over(Arc::clone(&self.app.secrets_file)));\n        &self.app.vault"),
    ],
    "check_models_dir_source": [
        ([], "rust/crates/admin/src/fleet/launch/migration.rs", "    /// A complete, self-contained start script.", '    fn models(llama_home: &std::path::Path) -> std::path::PathBuf { llama_home.join("models") }\n\n    /// A complete, self-contained start script.'),
        ([], "rust/crates/admin/src/fleet/launch/migration.rs", "    /// A complete, self-contained start script.", '    fn models(llama_home: &str) -> String { format!("{llama_home}/models") }\n\n    /// A complete, self-contained start script.'),
    ],
    # The endings of one weight file are gathered once (issue #722): the page of downloads, the library and a scout must answer about one
    # file one way. Each breakage is a way the second copy comes back, or the one collector stops reading the operator's words.
    "check_weight_endings_rule": [
        # A walk counts by a list it made itself: the library and the page part company on one file.
        ([], "rust/crates/admin/src/models/gc.rs",
         '        for path in Walker::ending_in_any(&models_dir, &self.app.runners.weight_formats().endings()) {',
         '        let mine = rules::WeightFormats::of(["gguf", "strata"]);\n        for path in Walker::ending_in_any(&models_dir, &mine.endings()) {'),
        # The document's key is read by a second file: who keeps the list stops being one question.
        ([], "rust/crates/admin/src/routes/engine_ids.rs",
         "    fn list(app: &App, h: &mut Exchange<'_>) -> Result<(), AppError> {",
         "    fn list(app: &App, h: &mut Exchange<'_>) -> Result<(), AppError> {\n        let _said = app.admin.read(|doc| doc.get(\"weightEndings\").cloned());"),
        # The registry is told the words by a second hand: a saved list can be half-told.
        ([], "rust/crates/admin/src/routes/engine_ids.rs",
         "    fn list(app: &App, h: &mut Exchange<'_>) -> Result<(), AppError> {",
         "    fn list(app: &App, h: &mut Exchange<'_>) -> Result<(), AppError> {\n        app.runners.spoken(vec![\"strata\".to_string()]);"),
        # The page is handed the controller's own key instead of the API's words: a second home of the same fact.
        ([], "static/js/engine-ids.js",
         '  static PATH = "/api/engine-ids";',
         '  static PATH = "/api/engine-ids";\n  static KEY = "weightEndings";'),
        # The page reads the key off an answer, though the API calls the same list `endings`.
        ([], "static/js/engine-ids.js",
         '  static PATH = "/api/engine-ids";',
         '  static PATH = "/api/engine-ids";\n  static words(answer) { return answer.weightEndings || []; }'),
        # The collector stops reading the operator's words: the guard is then looking at nothing.
        ([], "rust/crates/admin/src/domain/runner/mod.rs",
         '        let (linked, spoken, id_formats) = (self.linked.last(), self.spoken.last(), self.id_formats.last());',
         '        let (linked, spoken, id_formats) = (self.linked.last(), Default::default(), self.id_formats.last());'),
    ],
    # The GC keeps the files a runner declares (issue #215): a list of its own knew three fields and called a live strata-ds set's Engram unused.
    # Each breakage is a way that second copy comes back, or the GC stops reading the declaration at all.
    "check_gc_runner_files": [
        # The three-field list returns as a const beside the rule it was meant to read: a second copy present is the defect.
        ([], "rust/crates/admin/src/models/gc.rs",
         '    const BUSY_PHASES: [&\'static str; 5] = ["resolving", "downloading", "loading", "starting", "running"];',
         '    const FILE_FIELDS: [&\'static str; 3] = ["MODEL_FILE", "MMPROJ_FILE", "SPEC_DRAFT_MODEL_FILE"];\n    const BUSY_PHASES: [&\'static str; 5] = ["resolving", "downloading", "loading", "starting", "running"];'),
        # The GC counts by its own inline list instead of the runner's declaration: the Engram stops being kept.
        ([], "rust/crates/admin/src/models/gc.rs",
         '        runner.row().model_files.iter().filter_map(|field| NamedPath::read(Some(*field), config.get_named(field))).collect()',
         '        ["MODEL_FILE", "MMPROJ_FILE", "SPEC_DRAFT_MODEL_FILE"].iter().filter_map(|field| NamedPath::read(Some(*field), config.get_named(field))).collect()'),
        # The GC stops reading the declaration entirely: the guard is then looking at nothing.
        ([], "rust/crates/admin/src/models/gc.rs",
         '        runner.row().model_files.iter()',
         '        [].iter()'),
        # A package declares a file field the config does not have (engines/, issue #221): a declaration that lies.
        ([], "engines/transcribe/engine.toml",
         'model_files = ["MODEL_FILE"]', 'model_files = ["MODEL_FILE_NOWHERE"]'),
    ],
    # Every package of the engines' catalog passes the format (issue #221): one table for the program and the guard, its cases holding the
    # two alike. Each breakage is a package the format must refuse, or the guard parting from its table, its document or the build.
    "check_engine_packages": [
        # A section the format never knew, one letter off the one it skips (#760).
        ([], "engines/gr00t/engine.toml", "[start]\n", '[trials]\ncontext_field = "CTX_SIZE"\nparallel_field = "PARALLEL"\n[start]\n'),
        # Prose of a catalog package with only the English fallback.
        ([], "engines/whisper/engine.toml", 'en = "whisper"\n',
         'en = "whisper"\n\n[words.about]\nen = "Speech recognition"\n'),
        # A complete package translation that competes with the shared field help.
        ([], "engines/whisper/engine.toml", 'en = "whisper"\n',
         'en = "whisper"\n\n[words.fields.WHISPER_MODEL]\n'
         'en = "Speech model"\nzh = "语音模型"\nes = "Modelo de voz"\n'
         'de = "Sprachmodell"\nru = "Модель речи"\nar = "نموذج الكلام"\n'),
        # A language is present but the English text was pasted in place of its translation.
        ([], "engines/whisper/engine.toml", 'en = "whisper"\n',
         'en = "whisper"\n\n[words.about]\n'
         'en = "Transcribes a recording"\nzh = "转录录音"\nes = "Transcribes a recording"\n'
         'de = "Transkribiert eine Aufnahme"\nru = "Распознаёт запись"\nar = "ينسخ التسجيل"\n'),
        # The same statement cannot come from both a dictionary key and the package.
        ([], "engines/whisper/engine.toml", 'en = "whisper"\n',
         'en = "whisper"\n\n[words.benefits]\nen = "Speech recognition"\n'),
        # The schema must check the languages inside a map as well as those in a table.
        ([], [
            ("contract/engine_package.json",
             '"name": "ar",\n       "type": "text",\n       "step": "#443"\n      }\n     ]\n    }\n   ]',
             '"name": "fr",\n       "type": "text",\n       "step": "#443"\n      }\n     ]\n    }\n   ]'),
            ("docs/engine-packages.md", "`words.fields.<config-field>.ar`", "`words.fields.<config-field>.fr`"),
        ]),
        # A launcher or GR00T that lost its memory section can no longer answer from its row.
        ([], "engines/basalt/engine.toml",
         '[memory]\nrule = "free"\nfloor_mib = 256\nreserve_mib = 256\nwho = "Basalt"\n'
         'why = "minimum free VRAM before the engine computes its model-specific memory plan"\nram = "resident"\n', ""),
        ([], "engines/gr00t/engine.toml",
         '[memory]\nrule = "fixed"\n# The policy took 7030 MiB on an RTX 5090 on 2026-10-13.\nfixed_mib = 7680\n'
         'who = "GR00T"\nwhy = "the policy took 7.0 GB on an RTX 5090"\nram = "nothing"\n', ""),
        # A migrated package must say a real name or omit the table. The old key cannot compete with it.
        ([], "engines/whisper/engine.toml", '[words.name]\nen = "whisper"', '[words.name]'),
        ([], "engines/whisper/engine.toml", 'en = "whisper"', 'en = ""'),
        ([], "engines/whisper/engine.toml", 'en = "whisper"', 'en = "whisper"\nxx = "whisper"'),
        ([], "engines/whisper/engine.toml", '[words]\n', '[words]\nlabel_key = "runnerCustom"\n'),
        # A field the format does not know: refused by name, never passed over.
        ([], "engines/whisper/engine.toml", 'health = "/health"', 'heath = "/health"'),
        # A package whose id is not its folder's: the RUNNER value and the catalog would name two engines.
        ([], "engines/moonshine/engine.toml", 'id = "moonshine"', 'id = "moon"'),
        # A switch written as a word: the kind of a field.
        ([], "engines/whisper/engine.toml", "one_card = true", 'one_card = "yes"'),
        # A pip package of the catalog at a range of versions (#229): the scout would install whatever pip found that day.
        ([], "engines/moonshine/engine.toml", "moonshine-voice==", "moonshine-voice>="),
        # A package installed by pip that names no repository it is made in (#224): a link to Moonshine would find a draft, not it.
        ([], "engines/moonshine/engine.toml", 'repository = "https://github.com/moonshine-ai/moonshine"\n', ""),
        # …and one that names it by an address git cannot take: a link to an engine is https:// or ssh://.
        ([], "engines/basalt/engine.toml", 'repository = "https://github.com/jesdga95/basalt"', 'repository = "github.com/jesdga95/basalt"'),
        # A word of a package that a language of the caravan lacks: catalog packages speak all six.
        ([], "engines/transcribe/engine.toml", 'minus_key = "runnerTranscribeMinus"', 'minus_key = "runnerTranscribeMinusNowhere"'),
        # The guard and the table part on a case: the two readers of one format would no longer be held alike.
        ([], "contract/engine_package.json", '"why": "unknown"', '"why": "type"'),
        # …the other way: a package the table reads and the guard refuses (an unknown field planted in the full case).
        ([], "engines/translate/engine.toml", "[start]", '[start]\nswitches = ["ENABLE_JINJA"]'),
        ([], "engines/translate/engine.toml", "[engine]", 'meanings.context.fields = ["CTX_SIZE"]\n[engine]'),
        ([], "engines/translate/engine.toml", 'fields = ["TRANSLATE_SRC_LANG", "TRANSLATE_TGT_LANG"]', 'fields = ["MODEL_FILE"]'),
        # The board learns a live protocol the format does not take: a package of it would be refused, a protocol the board speaks.
        ([], "static/js/voice-live.js", 'export const LIVE_PROTOCOLS = { "minicpm-omni": MiniCpmOmniTalk };',
         'export const LIVE_PROTOCOLS = { "minicpm-omni": MiniCpmOmniTalk, "walkie": MiniCpmOmniTalk };'),
        # A field of the format no step reads: the table must say which step of the epic reads each field.
        ([], "contract/engine_package.json", '"step": "#228"', '"note": "#228"'),
        # The format's document forgets a field.
        ([], "docs/engine-packages.md", "`models.give`", "`models.giving`"),
        # A package's own words (#224) in a language the caravan does not speak, and one of its languages gone from the table.
        ([], "contract/engine_package.json", '"name": "ar",', '"name": "fr",'),
        # …and English no longer required: a page in another language would show nothing where the package said its name in English.
        ([], "contract/engine_package.json", '"step": "#224",\n       "required": true', '"step": "#224"'),
        # A job the vocabulary of model-jobs does not have, said by a package of the catalog: what an engine does is said in its words.
        ([], "engines/whisper/engine.toml", 'id = "whisper"', 'id = "whisper"\njobs = ["listening"]'),
        # A delivery without the catalog: the controller compiles engines/ in, and the build would not find it.
        ([], "deploy/nas/release_ship.py", 'SOURCE = ("rust", "contract", "engines")', 'SOURCE = ("rust", "contract")'),
        # …nor would the image's build.
        ([], ".dockerignore", "!engines/\n", ""),
        # A file of a package's folder its [assets] does not name (#229): no scout would fetch it, and the cell would run what its $HOME had.
        ([], "engines/basalt/engine.toml", 'files = ["run_basalt.sh", "engine_home.sh", "basalt_launch.py"]',
         'files = ["run_basalt.sh", "engine_home.sh"]'),
        # A name [assets] lists that neither the package's folder nor cells/ holds.
        ([], "engines/basalt/engine.toml", '"engine_home.sh", "basalt_launch.py"]', '"engine_home.sh", "basalt_launch.py", "basalt_server.py"]'),
        # The server gets neither table if a package names a file it does not bundle.
        ([], "engines/whisper/engine.toml", '"whisper_models.json", "whisper_server.py"', '"whisper_sizes.json", "whisper_server.py"'),
        ([], "engines/translate/engine.toml", '"nllb_models.json", "translate_server.py"', '"nllb_checkpoints.json", "translate_server.py"'),
        # A frozen package (#229) that names a version to move to: an update would take a DeepSeek cell to a Strata without DeepSeek.
        ([], "engines/strata-ds/engine.toml", "\n[license]\n", '\n[[newer]]\nversion = "v0.2.14"\ndate = 2026-11-15\n\n[license]\n'),
        # The format's table excludes a field that is not beside the one excluding it: the rule would stand with nothing to exclude.
        ([], "contract/engine_package.json", '"excludes": [\n    "newer"\n   ]', '"excludes": [\n    "nower"\n   ]'),
        # A package that says both its start line and a legacy launcher line (#397): one start has two commands.
        ([], "engines/basalt/engine.toml", "\n[license]\n",
         '\n[launcher]\nlauncher = "run_basalt.sh"\nfolder_rule = "picked"\ndisplay_name = "Basalt"\n\n[license]\n'),
        # …and the table that no longer says it: the guard would read two lines in one package, which the program refuses.
        ([], "contract/engine_package.json", '"excludes": [\n    "launcher"\n   ],\n', ""),
        # A group of a start line that says no words (#397): nothing would stand in the line for it.
        ([], "contract/engine_package.json", '"name": "words",\n       "type": "words",\n       "required": true,',
         '"name": "words",\n       "type": "words",'),
        # The format's document forgets a field of the start line (#397): a package would say what no page explains.
        ([], "docs/engine-packages.md", "`start.args.when`", "`start.args.whenever`"),
        # A launcher's name is printed verbatim in refusals and as the cell's fallback label (#399).
        ([], "engines/basalt/engine.toml", 'display_name = "Basalt"', 'display_name = 12'),
        # A package that puts vLLM into its venv and pins a part of it (#385), as the three voice packages did with two and three pins:
        # Whisper's 34 pins with vLLM among them, of the 200 a venv of vLLM alone holds.
        ([], "engines/whisper/engine.toml", '  "faster-whisper==1.2.1",\n', '  "faster-whisper==1.2.1",\n  "vllm==0.30.0",\n'),
        # …and vLLM's own package on a venv bigger than the voice packages' — a newer vLLM in one package of the four: they pin fewer
        # packages than a venv of vLLM holds now, and stay red until they move with it.
        ([], "engines/vllm/engine.toml", '  "z3-solver==4.15.4.0",\n]',
         '  "z3-solver==4.15.4.0",\n' + "".join(f'  "more-{number}==1.0",\n' for number in range(80)) + "]"),
        # …and no measure at all: a vLLM package that does not pin vLLM leaves nothing to measure the others by — red, not a quiet pass.
        ([], "engines/vllm/engine.toml", '  "vllm==0.30.0",\n', '  "vllm-nightly==0.30.0",\n'),
        # A catalog step that downloads by itself and does not say so (#544): curl and an address, no `fetches`.
        ([], "engines/transcribe/engine.toml", 'run = "cmake --build build --parallel 4"',
         'run = "curl -fsSLO https://example.org/libtranscribe.so && cmake --build build --parallel 4"'),
        # …wget with no address in the line: it reads its addresses from a file.
        ([], "engines/whisper/engine.toml", "run = \"venv/bin/python -c 'import faster_whisper, ctranslate2'\"",
         "run = \"wget -qi urls.txt && venv/bin/python -c 'import faster_whisper, ctranslate2'\""),
        # …an address with neither tool: git fetches it as well.
        ([], "engines/transcribe/engine.toml", 'run = "test -f build/src/libtranscribe.so"',
         'run = "git clone --depth 1 https://example.org/extra.git && test -f build/src/libtranscribe.so"'),
        # …an address beside pip's index, which is the one address a step names without the mark: only the index goes free.
        ([], "engines/voice-clone/engine.toml", "--extra-index-url https://download.pytorch.org/whl/cu128 ",
         "--extra-index-url https://download.pytorch.org/whl/cu128 --find-links https://example.org/wheels "),
        # Strata's step that takes the program of Qwen4 through its release's signed feed, without its mark.
        ([], "engines/strata/engine.toml", 'fetches = "signed-feed"\n', ""),
    ],
    "check_messages_i18n": [
        ([], "static/js/i18n/ru.js", 'pbQueueInvalid: "Нужно целое число от {min} до {max}"',
         'pbQueueInvalid: "Нужно целое число от {min} до"'),
        ([], "static/js/i18n/ru.js",
         '  grpSampling:', '  grpSamplingRENAMED:'),
        # A Russian value left standing in another language's table — neither the
        # en-copy nor the english-phrase check sees it, which is how
        # `computeAuto: "авто"` sat in the Chinese one.
        ([], "static/js/i18n/zh.js",
         'computeAuto: "\u81ea\u52a8",', 'computeAuto: "\u0430\u0432\u0442\u043e",'),
        # An English sentence left in a non-latin table. The english-phrase rule
        # could not see one until 2026-10-07: under one re.IGNORECASE the ALLCAPS
        # identifier alternative stripped every latin word before it looked.
        ([], "static/js/i18n/zh.js",
         'computeAuto: "\u81ea\u52a8",', 'computeAuto: "Pick the size automatically",'),
        # A key written twice: the later line silently wins, so the loaded table
        # looks whole and only the file's text shows it (2026-10-07, a new key
        # took a name Routing already used).
        ([], "static/js/i18n/de.js",
         '  deleteAction: "L\u00f6schen",', '  deleteAction: "L\u00f6schen",\n  deleteAction: "Entfernen",'),
        # Words written without their diacritics (found 2026-10-13): German spelled out, Spanish dropped.
        # The file is the witness: it writes «für» and «sesión» right many times beside the plain one.
        # French and Vietnamese left with their tables on 2026-11-01; their shapes stay on samples
        # (test_i18n_untranslated.py).
        ([], "static/js/i18n/de.js",
         "g\u00fcnstig genug f\u00fcr Massen", "g\u00fcnstig genug fuer Massen"),
        ([], "static/js/i18n/es.js",
         "Se requiere iniciar sesi\u00f3n", "Se requiere iniciar sesion"),
        # A count without a form its language has (issue #135): Russian without \u00abfew\u00bb, so 2, 22 and 131 072 would take \u00abother\u00bb \u2014
        # right for 131 072 by luck, wrong where \u00abother\u00bb differs. The table loads whole and translated; only the counting rule sees it.
        ([], "static/js/i18n/ru.js",
         "few {# \u0442\u043e\u043a\u0435\u043d\u0430} many {# \u0442\u043e\u043a\u0435\u043d\u043e\u0432}", "many {# \u0442\u043e\u043a\u0435\u043d\u043e\u0432}"),
        # \u2026a form its language has not (English has no \u00abfew\u00bb): a branch nobody reads, written as if it were read.
        ([], "static/js/i18n/en.js",
         "{n, plural, one {# token} other {# tokens}}", "{n, plural, one {# token} few {# tokens} other {# tokens}}"),
        # \u2026a count the English string makes and a translation does not: the figure would show unformatted and its word in one form.
        ([], "static/js/i18n/de.js",
         "{n, plural, one {# Token} other {# Tokens}}", "{n} Tokens"),
        # \u2026and a block the page's rule cannot read: a brace inside a branch leaves it on the page as written. In a string the English
        # does not count, so no other rule of the count sees it.
        ([], "static/js/i18n/zh.js",
         '  machineBuildEmptyIt: "\u53d6\u6d88\u9009\u62e9",', '  machineBuildEmptyIt: "\u53d6\u6d88\u9009\u62e9 {n, plural, other {# \u4e2a{unit}}}",'),
        # A number and its unit a line may part (issue #787): English itself, the word of a language that has no sign, the Russian «с», a field's help.
        ([], "static/js/i18n/en.js", 'nomMinutes: "{n}\\u00a0min"', 'nomMinutes: "{n} min"'),
        ([], "static/js/i18n/zh.js", 'cwChatSeconds: "{s}\\u00a0秒"', 'cwChatSeconds: "{s} 秒"'),
        ([], "static/js/i18n/ru.js", 'hardwareSeconds: "{n}\\u00a0с"', 'hardwareSeconds: "{n} с"'),
        ([], "static/js/i18n/en.js", "only for a tensor over 4\\u00a0GiB", "only for a tensor over 4 GiB"),
        # An Arabic unit that stands alone: only a letter with a vowel mark over it goes on as a word.
        ([], "static/js/i18n/ar.js", 'hardwareSeconds: "{n}\\u00a0ث"', 'hardwareSeconds: "{n} ث"'),
        # A word beside a bare number in the one form it has for several (issue #787), in English, whose counts every language follows; a word in two forms at
        # once, in a language alone; and an exception whose string no longer needs it.
        ([], "static/js/i18n/en.js", 'hardwareChipCores: "{n, plural, one {# core} other {# cores}}"', 'hardwareChipCores: "{n} cores"'),
        ([], "static/js/i18n/de.js", 'nomMore: "und {n} weitere"', 'nomMore: "und {n} weitere(r)"'),
        ([], "static/js/i18n/en.js", 'placeFits: "Fits the cards: all {total} layers on them."', 'placeFits: "Fits the cards: every layer on them, {total} in all."'),
        # \u2026and a block that asks \u00abone or several\u00bb (\u00ab=1\u00bb, issue #760) with one of the two answers: of two versions the page would show the block as written.
        ([], "static/js/i18n/ru.js",
         "{v, plural, =1 {\u0443\u0434\u0430\u043b\u0435\u043d\u0430} other {\u0443\u0434\u0430\u043b\u0435\u043d\u044b}}", "{v, plural, =1 {\u0443\u0434\u0430\u043b\u0435\u043d\u0430}}"),
    ],
    "check_i18n_calls": [
        # A number and its unit a line may part, in the /hf page's own table (issue #787).
        ([], "static/js/hf-text.js", 'moveEtaMinutes: "~{n}\\u00a0min left"', 'moveEtaMinutes: "~{n} min left"'),
        # A word of the /hf page beside a bare number, in one form for them all: this table counts nothing (issue #787). In English, and in two forms at once.
        ([], "static/js/hf-text.js", 'stTitle: "{format} · files: {n}"', 'stTitle: "{format} · {n} files"'),
        ([], "static/js/hf-text.js", 'overwriteSome: "überschreibt Dateien auf der Festplatte: {n}', 'overwriteSome: "überschreibt {n} Datei(en) auf der Festplatte'),
        ([], "static/js/system-page.js",
         '  admin() { return this.role === "admin"; }',
         '  admin() { t("keyThatWasNeverDefined"); return this.role === "admin"; }'),
        # A unit the code writes by itself, in English for every language (issue #794): after a space, right beside its figure, and as a value of its own.
        ([], "static/js/cell-speed.js", 'const speed = Units.say(format(this.speed), "t/s");', "const speed = `${format(this.speed)} t/s`;"),
        ([], "static/js/charts.js", 'Units.age(Math.round(ms), "millisecond")', "`${Math.round(ms)}ms`"),
        ([], "static/js/pace.js", 'unit = Units.word("GB")', 'unit = "GB"'),
        # The words a page holds until the dictionary comes (issue #787): a note of the board that tells of what was before…
        ([], "static/index.html", "Linux x86_64 with systemd, and a Mac with Apple Silicon (macOS), where the scout only reports the machine: on any other system",
         "Linux x86_64 with systemd only: on macOS or ARM"),
        # …the dictionary's sentence said anew, the page's left as it was…
        ([], "static/js/i18n/en.js", "cmdPortNote: \"$PORT is exported to", "cmdPortNote: \"$PORT is set to"),
        # …a hint inside an empty field, which is an attribute and no text…
        ([], "static/index.html", "e.g. 10.0.30.0/24; empty: this controller's own\">", "e.g. 10.0.30.0/24\">"),
        # …a hover, and the name the same button has for a reader…
        ([], "static/index.html", 'title="Open incidents"', 'title="Incidents"'),
        ([], "static/index.html", 'aria-label="Statistics"', 'aria-label="Usage &amp; spend statistics"'),
        # …and the pages naming their words another way: the rule looks at nothing, and must say so.
        ([], "scripts/check_i18n_calls.py", "ELEMENT = re.compile(r'<[a-z]", "ELEMENT = re.compile(r'<~[a-z]"),
        # A hover of several keys (issue #76): the second key undefined. Read as one word, such a value matched nothing and went unchecked.
        ([], "static/index.html",
         'data-title-i18n="topologyModelsLabel modelsPageSub"',
         'data-title-i18n="topologyModelsLabel modelsPageSubNeverDefined"'),
        # An icon of the bar on /hf whose hover names a key the shared dictionary has and /hf's own table has not (issue #106): /hf would
        # show the key there. Only the bar's rule sees it — the shared lookup finds the key.
        ([], "static/hf.html",
         'data-title-i18n="quantsPageTitle quantsPageSub"',
         'data-title-i18n="quantsPageTitle quantsTableLead"'),
        # …and an icon of that bar that names no hover at all.
        ([], "static/hf.html",
         ' data-t="header-quants" data-title-i18n="quantsPageTitle quantsPageSub"',
         ' data-t="header-quants"'),
        # A text of that bar whose key /hf's own table has not (issue #772): the way back would read the key…
        ([], "static/hf.html", '<span data-i18n="boardPageName">', '<span data-i18n="quantsTableLead">'),
        # …and one the table words otherwise than the other pages do.
        ([], "static/js/hf-text.js", '    authLogout: "Выйти",', '    authLogout: "Выход",'),
        # The /hf modules ask their own table, not the shared one.
        ([], "static/js/hf-page.js",
         'this.toast(error.message || hfT("errorWord"));', 'this.toast(error.message || hfT("errorWordNeverDefined"));'),
        # An error printed whole, with its English «Error:» before the words (issue #787).
        ([], "static/js/pool-swap.js", 't("poolReplacementGone") : error.message);', 't("poolReplacementGone") : String(error));'),
        # A language of the /hf table left in English: the key is there, so only
        # the translation rule can see it.
        ([], "static/js/hf-text.js",
         '    diskFitTitle: "No hay suficiente espacio en el disco de modelos",',
         '    diskFitTitle: "Not enough space on the models disk",'),
        # …and in a non-latin language, where only the english-phrase rule looks.
        ([], "static/js/hf-text.js",
         '    diskFitTitle: "模型磁盘空间不足",',
         '    diskFitTitle: "Not enough space on the models disk",'),
        # A word of the /hf table written without its accent beside the same word written right
        # (the table's own witness): the shared rule of check_messages_i18n looks here too.
        ([], "static/js/hf-text.js",
         '    sortDesc: "Absteigend — klicken für aufsteigend",',
         '    sortDesc: "Absteigend — klicken fuer aufsteigend",'),
        # A phrase of the one rule of "time left" worded otherwise on /hf than on the board: the same wait reads two ways on two
        # screens. The key is there, in every language, with its placeholders: only the mirror rule sees it.
        ([], "static/js/hf-text.js",
         '    moveEtaMinutes: "~{n}\\u00a0min left",',
         '    moveEtaMinutes: "≈{n}\\u00a0min left",'),
        # The rule learns a phrase no table has: the label would show the key itself, and neither t("…") nor hfT("…") names it.
        ([], "static/js/pace-rule.js",
         'if (minutes < 60) return say("moveEtaMinutes", { n: String(minutes) });',
         'if (minutes < 60) return say("moveEtaMinutesAndABit", { n: String(minutes) });'),
        # The comment /hf writes called otherwise on /hf than on /models, where it is shown: the copy drifted in one language. The
        # key is there in every language, translated: only the account of the models page's words sees it.
        ([], "static/js/hf-text.js",
         '    mdlFieldComment: "Мой комментарий",',
         '    mdlFieldComment: "Моя заметка",'),
        ([], "static/js/hf-text.js",
         '    modelDiskWorkLabel: "SSD-кэш движков",',
         '    modelDiskWorkLabel: "Полка движков",'),
        # The /quants link word drifted on /hf from the shared pages (issue #17): one question reads two ways.
        ([], "static/js/hf-text.js",
         '    quantsHelpLink: "Что это значит?",',
         '    quantsHelpLink: "Что означают эти коды?",'),
        # An engine's name drifted on /hf from the shared dictionary (issue #23): one engine reads two ways on two screens. The key is
        # there in every language, translated: only the account of the registry's names sees it.
        ([], "static/js/hf-text.js",
         '    runnerCustom: "Своя команда",',
         '    runnerCustom: "Другая команда",'),
        # The registry learns a runner whose name no table has: the badge would show the key itself on /hf. (A row of the code: the custom
        # command's, which with Ollama's and LM Studio's are the last rows written there; vLLM's, the anchor of before, is its package's
        # since #229, as GR00T's is.)
        ([], "rust/crates/admin/src/domain/runner/engines.rs",
         'label_key: "runnerCustom",', 'label_key: "runnerCustomX",'),
        # …and a runner whose row is its package's (engines/, issue #221) names such a key there: the moved names would have left the
        # account had the guard kept reading the code alone.
        ([], "engines/translate/engine.toml",
         'label_key = "runnerTranslate"', 'label_key = "runnerTranslateNowhere"'),
        # The engine badges' label drifted on /hf from the shared pages (issue #23).
        ([], "static/js/hf-text.js",
         '    modelEnginesTitle: "Движки, для которых помечена модель",',
         '    modelEnginesTitle: "Движки этой модели",'),
        # A mark of the engine IDs drifted on /hf from the shared pages (issue #720): one mark reads two ways on two screens.
        ([], "static/js/hf-text.js",
         '    fitManual: "отмечен",',
         '    fitManual: "помечен",'),
    ],
    "check_cell_form_text": [
        # A label written as plain text again: the cache switch's stood in English on every
        # other language's page (2026-10-13), and no other guard could see a sentence that
        # asks for no key.
        ([], "static/index.html",
         '<strong data-i18n="cacheModelsTitle">Cache model on host disk</strong>',
         '<strong>Cache model on host disk</strong>'),
        # The CSS rule that hides a field's descriptions goes: they show now, and the guard's
        # exemption for them is no longer true.
        ([], "static/css/monitor.css",
         '.topo-edit-form .field p:not(.field-note) {\n  display: none;\n}',
         '.topo-edit-form .field p:not(.field-note) {\n  display: block;\n}'),
        # …and the bare rule is back beside it: every note of every panel hidden again, as from
        # 2026-05-31 to 1.3.518, and nobody saw it.
        ([], "static/css/monitor.css",
         '.topo-edit-form .field p:not(.field-note) {\n  display: none;\n}',
         '.topo-edit-form .field p:not(.field-note) {\n  display: none;\n}\n.topo-edit-form .field p {\n  display: none;\n}'),
        # MODEL_NAME's only help was a hidden line under a field with no tip.
        ([], "static/js/llama-edit.js",
         'const _STATIC_TIP_FIELDS = ["MODEL_NAME", "COMMAND",', 'const _STATIC_TIP_FIELDS = ["COMMAND",'),
        # A note written as a plain paragraph of a field: the editor's CSS hides it.
        ([], "static/index.html",
         '<p class="field-note" data-i18n="vllmPanelNote">', '<p data-i18n="vllmPanelNote">'),
        # A note that is shown but never asked for a key: English on every other page.
        ([], "static/index.html",
         '<p class="field-note" data-i18n="strataPanelNote">', '<p class="field-note">'),
        # The NLLB model carrier without a `.field` of its own: hidden, it takes the languages with it.
        ([], "static/index.html",
         '<div class="field" id="tr-translateModelField">', '<div id="tr-translateModelField">'),
        # An exception that outlived its cause: an entry for an element that holds no untranslated prose
        # (the guard has none today; the entry is written into it here).
        ([], "scripts/check_cell_form_text.py",
         "EXCEPTIONS = {}", 'EXCEPTIONS = {"tr-purgeCacheNote": "an excuse that nothing needs any more"}'),
        # The model-cache note in English again, with no key: the words that stood here untranslated for
        # two months (until 1.3.525) must turn the guard red when they come back.
        ([], "static/index.html",
         '<span data-i18n="purgeCacheNoteBefore">Deletes downloaded .gguf files from</span>',
         '<span>Deletes downloaded .gguf files from</span>'),
        # A paragraph OUTSIDE a field is shown — the CSS hides only a field's paragraphs — so prose
        # in it needs its key like any other.
        ([], "static/index.html",
         '<div style="font-size:10px;opacity:.6;margin-bottom:4px" data-i18n="remoteCmdPathsHint">Binary and model paths resolved on remote host</div>',
         '<p style="font-size:10px;opacity:.6;margin-bottom:4px">Binary and model paths resolved on remote host</p>'),
    ],
    # What a page lost its way to (issue #787): a window whose call went with a redrawing, one that a class draws and nobody opens or builds, the hand of
    # a button that is drawn under another name by now, a word nobody says — and the guard itself, with a list that forgives too much or nothing to look at.
    "check_page_leftovers": [
        ([], "static/js/topology-render.js", "    renderTopologyCloudPicker(),\n", ""),
        ([], "static/js/hf-dialog.js", "export class HfDialog {",
         "class ForgottenDialog {\n  open() {}\n  html() { return `<div role=\"dialog\"></div>`; }\n}\nexport const FORGOTTEN = new ForgottenDialog();\nexport class HfDialog {"),
        ([], "static/js/hf-dialog.js", "export class HfDialog {", "export class ForgottenDialog {\n  html() { return `<div role=\"dialog\"></div>`; }\n}\nexport class HfDialog {"),
        ([], "static/js/cloud.js", 'type="button" data-cloud-picker-change>', 'type="button" data-cloud-picker-other>'),
        ([], "static/js/i18n/en.js", '  cancel: "Cancel",', '  cancel: "Cancel",\n  saidByNobody: "Nobody says me",'),
        ([], "scripts/check_page_leftovers.py", '    KNOWN = {"data-help", ', '    KNOWN = {"data-node-id", "data-help", '),
        ([], "scripts/check_page_leftovers.py", "    WINDOW = 'role=\"dialog\"'", "    WINDOW = 'role=\"window\"'"),
    ],
    "check_ui_words": [
        # The old word back on screen, in each place the screen's words live (issue #110): a language's table, the tour, the /hf page.
        ([], "static/js/i18n/ru.js", '  a11yCell: "Сборка",', '  a11yCell: "Ячейка",'),
        ([], "static/js/i18n/en.js", '  cellsDividerLabel: "Assemblies",', '  cellsDividerLabel: "Cells",'),
        # The Arabic plural, which the first sweep missed because its pattern was the singular's letters.
        ([], "static/js/i18n/ar.js", '  cellsDividerLabel: "التجميعات",', '  cellsDividerLabel: "الخلايا",'),
        # The English word left in another language's string, as it stood in the Chinese table.
        ([], "static/js/i18n/zh.js", '  a11yCell: "组装",', '  a11yCell: "cell",'),
        ([], "static/js/onboarding-strings.js",
         'кэш моделей скаута: сборка один раз',
         'кэш моделей скаута: ячейка один раз'),
        ([], "static/js/hf-text.js",
         '    modelsPageSub: "Everything the controller can serve — sizes, which assemblies use what,',
         '    modelsPageSub: "Everything the controller can serve — sizes, which cells use what,'),
        # The /hf tour, in a module of its own since #720 (hf-tour.js): the old word in its first step.
        ([], "static/js/hf-tour.js", "models directory — every assembly whose engine reads GGUF", "models directory — every cell whose engine reads GGUF"),
        # A word one language says no more (issue #787): the German of a button that brings back, which said it shows.
        ([], "static/js/i18n/de.js", 'nomShow: "Wiederherstellen"', 'nomShow: "Einblenden"'),
        # The caravan under one of its two other German names, and under one in a string whose key stands in quotes: 564 such strings went unread.
        ([], "static/js/i18n/de.js", 'caravanSilent: "Die Karawane hat nicht geantwortet"', 'caravanSilent: "Caravan hat nicht geantwortet"'),
        ([], "static/js/i18n/de.js", '"engineIdsEmpty": "Es gibt noch keine Engine-IDs."', '"engineIdsEmpty": "Der Karavan hat noch keine Engine-IDs."'),
        # The second Arabic word of an assembly and of a machine (#787): in a dictionary, and in a tour.
        ([], "static/js/i18n/ar.js", 'rackOpen: "افتح التجميع"', 'rackOpen: "افتح التجميعة"'),
        ([], "static/js/onboarding-strings.js", "محركات الجهاز موجودة الآن", "محركات الآلة موجودة الآن"),
        # The caravan by its Latin name in a language that has a word for it (issue #794): the other rows of the table go by the same reading.
        ([], "static/js/i18n/es.js", 'caravanSilent: "La caravana no respondió"', 'caravanSilent: "Caravan no respondió"'),
        # An engine's build called by the assembly's word in Russian (issue #787), and a new string of the English that names such a build.
        ([], "static/js/i18n/ru.js", 'trainBuild: "Версия движка неизвестна."', 'trainBuild: "Версия сборки неизвестна."'),
        ([], [("static/js/i18n/en.js", '  a11yCell: "Assembly",', '  a11yCell: "Assembly",\n  newBuild: "A newer build is out.",'),
              ("static/js/i18n/ru.js", '  a11yCell: "Сборка",', '  a11yCell: "Сборка",\n  newBuild: "Вышла новая сборка.",')]),
    ],
    "check_tour_i18n": [
        # A number and its unit a line may part (issue #787): in a tour of the board, where only the English string tells the Russian «с» from the preposition,
        # and in the /hf page's own.
        ([], "static/js/onboarding-strings.js", "примерно за 2\\u00a0с", "примерно за 2 с"),
        ([], "static/js/hf-tour.js", '       "What is selected, where it lands', '       "In 5 min: what is selected, where it lands'),
        ([], "static/js/onboarding-strings.js",
         '  tourCfgBuildB:', '  tourCfgBuildBRENAMED:'),
        # A step of the /hf tour still in English in another language.
        ([], "static/js/hf-tour.js",
         '       "Was ausgew\u00e4hlt ist, wohin es kommt, ob es passt und ob etwas \u00fcberschrieben w\u00fcrde \u2014 bevor Sie auf Download klicken. Laufende Downloads (mit Abbrechen) und unterbrochene (mit Fortsetzen) sind ebenfalls hier zu finden. Die Zeile eines Downloads hat dasselbe [[comment]]-Feld: Schreiben Sie \u00fcber das Modell, w\u00e4hrend es l\u00e4dt."],',
         '       "What is selected, where it lands, whether it fits and whether anything would be written over \u2014 before you press Download. Running downloads (with Cancel) and interrupted ones (with Resume) live here too. A download\'s row has the same [[comment]] box: write about the model while it downloads."],'),
        # The /hf page's own list of languages with another picture, or with none (#700); two languages with one picture on every page.
        ([], "static/js/hf-text.js", '["de", "Deutsch", "\U0001f968"]', '["de", "Deutsch", "\U0001f37a"]'),
        ([], "static/js/hf-text.js", '["ru", "Русский", "\U0001fa86"]', '["ru", "Русский"]'),
        ([], "static/js/i18n-data.js", 'label: "中文", emoji: "\U0001f43c"', 'label: "中文", emoji: "\U0001f958"'),
        # The sign-in page's own list drifting from the app's: a label, and a language left in its table.
        ([], "rust/crates/admin/src/web/page_shell.html", '["de","Deutsch"]', '["de","deutsch"]'),
        ([], "rust/crates/admin/src/web/page_shell.html", '    de:{langLabel:', '    nl:{langLabel:'),
        # A page drawn right to left again: the direction written by the board's language switch, a rule for it in a stylesheet.
        ([], "static/js/i18n.js", "  document.documentElement.lang = lang;\n", '  document.documentElement.lang = lang;\n  document.documentElement.dir = lang === "ar" ? "rtl" : "ltr";\n'),
        ([], "static/css/base.css", ".sys-back:hover { border-color: var(--accent); }", '.sys-back:hover { border-color: var(--accent); }\n:root[dir="rtl"] .sys-back { left: 0; }'),
    ],
    "testability_names": [
        (["--check"], "static/index.html",
         '<div id="tr-placementMap"',
         '<div data-t="hook-nobody-registered"></div>\n            <div id="tr-placementMap"'),
        # The way back (issue #369): a name written into the doc's list that nothing in the source emits. The list keeps no count
        # any more, so the names compared both ways are the whole of what holds it to the source.
        (["--check"], "docs/testability.md", "- `agent-row`\n", "- `agent-row`\n- `agent-nobody-emits`\n"),
        # A composed name whose builder is gone: the source and the doc still both name it, so only this check sees it.
        (["--check"], "static/js/models-page.js", 'hook: "models-fits", editable', 'hook: "models-fitted", editable'),
    ],
    "check_boot_guard": [
        ([], "static/system.html", 'data-t-state', 'data-t-state-DRIFTED'),
        # The /quants page (issue #17) without its inline guard: a lost module would strand it at "loading".
        ([], "static/quants.html", "/* Inline ON PURPOSE", "/* Inline ON PURPOSES"),
        # The same on a page the hand-written list of pages never named (both arrived 2026-11-27): the guard came
        # off /hardware for a month of green runs, because the check only ever read the nine names it was told.
        ([], "static/hardware.html", "/* Inline ON PURPOSE", "/* Inline ON PURPOSES"),
        # The boot's first word must be the first module that runs: moved down, a graph that never loads leaves nothing.
        ([], "static/js/main.js", 'import { BootStep } from "./boot-step.js";\nimport { LAUNCH_CATALOG } from "./launch-catalog.js";',
         'import { LAUNCH_CATALOG } from "./launch-catalog.js";\nimport { BootStep } from "./boot-step.js";'),
        # The writer and the reader of the step name must agree.
        ([], "static/js/boot-step.js", "window.__bootWaiting = what;", "window.__bootStep = what;"),
        # A step the banner can name, dropped from the boot.
        ([], "static/js/main.js", 'BootStep.waitsFor("/api/state");', ''),
    ],
    # The page must load whole (2026-11-20: the board was dead at "Cannot access 'LAUNCH_CATALOG' before initialization").
    # The second breakage is the outage itself, put back: the page's own entry dies on it. The rest belong to the second half of
    # the guard — every module of `static/js/` booted as an entry of its own. The board's own order of evaluation does NOT catch
    # those: read a binding in a constructor and the page still stands, while the module that owns the class dies when the graph
    # is entered from its side. The first five are the traps of issue #206, put back on purpose, in one line. The last four are
    # issue #208's: the sweep emptied, a lying ring row (gone module / closed ring), the cloud.js singleton ring put back, and a
    # page-visible name the move broke. RING stands empty now, so a returned ring has no row to hide behind.
    #
    # The first breakage sweeps every module, and so does the intact start: it is given the first one's arguments (GuardTrial.first), so this
    # one stays first. The page itself boots with it, so a sweep that boots the page's own entry alone does not notice. The sweep that finds
    # none boots none, the one cut short boots one. The others name the one module that dies of them (--only): one node for each, not one
    # for every module of the board. Before that ten starts of the eleven swept them all, twice in a `checks` job, and took 40 % of the
    # processor of its two self-tests (2026-12-27).
    "test_js_boot": [
        # A static initialiser reads `MachineDrawer.DISK` while machine-head.js evaluates: the page boots, `machine-drawer.js` dies.
        ([], "static/js/machine-head.js",
         "  static get PANES() {\n"
         "    return [MachineDrag.PANE, MachineDrawer.DISK, MachineDrag.PAGE, \"[data-machine-legend]\", \".launch-stage\", \"[data-stage-list]\", \"[data-setting-room]\", \"[data-setting-list]\", \"[data-build-nodes]\"];\n"
         "  }",
         "  static PANES = [MachineDrag.PANE, MachineDrawer.DISK, MachineDrag.PAGE, \"[data-machine-legend]\", \".launch-stage\", \"[data-stage-list]\", \"[data-setting-room]\", \"[data-setting-list]\", \"[data-build-nodes]\"];"),
        (["--only", "static/js/main.js"], "static/js/cell-settings.js", "    this.given = catalog;\n    this.aliasReader = aliases;",
         "    this.given = catalog ?? LAUNCH_CATALOG;\n    this.aliasReader = aliases;"),
        # The board's singleton builds `ServerOrder` as its module evaluates: `server-order.js` dies, the page does not notice.
        (["--only", "static/js/server-order.js"], "static/js/pool-board.js", "    this._sources = null;          //",
         "    this._sources = new ServerOrder();  //"),
        # The page's one set of landed readings read at construction (the defect of issue #206 in provider-glances.js).
        (["--only", "static/js/usage-stats.js"], "static/js/provider-glances.js",
         "    this.given = { edit, connect, remove, retry, landed, resets };",
         "    this.given = { edit, connect, remove, retry, landed: landed ?? READING_LANDED, resets };"),
        # The builder builds its settings panel as its module evaluates: `launch-settings.js` dies.
        (["--only", "static/js/launch-settings.js"], "static/js/machine-build.js", "    this.assembly = new LaunchAssembly();\n",
         "    this.assembly = new LaunchAssembly();\n    this._panel = new LaunchSettingsPanel(this);\n"),
        # The sweep cut short past its own list: every module of the folder has an answer, or the guard is red.
        ([], "scripts/test_js_boot.py", "    boot = entries()\n", "    boot = entries()[:1]\n"),
        # The sweep narrowed to nothing it can find: a guard that booted no module must not read as one that checked everything.
        ([], "scripts/test_js_boot.py", '(ROOT / "static" / "js").rglob("*.js")',
         '(ROOT / "static" / "js").rglob("*.mjs")'),
        # A row of the ring list that names a module the tree does not have: the list lies, and the death behind it goes unlisted.
        (["--only", "static/js/main.js"], "scripts/test_js_boot.py", 'RING = {}',
         'RING = {\n    "static/js/pools-gone.js": "a ring whose module is gone",\n}'),
        # A row of the ring list kept after the ring closed: a module that loads whole may not be forgiven by an old line.
        (["--only", "static/js/main.js"], "scripts/test_js_boot.py", 'RING = {}',
         'RING = {\n    "static/js/main.js": "a ring that closed",\n}'),
        # The ring of issue #208 put back: cloud.js builds a singleton as it itself evaluates, reading a neighbour's class before
        # that module ran. With RING empty nothing forgives it, and the guard is red on that entry.
        (["--only", "static/js/pools.js"], "static/js/cloud.js", 'import { PoolCards } from "./pools.js";',
         'import { PoolCards } from "./pools.js";\nconst POOL_CARDS = new PoolCards();'),
        # A page-visible name broken by a move: cloud.js stops exporting what topology-dnd.js imports, and the page no longer links.
        (["--only", "static/js/main.js"], "static/js/cloud.js", 'export function closeCloudProviderModal() {', 'function closeCloudProviderModal() {'),
    ],
    # The bar of every page is the template's, and the way back to the main board is in it (1.3.552): a page edited by hand, the
    # machine's window without its link (the defect that started this), a second bar, a stylesheet that takes the link away
    # elsewhere, the rule keyed on a word Routing shares with the board, a page with no row, and the views' words changed.
    "check_header": [
        # The document's table of pages against the pages there are (#787): a page with no row, a page started by another script, a path the
        # controller does not serve, a page that is gone, and a count of files, out of date with the next merge.
        ([], "docs/frontend.md", "| `static/tokens.html` | `/tokens` |", "| `/tokens` |"),
        ([], "docs/frontend.md", "`/js/token-counters-page.js` | what", "`/js/tokens-page.js` | what"),
        ([], "docs/frontend.md", "| `/tokens` | `/js/token", "| `/token` | `/js/token"),
        ([], "docs/frontend.md", "| `static/tokens.html` |", "| `static/tokens.html` | `/tokens` | `/js/token-counters-page.js` | |\n| `static/token.html` |"),
        ([], "docs/frontend.md", "The UI is native ES modules", "The UI is 477 native ES modules"),
        ([], "static/routing.html", 'data-t="header-back" href="/board"', 'data-t="header-back" href="/boards"'),
        ([], "static/quants.html", 'data-t="header-back" href="/board"', 'data-t="header-back" href="/boards"'),
        ([], "static/index.html",
         next(line for line in (ROOT / "static/index.html").read_text(encoding="utf-8").splitlines(keepends=True)
              if 'data-t="header-back" data-view-only="machine"' in line),
         ''),
        ([], "static/models.html", '<!-- header:end -->\n', '<!-- header:end -->\n  <header class="topbar" data-t="header"></header>\n'),
        ([], "static/css/topology-board.css", 'html[data-board-view="machine"] .topology-cables { display: none; }\n',
         'html[data-board-view="machine"] .topology-cables { display: none; }\nhtml[data-board-view="machine"] .topbar-back { display: none; }\n'),
        ([], "static/css/base.css", 'html:not([data-board-view="machine"]) .topbar-back[data-view-only="machine"] { display: none; }',
         'html[data-board-view="main"] .topbar-back { display: none; }'),
        ([], "scripts/gen_header.py",
         '        "system": Page(file="system.html", title="System &amp; settings", title_key="systemSubtitleBrand",\n                       tour=False),\n', ''),
        ([], "static/js/board-view.js", 'return this.isMachine ? "machine" : "main";', 'return this.isMachine ? "machine" : "home";'),
        # The browser's tab (issue #787): a page called otherwise in the tab than in its bar, the dash of six pages of before, and no tab at all.
        ([], "static/models.html", "<title>Models on disk — Lama Caravan</title>", "<title>Models — Lama Caravan</title>"),
        ([], "static/engines.html", "<title>Engines — Lama Caravan</title>", "<title>Engines - Lama Caravan</title>"),
        ([], "static/hf.html", "<title>Hugging Face — Lama Caravan</title>", ""),
        # The bar's stylesheets unlinked: the header draws unstyled (issue #58, #70). Each page must link cards.css and form.css.
        ([], "static/quants.html", '<link rel="stylesheet" href="/css/form.css">\n', ''),
        ([], "static/params.html", '<link rel="stylesheet" href="/css/cards.css">\n', ''),
    ],
    # A machine-level action that the board cannot take back must ask the name TYPED: each of the three, put back to
    # a dialog a click answers (or one whose suggestion Tab takes), must turn the guard red.
    "check_typed_machine_actions": [
        ([], "static/js/topology-render.js",
         'const ok = await appConfirmTyped(\n        t(hostPowerTextKey(hostId, "reboot"))',
         'const ok = await appConfirm(\n        t(hostPowerTextKey(hostId, "reboot"))'),
        ([], "static/js/topology-render.js",
         'const ok = await appConfirmTyped(\n        t(hostPowerTextKey(hostId, "poweroff"))',
         'const ok = await appPrompt(\n        t(hostPowerTextKey(hostId, "poweroff"))'),
        ([], "static/js/remote-cells.js",
         'if (!(await appConfirmTyped(question, name,', 'if (!(await appConfirm(question, name,'),
        # Typed, but not the machine's name: the words asked for are something else.
        ([], "static/js/topology-render.js",
         'hostId,\n        { confirmLabel: t("hostRebootOk")', '"reboot",\n        { confirmLabel: t("hostRebootOk")'),
    ],
    "check_field_homes": [
        ([], "static/js/constants.js",
         '"TEMPERATURE", "TOP_K", "TOP_P", "MIN_P"] }',
         '"TOP_K", "TOP_P", "MIN_P"] }'),
        # A runner panel renamed in the markup: the loader walks nothing, and the page's address had no panel to show in.
        ([], "static/index.html", 'id="tr-pageFields"', 'id="tr-pageFieldz"'),
        ([], "static/index.html", 'id="tr-packageFields"', 'id="tr-packageFieldz"'),
    ],
    "check_runner_model_fields": ([], "contract/controller.json", '"modelField": "TRANSLATE_MODEL"', '"modelField": "NO_SUCH_FIELD"'),
    "check_command_mirrors": [
        # A launch argument is assembled again in the cell editor.
        ([], "static/js/command-preview.js",
         "target.textContent = reply.command;", 'target.textContent = `serve --host ${reply.command}`;'),
        # The Settings step of a saved build makes a llama.cpp line of its own again (#651, #752): a flag pushed as a word of the page.
        ([], "static/js/cell-settings-step.js",
         "const { reading, tab } = this, said = tab.lineOf(this.key, reading);",
         'const { reading, tab } = this, said = { state: "ready", words: [{ word: "--ctx-size", kind: "alias" }] };'),
    ],
    "check_models_root": [
        # The defect of issue #214 coming back: a package start names its own place for the library again.
        ([], "rust/crates/admin/src/domain/runner/start_line/model_path.rs",
         "{MODELS_ROOT}{}", '\\"${{LLAMA_MODELS_DIR:-$HOME/llama-model-cache}}\\"/{}'),
        # The editor adds its own shell path instead of using the response as given.
        ([], "static/js/command-preview.js", "target.textContent = reply.command;",
         'target.textContent = \'${LLAMA_MODELS_DIR:-$HOME/llama-model-cache}/\' + reply.command;'),
        # The page's copy of the folder drifts from the program's.
        ([], "static/js/cell-defaults.js", 'static MODELS_HOME_FOLDER = "llama-model-cache";', 'static MODELS_HOME_FOLDER = "llama.cpp/models";'),
        # The folder a cell of another machine is told written as a word of its own, not built of the one folder.
        ([], "static/js/cell-defaults.js", "static REMOTE_MODELS_DIR = `~/${this.MODELS_HOME_FOLDER}`;",
         'static REMOTE_MODELS_DIR = "~/llama-model-cache";'),
        # The program's word renamed: the guard looks at nothing, and must say so.
        ([], "rust/crates/admin/src/domain/runner/mod.rs", "pub const MODELS_ROOT: &str", "pub const MODELS_ROOTS: &str"),
    ],
    # A field riding through rebuilds must be named in every one: drop the
    # name at one boundary — the guard must name EXACTLY that one.
    "check_static_modules": [
        # The exact defect that shipped: an import list with a doubled comma.
        # `node --check` passes this file; the board dies at parse.
        ([], "static/js/topology-render.js",
         "  startRemoteStartWatch,\n", "  startRemoteStartWatch,,\n"),
        # Nothing left to parse — a check that checks nothing must say so.
        ([], "scripts/check_static_modules.py",
         'JS_DIRS = ("static/js", "static/js/i18n")', 'JS_DIRS = ("static/nowhere",)'),
    ],
    "check_board_live_patch": [
        # The live patcher restates a fact the builder already owns — the
        # shape that let a fixed line last exactly one poll tick.
        ([], "static/js/topology-render.js",
         '_liveSet(nodeEl, "[data-live-hostage]", hostAgeText(n));',
         '_liveSet(nodeEl, "[data-live-hostage]", t("nodeScoutLastReport", { ago: `${n.ageSeconds}s` }));'),
        # The single source stops building it — nothing left to protect.
        ([], "static/js/host-words.js",
         't("nodeScoutLastReport", { ago: HostWords._ageShort(age) })', '`${HostWords._ageShort(age)} ago`'),
        # 1.3.588: the patch reads a cell's request count itself — the line's work has two rules again, and the ring and `last` can disagree.
        ([], "static/js/topology-render.js",
         "const speed = new CellSpeed(s, running);", "const speed = new CellSpeed(s, running); const busyNow = s.requestsProcessing > 0;"),
        # The class stops reading the count — nothing left to protect.
        ([], "static/js/cell-speed.js",
         "this.requests = CellSpeed.count(s.requestsProcessing);", "this.requests = CellSpeed.count(s.requests);"),
        # The class goes away (renamed) — the guard says there is nothing to check, instead of staying green.
        ([], "static/js/cell-speed.js", "export class CellSpeed {", "export class CellSpeeds {"),
        # 1.3.589: the machine's token speed panel reads the count itself — a second place that says who works.
        ([], "static/js/charts.js",
         "this.running().filter((s) => new CellSpeed(s, true).working)", "this.running().filter((s) => s.requestsProcessing > 0)"),
        # 2026-11-07: the patch sums a cell's cards itself — the badge the builder drew and the one the tick writes read the report two ways.
        ([], "static/js/topology-render.js",
         "...CellMemory.measured(s, n) });",
         "...CellMemory.measured(s, n), vramBytes: Object.values(s.gpuMem || {}).reduce((a, b) => a + b, 0) * 2 ** 20 });"),
        # The class stops reading the cards' figures — nothing left to protect.
        ([], "static/js/cell-memory.js", "const mem = s.gpuMem || {};", "const mem = s.gpuMemory || {};"),
        # Issue #82: the patch writes a machine's RAM figures itself again — the row the builder drew and the one the tick writes read the
        # report two ways, as both did before.
        ([], "static/js/topology-render.js",
         "    MachineCpu.of(n).patch(nodeEl);",
         "    MachineCpu.of(n).patch(nodeEl); const ram = n.cpu?.ram || {}; _liveSet(nodeEl, \"[data-live-cpuram]\", `${ram.usedGb}/${ram.totalGb} GB`);"),
        # The class stops reading the RAM in use — nothing left to protect.
        ([], "static/js/machine-cpu.js", "this.usedGb = ram.usedGb;", "this.usedGb = ram.used;"),
        # Issue #341: the patch reads a machine's sensors itself — the head the builder drew and the one the tick writes would say two things.
        ([], "static/js/topology-render.js",
         "    MachineHeat.of(n).patch(nodeEl);",
         "    MachineHeat.of(n).patch(nodeEl); _liveSet(nodeEl, \"[data-live-heat]\", String((n.temperatures || [])[0]?.tempC));"),
        # The class stops reading the sensors — nothing left to protect.
        ([], "static/js/machine-heat.js", "return Array.isArray(this.node.temperatures) ? this.node.temperatures : null;",
         "return Array.isArray(this.node.sensors) ? this.node.sensors : null;"),
    ],
    "check_proxy_id_namespace": [
        ([], "rust/crates/admin/src/domain/client_proxy.rs",
         f'pub const PROXY_ID_PREFIX: &str = "{PROXY_NAMESPACE}:proxy:";',
         f'pub const PROXY_ID_PREFIX: &str = "{prefix}:proxy:";')
        for prefix in ("controller", "in", "out", "rule")
    ],
    # `grep -q` on a pipe under pipefail: a machine with two cards read "no NVIDIA GPU" (2026-11-02). The scout's installer reads ufw's
    # state through such a pipe.
    "check_shell_pipes": (
        [], "rust/crates/scout/install.sh",
        'grep "Status: active" >/dev/null', 'grep -q "Status: active"'),
    # The board's words about installing a scout against the installer (issue #108). Each breakage is a way they part again.
    "check_scout_target": [
        ([], "rust/crates/admin/src/fleet/host_power.rs", "let result = ScoutCall::of_host", 'let client = &self.app.http; let result = ScoutCall::of_host'),
        ([], "rust/crates/admin/src/fleet/host_power.rs", "let result = ScoutCall::of_host", 'let url = host.pointer("/agentUrl"); let result = ScoutCall::of_host'),
        ([], "rust/crates/admin/src/fleet/scout.rs", "fields.push((ScoutTarget::HEADER, Percent::encode(host)));", ""),
        ([], "rust/crates/admin/src/fleet/host_power.rs", "let result = ScoutCall::of_host", 'let url = host.get("agentUrl"); let result = ScoutCall::of_host'),
        ([], "rust/crates/admin/src/fleet/scout_pairing.rs", "match scout.unpair()", 'self.app.http.ask("POST", url, &[], &[], timeout)?; match scout.unpair()'),
    ],
    "check_scout_install_words": [
        # The release's table takes a third kind of machine and the words do not name it: the next platform landing without its words.
        ([], "contract/scout_platforms.json",
         '"facts": "scout-bundle-darwin-arm64.json"}',
         '"facts": "scout-bundle-darwin-arm64.json"},\n    {"platform": "linux-aarch64", "uname": "Linux-aarch64"}'),
        # The installer stops finding its machine in the controller's lines: no system is read, and nothing would hold the words.
        ([], "rust/crates/scout/install.sh", 'if [[ "$system" == "$SYSTEM" ]]; then', 'if [[ "$system" == "Linux-x86_64" ]]; then'),
        # One language's window no longer names the system: the hint silent on the main thing, the defect of 2026-11-15.
        ([], "static/js/i18n/ru.js", 'scoutInstallHint: "Для Linux x86_64 с systemd', 'scoutInstallHint: "Для Linux с systemd'),
        # One language's window forgets the Mac: the words promise less than the installer does.
        ([], "static/js/i18n/es.js", "o en un Mac con Apple Silicon (macOS) y luego", "y luego"),
        # The tour sends people to the clone's ./install.sh again.
        ([], "static/js/onboarding-strings.js", "在该机器上运行那里显示的命令。", "在该机器上执行其仓库中的 <code>./install.sh</code>。"),
        # A controller's answer sends people to git pull again.
        ([], "rust/crates/admin/src/fleet/scout_pairing.rs",
         "update it: run the command of ＋ Add scout on that machine", "update it: git pull and ./install.sh on that machine"),
        # The forget dialog names an uninstaller with no path: nobody stands in the folder it is in.
        ([], "static/js/i18n/de.js", "führe ~/caravan-scout/current/scripts/uninstall.sh auf", "führe uninstall.sh auf"),
        # The installer links its release under another name: the path the words name no longer exists.
        ([], "rust/crates/scout/install.sh", 'ln -sfn "releases/${COMMIT}" "${SCOUT_HOME}/current"', 'ln -sfn "releases/${COMMIT}" "${SCOUT_HOME}/active"'),
    ],
    # A flag llama.cpp took away: a cell with it says "invalid argument" and does not start (2026-11-03).
    "check_launch_migration": [
        ([], "contract/migration/legacy_0558c3771.tsv", "CTX_SIZE", "PORT"),
        ([], "rust/crates/admin/src/fleet/build_line.rs", "runner.own_command(config)", 'include_str!("legacy_0558c3771.tsv")'),
        ([], "rust/crates/admin/src/fleet/build_line.rs", "runner.own_command(config)", "source.linked_translation(config, runner)"),
        ([], "rust/crates/admin/src/fleet/build_line.rs", "runner.own_command(config)", "ParamDictionary::new()"),
        ([], "rust/crates/admin/src/domain/agent_assembly/draft.rs", "let values = self.values(doc, registry)?;", "SetFields::of(config);"),
        ([], "rust/crates/admin/src/fleet/build_line.rs", "runner.own_command(config)", "LegacyFields::favorites(registry, field)"),
        ([], "rust/crates/admin/src/domain/agent_assembly/draft.rs", "let values = self.values(doc, registry)?;", "let values = LegacyFields::preset(row, fields, table);"),
        ([], "rust/crates/admin/src/fleet/build_line.rs", "runner.own_command(config)", "LegacyFields::pairs(row)"),
        ([], "rust/crates/admin/src/fleet/build_line.rs", "runner.own_command(config)", "LegacyFields::comparison_kinds(row)"),
        ([], "rust/crates/admin/src/fleet/build_line.rs", "runner.own_command(config)", 'runner.own_command(config); let _ = "/api/param-entries/save";'),

        ([], "rust/crates/admin/src/fleet/build_line.rs", "runner.own_command(config)", "runner.command(config)"),
        ([], "rust/crates/admin/src/fleet/launch/preview.rs", "runner.own_command(config)", "runner.command(config)"),
        ([], "rust/crates/admin/src/fleet/build_line.rs", "let values = BuildValues::for_start(body)?;", "let values = FieldsToValues::new(records, id, row).translate(config);"),
        ([], "rust/crates/admin/src/fleet/start/line_part.rs", "let command = BuildLine::of(self.app).command(body, &run)?;", "let command = LaunchScript::of(self.app).write_controller(config);"),
        ([], "rust/crates/admin/src/fleet/start/line_part.rs", "let command = BuildLine::of(self.app).command(body, &run)?;", "let command = LlamaRoleFields::words(config);"),
        ([], "rust/crates/admin/src/fleet/launch/preview.rs", "let runner = self.app.runners.for_config(config);", "let runner = self.local_command(config, None);"),
        ([], "rust/crates/admin/src/routes/cells.rs", "let app = self.app;", "let app = self.app; LlamaArgs::build(config, paths, headers);"),
        ([], "rust/crates/admin/src/fleet/build_line.rs", "let aliases = self.aliases()?;", "let aliases = script.before_script(config, None);"),
        ([], "rust/crates/admin/src/fleet/start/line_part.rs", "let command = BuildLine::of(self.app).command(body, &run)?;", "let command = LlamaArgs::build_laid(config, paths, headers, own);"),
        ([], "rust/crates/admin/src/fleet/start/line_part.rs", "let command = BuildLine::of(self.app).command(body, &run)?;", "let command = script.local_laid(config, None);"),
        ([], "rust/crates/admin/src/fleet/start/line_part.rs", "let command = BuildLine::of(self.app).command(body, &run)?;", "let command = script.command_cell_laid(config);"),
        ([], "rust/crates/admin/src/fleet/start/line_part.rs", "let command = BuildLine::of(self.app).command(body, &run)?;", "let command = script.render_laid(config, None);"),
    ],
    "check_llama_flags": [
        ([], "rust/crates/rules/src/lib.rs",
         "pub mod alias_roles;", 'pub mod alias_roles; const X: &str = "--api-key";'),
        # An external test module named by #[cfg(test)] in lib.rs, with no hint in its own filename.
        ([], AllowedEdits([("rust/crates/wire/src/stutter.rs", "use std::fmt;", 'use std::fmt; const X: &str = "--api-key";')])),
        ([], "rust/crates/admin/src/config/extra.rs",
         '("--api-key", "API_KEY")', '("--host", "API_KEY")'),
        ([], "rust/crates/admin/src/config/builder.rs",
         "impl<'app> CellCommand<'app> {", """impl<'app> CellCommand<'app> { const X: &str = "OTHER_API_KEY=";"""),
        ([], "rust/crates/admin/src/routes/aliases.rs",
         'impl AliasRoutes {', 'impl AliasRoutes { const X: &str = "--api_key";'),
        ([], "rust/crates/admin/src/config/shown/key_mask.rs", '"--api-ke"', '"--api-"'),
        ([], "rust/crates/admin/src/config/shown/secrets.rs", '"key",\n        "keys"', '"keys"'),
        ([], "rust/crates/admin/src/config/args/service.rs",
         '("--api-key", "API_KEY")', '("--host", "API_KEY")'),
        ([], "rust/crates/admin/src/config/args/migration.rs",
         '("--api-key", "API_KEY")', '("--host", "API_KEY")'),
        ([], "rust/crates/admin/src/routes/cells.rs",
         'impl CellRoutes {', 'impl CellRoutes { const EXTRA_KEY: &str = "OTHER_API_KEY";'),
        ([], "rust/crates/admin/src/config/args/migration/switches.rs",
         'self.push(&["--load-mode", &load_mode]);', 'self.push(&["--no-mmap", &load_mode]);'),
        # Issue #229: the help is the package's pin's — a pin moved without its help, and the pin's web UI under a name its step does not
        # find (the build would take llama.cpp's own download instead, quietly).
        ([], "engines/llama-server/engine.toml",
         'commit = "171527522610996f5f0acf12334e185156ca8f44"', 'commit = "0123456789abcdef0123456789abcdef01234567"'),
        ([], "engines/llama-server/engine.toml", 'name = "llama-ui-v1.1.0.tar.gz"', 'name = "llama-b12774-ui.tar.gz"'),
    ],
    # The flash-attention / V-cache rule in one place per language, both copies on one table (issue #202).
    # Each breakage is the defect the guard is for: a second copy of the rule in the Apply path, and a browser
    # pin that no longer reads the shared table.
    "check_kv_cache_rule": [
        ([], "static/js/cell-config-check.js",
         '  const kv = isCommandPath ? "" : KvCache.refusedType(said);',
         '  const kv = isCommandPath ? "" : ((cfg) => { const flash = String(cfg.ENABLE_FLASH_ATTN ?? "").trim().toLowerCase();'
         ' if (!flash || ["1", "true", "yes", "on"].includes(flash)) return "";'
         ' const kind = String(cfg.CACHE_TYPE_V ?? "").trim().toLowerCase();'
         ' return ["", "f32", "f16", "bf16"].includes(kind) ? "" : kind; })(config);'),
        ([], "scripts/test_js_kv_cache.py", '"kv_cache.json"', '"kv_cache_copy.json"'),
    ],
    # The completeness of a split set is the runner's rule, asked of one place (issue #213). Each breakage is
    # the defect the guard is for: a second copy of the count in the listing, the listing counting the name
    # alone again, and the JS pin losing the measured five-of-six case.
    "check_listing_parts_rule": [
        ([], "rust/crates/admin/src/models/listing.rs",
         'const ROWS: [&\'static str; 3] = ["model", "mmproj", "draft"];',
         'const ROWS: [&\'static str; 3] = ["model", "mmproj", "draft"];\n    const SIX_PART_SETS_BRING: u32 = 5;'),
        ([], "rust/crates/admin/src/models/listing.rs",
         "runner.parts_brought(field, rel)",
         "None"),
        ([], "scripts/test_js_machine_models.py",
         "parts: 5, partsFound: 5",
         "parts: 6, partsFound: 5"),
    ],
    # A quality band is made once, by the weights (issue #274: the digit in a name, a regex over its letters and
    # a bit-depth number beside the table each spelled «loses too much», and the same 3.8 bits was one word in one
    # column and its opposite in the next). Each breakage is one of those readings coming back.
    "check_quant_band": [
        # A chip decides the band from what the quant weighs, in its own file: the verdict has a second home.
        ([], "static/js/quant-said.js",
         "QuantName.tone(band)",
         'QuantName.tone(entry.avg >= 5 ? "quantsQualityHigh" : "quantsQualityMid")'),
        # «Loses too much» reads the weights itself instead of asking the verdict.
        ([], "static/js/hf-repo-view.js",
         'return HfQuant.band(quant) === "quantsQualityLow";',
         "return (HfQuant.avgBits(quant) ?? 0) < 3.5;"),
        # The regex over the letters of a name is back (issue #274).
        ([], "static/js/hf-repo-view.js",
         'const BAND_FLOORS = [["quantsQualityLow", 0],',
         'const LOW_QUANT_RE = /^I?Q[123]/;\nconst BAND_FLOORS = [["quantsQualityLow", 0],'),
        # A shelf of the file list folds by a bit depth, hiding the honest row that stands on it.
        ([], "static/js/hf-repo-view.js",
         "for (const group of groups) group.low = group.rows.length > 0 && group.rows.every((row) => row.low);",
         "for (const group of groups) group.low = group.bits <= 3;"),
        # The reading of a name keeps a floor of its own beside the table.
        ([], "static/js/quant-name.js",
         "  static band(quant) {\n    return HfQuant.band(quant);\n  }",
         '  static band(quant) {\n    return (HfQuant.avgBits(quant) ?? 0) >= 5 ? "quantsQualityHigh" : "quantsQualityMid";\n  }'),
        # The snapshot is edited to accept two verdicts on equal weights — the defect written into the pin.
        ([], "scripts/test_js_quants_page.py",
         '[[3.8,"quantsQualityMid",false],[3.8,"quantsQualityMid",false]',
         '[[3.8,"quantsQualityMid",false],[3.8,"quantsQualityLow",false]'),
        # The fold of a mixed shelf stops being pinned: a first choice is folded away and nobody notices.
        ([], "scripts/test_js_hf_repo_view.py",
         '("a_shelf_folds_only_when_every_quant_on_it_loses", "",',
         '("a_shelf_folds_by_its_bit_depth", "",'),
    ],
    # The /quants page is a snapshot of values, not a check, and it is named here for one pin: the size
    # order of the legend (issue #312, the owner, on the live page: «S, M, L, XL, XXL, затем XS и XXS»).
    # The page prints a group in the order of the TOKENS table, so the row out of place is made in the
    # table — the one place the order lives: the legend prints it as it stands.
    "test_js_quants_page": [
        ([], "static/js/quant-name.js",
         '  { text: "XXS", word: "quantsWordXXS", help: "quantsTokXXS", group: "grade" },\n'
         '  { text: "XS", word: "quantsWordXS", help: "quantsTokXS", group: "grade" },\n'
         '  { text: "S", word: "quantsWordS", help: "quantsTokS", group: "grade" },',
         '  { text: "S", word: "quantsWordS", help: "quantsTokS", group: "grade" },\n'
         '  { text: "XXS", word: "quantsWordXXS", help: "quantsTokXXS", group: "grade" },\n'
         '  { text: "XS", word: "quantsWordXS", help: "quantsTokXS", group: "grade" },'),
    ],
    # The quant read off a name is the dictionary's rule (issue #217). Each breakage is the defect the guard is for:
    # a copy that drifts from the dictionary, or a second home of the rule beside it.
    "check_quant_rule": [
        # The browser's mirror loses a word the dictionary has: the copies drift, and a name reads as no quant.
        ([], "static/js/hf-repo-view.js",
         '"Q4_K_L", "Q4_K_XL", "Q4_K_XXL",',
         '"Q4_K_L", "Q4_K_XL",'),
        # The prefix mirror drifts: the UD- labels have no prefix the browser knows.
        ([], "static/js/hf-repo-view.js",
         '{ text: "UD", word: "quantsWordUD", help: "quantsTokUD" },',
         '{ text: "UDX", word: "quantsWordUD", help: "quantsTokUD" },'),
        # The dictionary loses the UD- prefix: the measured pair is one label again.
        ([], "contract/hf_quant.json",
         '"prefixes": [\n  "UD"\n ],',
         '"prefixes": [\n  "XX"\n ],'),
        # A case pins a label the vocabulary cannot say: an invention, not a reading.
        ([], "contract/hf_quant.json",
         '"name": "m-Q8_0.gguf",\n   "quant": "Q8_0"',
         '"name": "m-Q8_0.gguf",\n   "quant": "Q8_1"'),
        # The server's pattern is its own text again, beside the dictionary.
        ([], "rust/crates/admin/src/models/hf/quant.rs",
         "Ok(Self { pattern })",
         'Ok(Self { pattern: RegexBuilder::new(r"\\b(Q4_K_M|Q8_0|BF16)\\b").case_insensitive(true).build()? })'),
        # HubMemory stops asking the rule: a pattern of its own beside it.
        ([], "rust/crates/admin/src/models/hf.rs",
         "quant: QuantRule::new()?",
         "quant: QuantRule::compiled()?"),
        # A second home of the rule: a written quant alternation in a file that should ask the dictionary.
        ([], "static/js/machine-build.js",
         'static TITLES = { engine: "machineBuildEngine", quant: "machineBuildQuant", params: "machineBuildParams" };',
         'static TITLES = { engine: "machineBuildEngine", quant: "machineBuildQuant", params: "machineBuildParams" };\nconst SECOND_QUANT_RE = /\\b(Q4_K_M|Q8_0)\\b/i;'),
        # The vendor prefixes get a second home in the reading module.
        ([], "static/js/quant-name.js",
         "export class QuantName {",
         'const PREFIXES = [{ text: "UD", word: "quantsWordUD", help: "quantsTokUD" }];\n\nexport class QuantName {'),
        # The program's copy runs no table: it is held to nothing.
        ([], "rust/crates/admin/tests/contract.rs",
         'let data = table("hf_quant");',
         'let data = table("hf_quants");'),
        # The measured case is pinned no longer.
        ([], "scripts/test_js_machine_models.py",
         "issue #217: обе папки замера",
         "issue #999: обе папки замера"),
    ],
    # A default cell's number must be the sentence's own. Cards that name a value twice are not here; a row that
    # copies one number from another card, or names a mode, is a choice, not a fact.
    "check_model_defaults": [
        # The table says 1.2 while its sentence still says 1.0: the number is no longer read out of the sentence.
        ([], "contract/model_defaults.json",
         '"--temp": "1.0",\n        "--top-p": "1.0"', '"--temp": "1.2",\n        "--top-p": "1.0"'),
        # A number written into a sentence that never said it.
        ([], "contract/model_defaults.json",
         '"Сэмплинг: temperature=1.0, top_p=0.95, top_k=64 — для всех задач."',
         '"Сэмплинг: temperature=1.0, top_p=0.90, top_k=64 — для всех задач."'),
        # The same numbers, now named for one mode: which of the two to run depends on the mode, so it is a choice.
        ([], "contract/model_defaults.json",
         '"Сэмплинг: temperature 1.0, top_p 0.95, top_k 64 — для любых задач."',
         '"Сэмплинг с рассуждениями: temperature 1.0, top_p 0.95, top_k 64."'),
        # A use word is a mode word: "для текста" says the values for text, not for the model. It is read at the start
        # of a word, which is why an intact tree with "Контекст 1M токенов" is green — there "текст" is inside a word.
        ([], "contract/model_defaults.json",
         '"Сэмплинг: temperature 1.0, top_p 1.0. Контекст 1M токенов, max_tokens ≥ 256K."',
         '"Сэмплинг для текста: temperature 1.0, top_p 1.0. Контекст 1M токенов, max_tokens ≥ 256K."'),
        # A flag the caravan cannot say: the cards name a penalty, llama.cpp knows its flag, no alias of the caravan writes it.
        ([], "contract/model_defaults.json",
         '"--predict"\n  ],', '"--predict", "--presence-penalty"\n  ],'),
        # A flag the checked llama.cpp does not know: an advice its build would refuse.
        ([], "contract/model_defaults.json",
         '"--predict"\n  ],', '"--predict", "--made-up-sampling"\n  ],'),
        # A row the program no longer states: the guard would be holding a copy, not the table.
        ([], "rust/crates/admin/src/models/defaults.rs",
         '("gemma-4-31B-it-GGUF", &[("--temp", "1.0"), ("--top-p", "0.95"), ("--top-k", "64")]),', ''),
        # A number the program states with no sentence of the table behind it.
        ([], "rust/crates/admin/src/models/defaults.rs",
         '("flint-GGUF", &[("--temp", "1.0"), ("--top-p", "0.95"), ("--top-k", "20")]),',
         '("flint-GGUF", &[("--temp", "1.0"), ("--top-p", "0.95"), ("--top-k", "20")]),\n        ("Made-Up-GGUF", &[("--temp", "0.5")]),'),
    ],
    "check_cell_self_capture": (
        [], "engines/whisper/whisper_server.py",
        '        self.state["phase"] = "loading"',
        '        class Load:\n            def start(self):\n                self.state["phase"] = "loading"'),
    "check_board_401": [
        # A provider's refusal sent as the board's own 401: the page goes to /login.
        ([], "rust/crates/admin/src/cloud/subscription.rs", "sign in again in the account settings\"),\n                        502,",
         "sign in again in the account settings\"),\n                        401,"),
        # The words of a judge's dead key in a file whose answers a page meets (#779): let through there, they would send its reader to /login.
        ([], "rust/crates/admin/src/nominations/answers/refusal.rs", 'AppError::with_status(format!("the caravan did not write {file}: {why}"), 503)',
         'AppError::with_status("This key opens nothing", 401)'),
    ],
    "check_cell_python_floor": (
        # moonshine's signatures carry `str | None`: without the deferral the cell dies on 3.9 at import.
        [], "engines/moonshine/moonshine_server.py",
        "from __future__ import annotations\n", ""),
    "check_engine_home": [
        # The table of homes of before misses a home a launcher names (#422): the owner is told none stands on a machine where it does.
        ([], "contract/homes_before.json", '  {"engine": "inferssd", "folder": "inferssd", "root": "inferssd"},\n', ""),
        # The table names a home nothing installs: every scout looks for it, and the inventory says a place nobody made.
        ([], "contract/homes_before.json", '  {"engine": "inferssd", "folder": "inferssd", "root": "inferssd"},\n',
         '  {"engine": "inferssd", "folder": "inferssd", "root": "inferssd"},\n'
         '  {"engine": "inferssd", "folder": "inferssd-venv", "root": "inferssd"},\n'),
        # The scout's own place moved, the table's did not: the runtime of before stands where no inventory looks.
        ([], "rust/crates/scout/src/runtimes/prism.rs", '"~/.local/share/caravan/prismml"', '"~/.local/share/caravan/prism"'),
        # A launcher takes one more engine in the variable of its homes: that engine's home of before is in no table.
        ([], "engines/voice-clone/run_tts.sh", "  xtts|cosyvoice|f5|mock) ;;", "  xtts|cosyvoice|f5|mock|kokoro) ;;"),
        # The rule stops recognising an installed old home: every engine would be
        # re-installed under ~/engines beside the one the machine already runs.
        ([], "cells/engine_home.sh", 'if [ -d "$2" ]', 'if [ -f "$2" ]'),
        # A runner group stops carrying the helper: its launcher refuses on the machine. moonshine's group is its package's [assets]
        # since #363.
        ([], "engines/moonshine/engine.toml",
         'files = ["run_moonshine.sh", "engine_home.sh",',
         'files = ["run_moonshine.sh",'),
        # The version folder a start names stops being heard (issue #229): a cell of an engine installed from its package runs its
        # home of before, or none, while the board says the version the machine installed.
        ([], "cells/engine_home.sh", "  if [ -n \"${4:-}\" ]; then printf '%s\\n' \"$4\"; return 0; fi\n", ""),
        # A home of before is made again among a package's versions: two installs in one folder, and removing the old one takes the
        # versions with it (!747).
        ([], "cells/engine_home.sh", "      return 1\n", "      break\n"),
        # The shell looks for another mark than the installer writes: no version of a package is ever seen.
        ([], "cells/engine_home.sh", "/*/.caravan-engine.json; do", "/*/.caravan-version.json; do"),
        # A launcher of an engine with a package forgets the folder its start names.
        ([], "engines/strata/run_strata.sh", ' "${CARAVAN_ENGINE_HOME:-}")"', ')"'),
        # The same with a venv in the version's folder: a Qwen3-Omni cell installed from its package runs a venv of before, or none.
        ([], "engines/qwen3-omni/run_vllm_omni.sh", ' "${CARAVAN_ENGINE_HOME:+$CARAVAN_ENGINE_HOME/venv}")"', ')"'),
        # And PersonaPlex's: a cell installed from its package runs the venv of before, or none.
        ([], "engines/personaplex/run_personaplex.sh", ' "${CARAVAN_ENGINE_HOME:+$CARAVAN_ENGINE_HOME/venv}")"', ')"'),
        # And LFM2.5-Audio's, whose checkout is the version's folder itself.
        ([], "engines/lfm-audio/run_lfm_audio.sh", ' "${CARAVAN_ENGINE_HOME:-}")"', ')"'),
        # And MiniCPM-o's: a cell installed from its package runs the build of before, or none.
        ([], "engines/minicpm-omni/run_minicpm_omni.sh", ' "${CARAVAN_ENGINE_HOME:-}")"', ')"'),
        # And GR00T's.
        ([], "engines/gr00t/run_gr00t.sh", ' "${CARAVAN_ENGINE_HOME:-}")"', ')"'),
        # A launcher makes its engine's venv again where none stands (#420): a home of before in ~/engines/moonshine, where the
        # package's version would go, as moonshine's did until then.
        ([], "engines/moonshine/run_moonshine.sh",
         '    echo "moonshine: no moonshine-voice at $VENV — install the package moonshine on this machine (/engines)" >&2\n',
         '    python3 -m venv "$VENV" && "$VENV/bin/pip" install moonshine-voice\n'),
        # The scout's installer builds llama.cpp on a new machine again (#420): ~/llama.cpp, a home of before on every machine it comes to.
        ([], "rust/crates/scout/install.sh",
         '    sudo apt-get update -qq && sudo apt-get install -y python3\n  fi\n',
         '    sudo apt-get update -qq && sudo apt-get install -y python3\n  fi\n'
         '  git clone --depth 1 https://github.com/ggml-org/llama.cpp "$HOME/llama.cpp"\n'),
    ],
    # An engine named in the caravan's own code (issue #231): what the engine is, its package says.
    "check_engine_names": [
        # A branch on an engine's id grows in a file that names none: the defect the guard is for.
        ([], "rust/crates/admin/src/fleet/clients.rs", "    pub fn of(app: &'app App) -> Self {",
         "    pub fn of(app: &'app App) -> Self {\n        if RunnerRegistry::runner_id(&app.config()) == \"vllm\" {}"),
        # The same in the page, as a key a table looks the engine up by: an identifier that is the id, not a string.
        ([], "static/js/card-fold.js", "export const CARD_FOLD = new CardFold();",
         "export const CARD_FOLD = new CardFold();\nconst ICONS = { whisper: \"mic\" };"),
        # An excused file names one engine more than its entry says.
        ([], "rust/crates/scout/src/cells/probe.rs", 'const STRATA_READ: &\'static str = "strata:prompt_tokens_read";',
         'const STRATA_READ: &\'static str = "strata:prompt_tokens_read";\n    const WORDS: &\'static str = "whisper:words_total";'),
        # A still-needed entry taken away: the code it excused is unexcused.
        ([], "scripts/check_engine_names.py", '    StillNamed("rust/crates/scout/src/cells/probe.rs", "strata vllm", Why.METRICS),\n', ""),
        # The ratchet: an entry for a file that names no engine stays on the list, and the list lies.
        ([], "scripts/check_engine_names.py", "STILL_NAMED = [\n",
         'STILL_NAMED = [\n    StillNamed("rust/crates/admin/src/fleet/clients.rs", "vllm", Why.METRICS),\n'),
        # The other half of the ratchet: a new exception with the code it excuses. Within the tree alone both are green; held to the
        # list of the base (here the untouched guard of the tree under test), the list grew, and it only melts.
        (["--base-file", str(ROOT / "scripts" / "check_engine_names.py")], [
            ("rust/crates/admin/src/fleet/clients.rs", "    pub fn of(app: &'app App) -> Self {",
             "    pub fn of(app: &'app App) -> Self {\n        if RunnerRegistry::runner_id(&app.config()) == \"vllm\" {}"),
            ("scripts/check_engine_names.py", "STILL_NAMED = [\n",
             'STILL_NAMED = [\n    StillNamed("rust/crates/admin/src/fleet/clients.rs", "vllm", Why.METRICS),\n'),
        ]),
        # An exception made wider: a branch excused on its line, now excused in the whole file — green in the tree, red against the base.
        (["--base-file", str(ROOT / "scripts" / "check_engine_names.py")], "scripts/check_engine_names.py",
         'Why.LLAMA_BEFORE,\n               at=(\'if engine == "llama-server"\',)),',
         'Why.LLAMA_BEFORE),'),
        # A class cut out of a file takes the names with it (#687): `was` may name a file still in the tree. But a file that keeps an
        # exception of its own is not moved from: the names are in both files, one more exception, red against the base.
        (["--base-file", str(ROOT / "scripts" / "check_engine_names.py")], [
            ("static/js/cell-label.js", "BoardEngines.isVllm(_runner)", '_runner === "vllm"'),
            ("scripts/check_engine_names.py", "STILL_NAMED = [\n",
             'STILL_NAMED = [\n    StillNamed("static/js/cell-label.js", "vllm", Why.NODE, was="static/js/board-engines.js"),\n'),
        ]),
        # And one file cut in two, both new files saying the same `was`: the names would be carried twice, so it is one more exception.
        # Held to the base of before the cut: with the new file's pair already in the base, the rule would not be what turns it red.
        (["--base-file", EngineNamesBase.path()], [
            ("static/js/cell-label.js", "BoardEngines.isVllm(_runner)", '_runner === "vllm"'),
            ("scripts/check_engine_names.py", "STILL_NAMED = [\n",
             'STILL_NAMED = [\n    StillNamed("static/js/cell-label.js", "vllm", Why.NODE, was="static/js/topology-nodes.js"),\n'),
        ]),
        # A permanent exception with no word after «навсегда:»: the name would stay for good with no reason said, and the guard's line
        # would count it among the ones there is nothing left to melt (#363). Within the tree alone the entry excuses the code: red only
        # for the empty reason.
        ([], [
            ("static/js/card-fold.js", "export const CARD_FOLD = new CardFold();",
             "export const CARD_FOLD = new CardFold();\nconst ICONS = { whisper: \"mic\" };"),
            ("scripts/check_engine_names.py", "STILL_NAMED = [\n",
             'STILL_NAMED = [\n    StillNamed("static/js/card-fold.js", "whisper", "навсегда:  "),\n'),
        ]),
        # And HOMONYMS melt alike: a word written anew as a homonym, with the line it excuses — a branch on the engine would pass so.
        (["--base-file", str(ROOT / "scripts" / "check_engine_names.py")], [
            ("rust/crates/admin/src/fleet/clients.rs", "    pub fn of(app: &'app App) -> Self {",
             "    pub fn of(app: &'app App) -> Self {\n        let _job = \"translate\";"),
            ("scripts/check_engine_names.py", "HOMONYMS = [\n",
             'HOMONYMS = [\n    Homonym("rust/crates/admin/src/fleet/clients.rs", "translate", JOB, at=(\'let _job = "translate"\',)),\n'),
        ]),
        # A new key of a dictionary that names an engine. A dictionary is excused by its keys, not whole: excused whole, the new key
        # passed in silence, for the pair (en.js, whisper) was excused already and only the hits grew (#442).
        ([], "static/js/i18n/en.js", "export default {\n",
         'export default {\n  runnerWhisperNote: "Recognises speech with whisper.",\n'),
        # A key excused for one engine names one more: each id is excused on its own keys, not on every key of the file.
        ([], "static/js/i18n/en.js", '  restoreBuildText: "Copies the archived llama-server build',
         '  restoreBuildText: "Copies the archived llama-server or whisper build'),
        # The same in the controller's help of the fields: a new field's help that names an engine.
        ([], "rust/crates/admin/src/config/field_help.json", "{\n",
         '{\n "SPEECH_MODEL": "The whisper model of the assembly.",\n'),
        # And the new key with its piece of line added to the list: green in the tree, against the base the pair is excused on more
        # keys than it was, an exception made wider.
        (["--base-file", str(ROOT / "scripts" / "check_engine_names.py")], [
            ("static/js/i18n/en.js", "export default {\n",
             'export default {\n  runnerWhisperNote: "Recognises speech with whisper.",\n'),
            ("scripts/check_engine_names.py", "STILL_NAMED = [\n",
             'STILL_NAMED = [\n    StillNamed("static/js/i18n/en.js", "whisper", Why.RUNNER_HELP, at=(" runnerWhisperNote:",)),\n'),
        ]),
    ],
    # A script that needs the Rust programs, run where they are not (issue #370): its «ok» says nothing was checked.
    "check_ci_program_scripts": [
        # The boot smoke run nowhere with the controller: «SKIPPED» in `checks` was all CI ever said of the controller's start.
        ([], ".gitlab-ci.yml", "    - python3 scripts/check_boot_smoke.py\n", ""),
        # The job that has the programs, no longer told they are required: a missing program there passes too.
        ([], ".gitlab-ci.yml", '    CARAVAN_RUST_REQUIRED: "1"\n    CARAVAN_RUST_ADMIN_BIN: rust/target/release/caravan-admin\n',
         "    CARAVAN_RUST_ADMIN_BIN: rust/target/release/caravan-admin\n"),
        # `checks` running them again: the eight quiet «ok» lines are back.
        ([], "scripts/ci_checks.py", " and script not in self.elsewhere]", "]"),
        # `checks` running something else than the program this guard reads.
        ([], ".gitlab-ci.yml", "    - python3 scripts/ci_checks.py\n", "    - python3 scripts/check_ci_coverage.py\n"),
        # The boot smoke's breakages run nowhere: the self-test in `checks` names them as run elsewhere, and elsewhere is gone.
        ([], ".gitlab-ci.yml", "    - python3 scripts/test_guards_fail.py --only check_boot_smoke\n", ""),
        # A new script that passes without a program, and no job runs it with one.
        ([], "scripts/test_rust_test_runner.py", "#!/usr/bin/env python3\n",
         '#!/usr/bin/env python3\nimport os\nos.environ.get("CARAVAN_RUST_REQUIRED")\n'),
    ],
    # The Rust build CI keeps between pipelines (issue #531): cargo meets it only after scripts/ci_rust_cache.py has checked it, and
    # the script checks what the cache holds. Each breakage is a way the job passes on a build nobody checked, or cold every time.
    "check_ci_rust_cache": [
        # No check: cargo judges the restored build by the times of the checkout.
        ([], ".gitlab-ci.yml", "    - python3 scripts/ci_rust_cache.py prepare\n", ""),
        # The check after a cargo line: that cargo read a build nobody checked.
        ([], ".gitlab-ci.yml", "    - python3 scripts/ci_rust_cache.py prepare\n    - cd rust\n    - cargo fmt --all -- --check\n",
         "    - cd rust\n    - cargo fmt --all -- --check\n    - python3 ../scripts/ci_rust_cache.py prepare\n"),
        # No record: every next job throws the cache away.
        ([], ".gitlab-ci.yml", "    - python3 ../scripts/ci_rust_cache.py record\n", ""),
        # A cargo line after the record: the record is not of the build the cache takes.
        ([], ".gitlab-ci.yml", "    - python3 ../scripts/ci_rust_cache.py record\n",
         "    - python3 ../scripts/ci_rust_cache.py record\n    - cargo build --locked --release -p scout\n"),
        # A checked folder left out of the cache: every restore looks broken, and the job is cold every time.
        ([], ".gitlab-ci.yml", "      - .cargo-home/registry/cache/\n", ""),
        # A folder cached and not checked: cargo takes it blind.
        ([], ".gitlab-ci.yml", "      - rust/target/\n", "      - rust/target/\n      - .cargo-home/git/\n"),
        # The script checks a folder the cache no longer holds: the same two facts parted from the other side.
        ([], "scripts/ci_rust_cache.py", 'FOLDERS = (TARGET, f"{CARGO_HOME}/registry/index", f"{CARGO_HOME}/registry/cache")',
         'FOLDERS = (TARGET, f"{CARGO_HOME}/registry/index")'),
        # The folders as a flow list: read as no folders at all, every rule would pass or fail on a guess.
        ([], ".gitlab-ci.yml", "    paths:\n      - rust/target/\n      - .cargo-home/registry/index/\n      - .cargo-home/registry/cache/\n",
         "    paths: [rust/target/, .cargo-home/registry/index/, .cargo-home/registry/cache/]\n"),
        # The cache anchored for another job to take by an alias: the guard reads neither, and the other job restores the build blind.
        ([], ".gitlab-ci.yml", "  cache:\n    key:\n", "  cache: &rust-cache\n    key:\n"),
        # A cargo command before the check in the check's own step: one step, and cargo still reads a build nobody checked.
        ([], ".gitlab-ci.yml", "    - python3 scripts/ci_rust_cache.py prepare\n",
         "    - (cd rust && cargo fetch --locked) && python3 scripts/ci_rust_cache.py prepare\n"),
        # A key whose old archives the script does not remove: each new lock leaves 750 MB on the runner's disk in every slot.
        ([], ".gitlab-ci.yml", "      prefix: rust", "      prefix: cargo"),
        # A key without the compiler: a new Rust is restored into the old build.
        ([], ".gitlab-ci.yml", "        - rust/rust-toolchain.toml\n", ""),
        # The scout's build in a folder nobody keeps: made from nothing by every job, and nothing says so (#759).
        ([], ".gitlab-ci.yml", "CARGO_TARGET_DIR=target/scout cargo", "CARGO_TARGET_DIR=../scout-target cargo"),
        # CARGO_HOME back in the image: cargo downloads its crates past the cache.
        ([], ".gitlab-ci.yml", "    CARGO_HOME: $CI_PROJECT_DIR/.cargo-home\n", ""),
        # Another job restoring the build with no check at all.
        ([], ".gitlab-ci.yml", "rust-conformance:\n  image: python:3.12\n",
         "rust-conformance:\n  image: python:3.12\n  cache:\n    key: rust\n    paths:\n      - rust/target/\n"),
    ],
    # What scripts/ci_checks.py does, on a made-up tree (issue #759). Its text is pinned by check_ci_merge, and a pin is moved together with
    # the text: here each way a check could be lost while the job passes is seen by what it does.
    "test_ci_checks": [
        # A script failed, and the job passes.
        ([], "scripts/ci_checks.py", "return 0 if Checks(parser.parse_args().root.resolve()).run() else 1",
         "Checks(parser.parse_args().root.resolve()).run()\n    return 0"),
        # A failure swallowed: the script's line says «ok».
        ([], "scripts/ci_checks.py", "return Ended(run.returncode == 0, ", "return Ended(True, "),
        # A script lost: the last one found never runs, and nothing says so.
        ([], "scripts/ci_checks.py", "self.here = [script for script in found if", "self.here = [script for script in found[:-1] if"),
        # An early end: the first failure hides every script after it.
        ([], "scripts/ci_checks.py", '                self.say(f"FAIL {script}\\n{end.output}")\n',
         '                self.say(f"FAIL {script}\\n{end.output}")\n                return False\n'),
        # A long one beside the short ones: eight processes at a time, and the `rust` job waits for its cores.
        ([], "scripts/ci_checks.py", "while wait(short.values(), self.SILENT).not_done:", "while False:"),
        # A module of the tree taken into the program, whose text nobody pins: one that ends its process ends the job with 0 and no script run.
        ([], "scripts/ci_checks.py", "import argparse\n", "import argparse\nimport check_ci_program_scripts\n"),
        # The list of the scripts that need the programs could not be asked, and the job goes on without it.
        ([], "scripts/ci_checks.py", "        if said.returncode or not said.stdout or not all((self.root / script).is_file() for script in named):\n", "        if False:\n"),
        # The script that has the list ended before it said a word, with 0: every one of them runs here and passes with nothing checked (#370).
        ([], "scripts/ci_checks.py", " or not said.stdout or not all(", " or not all("),
        # The same with a word on the way out: the word is taken for the list.
        ([], "scripts/ci_checks.py", " or not all((self.root / script).is_file() for script in named):", ":"),
        # A warning beside the list is taken for a part of it: a script it names never runs, and nothing says so.
        ([], "scripts/ci_checks.py", "capture_output=True, encoding", "stdout=subprocess.PIPE, stderr=subprocess.STDOUT, encoding"),
        # The script that has the list hangs, and the log is empty till the job's own limit.
        ([], "scripts/ci_checks.py", ", timeout=self.ANSWERS_IN)", ")"),
    ],
    # Every CI job ends its script by saying the most memory its container held (issue #531): the runner's slots are sized by these
    # lines. Each breakage is a way a job ends silent, or says a number that is not its peak.
    "check_ci_memory_peak": [
        # The function defined and never called: no line at all.
        ([], ".gitlab-ci.yml", "      trap memory_peak EXIT\n", ""),
        # The file named and not read: the line still mentions memory.peak, and prints another number.
        ([], ".gitlab-ci.yml", "        peak=$(cat /sys/fs/cgroup/memory.peak 2>/dev/null || true)\n",
         "        peak=$(grep -c . /proc/meminfo 2>/dev/null || true)\n"),
        # A container with no such file says nothing, and an empty line reads as a peak nobody printed.
        ([], ".gitlab-ci.yml", '          \'\'|*[!0-9]*) echo "memory.peak: нет данных (/sys/fs/cgroup/memory.peak не прочитан)"; return 0 ;;\n',
         "          ''|*[!0-9]*) : ;;\n"),
        # The ceiling not read: the limit the runner lends the job printed as its measurement (#550), and the slot sized by it.
        ([], ".gitlab-ci.yml", "        ceiling=$(cat /sys/fs/cgroup/memory.max 2>/dev/null || true)\n", ""),
        # The ceiling reached and the line printing its number anyway: the same 4 GiB read as what the job needs (#550).
        ([], ".gitlab-ci.yml",
         '          echo "memory.peak: дошёл до потолка контейнера (/sys/fs/cgroup/memory.max), сколько нужно заданию — неизвестно"\n',
         '          echo "memory.peak: $peak байт, $((peak / 1048576)) МиБ"\n'),
        # A job's own before_script without the step: it replaces the default one, trap and all.
        ([], ".gitlab-ci.yml", "  before_script:\n    - *memory-peak\n    - python3 --version\n", "  before_script:\n    - python3 --version\n"),
        # The step after the job's own first commands: a failure there ends the job silent.
        ([], ".gitlab-ci.yml", "    - *memory-peak\n    - python3 --version\n    - node --version\n",
         "    - python3 --version\n    - *memory-peak\n    - node --version\n"),
        # A job's own trap on EXIT that forgets the peak: a shell keeps the last trap set.
        ([], ".gitlab-ci.yml", """      trap 'rm -rf "$work"; memory_peak' EXIT\n""", """      trap 'rm -rf "$work"' EXIT\n"""),
        # A job that takes nothing of the default.
        ([], ".gitlab-ci.yml", "rust-conformance:\n  image: python:3.12\n",
         "rust-conformance:\n  image: python:3.12\n  inherit:\n    default: false\n"),
        # A job that takes the default's runner tag and leaves the step out.
        ([], ".gitlab-ci.yml", "rust-conformance:\n  image: python:3.12\n",
         "rust-conformance:\n  image: python:3.12\n  inherit:\n    default: [tags, interruptible, timeout]\n"),
        # The same written as a flow mapping.
        ([], ".gitlab-ci.yml", "rust-conformance:\n  image: python:3.12\n",
         "rust-conformance:\n  image: python:3.12\n  inherit: {default: false}\n"),
        # The peak read in after_script: the container started again counts anew, and 5 MiB reads like a real peak (2026-12-06).
        ([], ".gitlab-ci.yml", "rust-conformance:\n  image: python:3.12\n",
         "rust-conformance:\n  image: python:3.12\n  after_script:\n    - cat /sys/fs/cgroup/memory.peak\n"),
    ],
    "check_undefined_names": (
        [], "engines/moonshine/moonshine_server.py", "import wave\n", ""),
    "check_js_names": [
        # An import forgotten (#787): the module parses, the page opens, and a machine's page throws at every drawing.
        ([], "static/js/topology-render.js", 'import { TitleWords } from "./title-words.js";\n', ""),
        # One name of a long list forgotten.
        ([], "static/js/topology-render.js", "  startRemoteStartWatch,\n", ""),
        # The import stands and the module gives no such name any more: the page dies while it loads.
        ([], "static/js/title-words.js", "export class TitleWords {", "class TitleWords {"),
        # Kept for a test alone (#787): an export, and a static member of a name other classes have too.
        ([], "static/js/history.js", "export function historyVia(row) {", "export async function loadHistoryEvents() {}\n\nexport function historyVia(row) {"),
        ([], "static/js/output-cells.js", "export class OutputCells {\n", 'export class OutputCells {\n  static WORDS = { stopped: "stopped" };\n'),
        # One of the list is gone: the list lies.
        ([], "static/js/board-engines.js", "static isPrism(", "static prism("),
        # The guard looks at nothing, and must say so: no modules where it looks, no parser in this node.
        ([], "scripts/check_js_names.py", 'DIRS = ("static/js", "static/js/i18n")', 'DIRS = ("static/nowhere",)'),
        ([], "scripts/_js_names.mjs", "internal/deps/acorn/acorn/dist/acorn", "internal/deps/acorn/gone"),
    ],
    "check_ci_coverage": [
        # A script exists on disk but the gate never calls it — green on the
        # author's machine, run nowhere else.
        ([], ".github/workflows/ci.yml",
         "          python3 scripts/test_engine_cell_server.py\n", ""),
        # A script IS named, but in a second `run:` of a step that already has
        # one. YAML keeps a single key, so the line never runs — and the guard
        # used to see the name and call it covered.
        ([], ".github/workflows/ci.yml",
         "        run: python3 scripts/check_boot_smoke.py\n",
         "        run: python3 scripts/check_boot_smoke.py\n"
         "        run: python3 scripts/test_engine_cell_server.py\n"),
    ],
    "check_test_ports": [
        # A test writes the eight lines again — bind to port 0, read the number, close, return it — and asks for ports the old way,
        # one number twice: the race that killed a server of test_proxy_forward.py with "Address already in use".
        ([], "scripts/test_engine_cell_server.py",
         "from _ports import free_port  # noqa: E402\n",
         "def free_port():\n    sock = socket.socket()\n    sock.bind((\"127.0.0.1\", 0))\n    port = sock.getsockname()[1]\n    sock.close()\n    return port\n"),
        # The same ask written the other way round — the empty host, as a socket is made for every address — is still a free port asked
        # of the kernel by the test itself.
        ([], "scripts/test_engine_cell_server.py", "dead_port = free_port()\n",
         "_sock = socket.socket()\n_sock.bind((\"\", 0))\ndead_port = _sock.getsockname()[1]\n_sock.close()\n"),
        # And in single quotes: the style of the quotes does not make the ask a different one.
        ([], "scripts/test_engine_cell_server.py", "dead_port = free_port()\n",
         "_sock = socket.socket()\n_sock.bind(('127.0.0.1', 0))\ndead_port = _sock.getsockname()[1]\n_sock.close()\n"),
        # A `free_port` of its own that binds nothing (a fixed number, a counter) is no pool either: it gives the same port to two servers.
        ([], "scripts/test_gr00t_server.py", "from _ports import free_port  # noqa: E402\n", "def free_port():\n    return 5000\n"),
        # The same own `free_port` written INSIDE a class: it asks the kernel just the same, and the rule that anchored `def`
        # on column zero walked past it — the way it walked past the method of `check_boot_smoke.py` (#654, step 8).
        ([], "scripts/test_gr00t_server.py", "from _ports import free_port  # noqa: E402\n",
         "class Ports:\n    def free_port():\n        return 5000\n"),
        # An exception `pool` whose file stopped asking scripts/_ports.py: the wrapper is a copy again, and the list still
        # vouches for it. The rule is only as good as the check that its reason is still true.
        ([], "scripts/check_boot_smoke.py", "from _ports import PORTS\n", ""),
    ],
    "check_context_window": ([], "rust/crates/admin/src/fleet/launch/migration.rs", "    /// A complete, self-contained start script.", '    const TRAINED: &str = "n_ctx_train";\n\n    /// A complete, self-contained start script.'),
    # The old habit back: an entry written at the top of `## Unreleased` instead of a file in changelog.d/ (scripts/changelog.py).
    # The rules on single files have their cases in scripts/test_changelog.py: a file here would be gone with the next release.
    "check_changelog_fragments": ([], "CHANGELOG.md", "Записи до выпуска — файлами в `changelog.d/`",
                                  "- Новая запись, как раньше.\n\nЗаписи до выпуска — файлами в `changelog.d/`"),
    "check_mr_report": [
        (MR_REPORT_ARGS, "scripts/fixtures/mr-report-notes.json", "## Красный прогон", "## Описание"),
        (MR_REPORT_ARGS, "scripts/fixtures/mr-report-notes.json", " / iid 2143", ""),
        (MR_REPORT_ARGS, "scripts/fixtures/mr-report-paths.txt", "changelog.d/", "docs/"),
        # A release MR's new section is its entry; an old section edited is none (issue #658).
        (MR_RELEASE_ARGS, "scripts/check_mr_report.py", "return bool(Changelog.releases(head) - Changelog.releases(base))", "return False"),
        (MR_RELEASE_ARGS, "scripts/fixtures/mr-report-changelog-head.md", "## 2.2.0 — 2026-12-17\n\n- New entry.\n\n", ""),
    ],
    "check_why_refs": [
        ([], "docs/why.md",
         "`rust/crates/admin/src/fleet/cell_ops/deletion.rs` (`CellOps::delete_answered`)", "`rust/crates/admin/src/fleet/gone.rs` (`CellOps::delete_answered`)"),
        # The file is there and the name in the brackets is not (#787): the Python's name of the Rust method, as six rules had it.
        ([], "docs/why.md", "(`HostPower::look`)", "(`power_schedule_tick`)"),
        # A word only a comment of the file says is no name of its code.
        ([], "docs/why.md", "(`HostPower::look`)", "(`HostPower::nobody`)"),
        # The method renamed in the code: the rule that names it is stranded.
        ([], "rust/crates/admin/src/topology/server/slot_facts.rs", "fn saved_command(", "fn kept_command("),
        # The guard reads no name any more: it looks at nothing, and must say so.
        ([], "scripts/check_why_refs.py", 'NAME = re.compile(r"`(', 'NAME = re.compile(r"~('),
    ],
    "check_oop_contract": [
        # A cell forgets a member the base declares abstract: it starts fine and
        # dies on the first request. The guard must name the member.
        ([], "engines/voice-clone/tts_server.py", "    def handle(self, body, headers, path):", "    def handle_work(self, body, headers, path):"),
        # The same in a server that lives in its package's folder (#229): the guard reads it there.
        ([], "engines/lfm-audio/lfm_audio_server.py", "    def handle(self, body, headers, path):", "    def handle_work(self, body, headers, path):"),
        # Logic creeps back into a class module as a fat top-level function.
        ([], "static/js/card-fold.js", "export const CARD_FOLD = new CardFold();",
         "export const CARD_FOLD = new CardFold();\nfunction strayLogic(a) {\n  if (a) {\n    return 1;\n  }\n  return 2;\n}"),
        # The ratchet: a module that is already class-based stays on the list —
        # the list lies and rule 3 stops watching it.
        ([], "scripts/check_oop_contract.py", '    "cables.js": "scripts/test_js_cables.py",',
         '    "cables.js": "scripts/test_js_cables.py",\n    "card-fold.js": "scripts/test_js_card_fold.py",'),
        # A reason that names a snapshot which does not pin this module.
        ([], "scripts/check_oop_contract.py", '    "cables.js": "scripts/test_js_cables.py",', '    "cables.js": "scripts/test_js_charts.py",'),
        # A snapshot that stopped loading its module — the name is still in its prose, where it always was.
        # The guard read «the name turned up» and let the row stand, so rule 3 stopped watching the file.
        ([], "scripts/test_js_cables.py",
         'const m = await import(pathToFileURL(process.env.JS_ROOT + "/cables.js").href);',
         "// static/js/cables.js is the module this snapshot is about"),
        # The recorded decision disappears from the public module reference.
        ([], "docs/frontend.md", "- Kept as functions by decision (OOP rewrite, decision 19, 2026-09-05):", "- Was once kept as-is (OOP rewrite, decision 19, 2026-09-05):"),
        # The length of a JS module (#677). A module not on LONG_MODULES one line over the limit: a new file at 601 lines.
        ([], *JsLength.to("static/js/cell-call.js", 601)),
        # A module that ends exactly at the limit stands: the limit is "no longer than", not "shorter than".
        ([], AllowedEdits([JsLength.to("static/js/cell-call.js", 600)])),
        # A module on the list grows by one line past its ceiling.
        ([], "static/js/cell-config.js", "\n", "\n//\n"),
        # A module on the list gets shorter and stays above the limit: the way down is open, and the ceiling is not asked to follow.
        ([], AllowedEdits([JsLength.without_header("static/js/pool-board.js")])),
        # A module that is no longer than the limit stays on the list: the list lies and the ceiling holds a file that is free.
        ([], "scripts/check_oop_contract.py", '    "cell-config.js": 611,\n', '    "cell-config.js": 611,\n    "cell-call.js": 700,\n'),
        # An entry names a module that is not there: the list lies the other way.
        ([], "scripts/check_oop_contract.py", '    "cell-config.js": 611,\n', '    "cell-config.js": 611,\n    "no-such-module.js": 700,\n'),
    ],
    # The vocabulary itself: a cell that names its job in a word nobody else
    # uses is findable only by whoever already knows its engine.
    # The boot smoke must see a controller that does not start, and a fresh one
    # that is open again before its first account (the door be41edff closed).
    "check_boot_smoke": [
        ([], "scripts/check_boot_smoke.py", "self.signed_in(self.first_account())", "self.signed_in(self.first_account()); self.failures.append('a guard that cannot fail')"),
    ],
    # The page reads no dictionary of meanings and no transitional field of the aliases (#651 step 5; the remainder of 5.4c emptied its
    # list): a new reader in any file (by a property, by a key's string, in the file the remainder emptied last), and a list that keeps a
    # place no file has.
    "check_front_dictionary_reads": [
        ([], "static/js/cell-defaults.js", "  static CACHE_MODELS = true;\n",
         "  static CACHE_MODELS = true;\n  static carried(row) { return row.paramCarriers; }\n"),
        ([], "static/js/cell-defaults.js", "  static CACHE_MODELS = true;\n",
         "  static CACHE_MODELS = true;\n  static said(data) { return data[\"meanings\"]; }\n"),
        ([], "static/js/build-values.js", "  get serviceFields() {",
         "  get fields() { return this.row?.aliasFields; }\n  get serviceFields() {"),
        ([], "scripts/check_front_dictionary_reads.py", "    LEFT = {}\n", '    LEFT = {"static/js/build-values.js": 1}\n'),
    ],
    "check_cell_kinds": [
        ([], "engines/whisper/whisper_server.py",
         'kinds = ["asr", "stt.whisper"]', 'kinds = ["stt.whisper"]'),
        # A server that moved into its package (#229) is read there: LFM2.5-Audio's, without its bare job word.
        ([], "engines/lfm-audio/lfm_audio_server.py",
         'kinds = ["tts", "tts.lfm-audio"]', 'kinds = ["tts.lfm-audio"]'),
        # Issue #451: what the engine does is one fact, its package's `engine.jobs`; the server of the package says it again in
        # `kinds`, and the two may not part. A server that says a word of the vocabulary, bare, beside a package that says another.
        ([], "engines/transcribe/transcribe_server.py", 'kinds = ["asr"]', 'kinds = ["tts"]'),
        # The package's side moved and the server's did not: whisper's package claims a job its server never said.
        ([], "engines/whisper/engine.toml", 'jobs = ["asr"]', 'jobs = ["asr", "tts"]'),
        # A server that says a job its package does not, beside the jobs it does: the jobs are equal, not one within the other.
        ([], "engines/moonshine/moonshine_server.py", 'kinds = ["asr", "tts"]', 'kinds = ["asr", "tts", "translate"]'),
    ],
    # A cell server reads a form with cell_base.Form and with nothing of its own (sinapse's ears, 2026-10-19: two of five copies of
    # the reader cut the last bytes of a recording): a copied reader, and a strip of a form's own bytes, must each turn this red.
    "check_cell_forms": [
        ([], "engines/voice-clone/tts_server.py", "from cell_base import CellServer, Form, Recording, Refusal   # noqa: E402\n",
         "from cell_base import CellServer, Form, Recording, Refusal   # noqa: E402\n\n\ndef _extract_file(body, ctype):\n    return None\n"),
        ([], "engines/moonshine/moonshine_server.py", 'raw = Form(body, headers.get("Content-Type", "")).file()',
         'raw = Form(body, headers.get("Content-Type", "")).file().rstrip(b"\\r\\n-")'),
    ],
    "check_cell_health_contract": (
        [], "engines/whisper/whisper_server.py",
        '    engine = "faster-whisper"\n', ''),
    # A route that cannot say what it does: /openapi.json would carry an empty
    # summary, a draft left UNSURE, and the page for people that drifted from
    # the code — the hand-written list had fallen 16 paths behind.
    "check_api_spec": [
        ([], "rust/crates/admin/src/routes/openapi.json", '"summary": "This API as OpenAPI 3.1: every route, what it does, what it reads, who may call it",', '"summary": "",'),
        ([], "rust/crates/admin/src/routes/openapi.json", '"summary": "This API as OpenAPI 3.1: every route', '"summary": "UNSURE: This API as OpenAPI 3.1: every route'),
        ([], "docs/http-api.md", '| `GET /openapi.json` | open |', '| `GET /openapi.json` | admin |'),
        # A page asks a route that was taken out of the program: the whole of a path, and the beginning of one a value follows.
        ([], "static/js/engines-page.js", 'this.get("/api/engines/add",', 'this.get("/api/engines/uninstall",'),
        ([], "static/js/engines-page.js", 'this.get("/api/engines/add",', 'this.get(`/api/engines/of/${adding.id}`,'),
    ],
    # A promise file keeps a day the program quoted as it was written (scripts/check_frozen_day_words.py). The intact tree is
    # green here, and that is the other half of the rule: a word of the run is right where the program computed the day
    # (`"date": "<today>"` in the journal rows). The first breakage is the defect that happened; the second shows the guard
    # reads every promise file, not only the one where the defect was found.
    "check_frozen_day_words": [
        ([], "tests/frozen/scout.jsonl", '(2026-11-03) `{path, how}`', '(<today>) `{path, how}`'),
        ([], "tests/frozen/admin.jsonl", '"date": "<today>"', '"description": "<today>"'),
        # The day a package quotes for a version of its engine (`released`, #306) is the program's own word as well.
        ([], "tests/frozen/admin.jsonl", '"released": "2026-11-28"', '"released": "<yesterday>"'),
        # The other half of the same rule: a promise holds `lastFired`, and the program writes that day only for a
        # schedule time the clock has already passed. A scenario time that can still be ahead of the run makes the
        # promise green only on the hours after it — pipelines #596, #603, #604, all before 03:30.
        ([], "scripts/test_rust_admin_conformance.py",
         '{"schedule": {"enabled": True, "at": "00:00", "daily": False}}',
         '{"schedule": {"enabled": True, "at": "23:59", "daily": False}}'),
    ],
    # A pin may not hold a value the controller reads from the internet (scripts/check_conformance_offline.py): the test writes its own copy, fresh for
    # its day, and the pins still answer that copy. The three ways this guard exists for: a copy taken away, a copy written with the fixture's date
    # (which the program never reads), and a copy the pins no longer answer.
    "check_conformance_offline": [
        ([], "scripts/test_rust_admin_conformance.py", "        self.codex()\n", ""),
        ([], "scripts/test_rust_admin_conformance.py", '"checkedAt": int(time.time())', '"checkedAt": self.WHEN'),
        ([], "scripts/test_rust_admin_conformance.py", '"codexNpm": {"version": "0.166.0"', '"codexNpm": {"version": "0.168.0"'),
        # The half that was already fixed before this guard existed: the copy of LiteLLM's table. Taken away, the pins hold whatever GitHub says today.
        ([], "scripts/test_rust_admin_conformance.py", "        self.pricing()\n", ""),
        # A copy with no date: nothing says when it was written, so the program goes to the internet.
        ([], "scripts/test_rust_admin_conformance.py", '"codexNpm": {"version": "0.166.0", "checkedAt": int(time.time())}', '"codexNpm": {"version": "0.166.0"}'),
    ],
    # Everything of the caravan opens in the tab the operator is in (the owner, 2026-10-17): a link of the board that asks
    # for a window of its own, a script that opens a new tab, and a page that leaves its tab through window.open in a
    # place that used to be an exception must each turn this red.
    # Every node a test starts gets NODE_FLAGS from scripts/_node.py (--single-threaded: node hung in process.exit,
    # 2026-10-21): a runner that builds its own command line again, a NODE_FLAGS without the flag, and a script that finds
    # node by itself must each turn this red. The hook is put together from halves: whole, it would be a hook written by
    # hand in this file.
    # The parts take their colours, font sizes and radii from ui.css's tokens, and the stylesheet styles every class the
    # parts draw: a raw colour in a part's rule, and a class a part draws that nothing styles, must turn this red.
    "check_ui_tokens": [
        ([], "static/css/ui.css",
         ".ui-win-foot:empty { display: none; }",
         ".ui-win-foot:empty { display: none; color: #12301f; }"),
        ([], "static/js/ui-parts.js",
         'quiet: "ui-btn ui-btn--quiet"',
         'quiet: "ui-btn ui-btn--hush"'),
        # The /quants page joined the tokens (issue #17): a raw colour in its rules is the defect back.
        ([], "static/css/quants.css",
         ".quants-row.is-low { opacity: .62; }",
         ".quants-row.is-low { opacity: .62; color: #ff0000; }"),
    ],
    # Issue #457: switch and recovery addresses, palette order, and the controller's verdicts on a drag.
    "test_js_on_demand_list": [
        ([], "static/js/on-demand-list.js", "static SERIES = [4, 2];", "static SERIES = [2, 4];"),
        ([], "static/js/on-demand-list.js", "on: group.on, busy, disabled: busy", "on: !group.on, busy, disabled: busy"),
        ([], "static/js/on-demand-view.js", "const on = intended ?? !group.on;", "const on = !group.on;"),
        ([], "static/js/on-demand-view.js", "{ groupId, cellId, switchOn: true }", "{ groupId, cellId }"),
        ([], "static/js/on-demand-view.js", "{ groupId, on: true, stopCellId: cellId }", "{ groupId, on: true }"),
        ([], "static/js/on-demand-drop.js", 'if (move.decision !== "ok") {', 'if (move.decision !== "ok" && move.decision !== "no") {'),
        ([], "static/js/on-demand-view.js", "feedback: OnDemandList.switchKey(groupId)", "feedback: OnDemandList.groupKey(groupId)"),
        ([], "static/js/on-demand-view.js", '      reread: true,\n      rereadOnRefusal:', '      reread: false,\n      rereadOnRefusal:'),
        ([], "static/js/on-demand-drop.js", "if (!await move.question(view)) return false;",
         "if (!(!move.out && move.runs) && !await move.question(view)) return false;"),
        ([], "static/js/on-demand-list.js", '(menu?.contentHtml() || "")', '(menu?.html() || "")'),
        # #737: the «!» of a refused switch — its name and hint, the hint of the switch, how long it stands and when it is said aloud.
        ([], "static/js/on-demand-list.js", 'aria-label="${why}" title="${why}" data-t="on-demand-list-switch-refused"',
         'title="${why}" data-t="on-demand-list-switch-refused"'),
        ([], "static/js/on-demand-list.js", "title: [refused, summary].filter(Boolean)", "title: [summary].filter(Boolean)"),
        ([], "static/js/on-demand-view.js", "?.on === this.listAsked.get(groupId)) {", "?.on === null) {"),
        ([], "static/js/on-demand-view.js", '      this.say("");\n', ""),
        ([], "static/js/on-demand-view.js", "        if (refused) this.say(", "        this.say("),
        # #737 remark 10: the group's menu is two lines and the rule between them, and the drag is the only way in and out: its lock, its reason and
        # where its refusal leaves the keyboard.
        ([], "static/js/on-demand-list.js", '      "-",\n', '      { text: t("onDemandListTransferIn") },\n      "-",\n'),
        ([], "static/js/on-demand-list.js", '      "-",\n', ""),
        ([], "static/js/on-demand-drop.js", "    this.pending.add(cellId);\n", ""),
        ([], "static/js/on-demand-drop.js", "    for (const lock of keys) view.listBusy.add(lock);\n", ""),
        ([], "static/js/on-demand-drop.js", "        else show(move.reason);\n", ""),
        ([], "static/js/on-demand-view.js", '    view.focusList(said.odListGroup, "on-demand-list-menu", "[data-ui-menu-toggle]", { preventScroll: true });\n', ""),
        ([], "static/js/on-demand-view.js", "    view.doc.activeElement?.blur?.();\n", ""),
        ([], "static/js/on-demand-view.js", "event.detail > 1 && ", "false && "),
        ([], "static/js/on-demand-view.js", 'event.detail > 1 && listed.closest(".ui-menu-list")', "event.detail > 1"),
        # #737 remark 11: the last to stop stands the highest of the stopped, a silence moves no row, and a strip that moves makes no other head.
        ([], "static/js/on-demand-list.js", "a.rank === stand ? ", "a.rank < 0 ? "),
        ([], "static/js/on-demand-member.js", "?? OnDemandPlaces.HEARD[heard] ?? state", "?? state"),
        ([], "static/js/on-demand-member.js", "this.said.get(lineId) ?? ", ""),
        ([], "static/js/on-demand-member.js", "if (!unsaid) this.said.set(lineId, state);", "if (!unsaid && !this.said.has(lineId)) this.said.set(lineId, state);"),
        ([], "static/js/on-demand-list.js", 'still: html(menu?.contentHtml() || "", ""), write:', 'still: html(menu?.contentHtml() || "", strip.html(this.strips.light)), write:'),
        ([], "static/js/on-demand-list.js", 'still: html(menu?.contentHtml() || "", ""), write:', 'still: html(menu?.html() || "", ""), write:'),
        ([], "static/js/last-stop.js", "return this.at ?? this.heard ?? ", "return this.at ?? "),
        # The keyboard's way back after «Save»: without the focus the drawing takes the panel's button away and Tab starts elsewhere.
        ([], "static/js/on-demand-view.js",
         'taken: () => this.letPanelGo(groupId),\n                          focus: () => this.focusList(groupId, "on-demand-list-menu", "[data-ui-menu-toggle]") });',
         "taken: () => this.letPanelGo(groupId) });"),
    ],
    # #737: a build's row says its state with its dot, its hint and its name, and with no word at the right.
    "test_js_builds_rows": [
        ([], "static/js/machine-builds-row.js", '<span class="build-data">', '<span class="build-data">${escapeHtml(row.status)} '),
        ([], "static/js/machine-builds-row.js", "quant, row.tId, row.status,", "quant, row.tId,"),
        # #737 remark 10: a group's menu opened under the list's lower edge comes into sight, and one in sight moves nothing.
        ([], "static/js/machine-builds-panel.js", "if (menu) list.scrollTop += ", "if (menu && !list) list.scrollTop += "),
        ([], "static/js/machine-builds-panel.js", "list.scrollTop += Math.max(0, Math.ceil(", "list.scrollTop += (Math.ceil("),
        # #737 remark 11: the time a build of a group works — said where it is known, of no other build, and written into the row that stands.
        ([], "static/js/machine-builds-row.js", '    else if (row.phase !== "stopped") build.extra = build.stop = "";\n', ""),
        ([], "static/js/machine-builds-row.js", 'row.phase === "running" && began !== null', 'row.phase === "running"'),
        ([], "static/js/machine-builds-row.js", "    else if (last.from !== null) Object.assign(", "    else Object.assign("),
        ([], "static/js/machine-builds-row.js", "      if (row.build.time) this.clock(row);\n", ""),
        ([], "static/js/machine-builds-row.js", '{ still: this.html(row, { label: "", title: "", time: "" }),', "{ still: this.html(row),"),
        ([], "static/js/machine-builds-row.js", "    if (grown.textContent !== time) {\n", "    {\n"),
        ([], "static/js/machine-builds-list.js", "map.node.online !== false && ", ""),
        ([], "static/js/machine-builds-list.js", "time: member ? { began,", "time: true ? { began,"),
    ],
    # #737 remark 11: the words of a time, what nobody knows of a day, the strip of a card and what the page asks for it.
    "test_js_run_strip": [
        ([], "static/js/run-time.js", '    if (m < 1) return t("runUnderMinute");\n', ""),
        ([], "static/js/run-time.js", "this.now - from < RunTime.DAY ? this.time(from) : this.day(from)", "this.time(from)"),
        ([], "static/js/run-time.js", "    if (from !== null && to - from >= RunTime.DAY) return this.stretch(from, to);\n", ""),
        ([], "static/js/i18n-data.js", "    if (first === last && to - from < 60) return last;\n", ""),
        # An absence drawn as an empty day: a silence, an answer that did not come, the time before the record.
        ([], "static/js/run-day.js", "now - this.heard > answer.speaks ? this.heard : null", "null"),
        ([], "static/js/run-day.js", "const unread = answer && error && !answer.failed ? at : null;", "const unread = null;"),
        ([], "static/js/run-day.js", "error && !answer.failed ?", "error ?"),
        ([], "static/js/run-day.js", "const since = Math.min(answer.since ?? now, now);", "const since = Math.min(answer.since ?? 0, now);"),
        ([], "static/js/run-day.js", 'if (state === "failed") return [this.gap(null, now, "unread")];', 'if (state === "failed") return [this.gap(null, answer?.since ?? now, "unread")];'),
        ([], "static/js/run-day.js", "start: Math.max(gap.start, since)", "start: gap.start"),
        ([], "static/js/run-day.js", ".filter((gap) => gap.end > gap.start)", ".filter((gap) => gap.end > gap.start + answer.speaks)"),
        ([], "static/js/run-day.js", "run.to ?? this.mute ?? this.now", "run.to ?? this.now"),
        ([], "static/js/run-day.js", "Math.floor(now / 60) * 60 - RunTime.DAY", "now - RunTime.DAY"),
        ([], "static/js/run-strip.js", "(run.cards ? run.cards.some((card) => on.has(card)) : mine.has(run.cellId))", "mine.has(run.cellId)"),
        ([], "static/js/run-strip.js", "then = run.former || !row", "then = !row"),
        ([], "static/js/run-strip.js", "      if (over.length && over.length >= over[0].share.rows) continue;\n", ""),
        ([], "static/js/run-strip.js", "run.to === null && day.mute === null", "run.to === null"),
        ([], "static/js/run-strip.js", "if (since === null && !blind) return", "if (!blind) return"),
        ([], "static/js/run-strip.js", "run.cellId === light.cell && !run.of.another", "run.cellId === light.cell"),
        ([], "static/js/run-strip.js", "at < 0 && Number.isFinite(by) ? last : at + by", "at + by"),
        ([], "static/js/run-strip.js", "name = lit?.runs ? [...lit.runs][0].of.name : \"\"", "name = \"\""),
        ([], "static/js/run-strip.js", "const name = HiddenWords.said(", "const name = String("),
        ([], "static/js/run-strip.js", "far(near) <= far(run)", "far(near) >= far(run)"),
        ([], "static/js/run-strips.js", "if (!host || !this.doc?.querySelector(MachineDrawer.BUILDS)) return;", "if (!host) return;"),
        ([], "static/js/run-strips.js", "this.asked !== wanted && ", ""),
        ([], "static/js/run-strips.js", "    if (host !== this.host) return;\n", ""),
        ([], "static/js/run-strips.js", "    if (said.error) this.asked = null;\n", ""),
        ([], "static/js/run-strips.js", "        if (answer.failed) throw Object.assign(new Error(\"the journal is not read\"), { answer });\n", ""),
        ([], "static/js/run-strips.js", "...(err?.answer ? { answer: err.answer, at: this.clock.now() } : {}), ", ""),
        ([], "static/js/run-strips.js", "known = !this.said.error && this.said.answer?.revision === wanted;", "known = this.said.answer?.revision === wanted;"),
        ([], "static/js/run-strips.js", "event.buttons ? this.pointed : this.under(event)", "this.under(event)"),
        ([], "static/js/run-strips.js", "if (!event.relatedTarget) this.point(null);", ""),
        ([], "static/js/run-strips.js", "[this.pointed, this.place]", "[this.pointed]"),
        ([], "static/js/run-strips.js", "    const from = this.pointed?.group === strip.id ? this.pointed : this.walked;\n", "    const from = this.walked;\n"),
    ],
    # Issue #458: the machine's GPU lanes and group list after removing the old controls.
    "test_js_on_demand": [
        # #737: the strips of the last day are bound where the list that draws them is.
        ([], "static/js/on-demand-view.js", "    RUN_STRIPS.bind(this.doc, { node: () => this.node(), patch: () => this.patch() });\n", ""),
        ([], "static/js/on-demand-view.js", "patch: () => this.patch() }", "patch: () => {} }"),
        ([], "static/js/ui-parts.js", 'Lane.captionKey(this))}>${name}',
         'Lane.captionKey(this))}><button role="checkbox" data-t="machine-card-tick">✓</button>${name}'),
        ([], "static/js/machine-head.js", '      + MachineSide.part("activity",',
         '      + \'<section data-t="machine-side-ondemand">On demand</section>\'\n      + MachineSide.part("activity",'),
        ([], "static/js/machine-head.js", 'labelSeries: group?.labelSeries ?? null,', 'labelSeries: group?.labelSeries ?? null, badge: group ? t("machineOnDemandTitle") : "",'),
        ([], "static/js/machine-head.js", 'labelSeries: group?.labelSeries ?? null,', 'labelSeries: null,'),
        ([], "static/js/on-demand-view.js", ': "/api/on-demand/group/switch", body,', ': "/api/on-demand/card", body,'),
        ([], "static/js/on-demand-view.js", 'refused: (err) => t("onDemandLeaveRefused", { error: errorWords(err) }),\n    taken:', 'refused: () => "",\n    taken:'),
        ([], "static/js/on-demand-view.js", '    ACTIVITY_SEEN.add(() => this.paintList());\n', ""),
    ],
    # Issue #746: a person writes to a stopped model of a group — the words over the field, the message on the wire, the talk where it stands.
    "test_js_on_demand_talk": [
        ([], "static/js/on-demand-talk.js", '    if (this.silent) return "silent";\n', ""),
        ([], "static/js/on-demand-talk.js", 'static ON = { starting: "starting", draining: "busy", leaving: "leaving" };', 'static ON = { starting: "starting" };'),
        ([], "static/js/on-demand-talk.js", 'return (swap ? swap.html() : "") + ', "return "),
        ([], "static/js/on-demand-talk.js", "const why = swap ? this.lastFailure : this.why;", 'const why = swap ? "" : this.why;'),
        ([], "static/js/on-demand-talk.js", '    if (reason === "busy" && this.keeps) return "stuck";\n', ""),
        ([], "static/js/on-demand-talk.js", "return this.loading && this.loads && !OnDemandPlace.paired(this.cell);", "return this.loads;"),
        ([], "static/js/on-demand-talk.js", "return this.loading && this.loads && !OnDemandPlace.paired(this.cell);", "return this.loading && this.loads;"),
    ],
    "test_js_cell_message": [
        ([], "static/js/cell-message.js", '    win?.addEventListener?.("pagehide", () => this.leave());\n', ""),
        ([], "static/js/cell-message.js", "if (!one || !this.pace.due()) return;", "if (!one) return;"),
        ([], "static/js/cell-message.js", 'state: known ? said.state : "unknown"', "state: said.state"),
    ],
    "test_js_page_chat": [
        ([], "static/js/cell-chat.js", 'draft: [question.text, now.draft].filter(Boolean).join("\\n")', "draft: question.text"),
        ([], "static/js/cell-chat.js", 'code === "cancelled" ? "" : " is-bad"', 'code === "cancelled" ? "" : ""'),
        ([], "static/js/cell-chat-page.js", "if (!named) this.say(this.chat.phaseWords(phase));", "this.say(this.chat.phaseWords(phase));"),
        ([], "static/js/cell-chat-page.js", "if (cut > 0) room.scrollTop -= Math.ceil(cut);", ""),
        ([], "static/js/cell-chat-page.js", "if (!end || this.sight.get(cellId) === false) return;", "if (!end) return;"),
        # «Send» of the one who writes is kept on the screen when the assembly's head takes another line (issue #676).
        ([], "static/js/cell-chat-page.js", 'if (send) view.querySelector(CellChatPage.SEND)?.scrollIntoView({ block: "nearest" });', ""),
        # And when the answer takes its place over the field, or while a model that runs answers; never for a person who scrolled the page away.
        ([], "static/js/cell-chat-page.js", "for (const part of [CellChatPage.SEND, CellChatPage.WHY])", "for (const part of [CellChatPage.WHY])"),
        ([], "static/js/cell-chat-page.js", "if (this.sight.get(cellId) !== false) for (const part", "for (const part"),
        ([], "static/js/cell-chat-page.js", ".busy ? view.querySelector(CellChatPage.SEND) : null", ".busy ? null : null"),
        # The page moved for the path: «Send» under the field a person writes in is kept, and the row of a message that waits; nothing where the page stood.
        ([], "static/js/cell-chat-page.js", 'if (writes?.send) view.querySelector(CellChatPage.SEND)?.scrollIntoView({ block: "nearest" });', ""),
        ([], "static/js/cell-chat-page.js", "      this.keepSeen(view);\n      if (writes?.send)", "      if (writes?.send)"),
        ([], "static/js/cell-chat-page.js", "    if (!scroll()) return;\n", "    scroll();\n"),
        ([], "static/js/in-place.js", "while (same && InPlace.key(same) !== InPlace.key(want)) same = same.nextSibling;", "same = null;"),
    ],
    "test_js_cell_log": [
        # Issue #676. The log is read when its tab brings it onto the page; the page's own reading of it is said to nobody; a late answer of the
        # read before does not stand in the place of the run picked since.
        ([], "static/js/cell-log.js", "return came || grows ?", "return grows ?"),
        ([], "static/js/cell-log.js", "quiet: !came", "quiet: false"),
        ([], "static/js/cell-log.js", "if (this.of(k).reading !== reading) return this.of(k);", ""),
        # Written over itself, it leaves the reader at their line, the choice at the run that was read and the keyboard on a press.
        ([], "static/js/cell-log.js", "this.placeOf(cellId).drawn(view.querySelector(CellLog.LINES));", ""),
        ([], "static/js/cell-log.js", "if (pick) pick.value = CellLog.chosen(this.of(cellId));", ""),
        ([], "static/js/cell-log.js", 'if (inside && !view.contains(held)) view.querySelector("button")?.focus({ preventScroll: true });', ""),
        # Issue #772. A log only an administrator reads is no failure: said in words, with no other try under it.
        ([], "static/js/cell-log.js", 'isAdminsOnly(e?.data) ? {', 'false ? {'),
        ([], "static/js/cell-log.js", ' || before.state === "closed"', ""),
    ],
    "test_js_power_step": [
        # Issue #676. A build that stands has no figures of now; a start on its way has no start button: the switch it reads would stop it.
        ([], "static/js/server-line.js", "const facts = !running && !isBroken ? [] : [", "const facts = ["),
        ([], "static/js/launch-cell-stage.js", 'if (power.on || power.lamp === "moving") return talk("comes", says("pathTalkComes"));', ""),
        # What went wrong stands under the facts whichever tab is open; the tab pressed is kept for its build; the last answer's speed says so.
        ([], "static/js/launch-cell-stage.js", "return [notice, view.startHtml,", "return [view.startHtml,"),
        ([], "static/js/machine-build.js", "return this.tabs.get(String(cellId)) || Object.keys(CellStage.TABS)[0];", "return Object.keys(CellStage.TABS)[0];"),
        ([], "static/js/cell-speed.js", "...(this.held ? { said: this.words(format), tip: this.hint() } : { tip: this.words(format) })", "tip: this.words(format)"),
        # An assembly inside an engine whose model is not in memory has no figure to name.
        ([], "static/js/cell-memory.js", "if (this.reserved || !this.live) return [];", "if (this.reserved) return [];"),
        # The power is the path's last step and the one an assembly opens on; its toggle stands outside the press on its words; the links of before
        # lead to the tab their panel is now.
        ([], "static/js/launch-path.js", '{ switch: "power", step: "power" },', '{ switch: "power", step: "power" },\n    { step: "talk", word: "pathNodePlace" },'),
        ([], "static/js/machine-build.js", 'return this.nodes.get(String(cellId)) || "power";', 'return this.nodes.get(String(cellId)) || "params";'),
        ([], "static/js/launch-path.js", "${LaunchSafety.html(state, view.key, node.step ? show : undefined)}", "${node.step ? show(LaunchSafety.html(state, view.key)) : LaunchSafety.html(state, view.key)}"),
        ([], "static/js/cell-details-control.js", "cells, CellDetailsControl.tabOf(tab));", "cells);"),
        ([], "static/js/machine-build.js", "    CELL_LOG.follow(doc);\n", ""),
        # An assembly opened by a link: its path is brought into the page's window.
        ([], "static/js/nodes-lane.js", "queueMicrotask(() => MACHINE_BUILD.bringPath());", "queueMicrotask(() => {});"),
    ],
    # Issue #676: the whole path of what a person opens, in the page's window. By a press on its row or its block: once, for what the path's own room
    # shows, and only where the window holds it; the block's press has the keyboard back with no scroll of its own, which took the path away again.
    "test_js_machine_build": [
        ([], "static/js/machine-build.js", "        if (this.inspected) this.bringPath();\n", ""),
        ([], "static/js/machine-build.js", "bringPath() { this.pathSight.bring(); }", "bringPath() { this.pathSight.keep(true); }"),
        ([], "static/js/room-scroll.js", "bottom: Math.min(last.bottom, own.bottom) }", "bottom: last.bottom }"),
        ([], "static/js/room-scroll.js", "top: Math.max(first.top, own.top)", "top: first.top"),
        ([], "static/js/room-scroll.js", "if (!room || !first || last.bottom - first.top > room.bottom - room.top) return null;", "if (!room || !first) return null;"),
        # A path that stood whole stands whole after a drawing: the words of a state push it down. Not one the person scrolled away, till they scroll it back,
        # open something or have a higher window; and not under what they hold.
        ([], "static/js/machine-build.js", "    this.keepPath();\n    CELL_LOG.follow(doc);", "    CELL_LOG.follow(doc);"),
        ([], "static/js/machine-build.js", "if (!this.carry && !this.plan?.dragging) this.pathSight", "if (!this.plan?.dragging) this.pathSight"),
        ([], "static/js/machine-build.js", "if (!this.carry && !this.plan?.dragging) this.pathSight", "if (!this.carry) this.pathSight"),
        # Nor the empty path of nothing opened: a map that grew over it took its own lanes out of the window.
        ([], "static/js/machine-build.js", "this.pathSight.keep(!!(this.inspected || this.model));", "this.pathSight.keep(true);"),
        ([], "static/js/machine-build.js", "this.pathSight.keep(!!(this.inspected || this.model));", "this.pathSight.keep(!!this.inspected);"),
        ([], "static/js/machine-build.js", '    doc.addEventListener("scroll", () => this.pathSight.scrolled(), true);\n', ""),
        ([], "static/js/machine-build.js", "this.pathSight.scrolled(true);", "this.pathSight.scrolled();"),
        ([], "static/js/room-scroll.js", "if (opened && this.whole && !this.left) this.before(", "if (opened && !this.left) this.before("),
        ([], "static/js/room-scroll.js", "if (opened && this.whole && !this.left) this.before(", "if (opened && this.whole) this.before("),
        ([], "static/js/room-scroll.js", "    if (!resized && Math.abs((Number(this.page()?.scrollTop) || 0) - this.at) < 1) return;\n", ""),
        ([], "static/js/room-scroll.js", "    this.left = false;\n    this.scroll();", "    this.scroll();"),
        # The path the live patch wrote is given to the motion of its switches: the plate slides from where it stood, the blink goes on (#753).
        ([], "static/js/machine-models.js", "        LAUNCH_SAFETY_MOTION.settle(written, doc);\n", ""),
        # The power of a saved assembly is an administrator's to press, by the word the launch being built asks at every drawing (#753).
        ([], "static/js/machine-build.js", "powerOfCell({ admin: !!this.panel.deps.admin?.(), ", "powerOfCell({ admin: true, "),
    ],
    "test_js_machine_head": [
        ([], "static/js/machine-head.js", '[data-machine-pick="${back}"]`)?.focus?.({ preventScroll: true });', '[data-machine-pick="${back}"]`)?.focus?.();'),
        # What the live patch writes stands over the path: the path is looked at after it.
        ([], "static/js/machine-head.js", "    MACHINE_BUILD.keepPath();\n", ""),
    ],
    # The keyboard of the question window (#772, #676): a key held down is one press, Tab stays in the window, and the answer gives the keyboard back — to the same row,
    # over a drawing, to the button of a menu that closed.
    "test_js_question_keys": [
        ([], "static/js/dialogs.js", "    KEYS.spend();\n    KEYS.take();\n", "    KEYS.take();\n"),
        ([], "static/js/dialogs.js", "    KEYS.spend();\n    KEYS.take();\n", "    KEYS.spend();\n"),
        ([], "static/js/dialogs.js", "export function settleAppConfirm(ok) {\n  KEYS.spend();\n", "export function settleAppConfirm(ok) {\n"),
        ([], "static/js/dialogs.js", "  KEYS.give();\n", ""),
        ([], "static/js/question-keys.js", "if (!this.spent.has(event.code) && ", "if (!this.spent.size && "),
        ([], "static/js/question-keys.js", "this.spent.delete(event.code); this.under", "this.spent.clear(); this.under"),
        # The same of every window of a page (#787): a held key stays in its window, and Enter with the control it went down on.
        ([], "static/js/question-keys.js", " && QuestionKeys.stays(this.under.get(event.code), event)) return;", ") return;"),
        ([], "static/js/question-keys.js", "if (!from || from.over !== QuestionKeys.over(target)) return false;", "if (!from) return false;"),
        ([], "static/js/question-keys.js", "if (!from || from.over !== QuestionKeys.over(target)) return false;", "if (from && from.over !== QuestionKeys.over(target)) return false;"),
        ([], "static/js/question-keys.js", 'return key !== "Enter" || from.at === target || ', "return from.at === target || "),
        ([], "static/js/question-keys.js", " || (!!named(from.at) && named(from.at) === named(target));", ";"),
        ([], "static/js/question-keys.js", "(!!named(from.at) && named(from.at) === named(target))", "named(from.at) === named(target)"),
        ([], "static/js/question-keys.js", "    event.stopImmediatePropagation();\n", ""),
        ([], "static/js/question-keys.js", " || event.defaultPrevented || !this.window) return;", " || !this.window) return;"),
        ([], "static/js/question-keys.js", " || event.defaultPrevented || !this.window) return;", " || event.defaultPrevented) return;"),
        ([], "static/js/question-keys.js", "    event.preventDefault();\n    this.take();\n", "    event.preventDefault();\n"),
        ([], "static/js/question-keys.js", ", #confirmText, #confirmPath", ""),
        ([], "static/js/question-keys.js", ".find((el) => { el.focus(); return this.doc().activeElement === el; });", "[0]?.focus();"),
        ([], "static/js/question-keys.js", " && !this.window?.contains(at)) this.from = at;", ") this.from = at;"),
        ([], "static/js/question-keys.js", "?.focus({ preventScroll: true });", "?.focus();"),
        ([], "static/js/question-keys.js", ".find((el) => el.dataset.tId === tId) || null;", "[0] || null;"),
        ([], "static/js/question-keys.js", "(UiMenus.buttonOver(at) || at)", "at"),
        # The window of /hf is a page's own and has the same keyboard (#787).
        ([], "static/js/hf-dialog.js", "new HfDialogKeys(() => doc).bind()", "new HfDialogKeys(() => doc)"),
        ([], "static/js/hf-dialog.js", "      this.keys.spend();\n      this.keys.take();\n", "      this.keys.take();\n"),
        ([], "static/js/hf-dialog.js", "      this.keys.spend();\n      this.keys.take();\n", "      this.keys.spend();\n"),
        ([], "static/js/hf-dialog.js", "        this.keys.spend();\n        this.keys.give();\n", "        this.keys.give();\n"),
        ([], "static/js/hf-dialog.js", "        this.keys.give();\n", ""),
        ([], "static/js/hf-dialog.js", ".at(-1) || null;", "[0] || null;"),
    ],
    "test_js_launch_path": [
        ([], "static/js/launch-path.js", "    if (el?.matches?.(LaunchKeys.TOGGLE)) return { toggle: el.dataset.tId };\n", ""),
        ([], "static/js/launch-path.js", "el.dataset.tId === held.toggle && !el.disabled", "el.dataset.tId === held.toggle"),
        ([], "static/js/launch-path.js", " && !held?.step && !held?.toggle) return;", " && !held?.step) return;"),
        # A stopped assembly in a viewer's hands stands, as it does in an administrator's: «Ready» is for a plan that lays it (#753).
        ([], "static/js/launch-path-state.js", '["ready", "admin", "room"].includes(power?.state)', '["ready", "room"].includes(power?.state)'),
    ],
    # A step of a tour (#669): its ring holds a heading with its fields, a room brings it into sight and is left to the person who scrolled it, what came
    # late and a window that changed are not missed, and the card is never laid over what it tells about.
    "test_js_onboarding": [
        ([], "static/js/tour-place.js", "    if (!this.until) return { left, top, right, bottom };", "    return { left, top, right, bottom };"),
        ([], "static/js/tour-place.js", '      RoomScroll.scroll(room, this.sight(room, box, ["top", "bottom", "scrollTop"], card), "scrollTop");\n', ""),
        ([], "static/js/tour-place.js", "    this.theirs ||= moved;\n", ""),
        ([], "static/js/tour-place.js", "    if (moved && way) return null;\n", ""),
        ([], "static/js/tour-place.js", "top: this.end ? Math.max(box[start], last) : box[start]", "top: box[start]"),
        ([], "static/js/tour-place.js", "ring: { ...ring, bottom: foot - GAP }", "ring"),
        ([], "static/js/onboarding.js", "    beat = setInterval(position, 250);\n", ""),
        ([], "static/js/onboarding.js", 'window.addEventListener("resize", laid,', 'window.addEventListener("resize", position,'),
    ],
    "test_js_onboarding_tours": [
        ([], "static/js/onboarding-tours.js", '[data-tr-block="build"]`, until,', '[data-tr-block="build"]`,'),
        ([], "static/js/onboarding-tours.js", '".board-col:has(#topologyClients)"', '"#topologyClients"'),
    ],
    "test_js_launch_safety": [
        ([], "static/js/launch-safety.js", "state.lamp === \"moving\" ? 'aria-disabled=\"true\"' : \"disabled\"", '"disabled"'),
        # The tile the owner took on 2026-12-27 (#753): green is «ready to start» and «running» alone, and what blinks on the path goes on over a drawing.
        ([], "static/js/launch-safety.js", 'state.state === "ready"', '["ready", "unknown"].includes(state.state)'),
        ([], "static/js/launch-safety.js", "    this.keepBeat(root, doc);\n", ""),
        # No press of a saved assembly is a viewer's, and the hover says whose it is.
        ([], "static/js/launch-switch-state.js", '(admin ? { attrs, action, stops } : { reason: attrs && t("launchSafetyReadOnly") })', "({ attrs, action, stops })"),
    ],
    # By a row of the models' list.
    "test_js_machine_models": [
        ([], "static/js/machine-models.js", "        this.opened();\n", ""),
    ],
    "test_js_main": [
        ([], "static/js/main.js", "opened: () => MACHINE_BUILD.bringPath() });", "});"),
        # A machine's page drawn before the caravan said who looks is drawn again with the answer (#753).
        ([], "static/js/main.js", "    else applyTopologyUpdate();\n", ""),
    ],
    # A build with no memory limit of its own: its tile's hover does not say it runs under one (issue #676).
    "test_js_cell_memory": [
        ([], "static/js/cell-memory.js", 'tip: scope && scope.ceiling !== null ? this.scopeTitle() : ""', 'tip: scope ? this.scopeTitle() : ""'),
    ],
    "test_js_ui_parts": [
        ([], "static/js/ui-parts.js", 'if (!this.badge) return words;', "if (!this.badge || !this.labelSeries) return words;"),
        ([], "static/js/ui-parts.js", 'JSON.stringify([labelSeries ?? null, badge || ""])', 'JSON.stringify([badge || ""])'),
        ([], "static/js/ui-parts.js", '<p class="ui-menu-note">${escapeHtml(this.note)}</p>', '<p class="ui-menu-note">${this.note}</p>'),
    ],
    "test_js_ui_menus": [
        ([], "static/js/ui-menus.js", "!!item.closest(UiMenus.LIST)?.popover", ""),
        ([], "static/js/ui-menus.js", "    if (list.popover) list.showPopover?.();\n", ""),
        ([], "static/js/ui-menus.js", '    if (this.doc.querySelector?.("#confirmOverlay:not([hidden])")) return;\n', ""),
        ([], "static/js/ui-menus.js", '    if (target?.closest?.("#confirmOverlay")) return;\n', ""),
        ([], "static/js/ui-menus.js", '(!(e.detail > 1) || target.closest(".ui-menu-note"))', "true"),
        ([], "static/js/ui-menus.js", ' || target.closest(".ui-menu-note")', ""),
    ],
    "test_js_polling": [
        ([], "static/js/polling.js", "previous && force !== true &&", "previous &&"),
        ([], "static/js/polling.js", "previous.host === BOARD_VIEW.machine && ", ""),
        ([], "static/js/polling.js", "await ON_DEMAND_PACE.poll(() => this.fetch())", "await this.fetch()"),
        ([], "static/js/polling.js", "if (!BOARD_VIEW.isMachine) await refreshOnDemand();", "if (!BOARD_VIEW.isMachine) void refreshOnDemand();"),
        ([], "static/js/polling.js", "if (BOARD_VIEW.isMachine || (window.ROUTER_STANDALONE && !MONITOR_PACE.due())) void", "if (BOARD_VIEW.isMachine) void"),
        # A machine's page waits for the monitor again, and a beat's failure covers the answer of a press (#772).
        ([], "static/js/polling.js", "if (BOARD_VIEW.isMachine || (window.ROUTER_STANDALONE && !MONITOR_PACE.due())) void",
         "if (window.ROUTER_STANDALONE && !MONITOR_PACE.due()) void"),
        ([], "static/js/polling.js", 'if (!$("toast").classList.contains("show")) toast(words);', "toast(words);"),
    ],
    "check_node_start": [
        ([], "scripts/_js_pins.py", "probe_args(node, harness, path), capture_output=True",
         "[node, \"--import\", f\"data:text/javascript," + "import {{ register }} from 'node:module'; "
         "register('{harness.as_uri()}');\", str(path)], capture_output=True"),
        ([], "scripts/_node.py", 'NODE_FLAGS = ("--single-threaded",)', "NODE_FLAGS = ()"),
        ([], "scripts/check_static_modules.py", "    node = find_node()\n", '    node = shutil.which("node")\n'),
        # Two scripts with one probe: beside each other in the `checks` job, each runs the other's pins (#759). The names stand without
        # their beginning: the guard reads this file too.
        ([], "scripts/test_js_topology_render.py", "js_topology_render.tmp.mjs", "js_client_proxies.tmp.mjs"),
        ([], "scripts/test_js_builds_usage.py", "builds_usage_probe.mjs", "builds_drawer_probe.mjs"),
        ([], "scripts/test_js_engine_move_windows.py", "engine_move_windows.mjs", "engine_moves.mjs"),
    ],
    # A snapshot's answer is written in one place, emit() in scripts/_js_pins.py (issue #190): the answer
    # printed with console.log and then process.exit(0) is cut at the pipe's ~64 KB, and the reader blames
    # the module under test. Each breakage is a way the cutting comes back. The old shapes are assembled
    # from halves here so this file does not carry them whole — the guard scans this file too.
    "check_js_emit": [
        # The old tail back in one snapshot: the answer through console.log, then the exit that does not wait.
        ([], "scripts/test_js_utils.py", '+ emit("{ out, rev }"))',
         '+ "\\nconsole.log(' + 'JSON.stringify({ out, rev })); process.exit(0);\\n")'),
        # A second copy of the writing loop, in the snapshot that once carried its own.
        ([], "scripts/test_js_llama_edit.py", '+ emit("{ out, rev }"))',
         '+ "\\n{ const s = Buffer.from(JSON.stringify({ out, rev })); fs.writeSync(' + '1, s); } process.exit(0);\\n")'),
        # The shared writer loses the retry while the pipe is full: the rest of the answer is dropped.
        ([], "scripts/_js_pins.py", 'catch (e) { if (e.code !== \\"EAGAIN\\") throw e; }',
         'catch (e) { }'),
    ],
    # Every Rust test binary cargo starts goes through scripts/rust_test_runner.py (2026-11-04: an abandoned `cargo test` spun two
    # hung tests on a Mac for three days). The root config that stops naming the runner, a CI job that names its own, and a limit
    # the CI job's timeout would beat must each turn this red.
    "check_rust_test_start": [
        ([], ".cargo/config.toml", 'runner = "scripts/rust_test_runner.py"', ""),
        ([], ".gitlab-ci.yml", "    CARGO_TERM_COLOR: never\n",
         "    CARGO_TERM_COLOR: never\n    CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUNNER: \"\"\n"),
        ([], "scripts/rust_test_runner.py", "    LIMIT = 300.0\n", "    LIMIT = 3600.0\n"),
    ],
    # The scout's frozen answers are re-recorded only by the manual job (issue #191): after #189 the file had only its version
    # edited by hand, and the promise stopped being a recording. Each breakage is a way the hand edits come back.
    "check_scout_rerecord": [
        # The job becomes automatic: every pipeline rewrites the promise with whatever this run said.
        ([], ".gitlab-ci.yml", "  when: manual\n", ""),
        # A manual job that holds the pipeline waiting for a hand.
        ([], ".gitlab-ci.yml", "  allow_failure: true\n", ""),
        # The image and the binary get a second home: the recording is made of the proxy comparison's program.
        ([], ".gitlab-ci.yml", "  extends: rust-scout-conformance\n", "  extends: rust-conformance\n"),
        # The job no longer writes: it compares, and the file is never re-recorded.
        ([], ".gitlab-ci.yml", "test_rust_scout_conformance.py --write", "test_rust_scout_conformance.py"),
        # The comparison itself writes: the promise is rewritten by every pipeline, a difference never goes red.
        ([], ".gitlab-ci.yml", "    - python3 scripts/test_rust_scout_conformance.py\n",
         "    - python3 scripts/test_rust_scout_conformance.py --write\n"),
        # The written file is not handed over: no way to take the recording from the job's trace.
        ([], ".gitlab-ci.yml", "    - base64 -w 76 tests/frozen/scout.jsonl\n", ""),
        # The comparison may run with no binary and say "nothing compared": the re-recording would print the old file back as fresh.
        ([], ".gitlab-ci.yml", '    CARAVAN_RUST_REQUIRED: "1"\n    CARAVAN_RUST_SCOUT_BIN: rust/target/scout/x86_64-unknown-linux-musl/release/caravan-scout\n  script:\n    - python3 scripts/test_rust_scout_conformance.py\n',
         '    CARAVAN_RUST_SCOUT_BIN: rust/target/scout/x86_64-unknown-linux-musl/release/caravan-scout\n  script:\n    - python3 scripts/test_rust_scout_conformance.py\n'),
        # A racing field exempted without a witness: the list grows because a run was red once, and the promise stops promising.
        ([], "scripts/test_rust_scout_conformance.py",
         'RACING_BY_RECORDING = {"ready": "two recordings of one scout binary, minutes apart on 2026-12-01 (jobs 9325 and 9326): '
         'healthSeconds 0.3 and 0.2"}',
         'RACING_BY_RECORDING = {"ready": "it floats between runs"}'),
        # A racing field is still written into the recording: the next run is red for losing the race the recording kept.
        ([], "scripts/test_rust_scout_conformance.py", "UNPROMISED = RACING | set(RACING_BY_RECORDING) | {\"driver\"}",
         'UNPROMISED = RACING | {"driver"}'),
        # One field forgiven twice — the ratchet and `NEWER` both look away, and the re-record absorbs what this run said.
        ([], "scripts/test_rust_scout_conformance.py",
         'NEWER = {"/api/scout/update", "/api/llama-node/cache/off", "/api/llama-node/cache/library", "off", "library"}',
         'NEWER = {"/api/scout/update", "/api/llama-node/cache/off", "/api/llama-node/cache/library", "off", "library", "ready"}'),
    ],
    "check_same_tab_links": [
        ([], "static/index.html", 'href="/models" data-t="header-models"', 'href="/models" target="caravan-models" data-t="header-models"'),
        ([], "static/js/topology-dnd.js", 'window.location.assign("/routing");', 'window.open("/routing", "_blank");'),
        ([], "static/js/hf-downloads.js", "this.go = go || ((url) => globalThis.location.assign(url));", 'this.go = go || ((url) => globalThis.open(url, "_blank"));'),
    ],
    # Numbers and dates by the PAGE's language, through i18n-data.js Counting/Dating (issue #159). Each breakage is a page asking the
    # browser's locale or a fixed one again: a figure in en-US, a moment through toLocaleString, and an Intl formatter outside the rule's home.
    "check_page_lang_formats": [
        ([], "static/js/hardware-facts.js", "return Dating.of(lang).numeric(epoch);", "return new Date(Number(epoch) * 1000).toLocaleString();"),
        ([], "static/js/card-rows.js", "Counting.of(lang).figure(this.max)", 'this.max.toLocaleString("en-US")'),
        ([], "static/js/last-stop.js", "Dating.of(this.lang).whole(this.at, this.timeZone)", "new Intl.DateTimeFormat(this.lang).format(new Date(this.at * 1000))"),
    ],
    # Every cell listens on its machine's loopback (step 7 of the owner's plan, 2026-11-08). Each breakage is a cell open to the whole
    # network again the day the owner's ufw rule is gone: a script's own address, a Python server's, a variable the environment may
    # say otherwise, a builder's word, and the two copies of the address parting.
    "check_cell_listen": [
        ([], "engines/qwen3-omni/run_vllm_omni.sh", '--host 127.0.0.1 --port "$PORT"', '--host 0.0.0.0 --port "$PORT"'),
        # A wrapper that moved into its package (#229) is read still: Basalt's server bound on every address.
        ([], "engines/basalt/basalt_launch.py", '"--host", "127.0.0.1"', '"--host", "0.0.0.0"'),
        ([], "cells/cell_base.py", "_Server((LISTEN, self.port)", '_Server(("", self.port)'),
        ([], "engines/inferssd/inferssd_launch.py", '"LAUNCH_SCOPE", "LLAMA_SERVER_HOST",', '"LAUNCH_SCOPE", "IGNORED_HOST",'),
        ([], "rust/crates/admin/src/domain/runner/vllm.rs", "CellDoor::LISTEN.to_string(),", '"0.0.0.0".to_string(),'),
        ([], "cells/cell_base.py", 'LISTEN = "127.0.0.1"', 'LISTEN = "127.0.0.2"'),
    ],
    # One delivery at a time (deploy/nas/release_ship.py, DeliveryLock). Each breakage is a way two deliveries could run at once again.
    "check_delivery_lock": [
        # The delivery no longer takes the lock.
        ([], "deploy/nas/release_ship.py", '        with self.locked("ship"):\n            self.deliver()', "        self.deliver()"),
        # A subclass with an entry of its own that skips the lock: ScoutShip.ship runs its body bare.
        ([], "deploy/nas/scout_ship.py", '    def deliver(self):\n        """The scout of the commit origin/main', '    def ship(self):\n        """The scout of the commit origin/main'),
        # A taken lock lets the run go on.
        ([], "deploy/nas/release_ship.py", '            raise SystemExit(f"another delivery holds the lock', '            return self or SystemExit(f"another delivery holds the lock'),
    ],
    # THIRD-PARTY-NOTICES.md says what rust/Cargo.lock holds (issue #233). Each breakage is a way the programs would go out with notices
    # that no longer match the code in them: the anchors name no version, so a crate's update does not stale them.
    "check_third_party_notices": [
        # The lock moves on and the file does not: serde_json at another version.
        ([], "rust/Cargo.lock", 'name = "serde_json"\nversion = "', 'name = "serde_json"\nversion = "0.0.0-'),
        # A crate gone from the file while the lock still holds it.
        ([], "THIRD-PARTY-NOTICES.md", "| serde_json | ", "| serde-json-gone | "),
        # A new crate in the lock that the file does not name.
        ([], "rust/Cargo.lock", '[[package]]\nname = "serde_json"',
         '[[package]]\nname = "left-pad"\nversion = "1.0.0"\nsource = "registry+https://github.com/rust-lang/crates.io-index"\n\n'
         '[[package]]\nname = "serde_json"'),
        # The scout built for another machine than the file was written for.
        ([], "contract/scout_platforms.json", '"target": "aarch64-apple-darwin"', '"target": "aarch64-unknown-linux-gnu"'),
        # The licence texts gone: every crate in the programs left without its text.
        ([], "THIRD-PARTY-NOTICES.md", "## Licence texts of the crates\n", ""),
        # The two homes of "never compiled" parting: the Rust contract forgets one.
        ([], "scripts/check_rust_contract.py", '"openssl-probe", "schannel"', '"schannel"'),
        # A notice changed by hand: the year and the owner of Strata's copyright.
        ([], "THIRD-PARTY-NOTICES.md", "Copyright (c) 2026 Niko1221 and the Strata contributors", "Copyright (c) 2025 Niko1221"),
        # Adapted code that lost its mark: the notice names a piece the file no longer owns up to.
        ([], "engines/strata/strata_launch.py", "# Third-party code: Strata (", "# Adapted from Strata ("),
        # A mark with no notice: other people's code taken in without its licence.
        ([], "static/js/river-core.js", "/*\n * river-core.js:", "/* Third-party code: left-pad. */\n/*\n * river-core.js:"),
    ],
    # The licences table missing an engine (issue #232): a reader reads a missing row as "no restriction".
    "check_readme_licences": [
        # A row deleted outright: the engine's licence is unsaid.
        ([], "README.md",
         "| Basalt *(code)* | MIT — its packs carry their models' licences (Qwen, DeepSeek), as each model's card says |\n",
         ""),
        # The name left in the licence cell only: a mention is not a row, and the guard must not read it as one.
        ([], "README.md",
         "| transcribe.cpp *(code)* | MIT |",
         "| the ggml ASR engine *(code)* | MIT — transcribe.cpp |"),
    ],
}


class Tally:
    """What the self-test said, line by line, and what each line counts as: passed, failed, skipped, run elsewhere.

    Each start of a guard fills a tally of its own, apart from the starts running beside it, and the run adds them up in the
    guards' order: the names in the last line stand in that order too, whichever start ended first.
    """

    def __init__(self):
        self.lines = []
        self.passed, self.failed, self.skipped, self.elsewhere = [], [], [], []

    def check(self, name, cond, detail=""):
        (self.passed if cond else self.failed).append(name)
        self.lines.append(f"  {'ok  ' if cond else 'FAIL'} {name}{'' if cond else '  — ' + str(detail)[:200]}")

    def skip(self, what, line):
        self.skipped.append(what)
        self.lines.append(line)

    def away(self, guard, line):
        self.elsewhere.append(guard)
        self.lines.append(line)

    def add(self, other):
        """Another tally's counts after this one's. Its lines are not kept: the run prints them as their turn comes."""
        self.passed += other.passed
        self.failed += other.failed
        self.skipped += other.skipped
        self.elsewhere += other.elsewhere

    def last_line(self):
        tail = f", {len(self.elsewhere)} run elsewhere ({', '.join(self.elsewhere)})" if self.elsewhere else ""
        tail += f", {len(self.skipped)} skipped ({'; '.join(self.skipped)})" if self.skipped else ""
        return f"\n{len(self.passed)} passed, {len(self.failed)} failed{tail}"


class Jobs:
    """How many starts of guards run at once."""

    #: Four at most when --jobs does not say, whatever the cores: the CI runner's container has 6 GiB, the host under it keeps about
    #: 40 of its 60 GiB for a model, and the runner takes two jobs at a time (#526).
    MOST = 4
    #: The guards whose start may hold far more memory than one python, for it starts many processes at once. A whole sweep of
    #: test_js_boot is a pool of up to 12 node processes, 950 MiB on a Mac (2026-12-06): four at once would be some 4 GiB of the
    #: runner's 6. Their starts run at most HEAVY_AT_ONCE at a time, whatever --jobs says. No guard here starts cargo (the image of
    #: the `checks` job has none): one that comes to start cargo, or a pool of its own, is named here.
    HEAVY = {"test_js_boot"}
    HEAVY_AT_ONCE = 2

    @classmethod
    def default(cls):
        return min(cls.MOST, cls.cores())

    @staticmethod
    def cores():
        """The cores this process may run on where the system says it, else all the machine's; one when neither is known."""
        if hasattr(os, "process_cpu_count"):  # Python 3.13 and later
            return os.process_cpu_count() or 1
        if hasattr(os, "sched_getaffinity"):  # Linux before 3.13: the CI image's Python
            return len(os.sched_getaffinity(0)) or 1
        return os.cpu_count() or 1


class GivenUp(Exception):
    """The run was given up — a start broke, or the person stopped it — and no guard starts after that."""


class GuardStart:
    """How a guard is started in a copy of the tree, and the switch that stops new starts once the run is given up.

    A worker that went on after that would start guard after guard whose lines nobody prints, and a ^C would wait for all of them.
    """

    #: Seconds one start of a guard may take: over that, it hung.
    LIMIT = 180

    def __init__(self):
        self.given_up = threading.Event()

    def run(self, tree, guard, args):
        if self.given_up.is_set():
            raise GivenUp(guard)
        proc = subprocess.run([sys.executable, f"scripts/{guard}.py", *args],
                              cwd=tree, capture_output=True, text=True, timeout=self.LIMIT, env={**os.environ, **PROGRAM_PATHS})
        return proc.returncode, (proc.stdout + proc.stderr).strip()


class TreeCopies:
    """The tree's files, and the copies of them the breakages are made in, each in a temporary folder of its own; all of them go
    when the run ends, on every way out of it.

    Every copy lies as the one copy always lay, `tree` in a folder `caravan-guards-…`, so a path a guard prints is as long in
    each of them. A FAIL line keeps 200 characters of what the guard said: under a longer path it lost the end of the guard's
    words, and the same failure read differently with --jobs 1 and side by side (#526).
    """

    def __init__(self):
        self.files = self.listed()
        self.folders = []

    def __enter__(self):
        return self

    def __exit__(self, *_):
        for folder in self.folders:
            folder.cleanup()

    @staticmethod
    def listed():
        """Tracked files AND untracked ones git is not ignoring.

        `git ls-files` alone misses a file that exists but has never been staged —
        which is the normal state of a tree mid-sync, and of any tree where a new
        guard was just written. The copy then lacked the very script under test and
        the failure read as "the guard is broken" rather than "the guard is not in
        the copy".
        """
        out = subprocess.run(["git", "ls-files", "-c", "-o", "--exclude-standard"],
                             cwd=ROOT, capture_output=True, text=True, check=True)
        return [line for line in out.stdout.splitlines() if line.strip()]

    def made(self):
        """A new copy of the tree. The workers make theirs side by side: each list.append is whole under the GIL."""
        folder = tempfile.TemporaryDirectory(prefix="caravan-guards-")
        self.folders.append(folder)
        tree = Path(folder.name) / "tree"
        for rel in self.files:
            src = ROOT / rel
            if not src.is_file():
                continue
            dst = tree / rel
            dst.parent.mkdir(parents=True, exist_ok=True)
            shutil.copy2(src, dst)
        return tree


class GuardTrial:
    """One guard's self-test: green on the intact tree first, then red on each breakage and green on its controls.

    Each start is made in a clean copy and leaves it clean: a breakage's files are written back on every way out of it, so any
    copy will do for any start, and the breakages of one guard need not share one (#526).
    """

    #: What a guard answers when it is asked for what it does not have: argparse's own answer to a word it does not know, and a guard's own to
    #: the name of a question that is not among its questions. A red run ends with 1.
    ASKED_WRONGLY = 2

    def __init__(self, position, guard, by_name, elsewhere, start):
        self.position = position
        self.guard = guard
        # A guard is required to fail two ways, but this harness used to try
        # only one of them — so the second way was never watched fail. A
        # value may now be a LIST of breakages; each is applied to the clean
        # tree in turn.
        spec = BREAKAGES[guard]
        self.breakages = spec if isinstance(spec, list) else [spec]
        self.by_name = by_name
        self.elsewhere = elsewhere
        self.heavy = guard in Jobs.HEAVY
        self.start = start

    def first(self, tree):
        """The guard on the intact tree: its tally, and whether its breakages are to be tried."""
        guard = self.guard
        tally = Tally()
        if self.elsewhere:
            # It starts the Rust programs, and only a job that has them can see it fail: said, not skipped (#370).
            tally.away(guard, f"  elsewhere {guard}: starts the Rust programs — the CI job that has them runs it: --only {guard}")
            return tally, False
        code, out = self.start.run(tree, guard, self.breakages[0][0])
        missing = _missing_tool(out)
        if missing and self.by_name:
            tally.check(f"{guard}: runs here, asked for by name", False, f"нет {missing}: {out[:160]}")
            return tally, False
        if missing:
            # "cannot run here" is not "cannot fail". check_messages_i18n
            # shells out to node, which the controller does not have; calling
            # that a guard failure would teach the reader to ignore a red
            # line that sometimes means something. Said out loud, and
            # counted apart, so a skip can never pass for a pass.
            tally.skip(f"{guard} (нет {missing})", f"  skip {guard}: не запускается здесь — нет {missing}")
            return tally, False
        green = code == 0
        tally.check(f"{guard}: green on an intact tree", green, out)
        by_name = next((args for args, *_ in self.breakages if args[:1] == ["--only"] or len(args) == 1 and args[0][:1] != "-"), None)
        if green and by_name:
            # Its breakages ask one question each by its name: `--only WORDS`, or a lone word. Were the question renamed, its breakage would be
            # «noticed» for ever, had the guard no other answer for a name it does not have (#789).
            code, out = self.start.run(tree, guard, [*by_name[:-1], "words no question has"])
            tally.check(f"{guard}: tells a question it does not have from a breakage", code == self.ASKED_WRONGLY, f"exit {code}. Output: {out[:160]}")
        return tally, green                    # a red baseline makes the next check meaningless

    def broken(self, tree, index):
        """The guard under its breakage `index` (from 0), made in `tree` and written back out of it."""
        breakage = self.breakages[index]
        tally = Tally()
        # A breakage is (args, file, find, replace), or (args, [(file, find, replace), …]) when the defect takes
        # more than one file at once: new code and the exception that excuses it (#231).
        args, edits = breakage[0], (breakage[1] if len(breakage) == 2 else [breakage[1:]])
        label = self.guard if len(self.breakages) == 1 else f"{self.guard} [{index + 1}]"
        absent = [rel for rel, _, _ in edits if not (tree / rel).is_file()]
        if absent:
            # The public mirror leaves the private deployment out (deploy/nas/): a breakage of a file this tree
            # does not have cannot be made here. Said and counted apart, so a skip never passes for a pass.
            tally.skip(f"{label} (нет {', '.join(absent)})", f"  skip {label}: в этом дереве нет {', '.join(absent)}")
            return tally
        originals = {rel: (tree / rel).read_text(encoding="utf-8") for rel, _, _ in edits}
        stale = [(rel, find) for rel, find, _ in edits if find not in originals[rel]]
        if stale:
            tally.check(f"{label}: its edit still applies", False,
                        "; ".join(f"{rel} no longer contains the anchor {find!r}" for rel, find in stale) + " — update BREAKAGES")
            return tally
        tally.check(f"{label}: its edit still applies", True)

        try:
            for rel, find, replace in edits:
                target = tree / rel
                target.write_text(target.read_text(encoding="utf-8").replace(find, replace, 1), encoding="utf-8")
            code, out = self.start.run(tree, self.guard, args)
        finally:
            # The copy goes on to the next start as it came, on every way out: a breakage left in it would be read by a start
            # it was never meant for.
            for rel, original in originals.items():
                (tree / rel).write_text(original, encoding="utf-8")
        if isinstance(edits, AllowedEdits):
            tally.check(f"{label}: green on the allowed change", code == 0, out)
        else:
            why = "it was asked for what it does not have" if code == self.ASKED_WRONGLY else "it did not notice"
            tally.check(f"{label}: RED once broken", code not in (0, self.ASKED_WRONGLY), f"exit {code} — {why}. Output: {out[:160]}")
        return tally


class InTurn:
    """Every start one after another in one copy, in the guards' order: the path this test always had, kept as it was for --jobs 1.

    A red run is read again with it, start by start, with no queue to think about.
    """

    def run(self, trials, copies, said):
        tree = copies.made()
        for trial in trials:
            tally, go_on = trial.first(tree)
            said(tally)
            for index in range(len(trial.breakages) if go_on else 0):
                said(trial.broken(tree, index))


class Turn:
    """One start waiting for a worker: a trial's first (index 0) or its breakage `index - 1`; and its tally, once a worker made it."""

    def __init__(self, trial, index):
        self.trial = trial
        self.index = index
        self.key = (trial.position, index)
        self.ended = threading.Event()
        self.tally = None
        self.error = None

    def end(self, tally=None, error=None):
        self.tally, self.error = tally, error
        self.ended.set()

    def outcome(self):
        """The tally, once the start has ended; what broke it, raised here, in the thread that reads the tallies."""
        self.ended.wait()
        if self.error is not None:
            raise self.error
        return self.tally


class Turns:
    """The starts waiting for a worker, and which one a free worker takes.

    It takes the earliest in the guards' order that may start now, so the guard whose lines come next is the one being worked on,
    and the log flows. A heavy guard's starts run at most Jobs.HEAVY_AT_ONCE at a time; while that many run, a worker takes the
    next light start instead. The run is over when nothing waits and nothing runs, for a start still running may add more: a
    trial's first start adds its breakages when the guard is green.
    """

    def __init__(self):
        self.ready = threading.Condition()
        self.waiting = []
        self.running = 0
        self.heavy = 0
        self.given_up = False

    def put(self, turn):
        with self.ready:
            bisect.insort(self.waiting, turn, key=lambda each: each.key)
            self.ready.notify_all()

    def take(self):
        """The next start for this worker, or None: the run is over or given up."""
        with self.ready:
            while not self.given_up:
                for at, turn in enumerate(self.waiting):
                    if not turn.trial.heavy or self.heavy < Jobs.HEAVY_AT_ONCE:
                        del self.waiting[at]
                        self.running += 1
                        self.heavy += turn.trial.heavy
                        return turn
                if not self.running:
                    return None
                self.ready.wait()
            return None

    def done(self, turn):
        with self.ready:
            self.running -= 1
            self.heavy -= turn.trial.heavy
            self.ready.notify_all()

    def give_up(self):
        with self.ready:
            self.given_up = True
            self.ready.notify_all()


class SideBySide:
    """The starts on `jobs` workers, each worker in a copy of the tree of its own, made when it first needs one.

    A copy takes most of a second to make (0.8 s in CI), so a worker makes one and keeps it. The breakages of one guard go to
    whichever workers are free, not to one: check_rust_contract alone took 350 of the 386 s of a run that gave each guard whole to
    one worker, 27 starts of 13 s each (#526). The tallies are read in the guards' order, not in the order the starts end.
    """

    def __init__(self, jobs, start):
        self.jobs = jobs
        self.start = start
        self.turns = Turns()
        self.following = {}

    def run(self, trials, copies, said):
        firsts = [Turn(trial, 0) for trial in trials]
        for turn in firsts:
            self.turns.put(turn)
        workers = [threading.Thread(target=self.work, args=(copies,), name=f"guards-{n + 1}") for n in range(self.jobs)]
        for worker in workers:
            worker.start()
        try:
            for turn in firsts:
                said(turn.outcome())
                for following in self.following.get(turn.trial.position, []):
                    said(following.outcome())
        except BaseException:
            # A start that broke, or ^C: nothing new starts, and the copies are removed only after the guards running in them
            # have ended.
            self.start.given_up.set()
            self.turns.give_up()
            raise
        finally:
            for worker in workers:
                worker.join()

    def work(self, copies):
        tree = None
        while (turn := self.turns.take()) is not None:
            try:
                if tree is None and not turn.trial.elsewhere:
                    tree = copies.made()
                turn.end(tally=self.played(turn, tree))
            except BaseException as error:  # handed to the thread that reads the tallies, which raises it there
                turn.end(error=error)
            finally:
                self.turns.done(turn)

    def played(self, turn, tree):
        trial = turn.trial
        if turn.index:
            return trial.broken(tree, turn.index - 1)
        tally, go_on = trial.first(tree)
        if go_on:
            following = [Turn(trial, index + 1) for index in range(len(trial.breakages))]
            # Named before this start ends, and queued before it is done: the reader looks for them as soon as it has the first
            # tally, and a worker that saw nothing waiting and nothing running would end the run.
            self.following[trial.position] = following
            for each in following:
                self.turns.put(each)
        return tally


class SelfTest:
    """Every guard's trial, one start after another (--jobs 1) or side by side; the lines printed in the guards' order."""

    def __init__(self, guards, only, programs, jobs):
        self.start = GuardStart()
        self.trials = [GuardTrial(position, guard, guard in only, guard in programs and guard not in only, self.start)
                       for position, guard in enumerate(guards)]
        self.way = InTurn() if jobs == 1 else SideBySide(jobs, self.start)

    def run(self):
        total = Tally()

        def said(tally):
            for line in tally.lines:
                print(line)
            total.add(tally)

        with TreeCopies() as copies:
            self.way.run(self.trials, copies, said)
        print(total.last_line())
        return 1 if total.failed else 0


def main():
    parser = argparse.ArgumentParser(description="Every guard must be able to fail: each one's breakages, on a copy of the tree.")
    parser.add_argument("--only", default="", help="the guards to run, comma-separated; each must run here, a missing tool is red")
    parser.add_argument("--jobs", type=int, default=Jobs.default(),
                        help=f"how many guards' starts run at once, each in a copy of the tree of its own; 1 is the old path, one "
                             f"start after another (default: the cores, {Jobs.MOST} at most)")
    options = parser.parse_args()
    if options.jobs < 1:
        parser.error("--jobs: one at least")
    only = [name for name in options.only.split(",") if name]
    guards = sorted(p.stem for p in (ROOT / "scripts").glob("check_*.py"))
    guards.append("testability_names")
    # The boot guard is a test_*.py, not a check_*.py, so the glob above misses it — but its negative
    # cases (the rings of #206 and #208 put back) must actually run, or they are decoration. Named here.
    guards.append("test_js_boot")
    guards.append("test_js_llama_edit")
    # And the program that runs them all in CI: a check it loses is a check nobody runs (#759).
    guards.append("test_ci_checks")
    # And the one that runs clippy in halves there: a helper no test calls has to stop it (#759).
    guards.append("test_ci_clippy")
    # So is the mirror's: one rule read by the sync's greps and by check_public_leaks.py, and the pair has to
    # be watched parting (issue #236).
    guards.append("test_public_leaks_agree")
    # And the pictures' two doors: the guard and the sync that asks it (issue #539).
    guards.append("test_public_pictures")
    # And the words on those pictures (issue #657).
    guards.append("test_public_picture_text")
    # And the board's number and README's install step (issues #658, #709): words and a rule no check_*.py watches.
    guards.extend(["test_release_ship_scout", "test_readme_deployment_rule", "test_public_mirror_files"])
    # And the sync itself, on made-up trees: what goes out, what it runs there, what it refuses (issue #711). And the commits it sends (#791).
    guards.extend(["test_public_copy_guards", "test_public_records"])
    # And the /quants snapshot (#312): it is the only place that sees the size order of the legend, so
    # its pin must be watched going red, or the order is a promise nobody checks.
    guards.append("test_js_quants_page")
    guards.extend(["test_js_machine_edge_tabs", "test_machine_page_fit_css"])
    # The group list, parts and menus carry the visible contract of switching and transfer (#457).
    guards.extend(["test_js_on_demand_list", "test_js_on_demand", "test_js_ui_parts", "test_js_ui_menus", "test_js_polling"])
    # The rows of the same drawer say their state without a word at the right (#737).
    guards.append("test_js_builds_rows")
    # And who ran on a card for a day, the time nobody can speak of apart from the time when nobody ran (#737).
    guards.append("test_js_run_strip")
    # A message to a stopped model of a group, from its field to its end (#746).
    guards.extend(["test_js_on_demand_talk", "test_js_cell_message", "test_js_page_chat"])
    # The Power step of a saved build in each of its states, and the log on its second tab (#676).
    guards.extend(["test_js_power_step", "test_js_cell_log"])
    # What a person opens has its whole path in the page's window; a build with no limit is not said to run under one (#676).
    guards.extend(["test_js_machine_build", "test_js_machine_head", "test_js_machine_models", "test_js_main", "test_js_cell_memory"])
    guards.extend(["test_js_question_keys", "test_js_launch_path", "test_js_launch_safety"])
    # What a step of a tour holds in its ring, and where its card stands (#669).
    guards.extend(["test_js_onboarding", "test_js_onboarding_tours"])

    unlisted = sorted(set(guards) - set(BREAKAGES))
    if unlisted:
        print(f"guard self-test: FAILED — no breakage defined for {unlisted}\n"
              f"  a guard with no negative test is a guard nobody has seen fail.",
              file=sys.stderr)
        return 1
    unknown = sorted(set(only) - set(guards))
    if unknown:
        print(f"guard self-test: FAILED — --only names no guard: {unknown}", file=sys.stderr)
        return 1
    # A breakage that asks one module by its name is red for its own reason only while the sweep holds that module. One that is gone, or that
    # the sweep was narrowed past, is said here, by name.
    missed = sorted({args[1] for args, *_ in BREAKAGES["test_js_boot"] if args} - set(swept()))
    if missed:
        print(f"guard self-test: FAILED — the sweep of test_js_boot does not hold the modules its breakages name: {missed}", file=sys.stderr)
        return 1
    unheard = sorted(Jobs.HEAVY - set(guards))
    if unheard:
        print(f"guard self-test: FAILED — Jobs.HEAVY names no guard: {unheard}", file=sys.stderr)
        return 1
    programs = {Path(path).stem for path in ProgramScripts().paths}
    if only:
        guards = [guard for guard in guards if guard in only]
    return SelfTest(guards, only, programs, options.jobs).run()


if __name__ == "__main__":
    sys.exit(main())
