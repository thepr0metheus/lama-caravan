#!/usr/bin/env python3
"""Every `data-t` value the UI can emit — the list docs/testability.md publishes.

WHY THIS IS NOT A GREP. Most hooks are literals in the markup and a grep finds
them. Some are composed at runtime and a grep finds NOTHING:

    trigger.dataset.t = `${selectEl.dataset.t}-picker`   → cell-remote-model-picker
    `data-t="${tHook}"`                                  → cell-remote-compute
    mbadge(type, text, title, "cell-source-stale")       → cell-source-stale

Counting only the literals undercounts by eleven, and a reader who greps, gets a
smaller number than the doc, and concludes the doc has drifted will "fix" it in
the wrong direction. So the composed names are declared here, next to the rule
that composes them, and the doc's list is written by this script.

    python3 scripts/testability_names.py            # the list
    python3 scripts/testability_names.py --check    # non-zero if the doc disagrees
    python3 scripts/testability_names.py --write    # writes the doc's list from the source

THE LIST HOLDS NO COUNT (issue #369). Its header used to say how many names there
are, and every branch that added one had to guess the count main would have after
it: on 2026-12-01 that number reddened three merge requests and set two of them in
conflict. A count beside a list compared name by name both ways guards nothing the
names do not; so `--check` says the count in the log and the doc does not keep it.
One name stands to a line, so two branches that add names in different places of the
list merge by themselves; two that add at the same place conflict, and `--write`
settles that from the source.
"""
import os
import re
import subprocess
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
SCAN = ("static", "rust/crates/admin/src/web")

# Hooks assembled at runtime, with the site that assembles each. Add here when
# you add one — the guard below is what will otherwise catch you.
COMPOSED = {
    "hf-shelf-copy": "model-places.js: ShelfWords.chipHtml() with the repository row's hook",
    "models-shelf-copy": "model-places.js: ShelfWords.chipHtml() with the model row's default hook",
    # static/js/launch-settings-step.js — the «Settings» step of a new build (issue #752): LaunchSettingsStep.HOOKS
    "machine-build-alias": "launch-settings-step.js: LaunchSettingsStep.HOOKS.row, data-t-id <alias ID> (a setting's row; state refused|changed|set|caravan|empty: whose value it is)",
    "machine-build-group": "launch-settings-step.js: LaunchSettingsStep.HOOKS.group, data-t-id main|edit|set|caravan|<group id>|off|lost|unplaced (a group of the table)",
    "machine-build-setting": "launch-settings-step.js: LaunchSettingsStep.HOOKS.control, data-t-id <alias ID> (the box of a setting)",
    "machine-build-missed": "launch-settings-step.js: LaunchSettingsStep.HOOKS.missed, data-t-id lost|unplaced (a value of the set the launch does not take, a flag of the maker no setting takes)",
    "machine-build-settings-tab": "launch-settings-step.js: LaunchSettingsStep.HOOKS.tab, data-t-id set|all (what the launch starts with, or every setting of the engine ID; aria-pressed)",
    "machine-build-query": "launch-settings-step.js: LaunchSettingsStep.HOOKS.query (the search)",
    "machine-build-star": "launch-settings-step.js: LaunchSettingsStep.HOOKS.star, data-t-id <alias ID>",
    "machine-build-command": "launch-settings-step.js: LaunchSettingsStep.HOOKS.line (the launch command, each word by its source; state none|asking|ready|refused|unavailable)",
    "machine-build-flags": "launch-settings-step.js: LaunchSettingsStep.HOOKS.flags (under the command: the flags the machine's engine does not know)",
    "machine-build-not-sent": "launch-settings-step.js: LaunchSettingsStep.HOOKS.unsent (under the command: a role or an advice of the model's pick no setting takes)",
    # static/js/launch-engine-stage.js — the «Engine ID» step of the launch block (#748)
    "machine-build-engine-hint": "launch-engine-stage.js: EngineStage.linePart, said(hook, …) — how to choose, or that the blocks are not read",
    "machine-build-engine-menu": "launch-engine-stage.js: BuildIdGrid.menuHtml(…, {hook}) — the «⋯» of the engine picked, over the tiles",
    "engine-tile-menu": "build-id-grid.js: BuildIdGrid.menuHtml(…, {hook}) — the «⋯» of an engine's tile",
    "launch-set-editor": "launch-set-editor.js: native dialog owned by the shared editor",
    "param-group-editor": "param-group-editor.js: native dialog owned by the group editor",
    # static/js/alias-values-pane.js — the rows of the notes of values (#692): AliasValuesPane.HOOKS, by the row's field or act
    "alias-note-choice": "alias-values-pane.js: AliasValuesPane.HOOKS — a variant's word (list, tab of an engine ID)",
    "alias-note-choice-note": "alias-values-pane.js: AliasValuesPane.HOOKS — the comment of a variant",
    "alias-note-hint": "alias-values-pane.js: AliasValuesPane.HOOKS — a hint's value (number, file, text)",
    "alias-note-hint-note": "alias-values-pane.js: AliasValuesPane.HOOKS — the comment of a hint",
    "alias-note-switch": "alias-values-pane.js: AliasValuesPane.HOOKS — the comment of a switch's value (on, off)",
    "alias-note-choice-add": "alias-values-pane.js: AliasValuesPane.HOOKS — «Add a row» of the variants",
    "alias-note-choice-remove": "alias-values-pane.js: AliasValuesPane.HOOKS — the remove of a variant row",
    "alias-note-hint-add": "alias-values-pane.js: AliasValuesPane.HOOKS — «Add a row» of the hints",
    "alias-note-hint-remove": "alias-values-pane.js: AliasValuesPane.HOOKS — the remove of a hint row",
    # static/js/alias-window.js — the windows of /params and /engines: `data-t="${hook}"` and `data-t="${hook}-close"` of AliasWindow.open
    "alias-role-window": "alias-window.js: AliasWindow.open({hook}) — the window «Pass the role on» (#649)",
    "alias-role-window-close": "alias-window.js: AliasWindow.open({hook}) — its ✕",
    "alias-engine-window": "alias-window.js: AliasWindow.open({hook}) — the window behind «＋» of the engine tabs (#649)",
    "alias-engine-window-close": "alias-window.js: AliasWindow.open({hook}) — its ✕",
    "engine-id-new": "alias-window.js: AliasWindow.open({hook}) — the window «＋ Engine ID» of the block «Engine IDs» (#649)",
    "engine-id-new-close": "alias-window.js: AliasWindow.open({hook}) — its ✕",
    "engine-id-reassign": "alias-window.js: AliasWindow.open({hook}) — the window «Reassign…» of an engine ID (#649)",
    "engine-id-reassign-close": "alias-window.js: AliasWindow.open({hook}) — its ✕",
    "engine-id-name": "alias-window.js: AliasWindow.open({hook}) — the window «Name…» of an engine ID (#649)",
    "engine-id-name-close": "alias-window.js: AliasWindow.open({hook}) — its ✕",
    "engine-id-delete": "alias-window.js: AliasWindow.open({hook}) — the question of «Delete» for an engine ID no assembly takes (#649)",
    "engine-id-delete-close": "alias-window.js: AliasWindow.open({hook}) — its ✕",
    "engine-id-delete-held": "alias-window.js: AliasWindow.open({hook}) — the refusal that names the assemblies an engine ID holds (#649)",
    "engine-id-delete-held-close": "alias-window.js: AliasWindow.open({hook}) — its ✕",
    "engine-id-launch": "alias-window.js: AliasWindow.open({hook}) — the window «Launch…» of a custom-launch engine ID (#719)",
    "engine-id-launch-close": "alias-window.js: AliasWindow.open({hook}) — its ✕",
    "engine-move": "alias-window.js: AliasWindow.open({hook}) — the window «Move the assemblies of …» of the strip over the engine IDs (#760)",
    "engine-move-close": "alias-window.js: AliasWindow.open({hook}) — its ✕",
    "engine-remove": "alias-window.js: AliasWindow.open({hook}) — the window «Delete old versions of …» of the same strip (#760)",
    "engine-remove-close": "alias-window.js: AliasWindow.open({hook}) — its ✕",
    "engine-edit": "alias-window.js: AliasWindow.open({hook}) — the window «Edit…» of an engine's opened row (#760)",
    "engine-edit-close": "alias-window.js: AliasWindow.open({hook}) — its ✕",
    "engine-version-window": "alias-window.js: AliasWindow.open({hook}) — the window «Delete the version…» of an engine's opened row (#760)",
    "engine-version-close": "alias-window.js: AliasWindow.open({hook}) — its ✕",
    "engine-install": "alias-window.js: AliasWindow.open({hook}) — the words for the agent that installs an engine (#714)",
    "engine-install-close": "alias-window.js: AliasWindow.open({hook}) — its ✕",
    "engine-offers": "alias-window.js: AliasWindow.open({hook}) — the commands an agent proposed for an engine ID (#714)",
    "engine-offers-close": "alias-window.js: AliasWindow.open({hook}) — its ✕",
    "engine-tip": "engine-tip.js: EngineTip.show() sets it on the element it makes, data-t-id the engine — the note under the mouse (#760)",
    "engine-ids-offers": "engine-ids-view.js: EngineIdsView.HOOKS — «Take the commands» of a row (#714)",
    "engine-ids-name": "engine-ids-view.js: EngineIdsView.HOOKS — «Name…» of a row",
    "engine-ids-reassign": "engine-ids-view.js: EngineIdsView.HOOKS — «Reassign…» of a row",
    "engine-ids-delete": "engine-ids-view.js: EngineIdsView.HOOKS — «Delete» of a row",
    # static/js/alias-editor.js — the fields of the editor, `data-t="alias-number-${key}"` and `data-t="alias-command-${key}"`
    "alias-number-min": "alias-editor.js: AliasEditor.templateHtml() — the lower bound of a number",
    "alias-number-max": "alias-editor.js: AliasEditor.templateHtml() — the upper bound of a number",
    "alias-number-unit": "alias-editor.js: AliasEditor.templateHtml() — the unit of a number",
    "alias-command-line": "alias-editor.js: AliasEditor.panelHtml() — the command's line",
    "alias-command-on": "alias-editor.js: AliasEditor.panelHtml() — the command of a switch when on",
    "alias-command-off": "alias-editor.js: AliasEditor.panelHtml() — the command of a switch when off",

    # static/js/model-disk.js — the machine page's model disk (2026-11-03): a row's and a button's data-t handed to the part by name
    "node-cache-dir-remove": "model-disk.js: removeButton(\"node-cache-dir-remove\", …)",
    "node-cache-work": "model-disk.js: row({ testName: \"node-cache-work\" })",
    "node-cache-work-set": "model-disk.js: button(…, \"node-cache-work-set\", …)",
    "node-cache-work-remove": "model-disk.js: removeButton(\"node-cache-work-remove\", …)",
    # static/js/form.js — the visible widget above a hidden native <select>
    "cell-remote-model-picker": "form.js: `${selectEl.dataset.t}-picker`",
    "cell-remote-vllm-model-picker": "form.js: `${selectEl.dataset.t}-picker`",
    "cell-remote-whisper-model-picker": "form.js: `${selectEl.dataset.t}-picker`",
    "cell-remote-moonshine-model-picker": "form.js: `${selectEl.dataset.t}-picker`",
    # static/js/llama-edit.js — one per runner, carrying data-t-id
    "cell-remote-runner-tab": "llama-edit.js: data-t on each runner tab",
    # static/js/memory.js — the CPU/GPU/auto tiles, data-t-id cpu|gpu|auto
    "cell-remote-compute": "memory.js: tHook",
    # static/js/usage-stats.js — a pool step's two level handles on a limit bar: data-t="pool-${level}"
    "pool-switch": "usage-stats.js: subscriptionLimitRowHtml, handle(level)",
    "pool-stop": "usage-stats.js: subscriptionLimitRowHtml, handle(level)",
    # static/js/card-rows.js — a folded card's control: 📌 keeps it open, ▴ folds it back
    "fold-pin": "card-rows.js: FoldSlot.control() by mode",
    "fold-unpin": "card-rows.js: FoldSlot.control() by mode",
    # static/js/cell-memory.js — the two badges of the memory a cell holds, data-t="${CellMemory.HOOKS[which]}" (ram | gpu), data-t-state held|expected|none|unknown|idle
    "cell-ram": "cell-memory.js: CellMemory.badge",
    "cell-gpu": "cell-memory.js: CellMemory.badge",
    "cell-mem-limit": "cell-memory.js: CellMemory.scopeChip (the hook in CellMemory.SCOPE_HOOK, #183)",
    # static/js/pool-parts.js — the input dot of a card, the handle of a cable pulled from the right: data-t="${hook}" of PoolParts.PULL
    "pb-pull-model": "pool-parts.js: PoolParts.pullHtml",
    # static/js/reader-block.js — the reader block on Routing's Pools column (2026-11-06): the section and its one row for
    # the whole board. Its data-t-state is the word the rule answered (rust/crates/rules/src/media_reader.rs,
    # `Reader::word()`), held to the arms by scripts/check_media_reader_board.py, and the block's own state is `named` or
    # `quiet` — a fact about the name, not about the pools. The row names itself by `data-t-id`: it is the board's row, so
    # it has no pool's id to name itself by.
    "pb-reader-block": "reader-block.js: ReaderBlock.HOOKS.block",
    "pb-reader": "reader-block.js: ReaderBlock.HOOKS.row, data-t-id reader",
    # The bypass switch in the block's head and the line under the row that names what each state does to a picture
    # (issue #283, variant B): the switch is the board's fact (`top.reader.bypass`), the line is a language's words.
    "pb-reader-bypass": "reader-block.js: ReaderBlock.HOOKS.bypass, the switch's data-pb-bypass",
    "pb-reader-note": "reader-block.js: ReaderBlock.HOOKS.note",
    # static/js/card-rows.js — a cell line's switch: its hook says what flipping it does
    "cell-row-start": "card-rows.js: CellRow.lead() by the switch's state",
    "cell-row-stop": "card-rows.js: CellRow.lead() by the switch's state",
    # static/js/split-mode.js — split across cards, data-t-id layer|row|tensor; under it the chosen mode's three lines
    # (data-t-id = the mode) and the fold that compares all three: SplitMode.HOOKS
    "cell-remote-split": "memory.js: SplitMode.html(hook)",
    "cell-remote-split-about": "split-mode.js: SplitMode.HOOKS.about",
    "cell-remote-split-compare": "split-mode.js: SplitMode.HOOKS.compare",
    # static/js/machine-head.js — the parts of the side column of a machine's page (1.3.636): MachineSide.HOOKS.
    # The engines and the incidents moved to /engines (the owner, 2026-11-17): the incidents' hooks are literals there
    # (engines-incidents.js `engines-incidents*`), so nothing is composed for them.
    "machine-side-disk": "machine-head.js: MachineSide.HOOKS.disk",
    "machine-side-activity": "machine-head.js: MachineSide.HOOKS.activity",
    # static/js/header-machines.js — a machine's row in each of the bar's two lists (issue #117): MachineList.KINDS[kind].row, data-t-id the machine
    "header-machine": "header-machines.js: MachineList.KINDS.pages.row (a machine's page)",
    "header-hardware-machine": "header-machines.js: MachineList.KINDS.hardware.row (a machine's hardware map)",
    "cell-settings-star": "cell-settings.js: CellSettings.HOOKS.star",
    "cell-settings-draft": "cell-settings.js: CellSettings.HOOKS.draft — the note of a build still on its fields (#651 step 5)",
    "models-job-filter": "model-facts.js: ModelFacts.HOOKS.job",
    "models-window-filter": "model-facts.js: ModelFacts.HOOKS.window",
    "models-row-jobs": "model-facts.js: ModelFacts.HOOKS.jobs",
    "models-row-window": "model-facts.js: ModelFacts.HOOKS.ctx",
    # static/js/placement.js — where the model lives (it replaced the auto/all/manual tiles and their slider): PlacementPanel.HOOKS.
    # data-t-id = a card's index (card, limit, all, none) or cards|ram (kv); data-t-state on the panel fitted|held|tensor|unknown,
    # on the verdict fits|spill|kvRam|ramShort|over|unknown, on the held note off|layers|split|moe
    "cell-remote-placement": "placement.js: PlacementPanel.HOOKS.panel",
    "cell-remote-placement-card": "placement.js: PlacementPanel.HOOKS.card",
    "cell-remote-placement-limit": "placement.js: PlacementPanel.HOOKS.limit",
    "cell-remote-placement-all": "placement.js: PlacementPanel.HOOKS.all",
    "cell-remote-placement-none": "placement.js: PlacementPanel.HOOKS.none",
    "cell-remote-placement-ram": "placement.js: PlacementPanel.HOOKS.ram",
    "cell-remote-placement-kv": "placement.js: PlacementPanel.HOOKS.kv",
    "cell-remote-placement-verdict": "placement.js: PlacementPanel.HOOKS.verdict",
    "cell-remote-placement-held": "placement.js: PlacementPanel.HOOKS.held",
    "cell-remote-placement-fit": "placement.js: PlacementPanel.HOOKS.fit",
    "cell-remote-placement-threads": "placement.js: PlacementPanel.HOOKS.threads (the RAM lane's «Use N»)",
    # static/js/cell-details.js: the panels of a saved assembly the launch block's stage draws a node at a time, and the ⋯ of its path, keyed
    # by cell id. The window they stood in and its strip of tabs are gone (issue #104, stage 2): there is no cell-details nor cell-details-tab.
    **{f"cell-details-{part}": f"cell-details.js: CellDetails.HOOKS.{part}"
       for part in ("panel", "more", "menu", "item", "button")},
    # The selected model's one pair of jump links (issues #18/#32), drawn by jumps() as data-t="${hook}" in both states (issue #41).
    "machine-model-jump-models": "launch-workspace.js: jumps(), data-t=\"${hook}\" — the 📦 link to /models",
    "machine-model-jump-hf": "launch-workspace.js: jumps(), data-t=\"${hook}\" — the 🤗 link to /hf",

    # static/js/cell-log.js — the server's own log in a cell window's Log tab (1.3.623): CellLog.HOOKS, data-t-id = the cell's
    # key; the section's data-t-state idle|loading|ok|error.
    "cell-log": "cell-log.js: CellLog.HOOKS.view (the section)",
    "cell-log-show": "cell-log.js: CellLog.HOOKS.show (read the log, or read it again after a refusal)",
    "cell-log-refresh": "cell-log.js: CellLog.HOOKS.refresh (read the chosen run again)",
    "cell-log-run": "cell-log.js: CellLog.HOOKS.run (the choice of a run)",
    "cell-log-lines": "cell-log.js: CellLog.HOOKS.lines (the lines)",
    # static/js/cell-chat.js — the text chat of a chat cell in its window's Talk tab (1.3.624): CellChat.HOOKS, data-t-id = the
    # cell's key; the section's data-t-state idle|waiting|busy|off, a message's user|answer|error.
    "cell-chat": "cell-chat.js: CellChat.HOOKS.view (the section)",
    "cell-chat-draft": "cell-chat.js: CellChat.HOOKS.draft (the message box)",
    "cell-chat-send": "cell-chat.js: CellChat.HOOKS.send",
    "cell-chat-clear": "cell-chat.js: CellChat.HOOKS.clear",
    "cell-chat-turn": "cell-chat.js: CellChat.HOOKS.turn (a message)",
    "cell-chat-attach": "cell-chat.js: CellChat.HOOKS.attach (what is pasted into the draft, not yet sent; issue #42)",
    "cell-chat-attach-remove": "cell-chat.js: CellChat.HOOKS.attachRemove (take one attachment back out of the draft)",
    "cell-chat-facts": "cell-chat.js: CellChat.HOOKS.facts (what the model takes in and gives out; issue #179)",
    "cell-chat-attach-pick": "cell-chat.js: CellChat.HOOKS.attachPick (the file picker beside the message box; issue #179)",
    "cell-chat-wait": "cell-chat.js: CellChat.HOOKS.wait (a message that waits its turn in its group's queue, state queue|loading; issue #746)",
    "cell-chat-cancel": "cell-chat.js: CellChat.HOOKS.cancel (takes that message out of the queue; issue #746)",
    "cell-chat-refused": "cell-chat.js: CellChat.HOOKS.ended (why a message came back into the field, state = the code of its end; issue #746)",
    "cell-chat-status": "cell-chat-page.js: CellChatPage.bind (the one line of the page read aloud: a message waits, its model comes, how it ended; issue #746)",
    # static/js/cell-settings.js — a llama.cpp cell's settings said by meaning in its window or block (issue #197): CellSettings.HOOKS,
    # data-t-id = the cell's key, a meaning adds ":<meaning id>", a star adds ":<FIELD>"; the editor's data-t-state idle|open,
    # a meaning's set|changed, the fields' button and its host idle|open, the foot's dirty|busy.
    "cell-settings": "cell-settings.js: CellSettings.HOOKS.view (the Settings step of a saved assembly; state open|idle)",
    "cell-settings-open": "cell-settings.js: CellSettings.HOOKS.open (fill the form for this cell here)",
    "cell-settings-query": "cell-settings.js: CellSettings.HOOKS.query (the search)",
    "cell-settings-tab": "cell-settings.js: CellSettings.HOOKS.tab, data-t-id key:set|all (those set, or every setting of the engine ID; aria-pressed)",
    "cell-settings-shut": "cell-settings.js: CellSettings.HOOKS.shut (why nothing may be changed now; state — the key of the words said)",
    "cell-settings-details": "cell-settings.js: CellSettings.HOOKS.details (the details of the build; state folded|open)",
    "cell-settings-code": "cell-settings.js: CellSettings.HOOKS.code (what the model's own code asks of the build; state needs|unknown|trusted)",
    "cell-settings-trust": "cell-settings.js: CellSettings.HOOKS.trust (trust the model's code: an edit, saved by Apply)",
    "cell-settings-alias": "cell-settings.js: CellSettings.HOOKS.alias, data-t-id key:<alias ID> (one alias's value row; state set|changed|empty|refused|unheld — #650)",
    "cell-settings-group": "cell-settings.js: CellSettings.HOOKS.group, data-t-id key:<group id> (a group of the /params page)",
    "cell-settings-advice": "cell-settings.js: CellSettings.HOOKS.advice, data-t-id key:<alias ID> (take the model's advice as the value)",
    "cell-settings-unplaced": "cell-settings.js: CellSettings.HOOKS.unplaced (an advice of the model no alias writes, named)",
    "cell-settings-engine-id": "cell-settings.js: CellSettings.HOOKS.engineId (the engine ID the build is on; state closed|open)",
    "cell-settings-pick": "cell-settings.js: CellSettings.HOOKS.pick, data-t-id key:<number> (an engine ID in the picker; state current|offered|refused)",
    "cell-settings-trial": "cell-settings.js: CellSettings.HOOKS.trial (what taking another engine ID changes, said before it is taken; state values|fields|unknown — what the controller says a save on it keeps the line on, #650)",
    "cell-settings-take": "cell-settings.js: CellSettings.HOOKS.take, data-t-id key:<number> (take the tried engine ID)",
    "cell-settings-line": "cell-settings.js: CellSettings.HOOKS.line (the build's line, each word by its source; state asking|ready|none|refused|unavailable)",
    "cell-settings-fields": "cell-settings.js: CellSettings.HOOKS.fields (the second half — the one editor of the service and build fields: come to this tab, or go home)",
    "cell-settings-fields-host": "cell-settings.js: CellSettings.HOOKS.fieldsHost (the host holding the engine editor; state idle|open)",
    "cell-settings-add": "cell-settings.js: CellSettings.HOOKS.add (add an alias: the way to the /params page; admin)",
    "cell-settings-save-set": "cell-settings.js: CellSettings.HOOKS.saveSet (keep these values as a saved set; admin)",
    "cell-settings-provenance": "cell-settings.js: CellSettings.HOOKS.provenance (the line about the set the cell was launched from; state absent|named, a mark whose set is gone draws no line — issue #205)",
    "cell-window-dirty": "settings-bar.js: SettingsBar.HOOKS.dirty (the foot: what is not applied)",
    "cell-window-apply": "settings-bar.js: SettingsBar.HOOKS.apply",
    "cell-window-discard": "settings-bar.js: SettingsBar.HOOKS.discard",
    "cell-window-saved": "settings-bar.js: SettingsBar.HOOKS.saved (the foot: what was saved and waits for a restart; state = the key of its words)",
    # static/js/cell-chips.js — passed to mbadge() as its testId argument
    "cell-source-stale": "cell-chips.js: mbadge(..., 'cell-source-stale')",
    "cell-crashed": "cell-chips.js: mbadge(..., 'cell-crashed')",
    "cell-model-stale": "cell-chips.js: mbadge(..., 'cell-model-stale')",
    "cell-model-disk-newer": "cell-chips.js: mbadge(..., 'cell-model-disk-newer')",
    "cell-model-in-library": "cell-chips.js: mbadge(..., 'cell-model-in-library')",
    # static/js/form.js — ⇪ on a file's row in the model picker: the card
    # names the file's ROLE, and which file exactly has diverged is only
    # visible here.
    "model-file-stale": "form.js: mbadge(..., 'model-file-stale') on the picker row",
    # static/js/form.js — 📚 on the row of a file only a library holds
    "model-in-library": "form.js: mbadge(..., 'model-in-library') on the picker row",
    # static/js/model-moves.js — the short list of libraries a ⇢ opens, set
    # through dataset.t on the element it builds
    "models-move-menu": "model-moves.js: showMenu sets menu.dataset.t",
    # static/js/hf-dialog.js — the /hf page's own window, set through
    # setAttribute on the overlay it builds
    "hf-confirm": "hf-dialog.js: HfDialog.confirm sets data-t on the overlay",
    # static/js/form.js — one per config tab, set on the constructed button
    "cell-config-tab": "form.js: renderFields sets data-t on each tab button",
    "cell-remote-translate-model": "index.html: NLLB model field (remote form)",
    "cell-remote-translate-src": "index.html: NLLB source language (remote form)",
    "cell-remote-translate-tgt": "index.html: NLLB target language (remote form)",
    "cell-remote-seamless-lang": "index.html: seamless target-language select (remote form)",
    # What the model DOES — one per job, on the picker row and on the cell card.
    # The suffix is the job id from contract/model_jobs.json, so the two
    # surfaces are found by the same five names.
    "model-job-llm": "form.js: jobChips() on the picker row",
    "model-job-asr": "form.js: jobChips() on the picker row",
    "model-job-embed": "form.js: jobChips() on the picker row",
    "model-job-tts": "form.js: jobChips() on the picker row",
    "model-job-translate": "form.js: jobChips() on the picker row",
    "model-job-speech-translate": "form.js: jobChips() on the picker row",
    "model-job-voice-chat": "form.js: jobChips() on the picker row",
    "model-job-robot-policy": "form.js: jobChips() on the picker row",
    "cell-job-llm": "cell-chips.js: CellChips.jobs() on the cell card",
    "cell-job-asr": "cell-chips.js: CellChips.jobs() on the cell card",
    "cell-job-embed": "cell-chips.js: CellChips.jobs() on the cell card",
    "cell-job-tts": "cell-chips.js: CellChips.jobs() on the cell card",
    "cell-job-translate": "cell-chips.js: CellChips.jobs() on the cell card",
    "cell-job-speech-translate": "cell-chips.js: CellChips.jobs() on the cell card",
    "cell-job-voice-chat": "cell-chips.js: CellChips.jobs() on the cell card",
    "cell-job-robot-policy": "cell-chips.js: CellChips.jobs() on the cell card",
    "cell-config-search": "config-locator.js: the settings search input above the tabs",
    # The switch on an engine's strip starts or stops its server — one of the two.
    "node-engine-start": "topology-nodes.js: engineLeverHtml() on an engine's strip",
    "node-engine-stop": "topology-nodes.js: engineLeverHtml() on an engine's strip",
    "cell-config-search-results": "config-locator.js: the search suggestion list",
    # The caravan's strip over the chips is an EngineStrip with its own hook.
    "node-caravan": "topology-nodes.js: nodeCaravanGroupHtml() passes EngineStrip its hook",
    # Routing's "＋ row" that starts a new cable from any point of it: one helper draws it in the strip below the board
    # (1.3.533) and on the card of a pool that has no row yet.
    "pb-add-row": "pool-parts.js: PoolParts.newOutHtml() in a pool's strip, and on a pool with no row",
    # «Switch on» of an on-demand group: one button on two places of Routing, named by the place (issue #754).
    "pb-dock-switch": "model-panel.js: GroupSwitches.buttonHtml(…, {hook}) beside a model's phrase in the panel under Routing",
    # A cell's context — the window set and the most its model was trained for — is one chip with two places (1.3.648).
    "cell-row-ctx": "card-rows.js: CellContext.html() on a cell's line, its default name",
    "machine-model-ctx": "machine-models.js: launchHtml() names CellContext's chip on a saved launch",
    # The engine IDs a model is marked for, with the way to change them (issue #720): one helper draws the box on three pages, its hook
    # handed in by the page — ModelFits.editHtml(…, {hook}), data-t-id = the model's folder.
    "models-fits": "models-page.js: ModelFits.editHtml(…, {hook: \"models-fits\"}) — the opened model's foot on /models",
    "hf-fits": "hf-repo-view.js: ModelFits.editHtml(…, {hook: \"hf-fits\"}) — the repository's head on /hf",
    "machine-model-fits": "machine-models.js: ModelFits.editHtml(…, {hook: \"machine-model-fits\"}) — the column of the machine's Models list",
}

LITERAL = re.compile(r'data-t="([a-z][a-z0-9-]*)"')


def names():
    out = subprocess.run(
        ["grep", "-rhoE", r'data-t="[a-z][a-z0-9-]*"', *SCAN],
        cwd=ROOT, capture_output=True, text=True).stdout
    return sorted(set(LITERAL.findall(out)) | set(COMPOSED))


def unbacked_composed():
    """Composed names that nothing in the source can produce any more.

    COMPOSED is declared by hand, so it can outlive the code it describes:
    delete the line that builds a hook and this list still claims it, the doc
    still publishes it, and --check still passes — the doc is generated FROM
    this file, so it cannot notice. A suite then locates a name the page never
    emits and reads the empty result as a broken application. Reported from
    outside, exactly that way, on follow-up 5.

    A name is backed either by its literal appearing in the source
    (`const tHook = "cell-remote-compute"`) or by being the
    ONE derivation the code actually performs: `${selectEl.dataset.t}-picker`,
    over a base that is itself a literal hook.

    Only that suffix, deliberately. Accepting any `<literal>-<word>` would let
    `models-tree-toggle` pass on the strength of `models-tree` — which is the
    precise name that was reported as declared-but-absent, so a rule that waves
    it through is a rule that does nothing.
    """
    blob = subprocess.run(["grep", "-rhoE", r'"[a-z][a-z0-9-]*"', *SCAN],
                          cwd=ROOT, capture_output=True, text=True).stdout
    literals = set(re.findall(r'"([a-z][a-z0-9-]*)"', blob))
    bad = []
    for name in sorted(COMPOSED):
        if name in literals:
            continue
        if name.endswith("-picker") and name[:-len("-picker")] in literals:
            continue
        bad.append(name)
    return bad


class NamesDoc:
    """The list docs/testability.md publishes, between its own header and the first words after it: read and written from the
    source by one rule, so the doc is never typed by hand. A class: the shape of the block (its header, its groups, its end) is
    one fact that reading and writing share."""

    PATH = os.path.join(ROOT, "docs", "testability.md")
    HEAD = "Generated from the source, not from memory"
    END = "Repeated elements carry"
    # A group is the name's first word; these prefixes are one word of the page's own.
    TWO_WORD = ("on-demand",)

    def __init__(self, text):
        self.text = text

    @classmethod
    def read(cls):
        with open(cls.PATH, encoding="utf-8") as fh:
            return cls(fh.read())

    def block(self):
        """The list as it stands in the doc; None where its header or its end is gone."""
        start, end = self.text.find(self.HEAD), self.text.find(self.END)
        return None if start < 0 or end < start else self.text[start:end]

    def listed(self):
        return set(re.findall(r"`([a-z][a-z0-9-]*)`", self.block() or ""))

    @classmethod
    def group_of(cls, name):
        return next((word for word in cls.TWO_WORD if name.startswith(word + "-")), name.split("-")[0])

    @classmethod
    def render(cls, all_names):
        groups = {}
        for name in sorted(all_names):
            groups.setdefault(cls.group_of(name), []).append(name)
        lines = [f"{cls.HEAD}: the list keeps no count (#369), `--check` says it in its log.",
                 "Write it with `python3 scripts/testability_names.py --write`; `--check` fails when this list and the",
                 "source disagree. One name to a line, so two branches that add names in different places merge by",
                 "themselves.", ""]
        for group in sorted(groups):
            lines.append(f"**{group}**")
            lines.extend(f"- `{name}`" for name in groups[group])
            lines.append("")
        return "\n".join(lines) + "\n"

    MARKER = re.compile(r"^(<{7} |={7}$|>{7} )", re.M)

    def written(self, all_names):
        """The doc with its list written from `all_names`; the words around it as they were. A conflict inside the list goes with the list;
        one that stands outside it (the header itself, the words after it) is not this command's to settle, and it says so instead of
        writing a doc that still holds a marker."""
        block = self.block()
        if block is None:
            raise SystemExit("testability.md: the generated-names header or the words after it are gone")
        written = self.text.replace(block, self.render(all_names), 1)
        left = self.MARKER.search(written)
        if left:
            line = written.count("\n", 0, left.start()) + 1
            raise SystemExit(f"testability.md: a conflict marker stands outside the list, line {line}: settle the words around the "
                             f"list by hand (or take one side of the doc), then run --write again")
        return written


def main():
    all_names = names()
    if "--write" in sys.argv:
        doc = NamesDoc.read()
        with open(NamesDoc.PATH, "w", encoding="utf-8") as fh:
            fh.write(doc.written(all_names))
        print(f"testability.md: the list written from the source, {len(all_names)} data-t values")
        return 0
    if "--check" not in sys.argv:
        for n in all_names:
            print(n)
        print(f"\n{len(all_names)} values "
              f"({len(all_names) - len(COMPOSED)} literal + {len(COMPOSED)} composed)",
              file=sys.stderr)
        return 0

    doc = NamesDoc.read()
    if doc.block() is None:
        print("testability.md: the generated-names header is missing", file=sys.stderr)
        return 1
    listed = doc.listed()
    problems = []
    for name in unbacked_composed():
        problems.append(f"COMPOSED declares {name}, but nothing in the source "
                        f"builds it — the doc would publish a hook the page never emits")
    for n in sorted(set(all_names) - listed):
        problems.append(f"in the source but not in the doc: {n}")
    for n in sorted(listed - set(all_names)):
        problems.append(f"in the doc but no longer in the source: {n}")
    for p in problems:
        print(f"testability.md: {p}", file=sys.stderr)
    if problems:
        print("\nwrite the list from the source: python3 scripts/testability_names.py --write", file=sys.stderr)
        return 1
    print(f"testability contract OK: {len(all_names)} data-t values, doc matches source")
    return 0


if __name__ == "__main__":
    sys.exit(main())
