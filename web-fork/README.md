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
| `patches/gravecord-wasm.patch` | the changes to the existing `dc-*` crates (gateway, intl, auth) |

Note: `crates/dc-webhttp` (the fetch/WebSocket transport) is part of the patch
as a new crate.

## Verified state (2026-12-06)

- `cargo check -p app-web --target wasm32-unknown-unknown` — passes on the
  workspace's pinned stable Rust 1.98.1 (single-threaded; no nightly needed).
- Release wasm builds; the shell paints in a real browser (headless Edge,
  WebGL fallback when WebGPU is unavailable).
- **Login flow verified end to end against a mock Spacebar-shaped API**:
  `GET /users/@me` → `signed in as …` + `GET /users/@me/guilds` → guild list,
  rendered through GPUI.
- **Endpoint switch verified**: URL params (`?api=`/`?gateway=`/`?cdn=`) >
  saved choice (localStorage) > Discord; both directions exercised in a browser.
- Desktop unaffected: `cargo check` passes for the changed crates and for
  `gravecord` itself under vcvars64.

## Known blockers (next milestones)

- **Gateway runtime not verified.** `dc-gateway` compiles for wasm (WebSocket
  transport, gateway_url override, connect-timeout removal, `web_time` clock),
  but a live connect is blocked on one remaining refactor: the session's
  heartbeat/cadence machinery uses tokio's time driver, which needs a tokio
  runtime that the `wasm_bindgen_futures::spawn_local` architecture does not
  provide. The `token` also needs a mock that speaks the `zstd-stream` framing.
  Known remaining piece: swap the heartbeat interval timers for
  `gloo_timers` (the backoff wait in `web-fork` already does this).
- No token-login UI yet (token comes from the URL fragment `#t=`).
- dc-state/UI wiring (guilds render as plain lines, not a real list).
- Voice: out of scope for milestone 1; see the roadmap in the repo README.