# Parameters: one editable dictionary

**При первом запуске новой установки словарь алиасов пуст.** На странице `/params` уже есть 13 начальных групп.
Их можно переименовать и поменять местами. Готовые и созданные вручную алиасы хранятся в одном словаре.
Для создания и правки любого алиаса служит одна форма.

- Если словарь пуст, администратор может нажать «Взять готовые алиасы» на странице `/params`.
- При обновлении контроллер переносит старые записи словаря и привязки, если они есть.

The owner, 2026-11-12 (issue #15): «вот эти вот все параметры — они должны быть все кастомные, не должно быть отдельной
сущности "Your parameters"… через одну форму заведенные… и при установке новой лама караван чтобы у всех сразу хотя бы
такой набор уже был… чтобы агент быстро понимал "как это заполнять и как этим вообще работать"».

Алиас хранит команды в поле `commands`. Ключ каждой команды — идентификатор (ID) движка, например `E1`.
В [пакете движка](engine-packages.md) подстановка `{commands}` в строке запуска `[start]` задаёт место для команд алиасов.
Контроллер отклоняет старые пакеты с разделом `[meanings]`, потому что этот раздел исключили из формата пакета (#651).
Если пакет запускает свою команду без `{commands}`, укажите её поля и условия явно в `start.fields` и `start.switches`.

This page is the quick guide for an agent asked to fill parameters in. The launch machinery around sets is described
in `docs/launch-settings.md`; the endpoint list is in `docs/http-api.md`.

## New alias record and `/api/aliases` API (#648)

An alias stored in the new record format (`state/admin.json` under `paramEntries`) carries its single-language `name`, a mandatory
`comment` (`1–4000` characters, newlines allowed; no `help`, `helpKey`, or `helpField`), `group`, `place` within its group, `template`, and
`commands` keyed by engine ID (`E1`, `E2`, … from `engineIds`):

```json
{
  "id": "u-00000000-0000-4000-8000-000000000001",
  "name": "KV cache type",
  "comment": "Quantization of K and V cache tensors.",
  "group": "tabMemory",
  "place": 1,
  "role": "kv-cache",
  "template": { "type": "list" },
  "commands": {
    "E1": { "words": ["--cache-type-k", "{v}", "--cache-type-v", "{v}"], "choices": ["f16", "q8_0", "q4_0"] }
  }
}
```

- **Server-minted IDs**: `POST /api/aliases/put` without `id` mints `u-<uuid>` on the server and returns `{ok: true, id, alias, warnings, examples}`. Calling `put` with an unknown `id` returns 404 (`no alias <id>`).
- **Unique name**: `name` (`1–80` chars) is unique across Caravan; a duplicate is refused with 409 naming the holder's ID (`name "…" already belongs to alias <id>`).
- **System roles (`contract/alias_roles.json`, `rules::AliasRole`)**:
  - 35 fixed roles (`context`, `parallel`, `jinja`, `kv-cache`, `gpu-memory`, `cpu-offload`, `tensor-parallel`, `vram-reserve`, `expert-layers-in-ram`, `all-experts-in-ram`, `experts-in-ram-gib`, `lazy-mode`, `trust-model-code`, `loop`, `draft-language`, `target-language`, `cache-ram`, `batch`, `ubatch`, `swa-full`, `unified-cache`, `flash-attention`, `load-mode`, `draft-type`, `draft-layers`, `draft-device`, `draft-experts-in-ram`, `draft-kv-cache`, `primary-gpu`, `gpu-split-mode`, `gpu-split-proportions`, `kv-offload`, `threads`, `batch-threads`, `embedding-mode`) identify values Caravan's own rules read or write.
  - At most one alias holds each role, and one alias holds at most one role (`role`: `<role-id>` or `null`).
  - A role fixes the required template kind (`integer` flag on `number`), outer numeric bounds (an alias may narrow them, never widen them), and required `choices` for list roles Caravan writes itself (`on`/`off` on `lazy-mode`, `layer` on `gpu-split-mode`).
  - `POST /api/aliases/remove` refuses 409 for a role holder; `POST /api/aliases/put` can claim a free role (409 if occupied), while transferring or clearing (`to: null`) an existing holder's role runs through `POST /api/aliases/role/preview` and `POST /api/aliases/role` (`{role, to, moveValues}`, moving saved values across value-based assemblies and launch sets in one atomic write and refusing 409 if any assembly or set holds values on both aliases).
  - UI translations for role names and descriptions live under `aliasRoles.<id>.name` and `aliasRoles.<id>.does` in all six languages (`scripts/check_alias_roles.py`).
- **Templates**:
  - `number` (`{type: "number", integer: bool, min?, max?, unit?}`) — values stored as string words (`"0.70"` stays `"0.70"`), checked numeric, bounded, and integer-only when `integer: true`.
  - `boolean` (`{type: "boolean"}`) — `true` or `false`, command `{"on": [...], "off": [...]}` (`off` may be `[]`, neither contains `{v}`).
  - `file` (`{type: "file", extensions: [".gguf", ...]}`) — file path ending with one of `extensions`, command `{"words": [...]}` with optional `places` per engine ID.
  - `list` (`{type: "list"}`) — per-engine-ID choices inside command `{"words": [...], "choices": [...]}`.
  - `text` (`{type: "text"}`) — `1–160` non-control chars, command `{"words": [...]}`.
- **Notes on values (`valueNotes`, #692)**: an alias can say what each value is for. The field is a list of rows `{"value": "8192", "note": "enough for chat"}`, in the order written, at the alias, so one note serves every engine ID: the note of `layer` is the same on E2 and E3. A person writes it on `/params` (the rows of a list variant, the hints of a number, a file or a text, the two rows of a switch), and an agent writes it in the same draft (`aliases_preview`, `aliases_save`), under the same grants.
  - `number`, `file`, `text`: a row is a hint the build form offers. Its `value` goes through the check of the alias's own template, so `8192` must be an integer inside `min`–`max`, a path must end with one of `extensions`, a text must be `1–160` characters. A refused value is 400 with the key of the refusal (`trainMinimum`, `trainMaximum`, `bvNotInteger`, `bvNotNumber`, `bvFileExtension`, `bvTextLength`) beside the English `error`. A person may still type another value on the form.
  - `boolean`: the values are `on` and `off`, the two keys of its command. Anything else is 400 (`bvNotSwitch`).
  - `list`: the variants stay in `commands[E].choices` of each engine ID. A row names one by its word and keeps its note for all IDs. A variant that no engine ID names any more keeps its note: a save drops a note only when the draft leaves the row out, and the note is back when a variant of that word is added again.
  - A row has `1–80`-character values in a list, at most 64 rows, a value once, and a note of at most 400 characters (`\n` allowed, trimmed; empty or absent is no words). A row of a list or a switch with no words is not kept. An alias with no note has no `valueNotes` at all, so an alias nobody wrote a note for is stored exactly as before.
  - A page sends the whole list at every save, so the rows it does not show — the note of a list variant that no engine ID names now — stay. A draft without the field (an agent or a client that does not know it, or `null`) keeps the notes the alias has, and only an explicit `[]` clears them. A kept row must still pass the alias's bounds: a save that narrows them under a kept row is refused with the key of the bound, and a save that changes the kind of the value keeps nothing. Release 2.2.7 reads a stored alias that has the field (it takes the keys it knows and passes the rest), and its next save of that alias writes it without the field.
  - On the pages (step 3). `/params`: a list's variants are rows in the tab of the engine ID (the word, then the comment marked «shared»; `+` adds a row, a row the role needs shows a lock and cannot be renamed or removed); the hints of a number, a file or a text are a block above the tabs; a switch has its two constant rows. The page stops what the controller would refuse in English — a value written twice, a comment with no value, a comment over 400 characters, more than 64 rows, a control character — and says it in the screen's words before the write. The build window, tab «Settings»: a list, and a number, file or text with hints, draw a combobox (`static/js/value-combo.js`): the arrows, Enter, Escape and Tab work, the options are `role=option` in a `role=listbox`, and the comment of the value chosen stands under the field; a switch shows the comment of its value under its segments. A number, file or text may still be typed by hand. The notes of a variant no engine ID names are kept and sent whole, never shown.
- **One command rule (`AliasCommandRule`)**: `1–256` printable non-whitespace characters per word (quotes and braces allowed, such as `{"enable_thinking":true}`), first word starting with `-`, one or more `{v}` placeholders in the base words of non-boolean templates, per-engine reserved service flags refused, and a flag shared with another alias on the same engine ID reported as a warning (refused only when an assembly sets values on both aliases).
### Placement on the machine page

1. Open a saved assembly as an administrator. Only that assembly has blocks under the rack. The stripes under
   the device meters show the controller's estimate. The file total counts the model once, including its parts.
   The same companion path counts once. Cache is a separate cost. An unknown size has no segment.
2. Drag the model, a part or a companion onto a lane. If the command needs an explicit number, enter the value
   in its block first. For an SSD command use the cache shelf. Engram and the metadata file stay locked.
   A refusal names the reason. A shortage in GiB still allows the move. Selecting another assembly cancels
   the gesture, even if you return to the first one before releasing the pointer.
3. Choose a primary GPU and a second GPU on the same machine. The mode buttons follow the engine ID and
   the reported build. Where manual shares are available, set the primary share or choose automatic division.
   Changing only mode or share preserves independent placements. Use **One card** to remove the second GPU.
4. Check the listed changes and the total for the move. **Apply** saves the candidate returned by the controller
   in one request. **Cancel** drops pending changes. Neither action restarts a running assembly.
   A changed memory reading or build confirmation refreshes the forecast while you edit. Finish editing a
   budget and wait for its preview. **Apply** requires every edit to match the candidate, including values
   entered before picking a pair. In Settings you can replace a file path directly or clear it and type a new
   path. Both keep the place and layer count for validation. Applying an empty path removes the value.
   For on-demand use, create a group with both cards before adding a pair. A request waits until both are free.
   The assembly shows its own primary GPU first, even if the group lists the cards in the opposite order.

### Editing a part

In `/params`, select **Part of a file** for a numeric or list alias. Enter one complete name or mask per line.
Select GiB only for a numeric part measured in GiB. Each engine ID keeps its own GPU, RAM and SSD commands.
For a file alias, the three commands are available without masks. A blank command means that place is unavailable.
To check a mask, choose a library file and press **Check file**. The result shows the piece count and size.
If the controller rejects a place command, mask or unit, the form shows the reason in the selected language.
Fix the draft and check again. No matches and an unreadable index give different counts. The test path and result stay out of the saved alias.
The ready set requires an explicit action and an empty dictionary. Existing aliases keep their IDs and local commands.

### Placement API

- **File places (#659, step 2)**. See [the complete draft](../contract/alias_places.json). Send the whole command in `commands[engineId]` on preview and put. GET returns it unchanged. Omit `places` for the original file format. Launch still uses the mandatory base `words`. No data conversion is needed.
  - If present, `places` requires exactly `card`, `ram` and `ssd`. Each is a complete command of up to 32 words. An empty array means the engine does not support that place.
  - Each nonempty file command needs at least one `{v}` for the path. Place commands also accept `{layers}` for the model layer count and, only on `card`, `{card}` for the card index. Tokens can include substitutions such as `--file={v}`. Flag names are literal. Unknown or incomplete substitutions are refused.
  - Preview and put return `examples[engineId].places` alongside the base example. Each entry gives `supported`. When true it also gives `words` and a shell-quoted `line`. The example uses card 1 and 32 layers, independent of the machine. A supported card with `namesCard: false` cannot target a specific card.
  - Reserved flags and delegated access restrictions apply to every alternative. Shared flags on the same engine ID warn even in alternatives. Only active commands participate in launch conflicts. Older controllers cannot read rows with `places`. Before a downgrade restore the dictionary from a compatible backup.
- **Parts of a model (#659, step 3)**. The [draft](../contract/alias_part.json) adds `part` to the number or list alias that already owns the flag. The part survives edit, engine ID copy and GET. Send it back on put along with all commands. Omission removes it. This step leaves the launch line and ready aliases unchanged.
  - `part.masks` takes 1–32 nonblank names of up to 256 characters without controls. Match the whole name, case-sensitive. Only `*` is special and stands for any sequence, including an empty one and `/`. For example, `experts` excludes `mtp/experts`. Count each piece once across all matches. The optional `part.unit` is `ГиБ` on a number. If set, the numeric template can omit its unit or specify `ГиБ` or `GiB`. Preview and save reject conflicting units. Without `part.unit`, the template keeps its usual unit rules.
  - As for files, the base `words` remains mandatory. A list keeps its `choices`. Part alternatives can be constant (`--lazy-mode off`, `--n-cpu-moe 0`) or use `{layers}`. A numeric part can use `{v}` for its value. The restriction of `{card}` to card commands still applies. A file command still needs its path.
  - For a rejected place command, mask or part unit, preview keeps the English `errors` and adds a `refusal` object with the same `error`, translation `key` and `params` as put. Show that reason instead of a size estimate.
  - For an administrator, add `modelPath` to `POST /api/aliases/preview` only. Use the relative weight file name under the models folder or in a listed library, starting at shard 1. Absolute paths, traversal and non-weight endings are refused. No links are followed. The controller checks the draft before touching the selected file. The answer adds one `partSize` for the model, independent of the number of engine IDs or cards. A complete search without matches gives `{"pieces":0,"bytes":null}`. Missing or unreadable files, an incomplete split or an unavailable index give `{"pieces":null,"bytes":null}`. A matching empty section gives `{"pieces":1,"bytes":0}`. Preserve null through display.
  - On first selection a private in-memory index next to the header cache records GGUF spans up to the next offset or data end, or Basalt section offsets and lengths. GGUF data starts at the next boundary given by `general.alignment` (default 32 bytes). An unknown tensor type, impossible shape, overflow or short span invalidates the whole index. Each shard must be a distinct file. When present, `split.no` (zero-based) and `split.count` must agree with the ordered files. Each supplied `split.tensors.count` must be a positive INT32 equal to the number of tensors across all shards before any masks run. A numbered model requires unique tensor names across the whole set, including names outside the selection. Shards may omit the count. Basalt v2 section starts must align to 2 MiB. Count matching sections separately and sum the union of their byte ranges. The controller checks every shard before and after a read. The key covers the format version, whether the file belongs to a numbered set, ordered device and inode numbers, sizes, modification and status change times to nanoseconds. A move or replacement with a changed identity builds a new complete index. A mask edit reuses the index. The cache holds eight models with up to 65,536 pieces, 1,024 bytes per name and 4 MiB of names per model. Restart or eviction requires one new reading. No new disk format.
  - Library files stay behind the store probe deadline. A hit returns only the identity inside that private protocol. A remote machine uses the same original as a local one. A scout-only copy with no readable original gives an unknown size, including with an older scout. No tensor names enter the catalog or heartbeats. The older GGUF expert and PLE tests compare the two readers until step 7. The Basalt safety budget still follows the physical expert arena defined in `rules`, independently of editable masks.
- **Placement by engine ID (#659, step 4)**. Send the full `config`, `engineId` and `values` of the open assembly with `hostId` to `POST /api/cell-ram-plan`. Use `train: true` to inspect it or add one `placement` from [the examples](../contract/train_placement.json) to preview a move. To accept, send the candidate to `POST /api/topology/server-cell/save-config`, with the existing cell address when editing. Both routes check the complete candidate before writing anything. A stale card, missing role, incompatible command, changed layer count or conflicting `EXTRA_ARGS` rejects the move. A memory shortfall alone permits it. An assembly saved with placement keeps these checks by cell ID, even if a later edit omits the markers or sets `train` to false. A successful return to one card keeps the checks too.
  - `train` returns the candidate `config`, `engineId`, `values`, local command words in `argv`, `layout`, `changes`, `changedBytes`, `ramShortGiB` and `memory`. Use the command to compare arguments. A real start substitutes the machine's model paths, leased port and launch environment. Without a placement, an existing scalar value still emits `words`. A placed value saves `place`, optional physical `card`, and the scalar `value`. A unitless part with a literal command can omit `value`. Returning to a command with a placeholder needs its argument again. For a command containing `{layers}` it also saves `layers` from the model header. The controller checks that count again before start. A file keeps its relative path in `value` even when the command also uses `{layers}`.
  - A row of `parts` that has `aliasId` uses only that alias's commands for the engine ID. Empty alternatives are refused. Selecting a specific GPU requires `{card}`, except for the experts that must follow their layers onto the only model GPU. The controller converts physical numbers to process-local numbers when visibility is restricted. The role `lazy-mode` requires a supported architecture and SSD requires a mapped load. A RAM-resident part that can also go to disk gets the `ramShort` recommendation when the plan exceeds the bound. For `expert-layers-in-ram`, the zero used on a GPU cannot stand for a RAM layer count. Supply a positive integer when moving back to RAM. The expert budget in GiB must be an integer from 1 through 4096. Strata keeps Engram and metadata on disk by its own rule.
  - For each available placement command, `parts[].places[].takesValue` tells the editor whether that destination uses `{v}`. This follows the active engine ID even if the page loaded its alias catalog earlier.
  - If a measured part lies inside the weights of a single GPU, `memory.inWeights` identifies the `aliasId`, physical `card` and net `bytes` to label inside that card’s `weightsBytes`. Subtract those bytes from the other weights when drawing the strip. Never add them to the total. Without an exact attribution the weights stay together.
  - Placement refusals carry `key` and `params` alongside the English `error`. For a refused pair, `layout.partners[]` also keeps the original `reason`. The machine’s `enginePackages` may include `peerBuilds` (version and commit pairs reported with peer support). A change triggers a fresh preview. Only the controller decides whether a particular GPU pair and model can run.
  - The first element of `cards` is primary. A pair uses the engine ID's `primary-gpu`, `gpu-split-mode` and, for manual shares, `gpu-split-proportions`. Only the intersection of the release's modes and the alias choices is offered. Positive shares are relative to each other. Omission lets the engine divide the model. Strata DeepSeek takes an ordered list and chooses the split itself. Returning to one card clears mode and shares. An assembly that stands on one card, or on none, may keep these words from before: they place nothing and refuse nothing there, `layout.mode` and `layout.shares` are null, and a save leaves them as they are (#794). A GPU-resident projector and draft follow the main model when it moves. Editing the ratio or split mode alone keeps their independent assignments. A companion already in RAM stays there. `config.trainLayout` carries explicit physical companion selectors. Basalt reports choices per second card in `layout.partners`. See [versions and requirements](basalt.md#две-карты).
  - The ready table binds three selectors to each applicable engine ID. `lazy-mode` selects `per_layer_token_embd.weight` (RAM off, SSD on). `expert-layers-in-ram` selects routed GGUF experts, including chunked weights, excluding shared experts. RAM uses `--n-cpu-moe {layers}`, a card uses 0. The stock zero follows the model's layers. A single-card move updates its card. When moving the model to RAM or a pair, the controller keeps the explicit return as `{"place":"card","value":"0","followLayers":true}` if its command matches the scalar zero. This selects the card command without pinning a GPU. Preserve this value when saving. It still owns overlapping ranges in dictionary order and conflicts with expert flags in `EXTRA_ARGS`. On return to one GPU the physical card replaces the marker. Only a stored expert zero with no `{card}` can follow the layers. A drop onto a card still requires its physical number. A scalar zero stays scalar and does not claim ranges by itself. An explicit `{card}` still requires that card. The separate scalar switch for all experts still emits `--cpu-moe`. A placed RAM count must be positive and keep `FIT=0` on every edit and start. The old scalar commands retain their own fit and flag precedence. A count N moves routed tensors with block numbers below N into RAM. The index uses `blk.N.` independently of file order and tensor length. The scalar plan and the placement plan both read the engine ID and alias values. If the model keeps H layers on the host, the routed expert prefix has length max(H, N). An explicit `--cpu-moe` selects every expert. A trailing count overrides the scalar count. The controller estimates H layers of the remaining non-routed weights by the fraction H / block count. Shared experts stay in those weights. The GPU lanes divide only the remainder. An unreadable prefix leaves the affected totals unknown. `experts-in-ram-gib` selects only Basalt's `experts` section. A budget of 1–4096 GiB changes the RAM limit independently of the measured bytes. An empty budget keeps auto.
  - For the `lazy-mode` role a place command using `--lazy-mode` or `-lzm` must say `off` for RAM and `on` for SSD. The editor checks each engine ID. A conflicting old entry remains editable. The controller refuses its affected placement before saving or starting a build.
  - The projector remains a separate whole file. The service owns the path, the two opposite offload switches and its device flag. A fork of llama.cpp added by link gets the path alone, and `--no-mmproj-offload` where the operator keeps the projector in memory (#758). The draft's `draft-device` role names the physical GPU. A scalar requires the same physical `trainLayout.draft` selector, even when the request omits `train`. Choose the card with a draft placement to obtain both fields. The start translates it into the ordered visible set exactly once. Without that role the previous service path still works. With no gesture the old scalar commands keep their spelling and order.
  - `partSizes` maps role IDs to bytes. A complete scan with no matches returns null, as does an incomplete measurement. Zero means a measured empty section or the contribution of a scanned file with no hits when a sister matched. The controller and the scout rebuild the summary cache (format 11) from the ready alias masks. A local catalogue walk applies edited GGUF masks by file identity. For a library file with an edited mask, the list leaves that measurement unknown until the operator selects the file for a private index probe in the preview. The preview reports no matches as zero pieces with an unknown size. A measured empty section has size zero. Legacy scalar commands continue to work without selectors. With an engine ID, a scalar role without placement commands stays locked and shows the ID. Both the scalar and the joint plan check each destination against that ID. An empty command rules out that destination, including any field patch or advice for it. The older editor without an ID can still edit fields. If the expert size is unknown, `--cpu-moe` reserves the remaining model weights conservatively. The same reservation applies when `--n-cpu-moe N` covers every block in the header. The exact size remains unknown. A partial count or an unknown block count cannot establish full coverage. To enable gestures on an existing set, back up the settings, add the selectors and place commands from `contract/ready_aliases.json` to the existing aliases for the selected IDs, and preview before saving. Keep any local words. The ready loader refuses a nonempty set. To revert, restore the prior release and its settings together.
  - If an expert placement rule cannot be read, the form and the train leave the affected placement unknown. The start keeps the reservation from readable rules, including the indexed weight of the first N layers for `--n-cpu-moe N`. With no such weight to reserve, the start makes no expert reservation. A partial estimate can show a shortfall, but cannot confirm a fit. An earlier matching rule still wins, including a measured zero in RAM.
  - `memory.cards` estimates weights, cache, separately placed parts and total per physical card in bytes. The total model weight enters once. When masks overlap, the first placed alias in dictionary order gets the shared bytes. An expert prefix claims just the selected blocks at its turn. For disk masks, `memory.diskParts` maps each placed alias ID to its remaining bytes on SSD. Zero means an earlier alias claimed the entire match. Null means the size is unknown. The handle still shows the full mask match. Unclaimed expert ranges follow the remaining layers. The preview lists every role that moves. Its `changedBytes` counts a shared file once at the same destination. The remaining weights divide in the selected ratio or by reported free room where applicable. Row mode keeps the cache on the primary. Other adjustable llama.cpp modes divide it. Basalt follows its [adapter and GPU mode](basalt.md#две-карты). `shortGiB` gives the deficit on that card. An auxiliary file adds its own bytes once per destination, even when another role or alias names the same file there. Only a mask removes bytes from the model before the split. The RAM estimate weighs the remainder and the independently placed weights once. A missing match leaves the affected balance and total unknown. The RAM lower bound keeps known files, the draft, host KV and the conversation cache. For an incomplete placement, `need.placed` is true. The scout retains that flag at restart so it can sum the known host costs. Older plans can include GPU costs and keep their previous rule. The server reports a minimum shortfall if this bound alone exceeds available RAM. Otherwise an unknown balance cannot establish a fit. Null means the estimate is unknown. Zero means a known zero.
  - On-demand groups accept one or two distinct cards on one machine. A named pair must belong to the group in full. Its `cardFit.pair` preserves assembly order. The switch reserves both boards for one start or waits without taking either. A temporary `onDemandCard` is a number for one board or an ordered array for two. A start or restart rechecks both cards against the latest machine report, even between switch passes. The assembly itself may occupy the pair. A running or loading pair must stop before its cards change, even after a controller restart. Each launch attempt requires a current machine report, including retries after a VRAM error. The temporary choice leaves the permanent configuration and alias values unchanged.
- **Готовые алиасы и перенос старых записей** (`contract/ready_aliases.json`)
  - **Запуск.** Пока в хранилище нет `paramGroups`, контроллер показывает начальные группы. При запуске он не загружает готовый набор и не восстанавливает удалённые алиасы.
  - **Загрузка.** Кнопка «Взять готовые алиасы» отправляет от имени администратора `POST /api/aliases/ready`.
    Если в `paramEntries` уже есть хотя бы один алиас, контроллер отклоняет запрос с кодом 409. Наличие групп загрузке не мешает.
    В готовом наборе 12 групп и 98 алиасов с ID `u-<uuid>`. Имена и комментарии — на английском языке.
    Алиасам назначены 35 системных ролей. Контроллер копирует команды для каждого подходящего ID движка.
  - **Перенос при обновлении.** Если в `state/admin.json` есть раздел `paramBindings` или хотя бы одна запись старого формата в `paramEntries`,
    `AliasesMove` сначала сохраняет копию `admin.json.bak-before-aliases-<stamp>`. Затем контроллер переносит существующие записи.
    Он сохраняет имя (`label`) и подсказку (`help`) оператора и добавляет `comment` через пустую строку.
    Для недостающих имён, комментариев и названий групп он использует язык `CARAVAN_ALIASES_LANG` (`ru` по умолчанию или `en`).
    Прежнее значение `"all"` у `expert-layers-in-ram` переходит в отдельный переключатель `all-experts-in-ram` (`--cpu-moe`).
    Если задать любой из этих двух алиасов, контроллер отключит `FIT`.
  - **No alias keeps a dictionary key for an ID (#651 step 7).** The 96 ready aliases of a Caravan that upgraded kept the keys the dictionary gave them (`context`, `cache-ram`) as IDs. `AliasIdsMove` (`domain/aliases/migration/ids.rs`) gives each of them a new `u-<uuid>` at the next start, after the moves that still read a key (`AliasesMove`, `LaunchSetsMigration`, the move of the builds onto their values), keeps `admin.json.bak-before-alias-ids-<stamp>` first, and writes the same new ID wherever a value names the alias: `paramEntries`, `paramFavorites`, `launchSets[*].values` and `seed`, `topology.serverSlots[*].values` and `agentDrafts[*].values`. `runnerPresets` holds fields, not aliases, and `runnerPresetsRetired` is history: neither is rewritten. A second start finds no ID without `u-` and changes nothing.
  - **The journal is `aliasIdsMoved`** in `admin.json` (new ID → old ID). Code that still reads a build's fields by an alias's old meaning (`LegacyFields`: the move of a build on fields, the stars of `/api/config-favorites`, the holders of an alias) asks one rule, `AliasMeaning`: the alias's role, else the ID it was moved from, else its ID. The section goes with `LegacyFields`. A release before the move does not know it and does not find an alias with no role by its old meaning: the way back past the move is that release and the copy `admin.json.bak-before-alias-ids-<stamp>`.
  - **Find an alias by its role or its name, never by a remembered ID.** An ID is the Caravan's own: `GET /api/aliases` names the holder of each role, `aliases_find` takes `role` or a name, and a script or an agent that kept `context` finds no alias after the move.
- **Endpoints**: `GET /api/aliases` (any account — groups, aliases, `roles` with current holders and the template each requires, and `engineIds` with `reservedFlags`), `POST /api/aliases/preview`, `POST /api/aliases/put`, `POST /api/aliases/move` (`{id, group, before}`), `POST /api/aliases/remove` (refused with 409 for role holders or when assemblies/launch sets hold a value), `POST /api/aliases/role/preview` (`{role, to}`), `POST /api/aliases/role` (`{role, to, moveValues}`), and `POST /api/aliases/ready`.

## A build's values and its line from alias commands (#650, step 1)

A build keeps its values by alias ID: `topology.serverSlots[<cell>].values = {"<alias ID>": "<word>" | true | false}`. A word is
kept as it was written (`0.70` stays `0.70`); `null` or an empty word is no value, and the alias then writes nothing. The values are
checked against the aliases on the build's engine ID (`BuildValues::check`): an alias that does not exist is 404, a word its template
or the choices of that engine ID refuse is 400, and two aliases with a value that write one flag are 409.

The runner declares whether its builds use alias commands (`Runner::starts_from_commands`). This includes llama.cpp and its forks,
vLLM, Basalt, Strata, Strata DeepSeek, InferSSD, GR00T and packages with `{commands}`. Other engines use their own line.
For command engines only alias values on the selected engine ID supply roles. A saved field alone supplies no role.

- **The line** (`AliasLine`, `domain/aliases/line.rs`): the engine's service part, the command of each alias with a value on the
  build's engine ID in the order of `/params` (groups, then places), a launcher's pack, and the build's own words (`EXTRA_ARGS`) last,
  so they beat a command as they do today. Every `{v}` of a command takes the value; a switch whose «off» is empty writes nothing.
  llama.cpp's own words lose the caravan's `--host` and `--port`; Strata's stand after `--`, the word its launcher takes them after,
  which is the engine's: the line block says it `service`, of no field (`LineSource::Mark`, the review's finding 5 on !1149), and of no
  field on the line of a build on its fields as well (`CellCommand::fields_owners`, the review's M2 on !1149). A package
  whose line of values says `{extra}` says them there, once, as its line of fields does: after every command, and the words its line
  says after `{extra}` after them (`OwnPlace::Said`; item 10 of the fixes of !1149, #670). The builder does not lay them a second
  time. The own words are `EXTRA_ARGS` alone: the other words of the group of `{extra}` are the service part's — those before it in
  the tail, those after it after the own words (the reader's C on !1149).
- **Four values the caravan computes** (plan #627, question 4, answer A); the flag comes from the alias's command, the caravan computes
  only the word: the model's window for a window of `0` or none, as the engine's runner says it (`Runner::zero_window`, `ZeroWindow`):
  on llama.cpp and PrismML the model's, a Strata build's own; Basalt's launcher, which reads `0` itself, gets the word as said; a
  Strata pack and a Strata DeepSeek set get no word, and their launcher takes its own window (#651 step 4); the place's threads (`PLACE_THREADS`) where the build says none; the `--main-gpu`
  card by the number the process gives it (`DEVICE`); and a model read over the network loaded without its map
  (`LlamaArgs::over_network_mode`).
- **Fields to values** (`FieldsToValues`, `domain/aliases/migration/fields_to_values.rs`): each field is read the way the line builder reads it — a
  word without its edge spaces, an on/off word by `Flag::yes`. An alias reads the fields in the frozen migration table: the meaning of its role, or the dictionary key it kept (#648). The expert pair splits llama.cpp's one carrier:
  `N_CPU_MOE` to «Эксперты в RAM», `CPU_MOE` to «Все эксперты в RAM». Nothing is guessed: fields that one value cannot say, a word the
  alias does not take, and a carried field no alias with a command reads are each a refusal in words, and the build stays on its
  fields. A ready alias of a new caravan (`u-…`, no role) is linked to no field, so its field is refused.
- **The comparison** (`LineComparison`, `domain/aliases/compare.rs`, plan #627 section 7, point 2): words without a flag stand in the
  same places; each flag with its words is one of a set; a flag said twice (`--lora`) is held in its order; the own words of each
  line stand where its builder laid them, never found by their text — the line of before says it with its start script
  (`LaunchScript::render_laid`: `LlamaArgs::build_laid`, `Runner::own_on_fields`, `StartLine::command_laid`), the new line by its units
  (`LineSource::Own`, the mark in front of them with them, `LineSource::Mark`) —, and they are the same words, followed by the same
  words to the end of both lines: a flag said after them in one line and before them in the other changes which of the two a server
  keeps (the reader's A, C and D on !1149). A line of before whose builder said no place has no own words. Where neither line says own
  words, the rule is silent. The variables of the start are the same. Each difference is `lost`, `added`, `changed`, `places`, `own`
  or `env`; `own` says the own words of each line and every word after them.
  Transitional in step 1: the service part is the line of before without the alias flags and their words
  (`OldLaunch::transitional_service`), and the variables are the fields' on both sides; B7–B10 give each engine its own.
- **On save**: `ServerCells::save_build` decides in the same change that writes the fields (`BuildSave`: the fields, the values by
  alias ID, the engine ID a request sends). A build of a moved engine saved with `values` keeps them as sent, each held to its alias
  on the build's engine ID (`BuildValues::check`), and the save writes none of its fields from them (#651 step 5, the coordinator's
  variant 1). Creating a build, saving a config or switching to a command engine without `values` or with `null` returns
  HTTP 400 before writing. Refresh the page and save again. An explicit `{}` goes through validation. A reservation or label
  edit needs no new values.
- **`GET /api/aliases/lines`** (administrator only, a line may carry a key; writes nothing): for each saved build the line of before,
  the line from its values, the values, the refusals and each difference, and a count by engine. A build its translation refuses stays
  on its fields and is counted as `refused`, not among the differences. An engine moves only when every build of it that translates is
  `same` here, on the owner's data (plan #627 section 7, point 4). `?cell=<id>` checks that build alone (a build the caravan does not
  keep is a 404): the build form of a build of a moved engine still on its fields reads in its row the `values` its move would make
  now and `reasons`, why it would stay on its fields today (#651 step 5, the coordinator's variant 1 — the list is the move module's,
  the page reads no table of it). Each engine ID of `GET /api/aliases` says `fromCommands`: whether a build on it starts from its
  values, which the form edits, or from its fields. It also says `serviceFields` (#651 step 5): the fields a build on values of the
  ID keeps beside its values — its model's files, the service part of its line, the caravan's own (`ServiceFields::of`). The second
  half of the build form shows those alone for such a build: a field outside them changes nothing of its start, which a test holds
  for every moved engine and every field of the form. `null` where the ID's builds start from their fields.
- **`POST /api/aliases/basis`** (any account that may save a build; writes nothing): what a save of `{config, engineId}` would keep the
  build on — `{"basis": "values"}` or `{"basis": "fields"}` — decided by the save's own code: `LaunchLines::tried` cleans the config as
  the save cleans it (`ServerCells::kept_config`, one cleaning for the save, the trial and the line block — note 18165) and runs the
  same `decide`. An ID that is not, or names no engine, is refused as at a start. The build form's trial of an engine ID asks it before
  «Take» (#650, round 3) on the config «Take» would leave: the form says it before the pick (`CellForm.readAs`), and a pick it cannot
  say before — an engine by link mounts its own fields, a choice of Strata fills its model's helpers — is not asked about. The page
  holds no copy of the rule.
- **The snapshot test** `every_build_of_the_snapshot_says_its_line_from_alias_commands_or_its_differences`
  (`rust/crates/admin/tests/golden.rs`) runs the same check over `tests/golden`, with the aliases of the owner's caravan as #648 left
  them. It fails for a build of a moved engine that says another line, and prints the count for every other engine;
  `CARAVAN_LINES_SAY=1` prints each build's reasons.

## A build's value by role (#650, step 2)

The caravan reads and writes what a build says for a role only by the role (`AliasRole`, `contract/alias_roles.json`), never by an
alias ID or an engine field. One class answers, `domain/aliases/role_values.rs`:

- **`BuildRoles::value(role)`** gives one of three answers (`RoleAnswer`): a word; `Unset`, an alias holds the role and the build gives
  it no value; `NoHolder`, no alias holds the role. The rules weigh a build by these words (`rules::RoleWords`): its memory, its KV
  cache, its cards, its cache in RAM.
- **A build on old fields** has no inferred alias roles. The migration alone reads legacy fields for comparison.
  For an engine with its own command, explicit memory and placement declarations provide the calculation inputs.
- **A build on values**: `EngineIds::slot_config` lays the build's role words on the config every reader gets, under the key
  `roleWords` (`RoleWords::KEY`): each held role whose holder has a command on the build's engine ID, its word from
  `slot.values[<holder ID>]`, `null` where the build gives none. The key is a view: the save takes it away
  (`ServerCells::kept_slot_config`), the start does not send it to the scout, and a renamed holder or a role given to another alias is
  read at the next reading.
- **Write by role**: `RoleWriter::set` and `BuildRoles::write`. They write the fields the engine keeps the role in, and on a build on
  values the view as well. The machine page's plan places those roles in the values it saves with the build (`PlannedBuild.laid`); a
  save of the fields alone translates none of them, and a build on values it changes goes back onto its fields until the move
  (`BuildSave::decide`, the review's finding 1 on !1149). The card layout (the main card, the experts in RAM), the table of n-grams, the
  agent's plan and the load mode the RAM plan weighs write so.

A role no alias holds:

| Who asks | What the caravan does |
|---|---|
| a reckoning: memory, cards, window | takes what it takes for an empty field, and says so: `/api/cell-ram-plan` lists the roles in `rolesUnheld` |
| a write: the layout, the table of n-grams, the agent's plan | 409 in words, key `aliasRoleNoHolder` (`role`) |
| the start line | no flag: the line is made of alias commands, and the role has no alias |
| trust in a model's own code | no trust: a model with its own code is refused, as today |

A build on fields of an engine that keeps the role in no field is refused a write with 409, key `aliasRoleNoField` (`role`, `engine`).
A refusal names the role by the field on a build on fields (`CTX_SIZE must be 256..1048576`), and by `alias role <ID>` on values.

`scripts/check_alias_roles.py` holds that no Rust outside the class names a role ID as a string. At this step no engine had moved, and
every build stood on fields; since #651 step 1 the builds of the llama.cpp family stand on values (below).

## A build's value by role on the page (#650, step 3)

The page reads a build by role as the controller does, through one class: `AliasRoles` in `static/js/alias-roles.js`. The memory of a
start (`CardShare`), the KV refusal (`KvCache`), the trust in a model's own code (`ModelCode`), the Strata build (`Qwen4Build`), the
window field of the form and the names of launch sets ask it by role and name no field.

- **A build on fields**: the registry row says, by role ID, the fields a build on fields keeps each role in (`roleFields`, written by
  `BuildRoles::fields_by_role`). It replaced the row's `contextField`: the window is the field of the role `context` there, and the form
  falls back to `CTX_SIZE` as before.
- **A build on values**: the class reads the role words the controller laid on the config (`roleWords`). A build on fields and the same
  build on values give one plan of cards and memory (`scripts/test_js_alias_roles.py`).
- **A role no alias holds** is reckoned as an empty field and named: the line under the share bar of a build on values, and the parts
  of the RAM plan when the answer lists `rolesUnheld`, say «A role with no alias was counted as an empty field: Context window». A
  refusal the controller names by a role ID (`aliasRoleNoHolder`, `aliasRoleNoField`) is said by the role's name. The words are in all
  six languages.
- **The words of the share bar** name a role as the operator sees it, as the controller's refusals do: the field on a build on fields,
  the role's name on a build on values.

`scripts/check_alias_roles.py` now holds the page too: no JS outside `alias-roles.js` names a role ID as a string, and no place is
excused. The view of the page did not change at this step: every build still stood on fields.

## A build's values by alias in the build form (#650, step 4)

The Settings step of a build (`static/js/cell-settings.js`, the rules in `static/js/build-values.js`) says the build by alias, as the
owner's mockups of 2026-12-12 drew it. Since #752 it is one table, a setting a row (`docs/frontend.md`, «The Settings step»).

- **The engine ID.** A build picks an engine ID, not an engine. The step leads with the build's ID, its engine and version; how many
  aliases have a command on it is said by the tab «All N». The picker lists the IDs by engine; an ID whose engine does not take the build's model, and an ID of
  commands only, are not offered, each with why. An ID of the build's engine is taken at once. An ID of another engine is tried first:
  the step says which set aliases have no command there (their values stay in the build and leave the line) and which values its commands
  do not take (not written into its fields). A pick is applied by Apply, as a field is: the save sends `engineId`
  (`POST /api/topology/server-cell/save-config`), and the board's row of a build says the ID it is kept on (`engineId`).
- **The rows.** The aliases with a command on the build's engine ID, by the groups and places of this page. A row's input is by the
  alias's template, its hover says what the template takes, and beside it stand the words the launch command has for the value, as the
  controller built it — or that the value writes nothing. The caravan's own values are said as such: an unset window of a llama.cpp build
  is the model's, unset threads are the place's. A value the template does not take is said so in its row and shuts Apply. «—» of a switch
  and of a list means that nothing is set and the engine decides.
- **Older builds.** The controller compares the old line with the proposed values before moving a build. If these
  differ, it preserves the fields and records a refusal. Review the values in Settings before applying them.
  A service field cannot supply a missing alias value.
- **What Apply writes (#750).** Only what the person changed, over the assembly as the page reads it right before the save. The rest of the assembly
  stays, the fields the form does not know among it, such as the card chosen for the projector. A value saved elsewhere while the tab is open
  (another browser, a dragged part, an agent) comes into the tab by itself. A value the person is changing stays, and the line under it says what is saved:
  «Currently saved: 2048». Apply writes the typed value, Discard shows the saved one.
- **The model's advice.** A library row says the model's advice as llama.cpp's flag groups (`advice` of the models of `/api/state`,
  `models/advice.rs` `ModelAdvice`: the flags the tables of defaults add to the line, measured by llama.cpp's builder). The form puts
  each in the one alias whose command on the ID writes the same flag, with «Take». An advice no alias writes, or two aliases write, or
  the alias's template does not take, is not written and is named, with the way to this page. A build of an engine that does not read
  llama.cpp's config is advised nothing.
- **As today.** The service fields, the 27 build fields (plan question 4, advice A) and the build's own words stand behind one button,
  «Service fields and assembly fields»; the fields the aliases show are not repeated there, nor the runner tabs. The empty ones wait
  behind «Show all» (#752). The search, the star, «Save as a set…» and Apply stay. The tab's links (`/engines`, `/params`) go in this
  tab, by the caravan's rule.
- **The line.** Under the rows, the line as the controller builds it (`/api/llama-command-preview`, `runnerCommand`, with the form's
  `engineId`, so the version checked is the one that start runs on), each word by its source: the service part, the build's fields,
  the aliases' commands, the build's own words. The service part is the launcher, where it listens, the model and its name, and every
  word behind a flag the engine ID keeps for the caravan (`reservedFlags`, the plan's «Служебная часть»). A refusal of the controller
  is said in its own words. A build on values is laid in that order
  (step 1, the owner's word of 2026-12-12): the service part with the build fields, the commands by groups and places, the own words
  last. llama.cpp and PrismML have their own service part since #651 step 1 (`LlamaServicePart`, below), vLLM since step 2 and Basalt
  since step 3, Strata and Strata DeepSeek since step 4 (`Runner::command_service`, below). A build on fields keeps the line of
  before, word for word.

## llama.cpp and PrismML start from alias commands (#651, step 1)

Since this step the builds of the llama.cpp family start from the commands of their aliases (`Runner::starts_from_commands`): llama.cpp's own
server, PrismML, and a fork added by link that runs as llama.cpp (`cell.llama_config`, #322). vLLM followed in step 2, Basalt in step 3
and Strata in step 4 (below).

- **The line of a build on values** (`BuildLine`, `rust/crates/admin/src/fleet/build_line.rs`) goes in four parts, in this order
  («Порядок строки», the coordinator's note of 2026-12-12):
  1. the service part — the caravan's own words;
  2. the build fields no alias carries;
  3. the commands of the aliases with a value on the build's engine ID, by the groups and places of `/params`;
  4. the build's own words (`EXTRA_ARGS`), last.

  Within the first two parts each word stands where the line of fields said it (`LlamaServicePart::part`, its test
  `the_part_says_the_caravan_s_words_before_the_build_s_fields`). llama.cpp reads its flags in any order: `common_params_parse_ex` in `common/arg.cpp` (read at llama.cpp `b344b48b1`,
  2026-12-13) walks the words once and hands each flag to its own option, whose handler writes its own field of the parameters; a flag
  said twice keeps its last word («only last value will be used»), and what two flags settle together is settled after the walk. So
  the order of the aliases changes nothing the server does, and the own words still beat a command.
- **The service part** (`LlamaServicePart`, `config/args/service.rs`) is what the caravan keeps for itself: where the cell listens,
  its model and its companions' files, the layers on the cards and the fit, the cards it names, its name at the entry, its metrics —
  the flags no alias command may write (`reservedFlags`). Beside it stand the 27 build fields no alias carries (plan question 4,
  answer A): llama.cpp's own keys, CORS, slots, the HTTP server's threads. No alias flag is written there, whatever field says one.
- **The values the caravan computes** stay its own (`CaravanValues`): the model's window for a window of `0`, the place's threads, the
  card as the process sees it, no map for a model read over the network.
- **The special cases** of the line of fields are written out once, by the move (`LlamaFields`, `config/args/migration/move_fields.rs`):
  - the two switches of the loading of before fold into `LOAD_MODE`, which the form still sends;
  - thinking and the template's words: where both are said, one value of `chat-template-kwargs` with both keys, as the server was told
    them — two aliases cannot write one flag;
  - Jinja: where the field is unsaid and the engine adds the switch by itself (#324), the move writes the word the line of fields
    added;
  - the draft, as the line of fields started it: a draft file gets its type and its layers on the cards (`draft-layers = 999`), the
    model's own head gets `draft-mtp` and its most tokens, a draft from the prompt gets its type;
  - a word the line of fields left out stays among the fields as written (the coordinator's letter of 2026-12-13 after the check of
    lines on the live caravan: only the owner deletes a build's word). As a value it would change the line. An empty field goes: it
    says nothing;
  - a draft's such word is no value (`MovedFields::unsaid`; the owner's word of 2026-12-13 on group 3 of that check, «Без них»): a
    draft's numbers of a build that drafts nothing, drafts from its prompt or beside embeddings, the layers of a model's own head, a
    draft's type with no file to draft by, the switch of a draft's experts beside embeddings. The move does not take these values: the
    build moves without them, its line the same, and its fields keep them for the way back. In the snapshot (`tests/golden`) seven of
    the owner's builds keep a draft's numbers so, and move with no difference;
  - any other such word — Jinja said on beside embeddings, a thinking word that is no switch — keeps its build on its fields, refused
    by it (`MovedFields::kept`): `ENABLE_THINKING = "auto": the line of before leaves it out (it is no switch) and a value would say
    it; kept as written, the owner says whether it goes`;
  - YaRN: a window past the trained one stretched the window by itself (`--rope-scaling yarn`, `--rope-scale`, `--yarn-orig-ctx`, and
    `--override-kv` for the model's own key). The move writes the three values into the build's fields of their aliases, and
    `--override-kv` into the build's own words: no alias says it. The code sets no alias flag by itself any more (plan #627 line
    «YaRN уходит из кода»): a new build with a window past the trained one gets no YaRN word unless its aliases say one. A build with
    own words whose line of fields says more YaRN words after them than that pair stays on its fields: the line of values says those
    words before the own words, by the commands of their aliases (the reader's A on !1149). The window
    field's chip writes the same recipe into a new build when the operator presses it: the three values into the fields of their
    aliases, the pair into the build's own words — the model's key already there, alone or in a list of keys, gets the number, and no
    second pair is written. The recipe lies in the build and no start derives it again: a window changed after it is said under the
    window field, and a press writes the window's recipe (static/js/form.js `YarnChip`, static/js/cell-config.js `YarnHeld`).
- **The move at each start** (`LaunchLines::move_saved`, `fleet/launch_lines/moving.rs`): each saved build of a moved engine that
  keeps no values goes onto them where both hold — the line of its values says its line of before with no difference, and its moved
  fields say that line by the line of fields too (the way back: a release of before starts it by its moved fields). It keeps its moved
  fields and its values; the port is not stored. Every other build stays on its fields with today's reasons in `valuesRefused`: a
  build kept there at a start before, or by a save, is decided again with the aliases and the code of today, so a reason it keeps names
  what holds now (the coordinator's mail 2 on step 1, point 7) — an alias given its command since moves it at the next start. Before
  a write the controller keeps a copy of the document beside it: `admin.json.bak-before-values-<stamp>`; no copy, no move. A start
  that finds each build on its values, or holding today's reasons, writes nothing and copies nothing.
- **A build left on its fields** cannot start. Settings shows the proposed values and refusal reasons.
  Check the values and select “Put the assembly onto these values”. The next heartbeat clears this refusal.
- **Rollback**: the release before (`python3 deploy/nas/release_ship.py --back`) starts every build by its fields, and the moved fields
  say the same line there; for the document as it was before the move, the copy `admin.json.bak-before-values-<stamp>`. Before the
  way back keep a copy of `admin.json` as it is then: the move's copy holds no edit made after the deploy, and the release before
  drops the values of every build it saves (3). The way back and again (#651 step 5, the coordinator's variant 1): a save of this
  release writes a build's values and none of its fields, and a save of the release before writes the fields it is sent and drops the
  build's values and reasons (`fleet/server_cells.rs:187-188` of `f780af991`). The release before saves a build at every start from
  the board that succeeds, its form untouched too (`ScoutStart::start`, `fleet/start.rs:351` of `f780af991`). (1) After the way back
  the release before starts a build by its fields as the move left them: an edit of its values after the deploy is not in its line.
  (2) Back on this release, a build the release before neither saved nor started from the board starts by its values, the edits with
  them: the move does not touch a build that keeps values. (3) A build the release before saved or started from the board keeps no
  values, and the move puts it onto them again from its fields: an edit of its values made after the deploy comes back only from the
  copy kept before the way back. (4) A build made after the deploy: the machine page sends its values and the fields they say, and
  the release before starts it by those fields, its set and the caravan's defaults with them. Once the page sends no fields of the
  aliases (the rest of step 5.4c), such a build keeps fields of service alone: the release before starts it with no window, no slots,
  no types of the KV cache and no other value of the aliases — the engine's own defaults. There llama.cpp's line of the release before
  says `--ctx-size` with the window the model was trained on where it reads the model's header (`ctx_size_args`,
  `config/args.rs:239-251` of `f780af991`), and no flag of the window where it does not: a whole trained window with a KV cache of
  f16 may not fit the card.
- **A build's values are its settings** to the rule of one assembly (issue #110, `AssemblyFields::with_values`, each under
  `@<alias ID>`): two builds of the same fields and other values are two assemblies, and `POST /api/topology/server-cell/same-assembly`
  takes the values a new build would be saved with. The value of the alias that holds a role of the place (`placeRoles` of
  `contract/assembly.json`: the roles an engine keeps in fields of the place group, held to the registry by a test) says where the
  build lies and is no part of it, as a field of the place is none (`AssemblyFields::placing`): a build asked on card 1 is the one kept
  on card 0. The machine page asks of the build its save sends — the plan's cards laid in its values (`PlannedBuild.laid`) — before
  anything stops (`LaunchTarget.of`; the reader's Important 1 on !1149: asked before the cards, a copy kept went unnamed, a neighbour
  stopped and the save met 409). A run is weighed by them too (`RunMeasure`): an edit of a build's values makes its
  last run the measurement of the settings before, and the move keeps a measurement of a build it puts on its values its own — the
  line is the one it ran.
- **The snapshot** (`rust/crates/admin/tests/golden.rs`): every llama.cpp and PrismML build of `tests/golden` moves with no difference,
  but four made-up llama.cpp ones that stay on their fields by design, each with the reason it must name (`STAY_ON_FIELDS`):
  `synthetic-llama-embeddings` (Jinja said on beside embeddings, which the line of before leaves out), `synthetic-llama-cache-types`
  (a K and V cache of two types), `synthetic-llama-yarn` (a YaRN factor past its template) and `synthetic-llama-server` (made-up
  words). The list holds vLLM's one too (below). The files of the snapshot are not rewritten.

## vLLM starts from alias commands (#651, step 2)

Since this step vLLM's builds start from the commands of their aliases too (`Runner::starts_from_commands`). An engine moves by its runner's
word (`Runner::starts_from_commands`): the llama.cpp family by its package's (`cell.llama_config`), vLLM by its class (`VllmRunner`).
Basalt followed in step 3 and Strata in step 4 (below).

- **The line of a build on values** (`BuildLine::command_line`, `rust/crates/admin/src/fleet/build_line.rs`) goes in three parts, in
  this order:
  1. the service part (`Runner::command_service`, `VllmRunner::service_words`): `$VLLM_VENV/bin/vllm serve <model> --host 127.0.0.1
     --port "$PORT"`, then `--served-model-name <name>` — the operator's name, else its alias, else the checkpoint's. The venv is the
     one its start resolved; a model among the controller's models is said from where its scout brought it. No alias command may
     write these flags (`reservedFlags`). A build that names no model says an empty model word there, as its line of fields did, and
     its start refuses it before the scout is asked (`preflight_start`);
  2. the commands of the aliases with a value on the build's engine ID, by the groups and places of `/params`;
  3. the build's own words (`EXTRA_ARGS`), last.

  The line is the shell text its start runs (`CommandLine::text`): the service part as its runner writes it, for the shell reads the
  venv and the port at the start, and every other word quoted as one word. The caravan computes none of its values.
- **Where vLLM reads its flags**: `FlexibleArgumentParser.parse_args` (`vllm/utils/argparse_utils.py`, read at vLLM v0.30.0,
  `ced6857afa`, on 2026-12-13) writes each flag's `_` as `-`, warns of a flag said twice («Found duplicate keys», line 441) and hands
  the words to Python's `argparse` (line 448), which takes each option by its name wherever it stands and keeps the last word of a
  flag said twice. The model is the first word after `serve` (line 313), which the service part says. So the order of the aliases
  changes nothing the server does, and the own words still beat a command.
- **One line** for the start (`ScoutStart::command_part`: its `command` and `shellLine`), the board (`savedCommand`) and the line
  block of the form, which shows each word by its source and says the line as the shell text its start runs (`BuildLine::command`,
  `ValuesPreview::command`). A caller of `/api/llama-command-preview` that asks no full line (`runnerCommand`) reads llama.cpp's line
  alone, as before: another engine's build is refused there, whatever it stands on.
- **The fields as the line of fields read them** (`Runner::fields_as_read`, `VllmRunner::read_as_line`, plan #627 «Особые случаи по
  движкам»). The line of fields left out `auto` of `QUANTIZATION`, `DTYPE` and `KV_CACHE_DTYPE` and wrote any other word of them
  lower-cased, left out a tensor parallel of `0` or `1`, wrote `CPU_OFFLOAD_GB` only above 0 GiB, and the trust in the model's code
  (`TRUST_REMOTE_CODE`) only where it is on. The move and the save write the fields so: `auto`, `0` and `1` go, the words are
  lower-cased, the trust is `1` or nothing. The save, its trial and the line block clean a build so (`ServerCells::kept_config`, one
  cleaning), and a build saved again with its fields unchanged keeps its line: no `--dtype auto` its line of before never said. A
  value an operator gives an alias of a build on values is the operator's word, `auto` too.
- **The checks of form** move to the templates of the aliases. The line of fields refused four fields by their shape
  (`MAX_NUM_SEQS`, `KV_CACHE_DTYPE`, `REASONING_PARSER`, `CPU_OFFLOAD_GB`); a build on values is held to its aliases' templates
  (`BuildValues::check`): the parallel requests an integer of 1–999999, the cache's type one of `auto`, `fp8`, `fp8_e4m3`,
  `fp8_e5m2`, the weights' type one of `auto`, `half`, `float16`, `bfloat16`, `float`, `float32`, the share of a card 0.01–1, the
  weights in RAM 0–9999 GiB, the tensor parallel an integer of 1–256. A field whose word a template refuses keeps the build on its
  fields, the reason named.
- **The cards** are the value of the role `tensor-parallel` (`RunnerRow::parallel_cards`, `run_cards.rs`). A build on values has
  the words of its roles laid wherever it is read (`EngineIds::slot_config`) and at its start (`ScoutStart::weighed`): the cards it
  lands on, its share of each card, the weights it keeps in memory for each and the trust in its model's code are read by the values
  its line says. The scout is handed the fields. A start's `ram.lower` names the role then (`alias role cpu-offload`), as the form
  shows the alias.
- **The move at the start of a release** is step 1's (`LaunchLines::move_saved`): a vLLM build of before goes onto its values where
  the line of its values says its line of before with no difference — the flags as `argparse` reads them — and its moved fields say
  that line by the line of fields. Every other build stays on its fields with its reasons in `valuesRefused`. The copy
  `admin.json.bak-before-values-<stamp>` is kept before the first write.
- **Rollback**: the release before (`python3 deploy/nas/release_ship.py --back`) starts every vLLM build by its fields, and the moved
  fields say the same line there (a trust of `1` is on for it too); for the document as it was, the copy
  `admin.json.bak-before-values-<stamp>`.
- **The snapshot** (`rust/crates/admin/tests/golden.rs`): every vLLM build of `tests/golden` moves with no difference, but the
  made-up one (`synthetic-vllm`: a share of a card of 7 and a made-up weights' type), which stays on its fields by design
  (`STAY_ON_FIELDS`). The files of the snapshot are not rewritten.

## Basalt starts from alias commands (#651, step 3)

Since this step Basalt's builds start from the commands of their aliases too (`Runner::starts_from_commands`). Basalt moves by its package's
word: the head of its start line takes the commands of aliases, `{commands}` (`engines/basalt/engine.toml`, the format in
docs/engine-packages.md «Строка значений»), and `PackageRunner` says so (`Runner::starts_from_commands`). `BasaltRunner` keeps its
checks of a pack and of its bounds. A build on values is held to them by its values (#651 step 5): `BuildLine::command_line` lays the
role words of its values on the config the checks read, and a refusal names the role of an alias (`alias role parallel must be 1..8`).

- **The line of a build on values** (`BuildLine::command_line`) goes in three parts, in this order:
  1. the launcher with the cell's port, `bash $HOME/run_basalt.sh "$PORT"` — the head of the line before `{commands}`;
  2. the commands of the aliases with a value on the build's engine ID, by the groups and places of `/params`;
  3. the pack, the head after `{commands}` (`StartLine::service`, `ServiceText::tail`): the launcher reads its options anywhere
     around the port and the pack.

  Basalt's line takes no own words, as before. The launcher refuses a flag it does not know in words (`basalt: unknown flag …`), and a
  word beyond the port and the pack, before anything runs: it would be taken for the port or the pack. What the start weighs of the
  experts in RAM stays the caravan's (`CARAVAN_RESIDENT_EXPERTS_MIB`, `BasaltRunner::BUDGET_ENV`).
- **The line of a build on its fields** is the package's `[start.fields_line]`: the line of before word for word. The form, the window,
  the files and the model of such a build read it; the registry row says its fields (`start.fields`).
- **The fields as the line of fields reads them** (`Runner::fields_as_read`, `StartLine::fields_as_read`, start_line/on_fields.rs).
  The move and the save write the five values of the line explicitly: a window of 32768 for a field left out, of 0 for an empty one;
  one slot; the KV cache `auto`; no images (`off`); the budget of experts as written. A conversation cache of 0 goes: the line says no
  flag at 0 (#618).
- **A budget of experts left out or empty** moves with no value (the coordinator's decision of 13.12.2026 on the review's group 4).
  The line of fields says `--resident-budget-gib auto` for it, and the alias «Эксперты в RAM, ГиБ» (`experts-in-ram-gib`) takes a
  whole number of GiB, 1–4096: no value says `auto`. But the launcher takes `auto` where its line names no budget
  (`engines/basalt/run_basalt.sh` begins with `BUDGET=auto` and hands it on; `basalt_launch.py` tells the engine nothing at `auto`),
  so the line of values names no budget and starts the same. The rule lives in one place, `BasaltRunner::LAUNCHER_DEFAULTS`
  (`Runner::launcher_defaults`, `LauncherDefault`): the move reads no reason to stay in such a field (`Runner::kept_on_fields`), and
  the comparison of a line of before with a line of values holds the flag at `auto` as not said, in either line
  (`LineComparison::with_defaults`) — at the move, at the check of lines of a build on values, and of a build read by its fields. The
  way back is compared word for word: a release of before starts the build by its moved fields, and its line of fields says `auto`
  for the empty budget again. The other words the line of fields always says are no such words: without its flag the launcher's
  window is 32768 (`run_basalt.sh`), not the `0` of an empty field, so the move writes `--context 0`, one slot, the KV cache `auto`
  and no images as values. A save does not compare lines (step 1): a build saved from the form with an empty budget goes onto its
  values with no `--resident-budget-gib` as well.
- **The snapshot** (`tests/golden`): its three Basalt builds move with no difference — the one with a budget of 30 GiB and a cache of
  4096 MiB, and the two with an empty budget (a cache of 0, and no cache field).
- **The move at the start of a release** is step 1's, with its copy `admin.json.bak-before-values-<stamp>`.
- **Rollback**: the release before (`python3 deploy/nas/release_ship.py --back`) starts every Basalt build by its fields, and the
  moved fields say the same line there; for the document as it was, the copy `admin.json.bak-before-values-<stamp>`.

## Strata starts from alias commands (#651, step 4)

Since this step the builds of Strata and of Strata DeepSeek start from the commands of their aliases too (`Runner::starts_from_commands`), each
by its class's word (`Runner::starts_from_commands`): `StrataRunner` and `StrataDeepSeekRunner`. Both run Strata's launcher,
`run_strata.sh`, whose `strata_launch.py` reads its options by `argparse`, in any order, the port and the model by their places.

- **The line of a build on values** (`BuildLine::command_line`) goes in three parts, in this order:
  1. the service part (`Runner::command_service`; `StrataRunner::service` in `domain/runner/strata/on_values.rs`): the launcher with the
     cell's port and the model, `bash $HOME/run_strata.sh "$PORT" <model>`; `--family qwen4` for a build of Strata's own format
     (`.strata`), `--mtp <draft layer>` for a Flash-Next pack that names one; for a DeepSeek set `--family deepseek41`, its cards
     (`--cards`, the package's field of them) and the files it reads beside it (`--engram`, `--meta`, `--dspark`, `--mmproj`); then
     the name the server answers by, `--name` (the model name, else the alias);
  2. the commands of the aliases with a value on the build's engine ID, by the groups and places of `/params`: Strata's `context`,
     `kv-cache`, `draft-language`, `vram-reserve`, `cache-ram` and `loop` (`--loop on` for «вкл», nothing for «выкл»), Strata
     DeepSeek's `context` and `cache-ram`;
  3. the own words after `--`, as before (`ServiceText::own`, `OwnPlace::Last`). The line block says `--` the engine's word,
     `service`, of no field, and only the words after it `own`, of `EXTRA_ARGS` (`LineSource::Mark`, the review's finding 5 on !1149).
- **The checks of a start stay the start's** (point 3 of the step): a `.strata` build refuses a draft layer, a VRAM reserve and a
  window wider than its table weighs; a Flash-Next pack refuses Loop; both refuse a conversation cache of -1 or of a word that is no
  number. The service part refuses each before the start (`StrataRunner::build_refusals`, `StrataRunner::pack_refusals`,
  `StrataRunner::conversation_cache`). A build on values is weighed by its values (#651 step 5): `BuildLine::command_line` lays the
  role words of its values on the config they read, never the fields of roles its move left; its files stay fields. A refusal says the
  reason of the line of fields and names the role of an alias where that line names a field (`clear alias role loop`, not
  `clear STRATA_LOOP`).
- **A window of `0`, or none** (`Runner::zero_window`): a `.strata` build gets its own window, its table's, which its line of fields
  always said. A Flash-Next pack and a DeepSeek set get no `--context`: their launcher takes its own window where the line names none
  and refuses `0` (`strata_launch.py`), and their line of fields said none — it never passed the trained window
  (`StrataRunner::command`). What the start weighs of the window stays `Runner::asked_window`.
- **The fields as the line of fields reads them** (`Runner::fields_as_read`, `StrataRunner::fields_read`): the move and the save write
  the KV type in its set's spelling and the set's first, `int8`, for none; a pack's draft vocabulary so too, `cyrillic` for none; a
  pack's VRAM reserve of 0 goes, as the line says no flag at 0, and another stays as a number; a `.strata` build's draft vocabulary
  and its reserve go where they say nothing; a window and a conversation cache as numbers. A window of 0 or none stays as written:
  the start takes a `.strata` build's own window from its table each time (`Runner::zero_window`), so a model changed later keeps no
  number of the one before (the review of steps 2–4, point 5). A field the line refuses stays as written: the line of before is
  refused, and the build stays on its fields.
- **A `.strata` build that names a draft vocabulary** moves without it as a value: its line of fields leaves the vocabulary out (the
  build drafts nothing), and the move does not take a draft's word the line of before left out (`Runner::unsaid_on_values`, the owner's
  word of 2026-12-13, the rule of the llama.cpp family's draft). Its field `STRATA_DRAFT_VOCAB` keeps the word as written for the way
  back.
- **The snapshot** (`tests/golden`): of its seven Strata builds four move with no difference; three keep the refusal of their line of
  before (a `.strata` build with a draft layer, one with a VRAM reserve, a pack with Loop) and stay on their fields. The line of their
  values refuses them by the same words, and so does the move. The files of the snapshot are not rewritten.
- **The move at the start of a release** is step 1's, with its copy `admin.json.bak-before-values-<stamp>`.
- **Rollback**: the release before (`python3 deploy/nas/release_ship.py --back`) starts every Strata build by its fields, and the moved
  fields say the same line there; for the document as it was, the copy `admin.json.bak-before-values-<stamp>`.

## InferSSD and GR00T start from alias commands (#651, step 5)

Since this step InferSSD's and GR00T's builds start from the commands of their aliases too. Both move by their packages' word, as
Basalt does: the head of the start line takes `{commands}` (`engines/inferssd/engine.toml`, `engines/gr00t/engine.toml`), and
`[start.fields_line]` keeps the line of before word for word for a build still on its fields.

- **InferSSD**: `bash $HOME/run_inferssd.sh "$PORT" --context 32768`, the commands (`--batch {v}` of «batch», `--ubatch {v}` of
  «ubatch»), then the model, where the launcher reads it after its flags. The move writes both batch sizes explicitly: the line of
  fields says 1024, the launcher's own default, for a field left out or empty.
- **GR00T**: `bash $HOME/run_gr00t.sh "$PORT" <checkpoint> --backbone <folder>`, the commands (`--embodiment {v}` of
  «robot-profile», `--denoising-steps {v}` of «action-steps»), then `--name`. The move writes the robot's profile explicitly: the line
  of fields says the server's own default for an empty field. The steps of denoising stay as written: the line of fields leaves their
  group out for an empty field, and so does the line of values with no value.
- **Translate and Seamless keep their languages in their fields.** Their launchers read the languages as words of their own after the
  model (`run_translate.sh <port> <model> <source> <target>`, `run_seamless.sh <port> <model> <target>`), with no flag before them. A
  command of an alias is a flag with its value, and the order of commands is the order of `/params`, so a word of no flag has no
  command to be said by. The languages are fields of the build, as the model is, and the line stays word for word. The ready aliases
  «source-language» and «target-language» keep no command on these engines.
- **The snapshot** (`tests/golden`): its GR00T build moves with no difference. It holds no InferSSD build: the move test holds both
  (`the_move_puts_an_inferssd_and_a_gr00t_build_of_before_on_their_values`), with a batch size of no number that stays on its fields.
- **The move at the start of a release** is step 1's, with its copy `admin.json.bak-before-values-<stamp>`.
- **Rollback**: the release before starts every InferSSD and GR00T build by its fields, and the moved fields say the same line there;
  for the document as it was, the copy `admin.json.bak-before-values-<stamp>`.

## What the caravan says in a new build (#651, step 5.4c, the remainder)

A new build on an engine ID that starts from values gets the caravan's defaults as values by role alone (R2, the coordinator's note
18482): the window, the slots (`parallel`), the KV cache, flash attention, Jinja, the batch and the micro-batch, and the KV cache on the
cards (`NewCellDefaults.ROLES`, `static/js/cell-defaults.js`). Each value goes into the alias that holds its role on the build's
engine ID (`MachineBuild.roleDefaults`, `static/js/machine-build.js`). The code sets no flag of an alias without a role (the owner,
2026-12-08). The service part of the line stays the caravan's: the layers on the cards, the metrics, the slots endpoint and the web UI
(`serviceFields` of the ID in `GET /api/aliases`). The save of such a build sends those fields alone (`LaunchConfig.serviceOnly`,
`static/js/launch-config.js`).

**A new build of llama.cpp and PrismML no longer gets «Рассуждение» (thinking) from the caravan.** Set it in a set or in the build's
form. The line of a new build leaves out five words the caravan wrote before. Each is the engine's default now
(`contract/llama-server-help.txt`):

| Word | The engine's default | Help line |
|---|---|---|
| `--chat-template-kwargs {"enable_thinking":true}` | none: the model's chat template decides | 641 |
| `--cache-prompt` | enabled | 650 |
| `--op-offload` | true | 173 |
| `--repack` | enabled | 74 |
| `--warmup` | enabled | 477 |

The line gains one word, `--kv-offload`: the value of the role kv-offload, the engine's default (enabled, lines 71–72). The other words
and their order stay. The stand showed this for llama.cpp (E1) and PrismML (E2), with no card and with «По умолчанию».

- **The cost:** a model whose chat template does not think without the kwargs does not think in a new build.
- **PrismML:** its own help is not in `contract/`. Its defaults of these words are taken to be llama.cpp's, unverified.
- **The owner's builds keep their lines:** the move keeps `ENABLE_THINKING` as the value of «thinking», and the golden test
  `every_build_of_the_snapshot_says_its_line_from_alias_commands_or_its_differences` (`rust/crates/admin/tests/golden.rs`) holds
  `synthetic-llama-thinking-kwargs` and `synthetic-prism-bonsai` with `--chat-template-kwargs` and `"enable_thinking":true` in it.

**A new build of llama.cpp and PrismML also takes the engine's default for two switch words.** Before #651 the form wrote «0» into
every switch the operator did not turn on, so a build saved by it says `--no-cache-idle-slots` and `--no-reasoning-preserve`. A new
build on values says no switch the operator did not set. This was so before the remainder of step 5.4c already.

- `--cache-idle-slots` (enabled, requires the conversation cache, lines 468–470): when a task starts, the server copies the other
  idle slots into the conversation cache. **The difference is only in a build with 2 slots or more.** A new build says
  `--parallel 1` unless a set or the form says more, and a build of one slot has no other slot. The server saves a slot into the
  conversation cache at every change of conversation with the word or without it.
- `--reasoning-preserve` (enabled, lines 708–712): the history keeps the reasoning of every answer, not only of the last one, where
  the model's chat template can (`supports_preserve_reasoning`).
- **To turn either off,** set its alias (`cache-idle-slots`, `reasoning-preserve`) in a set or in the build's form.
- **The memory account does not change:** the caravan weighs the conversation cache by the role `cache-ram`, 8192 MiB when empty
  (#660, `CacheRam`, `rust/crates/admin/src/fleet/ram_plan.rs`). Idle slots go into that cache, within its limit.
- **Three more switch words go, and the behaviour stays:** `--no-kv-unified` (the unified KV cache is the default only when the
  number of slots is auto, lines 464–466, and a new build says `--parallel 1`), `--no-context-shift` (disabled, lines 472–473) and
  `--load-mode mmap` (auto is mmap unless a device does not support it, lines 90–91).
- **PrismML:** the defaults of these five words are taken to be llama.cpp's too, unverified.
- **The owner's builds keep their lines:** the move keeps each switch as the value of its alias, and the golden tests
  `every_real_cell_starts_with_the_line_it_had` and `every_build_of_the_snapshot_says_its_line_from_alias_commands_or_its_differences`
  hold the builds of the snapshot that say `--no-cache-idle-slots` and `--no-reasoning-preserve`.

## Alias commands and launch sets

Read `GET /api/aliases` for groups, alias templates, roles and commands by engine ID. Each ID declares
`fromCommands` and `serviceFields`. The form reads these declarations before it offers a parameter.
Ready templates come from `contract/ready_aliases.json`. An installed alias keeps its own ID.

`GET /api/launch-sets` returns groups, paramFavorites, sets, warnings, makerNow, makerEngineId, makerSkipped,
flags, fallback and unread. Use the alias catalog for the parameters. The former entries, usage and engine-use
routes have been removed. Read `GET /api/engine-ids` for version selection.
### Groups

```
POST /api/param-groups/put     {"id": "g-robots", "label": "Robots"}   → {"ok": true, "groups": [...]}
POST /api/param-groups/put     {"id": "tabChat", "label": "Conversation"}   (rename; keeps the place)
POST /api/param-groups/remove  {"id": "g-robots"}                       (refused while parameters name it)
POST /api/param-groups/order   {"order": ["g-robots", "tabBasics", ...]}    (a complete permutation)
POST /api/aliases/move   {"id": "u-3f9a1c2e-…", "group": "g-robots"}    (the ID of the alias; find it by its role or name)
```

A new group needs a literal label; labels are unique; at most 130 groups. A new id is any valid id — the form generates
`g-<uuid>`.

### Stored parameter bindings

Use `POST /api/aliases/put` to save commands by engine ID. A binding for the whole engine requires one
identical command on every ID. A draft checks the selected ID directly.

### Sets hold alias values

```
POST /api/launch-sets/put
{ "id": "s-long-context", "name": "Long context", "source": "owner",
  "values": {"<ID of the context alias>": 131072, "<ID of temperature>": 0.6, "u-dry-multiplier": 1.05} }
```

Values are validated against the alias templates. Since #651 (step 5.4c, the remainder) the page applies a set by alias ID
(`SetOnEngine.apply`, `static/js/launch-sets.js`): its values go onto the engine ID a launch of its engine is put on, as values, and
only where that ID starts from the commands of its aliases. No field and no `EXTRA_ARGS` word is written from a set. A value the ID does
not take is skipped with a reason, never guessed, and the set keeps it (`docs/launch-settings.md`, «Как набор прикладывается к
движку»; the cases: `scripts/fixtures/set-on-alias-cases.json`).

## Parameter tools for agents

Use an [agent token](security.md#agent-access-tokens) for the delegated alias API and the Model Context Protocol (MCP) adapter.
An agent's alias has the same fields and validation as an alias saved with `POST /api/aliases/put`.

### Scoped agent token

| MCP tool | HTTP route | Scope |
|---|---|---|
| `aliases_find` | `GET /api/agent/aliases/find` | `params.read` per returned group |
| `aliases_preview` | `POST /api/agent/aliases/preview` | `aliases.write` in the current and destination groups |
| `aliases_save` | `POST /api/agent/aliases/save` | Same grants as preview |
| `aliases_role` | `POST /api/agent/aliases/role`, or `/role/preview` with MCP `preview: true` | `aliases.write` in both holders' groups |
| `engine_ids_list` | `GET /api/agent/engine-ids` | Agent token |

Find existing aliases with `role=context` or `q`. The query matches name, alias ID, group, flags and engine IDs. Use `group` to select
a group by ID or name. Read the current engine IDs before preparing commands. Each command belongs to a single engine ID.

Send one [draft](#new-alias-record-and-apialiases-api-648) or wrap up to 50 drafts in an `aliases` array. Supply a comment in each draft
and omit `id` to create an alias. Preview returns an example for every command. Save returns the IDs assigned by the controller.
If any draft fails, the controller leaves all aliases unchanged. An identical retry returns the existing record with `unchanged: true`.
Use a returned ID to edit an existing alias. Preview and save both reject invalid drafts and check the current grants.

The operator controls aliases with `--trust-remote-code`, `--lora`, `--lora-scaled`, `--enable-lora`, `--lora-modules`,
`--main-gpu`, `--split-mode` or `--tensor-split` in their commands. An agent cannot write or set values for these aliases or transfer
their roles. The agent journal records delegated writes and refusals. The stored alias has no author field.

### Local MCP connection

Run `python3 scripts/caravan_params_mcp.py --url <controller> --token-file <private-file>` as an MCP server over standard input and output.
Use a token file with mode `0600` or supply `CARAVAN_AGENT_TOKEN`. The adapter reads the tool schemas from the OpenAPI document and uses
`/api/agent/me` to list the tools opened by the token's current grants. An operator can use `--cookie-jar` instead for the browser-session
alias routes. That connection uses one draft per preview or save and lists the dictionary through `aliases_find`.

On startup the controller retires old `bindings.write` grants. It keeps the other grants, saves a private backup of the account file
and logs the accounts that lost their last alias-writing grant. To roll back, restore the previous release and the backups of
`admin.json` and `agent-access.json`.

## Experts in RAM: two aliases

Two aliases name the MoE experts that stay in RAM, in two units (issue #328, the owner's word of 2026-11-30):

- `experts-in-ram-gib` («Эксперты в RAM, ГиБ») is a budget in whole GiB, 1–4096. Basalt carries it in `BASALT_RESIDENT_GIB`,
  which its line passes as `--resident-budget-gib` (`auto` when empty). The cell's memory need and its ceiling are weighed by
  that budget (`rules::ExpertBudget`); an empty field leaves the budget to the caravan's own weighing (#327).
- `expert-layers-in-ram` («Эксперты в RAM») is a count of layers. llama.cpp and Prism carry it in `N_CPU_MOE`
  (`--n-cpu-moe`). llama.cpp carries its word «all» too: `CPU_MOE` (`--cpu-moe`, every expert), written with auto-fit off
  (`FIT=0`, #485); Prism's pinned release has no `--cpu-moe`. A drop of the experts on the machine page writes this alias
  (#514, `ExpertLayers`): into RAM its «all», onto a card its 0, and the experts go with their layers.

A set may hold both. Each engine takes the alias it has a carrier for; a GiB figure is never turned into layers.

## The conversation cache in RAM: one alias

One alias, `cache-ram` («Лимит памяти кэша, МиБ»), names the RAM an engine keeps for conversations beside the one it serves, in MiB,
in the field `CACHE_RAM` of every engine that keeps such a cache (epic #616, the owner's word of 2026-12-08: one meaning for every
engine, no second alias):

- llama.cpp and PrismML pass it as `--cache-ram N`. Empty means 8192 MiB, 0 disables the cache and -1 means unlimited
  (`cacheMiB` and `totalMiB` are null on an otherwise weighed plan). The last `--cache-ram` or `-cram` in
  `EXTRA_ARGS` overrides the field. Even with all weights on cards, a known model with a positive budget gets a
  cache-only need. The plan sets `cacheUnlimited` for -1 even without a weight reservation, so the form can
  distinguish an unlimited cache from an unknown size. Its start with a positive cache budget carries `ram.need` without a weight reservation. Window KV is separate (`kvMiB`).
- Basalt passes it as `--conversation-cache-mib N` (#618), its engine's own flag, which `basalt-server` hands to the engine as typed.
  The group is omitted for an empty field or the literal `0`. Other words enter the group, subject to validation.
  Basalt and both Strata packages reject -1 before calling the scout.
- Strata and Strata-DS pass `--conversation-cache-mib N` to the engine, including 0 to disable it. An empty field
  leaves the command unchanged. Caravan counts the upper limit of 8192 MiB even when Strata uses less.
- Basalt promises the dense side plus the budget. Automatic experts share the remaining room. Explicit experts keep
  their budget. If Caravan cannot weigh the need and Basalt chooses its own expert allocation, the cache
  can receive less than its budget. The measured need plus 1 GiB raises the default soft ceiling only above 70% of the machine, subject
  to the machine bound. For incomplete needs the rule uses weights plus the known conversation budget and 2 GiB.
  With unlimited cache, known window, buffer and draft costs still count towards admission and the ceiling as
  a lower bound. On an all-card plan the cache must fit. Without a manual ceiling, the scout also limits the
  process to available memory at each start, including restarts (#316).
- `cacheMiB` is null for engines with no budget rule. An older controller or a saved launch from before #618 can omit
  the key entirely. That legacy need reads back with zero added. The scout now retains a known budget even if
  `totalMiB` is null. A restart preserves that absence.

## Where llama.cpp keeps parts of a model

Three aliases of the `tabPlacement` group say where llama.cpp keeps parts of a model (issue #503, epic #500), in the words of
the engine's own help (`contract/llama-server-help.txt`, v1.1.0). llama.cpp carries each in a field of its own, and the builder
speaks each flag from its value alone:

| Alias | Field | Flag and values | What weighs it |
|---|---|---|---|
| `lazy-mode` («Таблица n-грамм с диска») | `LAZY_MODE` | `--lazy-mode on\|auto\|off`; empty is the engine's `auto` | the RAM promise (`LazyTable`, #502) |
| `moe-cache-mib` («Кэш экспертов на карте, МиБ») | `MOE_CACHE_MIB` | `--moe-cache-mib N`, MiB of each card; 0 or empty: no cache | nothing: the caravan reserves no VRAM for llama.cpp |
| `moe-cache-cpu-share` («Доля промахов кэша на CPU») | `MOE_CACHE_CPU_SHARE` | `--moe-cache-cpu-share F`, 0 to 1 | nothing to weigh: it moves no memory |

- `lazy-mode`: `on` reads the rows of the table of n-grams (`per_layer_token_embd`) from the disk at any size, `auto` only over
  4 GiB, `off` keeps the table in RAM. The RAM promise reads the word the start line carries: the field, then a word of
  `EXTRA_ARGS` after it, which leads, as the server keeps the last word of a flag said twice. It leaves the table out of the
  promise only on a mapped model (`LOAD_MODE` empty, `auto` or `mmap`, a model not read over the network).
- `moe-cache-mib` and `moe-cache-cpu-share` are two units, two aliases: a cache in MiB and a share of its misses. The share
  matters only beside a cache, and the cache only beside experts kept in RAM (`expert-layers-in-ram`).
- PrismML's fork carries none of the three: its pinned release, `prism-b10743-adfffbe`, knows none of these flags (its
  `common/arg.cpp`). A set that names them leaves them out of a Prism assembly and says so.
- Basalt has no alias here. `--ple-io ram` locks Basalt's table of n-grams in RAM, and Basalt's memory rule does not count
  that table; `--mmap-experts` is already part of the `--resident-experts` its launcher passes.

## Multiple GPUs and LoRA

- llama.cpp uses the existing `SPLIT_MODE`, `TENSOR_SPLIT` and `MAIN_GPU` fields. The `tensor` mode is experimental.
  The main GPU index starts at zero among visible GPUs. It selects the model GPU in `none` mode and the GPU for
  intermediate results and KV cache in `row` mode. With `tensor`, both the weights and the cache must fit on
  the cards. The automatic placement still supplies its own split and proportions.
- vLLM counts its cards by the value of the role `tensor-parallel`: the alias's value for a build on values (#651 step 2), the
  `TENSOR_PARALLEL` field for a build on fields. Pipeline and data parallelism display verified flag templates for
  reference. The current Caravan planner only accounts for tensor parallelism. Expert parallelism requires a compatible
  mixture-of-experts model. See [vLLM serve arguments](https://docs.vllm.ai/en/stable/cli/serve/).
- Placement sets `CUDA_VISIBLE_DEVICES`. Choose visible cards on the placement step. SGLang, a separate ik_llama.cpp
  mapping, and extra Strata mappings currently have no verified binding in the dictionary.
- LoRA mappings use `--lora` or `--lora-scaled` in llama.cpp and `--enable-lora --lora-modules adapter={v}` in vLLM.
  Enter a path the engine can read for a compatible adapter. The scaled llama.cpp alias takes `path:scale`.
  Separate multiple entries with commas. Change the vLLM template to give the adapter a different name.

## What is checked, and where

- Rust value and refusal tests in `domain/aliases`, `param_groups_tests.rs`, `launch_sets_tests.rs` and
  `engine_catalog_tests.rs` run under `cd rust && cargo test -p admin`.
- HTTP checks run in `scripts/test_rust_admin_conformance.py` and `scripts/test_rust_engine_catalog.py`.
- The page: `scripts/test_js_params_page.py`, `scripts/test_js_catalog_workspace.py`, `scripts/test_js_alias_notes.py` (the notes of values; `scripts/test_js_alias_notes_chrome.py` presses the keys in a real Chrome); its layout:
  `scripts/test_params_layout_css.py`. The launch guards check the boundaries of the migration and the absence
  of retired dictionary reads.
