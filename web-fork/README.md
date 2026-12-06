# web-fork — gravecord's wasm web client (milestone 1)

This is the in-progress fork that turns gravecord into a browser client for a
self-hosted [Spacebar](https://github.com/spacebarchat)-compatible server. It
is **not** a standalone crate: it lives inside a gravecord checkout and builds
against that workspace's vendored GPUI (`vendor/zed`, pinned + patched) and the
`dc-*` crates.

## What is here

| Path | What it is |
|---|---|
| `app-web/` | the wasm binary crate: entry point, endpoint switch, login flow, session state, embedded fonts |
| `patches/gravecord-wasm.patch` | the changes to the existing `dc-*` crates (gateway, intl, auth, webhttp) |

## Default target: the public Spacebar instance

Unless the URL says otherwise, the page talks to spacebar.chat's own public
`rory` instance — probed live: API `https://api.rory.server.spacebar.chat/api/v9`,
gateway `wss://gateway.rory.server.spacebar.chat:443` (the value the API's own
`/gateway` reply returns), CDN `cdn.rory.server.spacebar.chat`. The instance is
CORS-open by reflection, so a browser page can talk to it directly. A self-hosted
instance is selected by URL parameters, or by editing the three consts at the top
of `app-web/src/server.rs`.

URL contract: `?api=…` `?gateway=…` `?cdn=…` (first visit) and `#t=<token>`
(fragment, never sent to the server).

## Verified state (2026-12-06)

- `cargo check -p app-web --target wasm32-unknown-unknown` — passes on the
  workspace's pinned **stable** Rust 1.98.1 (no nightly needed).
- Desktop unaffected: `cargo check -p dc-gateway -p dc-intl -p dc-auth
  -p dc-webhttp` and `cargo check -p gravecord` both pass under vcvars64.
- **REST verified against the live Spacebar instance**: a fetch of `/users/@me`
  returns the instance's own answer (HTTP 400 for an invalid token — the client
  renders the server's message).
- **Gateway verified against the live Spacebar gateway** (transport level):
  the session opens the WebSocket, enters `drive()`, sends nothing until HELLO,
  and stays connected for the whole test with no panics and no reconnect storm.
  The full IDENTIFY → READY → GUILD_CREATE path needs **a valid token** (the
  public instance's account) to exercise.
- **Verified in a real browser**: the shell paints (headless Edge, WebGL
  fallback when WebGPU is unavailable); the earlier login/session flow was
  verified against a local mock API with the same code path.

Two wasm-only bugs were found and fixed along the way, both worth knowing:

1. `tokio::time::*` has no time driver outside a runtime, and its clock falls
   back to the unsupported `std::time::Instant` on wasm — the session now uses
   `web_time` and a per-target `Timer` (tokio's sleep on the desktop, the page's
   `setTimeout` in the browser).
2. `setTimeout`'s delay is a signed 32-bit number, so the session's "never"
   arm (`u64::MAX / 4` seconds) must be clamped to `i32::MAX` — otherwise it
   wrapped to a negative value, fired instantly, and reconnect-stormed.

## Known gaps (next milestones)

- The gateway's live IDENTIFY → READY flow is untested for want of a valid
  token; the transport is verified up to HELLO.
- No token-login UI yet (the token comes from the URL fragment).
- dc-state/UI wiring: guilds render as plain lines, not a real list.
- Voice: out of scope for milestone 1; see the roadmap in the repo README.
- The wasm build carries diagnostic `[gw]` console logs; remove them once the
  live flow works.