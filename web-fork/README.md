# web-fork — gravecord's wasm web client (milestone 1)

This is the in-progress fork that turns gravecord into a browser client for a
self-hosted [Spacebar](https://github.com/spacebarchat)-compatible server. It
is **not** a standalone crate: it lives inside a gravecord checkout and builds
against that workspace's vendored GPUI (`vendor/zed`, pinned + patched) and the
`dc-*` crates.

## What is here

| Path | What it is |
|---|---|
| `app-web/` | the wasm binary crate: entry point, login flow, session state, embedded fonts |
| `crates/dc-webhttp/` | the browser fetch/WebSocket transport replacing `dc-http`'s Chromium stack |
| `patches/gravecord-wasm.patch` | the changes to the existing `dc-*` crates (gateway, intl, auth) |

## Reproducing

Against a gravecord checkout at the same commit:

```bash
git apply patches/gravecord-wasm.patch     # gateway/intl/auth wasm ports
# copy app-web/ and crates/dc-webhttp/ into the checkout (they are new files)
```

Then, from the checkout root:

```bash
cargo build -p app-web --target wasm32-unknown-unknown --release
wasm-bindgen target/wasm32-unknown-unknown/release/app_web.wasm --out-dir web-dist --target web
python -m http.server 8081   # serve the checkout root; open /index.html
```

The page reads its server from the URL: `?api=http://host/api/v9` and the token
from the fragment `#t=<token>` (fragments are never sent to the server, so a
pasted link does not leak the token into an access log).

## Verified state (2026-12-05)

- `cargo check -p app-web --target wasm32-unknown-unknown` — passes on the
  workspace's pinned stable Rust 1.98.1.
- Release wasm builds; the shell paints in headless Edge (WebGL fallback when
  WebGPU is unavailable).
- Login flow verified against a mock Spacebar-shaped API: `GET /users/@me` and
  `GET /users/@me/guilds` fetch through `dc-webhttp` and render.
- Desktop unaffected: `cargo check -p dc-gateway -p dc-intl -p dc-auth
  -p dc-webhttp` and `cargo check -p gravecord` both pass under vcvars64.

## Known gaps (next milestones)

- **Gateway not wired yet**: `dc-gateway` now has a wasm `WebSocket` transport
  (`web_ws.rs`) and a `gateway_url` config field, but `app-web` does not
  connect to it yet — that is the next step toward a live guild/channel view.
- **No token login UI**: the token comes from the URL fragment; a real login
  form (and `dc-auth`'s flow) is not ported.
- **Voice**: out of scope for milestone 1; see the roadmap in the repo README
  (Spacebar's WebRTC path).
- **`App::spawn` does not pump on this wasm platform** — the login task is
  driven by `wasm_bindgen_futures::spawn_local` with an owned `AsyncApp`
  instead. Worth revisiting if gpui's wasm executor changes.