# web-fork — gravecord's wasm web client (milestone 1)

This is the in-progress fork that turns gravecord into a browser client for a
self-hosted [Spacebar](https://github.com/spacebarchat)-compatible server. It
is **not** a standalone crate: it lives inside a gravecord checkout and builds
against that workspace's vendored GPUI (`vendor/zed`, pinned + patched) and the
`dc-*` crates.

## Endpoints are a compile-time switch, not edits

`crates/dc-proto/build.rs` generates the four network endpoints into
`$OUT_DIR/generated_pin.rs`; `src/pin.rs` includes it. Every build — desktop or
wasm — therefore carries exactly the endpoints it was compiled for, and a bad
value fails the build instead of failing at runtime:

```text
SPACEBAR_API_BASE   default https://api.rory.server.spacebar.chat/api/v9
SPACEBAR_GATEWAY    default wss://gateway.rory.server.spacebar.chat:443
SPACEBAR_CDN        default cdn.rory.server.spacebar.chat
SPACEBAR_ORIGIN     default https://spacebar.chat
SPACEBAR_APP_TITLE  default "Spacebar" (window title + resource metadata)
```

Change one variable and rebuild — REST, gateway WebSocket, CDN fetches
(attachments, avatars) and the app name all follow. The default is the public
Spacebar instance, probed live (`/api/v9/gateway` returns the gateway above;
`/ping` identifies "Spacebar Staging Official").

## What is here

| Path | What it is |
|---|---|
| `app-web/` | the wasm binary crate: entry point, endpoint switch, login flow, session state, embedded fonts |
| `crates/dc-proto/build.rs` | the compile-time endpoint generator |
| `patches/gravecord-wasm.patch` | the changes to the existing `dc-*` crates (gateway, intl, auth, webhttp, pin) |

## Verified state (2026-12-06)

- `cargo check -p app-web --target wasm32-unknown-unknown` — passes on the
  workspace's pinned **stable** Rust 1.98.1 (no nightly needed).
- Desktop unaffected: `cargo check` passes for the changed crates and for
  `gravecord` itself under vcvars64; the release binary carries the Spacebar
  endpoints and the "Spacebar" name (checked in the exe).
- **REST verified against the live Spacebar instance**: a fetch of `/users/@me`
  returns the instance's own answer (HTTP 400 for an invalid token).
- **Gateway verified against the live Spacebar gateway** (transport level):
  the session opens the WebSocket, enters `drive()`, and stays connected for
  the whole test with no panics and no reconnect storm. IDENTIFY → READY →
  GUILD_CREATE needs a **valid token** on the instance to exercise.
- Browser shell paints (headless Edge, WebGL fallback); the full login flow was
  verified against a local mock API with the same code path.

Two wasm-only bugs found and fixed:

1. `tokio::time::*` has no time driver outside a runtime and its clock falls
   back to the panicking `std::time::Instant` on wasm — the session now uses
   `web_time` plus a per-target `Timer`.
2. `setTimeout`'s delay is signed 32-bit: the session's "never" arm
   (`u64::MAX / 4` s) wrapped negative, fired instantly, and reconnect-stormed —
   now clamped to `i32::MAX`.

## Known gaps

- Live IDENTIFY → READY is untested for want of a valid token.
- No token-login UI (the token comes from the URL fragment `#t=`).
- Guilds render as plain lines, not a real list; `dc-state` is not wired.
- Discord-only extras stay on Discord hosts by design: game-detection
  manifests, emoji sprite sheets, the QR remote-auth socket.
- Diagnostic `[gw]` console logs are still compiled in.
- Voice: out of scope for milestone 1.