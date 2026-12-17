// Which pair of flash attention and V cache type llama.cpp starts with: the browser's copy of
// rust/crates/rules/src/cell_config.rs, so Apply says so before the cell crashes four times and gives up.
//
// llama.cpp keeps the V half of the KV cache in a quantized type (q8_0, q4_0 …) only with flash
// attention on; with it off the server exits at once with "quantized V cache requires flash_attn to
// be enabled". The form of a new cell offered exactly that pair (2026-10-14). The draft model's V
// cache is held to the same rule (issue #202): the engine's check stands in the context constructor,
// and the draft context takes the draft's cache types beside the very same flash-attn switch. The K
// half of either cache needs no flash attention: the engine checks the V type only. The two copies of
// the rule are held together by one table of cases (contract/kv_cache.json) that both
// run (rust/crates/admin/tests/contract.rs, scripts/test_js_kv_cache.py).
import { AliasRoles } from "./alias-roles.js";

export class KvCache {
  //: The cache types that hold plain numbers, so need no flash attention. "" is the type left
  //: unsaid: llama.cpp's own default, f16.
  static PLAIN = ["", "f32", "f16", "bf16"];

  //: The caches whose V half the rule reads, in the order it refuses: the model's own cache, then
  //: the draft's. One order for both copies of the rule. A build says them by role (#650 step 3,
  //: AliasRoles): on fields, the V half is the second field of the role (CACHE_TYPE_V).
  static V_ROLES = [AliasRoles.KV_CACHE, AliasRoles.DRAFT_KV_CACHE];

  // The first cache build `roles` (an AliasRoles reading) pairs with flash attention OFF, and its
  // quantized V type; null when every pair starts. Off means said and not a yes: flash attention
  // left unsaid is not a choice, llama.cpp then decides.
  static refusedPair(roles) {
    const flash = roles.word(AliasRoles.FLASH_ATTENTION).toLowerCase();
    if (!flash || AliasRoles.ON.includes(flash)) return null;
    for (const role of KvCache.V_ROLES) {
      const kind = roles.pair(role)[1].toLowerCase();
      if (!KvCache.PLAIN.includes(kind)) return { role, kind };
    }
    return null;
  }

  // The cache's role this build pairs with flash attention OFF, or "" when every pair starts.
  static refusedRole(roles) {
    return KvCache.refusedPair(roles)?.role || "";
  }

  // The quantized V cache type this build pairs with flash attention OFF, or "" when the pair is fine.
  static refusedType(roles) {
    return KvCache.refusedPair(roles)?.kind || "";
  }
}
