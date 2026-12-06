# web/ — the wasm client (GPUI on wasm)

The web target is the part of the fork that compiles to `wasm32-unknown-unknown`:

| Path | What it is |
|---|---|
| `app-web/` | the wasm binary crate: endpoint switch, login flow, gateway session, embedded fonts |
| `crates/dc-webhttp/` | browser `fetch`/WebSocket transport replacing `dc-http`'s Chromium TLS stack |
| `crates/dc-proto/build.rs` | the compile-time endpoint generator (shared with the desktop) |
| `demo/` | the GPUI framework demo (counter) with built `pkg-single` / `pkg-mt` artifacts |

The endpoints come from the same `SPACEBAR_*` switch as the desktop — see the root README.
`app-web/src/server.rs` additionally resolves a per-page override from the URL
(`?api=…&gateway=…&cdn=…`), saved in `localStorage`, defaulting to the pinned instance.

## Build

Prerequisites: rustup with the pinned stable toolchain (1.98.1), `wasm32-unknown-unknown`
target, **`wasm-bindgen-cli` 0.2.130** (its schema must match the crate exactly — 0.2.129 fails
with "different bindgen format" on a 0.2.130 build), the pinned Zed checkout
(`scripts/setup-vendor.ps1`), and the gravecord checkout with
`patches/gravecord-fork.patch` applied.

```powershell
# inside the gravecord checkout, after copying web/app-web and web/crates/dc-webhttp in:
cargo build -p app-web --target wasm32-unknown-unknown --release
wasm-bindgen target/wasm32-unknown-unknown/release/app_web.wasm --out-dir web-dist --target web
```

`build-web.bat` does the same steps with the asset proxy wired in: it builds with
`SPACEBAR_ORIGIN=http://127.0.0.1:8081`, so every `/assets/*` fetch resolves to this server
instead of `discordapp.com`. API, gateway and CDN stay on the pinned instance.

Serve the checkout root and open `index.html`; the page reads its server and token from the
URL: `?api=…&gateway=…&cdn=…#t=<token>` (the token travels in the fragment, never to the
server). The GPUI demo in `demo/` has its own COOP/COEP server (`demo/serve.py`) and built
artifacts.

## Verified (2026-12-06)

- Builds on **stable** 1.98.1; the shell paints in a real browser (WebGPU fallback when
  WebGPU is unavailable).
- REST verified against the live Spacebar instance: signed in, guild list loaded.
- **Gateway verified end to end**: connect → Hello → IDENTIFY → `READY` → `READY_SUPPLEMENTAL`
  → live `PRESENCE_UPDATE` dispatches, zero reconnects. Two wasm fixes landed for it: the
  gateway URL drops `compress=zstd-stream` (the C zstd library does not compile to wasm; the
  server answers text frames), and `os_versions()` falls back to the Windows 11 shape off
  Windows — Spacebar's Ajv validation rejects the empty strings the registry-less build
  produced with a bare close `4002`.

## Known gaps

1. `tokio::time` has no time driver outside a runtime and its clock falls back to the
   panicking `std::time::Instant` on wasm — the session uses `web_time` plus a per-target
2. `setTimeout`'s delay is signed 32-bit: the session's "never" arm (`u64::MAX / 4` s)
   wrapped negative and fired instantly, reconnect-storming — clamped to `i32::MAX`.

## Assets: the dev-server proxy

The browser will not read Discord's asset hosts cross-origin (`discord.com/assets` answers
`Access-Control-Allow-Origin: https://discord.com`, and the page runs under COEP `require-corp`),
so `serve-web.py` proxies them instead — `asset_proxy.py` mirrors `spacebar-cs`'s
`CdnAssetRoutes.cs`: storage first, an allow-list in place of `ExternalRequestPolicy`, upstream
contacted directly (no redirects, no compression, 5s connect / 15s overall, bounded to 10 MiB),
a failed cache write not fatal, and `Cache-Control: public, max-age=21600, s-maxage=21600,
immutable` with `nosniff` and a sandbox CSP.

| Route | Upstream |
|---|---|
| `/assets/<file>` | `https://discord.com/assets/<file>` |
| `/content-assets/<file>` | `https://cdn.discordapp.com/assets/content/<file>` |

Build the web client against it with `SPACEBAR_ORIGIN=http://127.0.0.1:8081`, and every
`/assets/*` fetch (fonts, icons, spinners, intl catalogs, notification sounds) plus the emoji
sprite sheets become same-origin. Verified: the emoji sheet (1.25 MB) and the diversity sheet
(263 KB) fetch and cache on the first hit, and repeat hits answer from disk in ~20 ms.

## Known gaps

- Live IDENTIFY → READY untested for want of a valid token.
- ~~No token-login UI~~ — the page now has a sign-in box: paste the token, it is kept in
  `localStorage` under `gravecord.token`, and `#t=<token>` still signs in without storing it.
  Without either, the shell says "not signed in" instead of spending a request on an
  anonymous `/users/@me`.
- Guilds render as plain lines; `dc-state` is not wired.
- Diagnostic `[gw]` console logs are still compiled in.
- Voice: out of scope for milestone 1.
