# Qwen Cabinet Bridge

A Chrome extension (Manifest V3) that hands your signed-in QwenCloud session to your
Caravan controller, so the board can read the Token Plan's credits — the remainder, the
total, the reset date — and show them on the account's card.

The name is the board's own: every language of the pairing window calls it
*Qwen Cabinet Bridge* (`cabinetPairStepExtension`).

## Why an extension

QwenCloud's personal cabinet API answers only to the browser's signed-in cookies. No API
key reaches it, and a headless sign-in is stopped by the provider's bot checks. The board
therefore asks the owner's browser once: you sign in to QwenCloud as usual, and this
extension passes the session cookies to the controller you paired it with. The night
discounts need no session at all — they stand even when the cabinet session expires.

## Install (once per browser)

1. Open `chrome://extensions`, turn on **Developer mode** (top right).
2. **Load unpacked** → pick this folder (`deploy/browser-extension/qwen-cabinet-bridge`).
3. Pin the puzzle-piece icon if you like; the popup is the whole interface.

## Pair (once per account)

1. On the board: **Model servers → Cloud accounts → your QwenCloud account →
   Sign in to the cabinet**. The board shows a pairing code, good for ten minutes.
2. In the extension popup: type the board's address (your controller, e.g.
   `https://caravan.example.com`) and the code, press **Pair**. Chrome asks to allow the
   extension to talk to that address — allow it; this is the only permission asked at
   runtime, and only for the controller you named.
3. Press **Open QwenCloud** and sign in there. The extension notices the sign-in by itself
   and sends the session; the board's window finishes on its own and the credits appear.

Already signed in? Step 3 is unnecessary — **Pair** claims the code immediately.

Afterwards the extension keeps the session fresh: it re-sends the cookies when the
QwenCloud sign-in changes and every 30 minutes while the browser runs. **Send now** does
it by hand; the popup says when the last send was.

## What leaves the browser

Only the Cookie header of `qwencloud.com` and `alibabacloud.com` (the sign-in lives on
both), only to the controller address you typed, only on a pairing, a sign-in or a
refresh. No other site is read, no other address is called. The pairing token the
controller hands back is stored in the extension's local storage, next to the address.

**Forget** drops the pairing — the token, the code, the account name. The controller
address stays; it is not a secret. To end the session on the controller side too, use
**Sign out of the cabinet** on the board.

One pairing per browser profile: the extension holds one controller account. A second
QwenCloud account pairs in another browser profile, or uses the board's paste fallback.

## Without the extension

The board's cabinet window has a fallback: paste the `Cookie` header of a signed-in
QwenCloud tab (or its whole *Copy as cURL*) and press **Take the session**. That session
is not refreshed automatically — when it expires, paste again or pair the extension.

## Development

The background's decisions are pinned by value in `scripts/test_js_bridge.py` (node, no
browser needed): the cookie merge and its priority, claim vs refresh, the dead-code and
dead-token verdicts, the debounce, the alarm. The wire contract it pins is the
controller's `POST /api/cabinet-bridge/session` (`rust/crates/admin/src/cloud/cabinet.rs`).