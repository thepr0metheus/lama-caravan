// The page's one reader of what a build says for a role (#650 step 3, plan #627 F5): the page's side of the controller's
// rust/crates/admin/src/domain/aliases/role_values.rs, by the same three answers, with absence said out loud — a word; «unset», an alias
// holds the role and the build gives it no value; «no holder», no alias holds the role.
//
// A build on fields (its engine has not moved yet, #650 B7–B10) says a role in the fields the controller names for it in the registry
// row, `roleFields` (`BuildRoles::fields_by_role`): its package's carrier, the expert pair split, a llama.cpp fork's own field, the window
// of any engine. The page keeps no copy of that rule. A build on values says a role in the words the controller laid on its config,
// `roleWords` (`RoleWords::KEY`): a role there is held, `null` is unset, a role not there has no holder. The role IDs the page asks by are
// written here and nowhere else on the page (scripts/check_alias_roles.py).

export class AliasRoles {
  /** The key the controller lays a build on values' role words under (`RoleWords::KEY`); never saved, the save takes it away. */
  static KEY = "roleWords";

  /** The roles the page asks by name (contract/alias_roles.json). */
  static CONTEXT = "context";
  static PARALLEL = "parallel";
  static KV_CACHE = "kv-cache";
  static GPU_MEMORY = "gpu-memory";
  static CPU_OFFLOAD = "cpu-offload";
  static TENSOR_PARALLEL = "tensor-parallel";
  static VRAM_RESERVE = "vram-reserve";
  static EXPERTS_IN_RAM_GIB = "experts-in-ram-gib";
  static TRUST_MODEL_CODE = "trust-model-code";
  static LOOP = "loop";
  static DRAFT_LANGUAGE = "draft-language";
  static DRAFT_TYPE = "draft-type";
  static DRAFT_LAYERS = "draft-layers";
  static DRAFT_DEVICE = "draft-device";
  static EXPERT_LAYERS_IN_RAM = "expert-layers-in-ram";
  static LAZY_MODE = "lazy-mode";

  /** #504 still supplies an unlabelled kind in a legacy build. */
  static legacyPartRole(kind) {
    return { ple: AliasRoles.LAZY_MODE, experts: AliasRoles.EXPERT_LAYERS_IN_RAM }[kind];
  }

  /** Missing measurements stay unknown. Zero is a measured contribution. */
  static partBytes(meta, role) {
    return meta?.partSizes?.[role] ?? null;
  }
  static CACHE_RAM = "cache-ram";
  static FLASH_ATTENTION = "flash-attention";
  static JINJA = "jinja";
  static BATCH = "batch";
  static UBATCH = "ubatch";
  static DRAFT_KV_CACHE = "draft-kv-cache";
  static GPU_SPLIT_MODE = "gpu-split-mode";
  static GPU_SPLIT_PROPORTIONS = "gpu-split-proportions";
  static KV_OFFLOAD = "kv-offload";
  static THREADS = "threads";
  static BATCH_THREADS = "batch-threads";
  static EMBEDDING_MODE = "embedding-mode";

  /** llama.cpp's form: the input each role is typed into, for the placement of a llama.cpp cell, which reads and writes them where no
   *  registry row is at hand (placement.js, machine-plan.js, machine-head.js), and for what a cell does (model-jobs.js cellJobs, `llama`).
   *  The `roleFields` of llama.cpp's own registry row say the same, and scripts/test_js_alias_roles.py holds the two equal. */
  static LLAMA_FIELDS = Object.freeze({
    [AliasRoles.KV_OFFLOAD]: "KV_OFFLOAD",
    [AliasRoles.GPU_SPLIT_MODE]: "SPLIT_MODE",
    [AliasRoles.GPU_SPLIT_PROPORTIONS]: "TENSOR_SPLIT",
    [AliasRoles.EMBEDDING_MODE]: "ENABLE_EMBEDDINGS",
  });

  /** The three answers for a role (`RoleAnswer`). */
  static WORD = "word";
  static UNSET = "unset";
  static NO_HOLDER = "noHolder";

  /** The words a switch reads as on, as the controller reads them (`RoleWords::on`): any case, spaces trimmed. */
  static ON = ["1", "true", "yes", "on"];

  /** The fields a build on fields of registry row `row` keeps `role` in, as the controller names them; none where its engine keeps the
   *  role in no field, or the row says none. */
  static fields(row, role) {
    const said = row?.roleFields?.[role];
    return Array.isArray(said) ? said.map(String) : [];
  }

  /** The first of those fields: the input of the form the role is typed into while builds stand on fields. "" for none. */
  static field(row, role) {
    return AliasRoles.fields(row, role)[0] || "";
  }

  /** The roles whose JSON nought is a value said — a budget of none —: the twin of `NOUGHT_SAID` of rust/crates/rules/src/role_words.rs. */
  static NOUGHT_SAID = [AliasRoles.CACHE_RAM, AliasRoles.EXPERTS_IN_RAM_GIB];

  /** A word as the controller reads a field (`Coerce::text`, `str(value or "")`, then stripped; role_words.rs `RoleWords::field`): null, `false`, a
   *  nought, an empty list or object and blank say nothing, but the nought of `nought` — a budget's — which is the word «0». A string
   *  «0» or «false» is a word (#668). */
  static wordOf(value, nought = false) {
    if (nought && value === 0) return "0";
    const empty = !value || (typeof value === "object" && Object.keys(value).length === 0);
    return empty ? "" : String(value).trim();
  }

  /** The build `config` of the engine of registry row `row`, as every reader of the page reads it. */
  static of(row, config) {
    return new AliasRoles(row, config);
  }

  /** A build of llama.cpp's line where no registry row is at hand, as the controller reads one (`LlamaRoleFields::words`): the words laid
   *  on it, a build on values; else each role of `LLAMA_FIELDS` by its llama.cpp field. */
  static llama(config) {
    const roleFields = Object.fromEntries(Object.entries(AliasRoles.LLAMA_FIELDS).map(([role, field]) => [role, [field]]));
    return new AliasRoles({ roleFields }, config);
  }

  constructor(row, config) {
    this.row = row || null;
    this.config = config && typeof config === "object" ? config : {};
  }

  /** The role words of a build on values of engine ID `number`, as the controller lays them on a saved build (`AliasRoles::words_of`,
   *  role_values.rs): each role whose holder has a command on that ID, in the holder's value (`valueWord`), null where the build gives
   *  the holder none. A role no alias holds, or whose holder says nothing on the ID, is left out: the build has no holder for it. The
   *  form lays them over the build it holds (#651 step 5), so every reader reads its values by role as it reads a saved build.
   *  `catalog`: an AliasCatalog — the holders are its roles' —; `values`: the build's values by alias ID. One table of cases holds the
   *  two rules equal: contract/build_values.json «roles», scripts/test_js_alias_roles.py. */
  static laidOf(catalog, number, values) {
    const said = values && typeof values === "object" && !Array.isArray(values) ? values : {};
    const laid = {};
    for (const role of catalog?.roles || []) {
      const holder = AliasRoles.holderOf(catalog, number, role?.id);
      if (holder) laid[role.id] = AliasRoles.valueWord(said[holder.id]);
    }
    return laid;
  }

  /** The alias that holds `role` on engine ID `number` of `catalog` (an AliasCatalog): the role's holder where it has a command on that
   *  ID; null where no alias holds the role, or its holder says nothing on the ID. The one rule the page reads a role of a build on values
   *  by (`laidOf`) and writes one by (CellForm.write, #651 step 5): a writer puts a role's word into this alias's value. */
  static holderOf(catalog, number, role) {
    const holder = catalog ? catalog.holder(role) : null;
    return holder?.commands?.[String(number || "")] ? holder : null;
  }

  /** A value as the controller reads it into a role's word (`BuildValue::read`): a switch "true" or "false", a word without its edge
   *  spaces, a number by its figures; null for no value — none, or a word of nothing but spaces. */
  static placed(value) {
    return value && typeof value === "object" && ["card", "ram", "ssd"].includes(value.place);
  }

  static valueWord(value) {
    if (AliasRoles.placed(value)) value = value.value;
    if (typeof value === "boolean") return String(value);
    if (typeof value === "number") return Number.isFinite(value) ? String(value) : null;
    if (typeof value !== "string") return null;
    const word = value.trim();
    return word === "" ? null : word;
  }

  /** The role words laid on a build on values; null for a build on fields. */
  laid() {
    const laid = this.config[AliasRoles.KEY];
    return laid && typeof laid === "object" && !Array.isArray(laid) ? laid : null;
  }

  /** Whether the build stands on values: the controller laid its role words on its config. */
  onValues() {
    return this.laid() !== null;
  }

  /** Whether an alias holds `role` on this build: it is among the laid words of a build on values, or its engine keeps it in a field. */
  held(role) {
    const laid = this.laid();
    return laid ? Object.hasOwn(laid, role) : AliasRoles.fields(this.row, role).length > 0;
  }

  /** What the build keeps for `role` as it stands, for a place that reads it as it read the field (a number, a switch): the laid word of a
   *  build on values (null: unset), the value of the role's field of a build on fields; undefined where no alias holds the role. */
  raw(role) {
    const laid = this.laid();
    if (laid) return Object.hasOwn(laid, role) ? laid[role] : undefined;
    const field = AliasRoles.field(this.row, role);
    return field ? this.config[field] : undefined;
  }

  /** The answer for `role`: {answer: WORD, word}, {answer: UNSET, word: ""} or {answer: NO_HOLDER, word: ""}. */
  value(role) {
    if (!this.held(role)) return { answer: AliasRoles.NO_HOLDER, word: "" };
    const word = AliasRoles.wordOf(this.raw(role), AliasRoles.NOUGHT_SAID.includes(role));
    return word ? { answer: AliasRoles.WORD, word } : { answer: AliasRoles.UNSET, word: "" };
  }

  /** The word the build gives `role`; "" where it gives none or no alias holds the role (`value` tells the two apart). */
  word(role) {
    return this.value(role).word;
  }

  /** Whether the build switches `role` on. */
  on(role) {
    return AliasRoles.ON.includes(this.word(role).toLowerCase());
  }

  /** The two words of a role kept in a pair of fields (the K and V halves of a cache), the second the first where the build says one:
   *  a build on values gives the role one value for both. */
  pair(role) {
    const first = this.word(role);
    const second = AliasRoles.fields(this.row, role)[1];
    if (this.onValues() || !second) return [first, first];
    return [first, AliasRoles.wordOf(this.config[second], AliasRoles.NOUGHT_SAID.includes(role))];
  }

  /** Of `roles`, the ones no alias holds on this build: what a reckoning took as an empty field, and says so. */
  unheld(roles) {
    return (roles || []).filter((role) => !this.held(role));
  }

  /** The key of a role's name in the page's languages: one in each (scripts/check_alias_roles.py). */
  static nameKey(role) {
    return `aliasRoles.${role}.name`;
  }

  /** A role's name in the reader's language, by the page's `t` (i18n.js), handed in as `EngineWords.label` takes it: this file reads no
   *  table. Its ID where no language names it — a role of a newer controller. */
  static name(role, t) {
    const key = AliasRoles.nameKey(role);
    const said = t(key);
    return said && said !== key ? said : String(role);
  }

  /** What a reckoning says of the roles it took as an empty field because no alias holds them (`unheld`, the controller's `rolesUnheld`):
   *  their names, never a nought in their place. "" where it took none. */
  static unheldWords(roles, t) {
    const named = (roles || []).map((role) => AliasRoles.name(role, t));
    return named.length ? t("aliasRolesUnheld", { n: named.length, roles: named.join(", ") }) : "";
  }

  /** What a write of role words into a build on values left out (`said`: `{ unheld, refused }`, the form's CellForm.write or placeRoles),
   *  on engine ID `id`: each role no alias holds there (`unheld`) and each word its holder refuses (`refused`, `{ role, word }`), with the
   *  words that name it, by the page's `t`. The one naming of the form's writers (#651 step 5): the model's insight draws it, a writer's
   *  toast says it (CellForm.unwrittenWords). [] where nothing was left out. */
  static unwritten(said, id, t) {
    return [...(said?.unheld || []).map((role) => ({ state: "unheld", words: t("bvRoleUnheld", { role: AliasRoles.name(role, t), id }) })),
      ...(said?.refused || []).map(({ role, word }) => ({ state: "refused",
        words: t("bvRoleRefused", { role: AliasRoles.name(role, t), word, id }) }))];
  }

  /** A refusal's parameters as the reader reads them (i18n.js `errorWords`): the role the controller names by its ID (`aliasRoleNoHolder`,
   *  `aliasRoleNoField`, rust/crates/admin/src/domain/aliases/role_values.rs) said by its name. */
  static namedIn(params, t) {
    return params && typeof params.role === "string" ? { ...params, role: AliasRoles.name(params.role, t) } : params;
  }
}
