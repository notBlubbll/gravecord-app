# web/ — gravecord in the browser (GPUI on wasm)

This is the **real gravecord client** compiled to `wasm32-unknown-unknown`: the same `app/`
crate the desktop binary uses (login view, shell, stores, chat UI), with the OS-only pieces
gated out and replaced by browser equivalents. It is not the GPUI counter demo.

## Layout

| Path | What it is |
|---|---|
| `app/` | the client. One module tree for both targets; `run_client()` is the wasm entry, `main.rs` the desktop one. |
| `app-web/` | the milestone-1 wasm shell (own endpoint picker). Kept for the demo/experiments; the real client does not use it. Also carries the bundled fonts. |
| `crates/dc-http-wasm/` (package `dc-http-web`) | the browser's `dc_http` facade: `fetch`-backed `Client`, public/limited/conditional GETs, asset + CDN URL rewriting. |
| `crates/reqwest-web/` | the browser's `reqwest` facade (URL, Method, StatusCode, headers, body). |
| `crates/dc-webhttp/` | earlier browser transport used by the demo. |
| `vendor/zed/` | pinned GPUI checkout (patched for wasm); set up by `scripts/setup-vendor.ps1`. |
| `serve-web.py` + `asset_proxy.py` | dev server: static files, COOP/COEP, and the same-origin asset proxy. |
| `build-real-web.bat` | builds the real client and runs `wasm-bindgen`. |
| `index-app.html` | the page that loads it, with the sign-in card. |

## Prerequisites

- Rust **stable 1.98.1** with the `wasm32-unknown-unknown` target
  (`rustup target add wasm32-unknown-unknown`).
- **`wasm-bindgen-cli` 0.2.130** — the CLI's schema must match the `wasm-bindgen` crate
  exactly. `build-real-web.bat` installs that version itself.
- Python 3 for the dev server.
- ~20 GB free disk while the wasm graph compiles (the debug artifact is ~190 MB).
- The fork's source: upstream gravecord with `patches/gravecord-fork.patch` applied, or this
  fork's checkout. The pinned `vendor/zed` tree is required (GPUI is not from crates.io).

## Build

From the gravecord checkout:

```bat
build-real-web.bat
```

What the script sets, and why:

| Setting | Why |
|---|---|
| `SPACEBAR_ORIGIN=http://127.0.0.1:8081` | `crates/dc-proto/build.rs` bakes the web-asset origin as the dev server, so `/assets/*` (icons, fonts, sounds, emoji sheets) is same-origin through the proxy. |
| `RUSTFLAGS=-C link-arg=-zstack-size=16777216` | The real Root view's render frames exceed wasm-ld's 1 MiB stack; the first draw traps as `memory access out of bounds`. |
| `RUSTC_WRAPPER=` | sccache's server has been dying on the app crate ("error reading compile response from server"); the wasm build compiles directly. |
| `CARGO_PROFILE_DEV_DEBUG=0`, `CARGO_PROFILE_DEV_INCREMENTAL=false` | Keeps the first artifact small and avoids huge incremental intermediates. |
| `wasm-bindgen-cli 0.2.130` | Version must match the crate's bindgen schema. |

Output:

```
target/wasm32-unknown-unknown/debug/gravecord.wasm   (input)
web-dist-app/gravecord.js                            (wasm-bindgen glue)
web-dist-app/gravecord_bg.wasm                       (the client)
```

`index-app.html` imports `./web-dist-app/gravecord.js` and calls `run_client()`.

## Run

```powershell
python serve-web.py
# http://127.0.0.1:8081/index-app.html
```

`serve-web.py` adds `Cross-Origin-Opener-Policy: same-origin` and
`Cross-Origin-Embedder-Policy: require-corp` (WebGPU/SharedArrayBuffer), sniffs `.wasm`, and
routes `/assets/` + `/content-assets/` through `asset_proxy.py`:

| Route | Upstream |
|---|---|
| `/assets/<file>` | `https://discord.com/assets/<file>` |
| `/content-assets/<file>` | `https://cdn.discordapp.com/assets/content/<file>` |

The proxy caches to `%LOCALAPPDATA%\gravecord\asset-proxy`, refuses redirects, bounds the body
to 10 MiB and only allows Discord's asset hosts.

## Signing in

The page has a sign-in card (hidden when a token is already stored):

- **Email/username + password** → `POST {instance}/api/v9/auth/login`, stores the returned token.
- **Account token** → stored directly.
- Either way the token goes to `localStorage["gravecord.token"]` and the page reloads into the
  client.

`index-app.html#t=<token>` also signs in without storing the token (the fragment is never sent
to a server). The wasm `Store` (shell.rs) keeps per-account tokens in `localStorage` under the
desktop's target names (`gravecord/session`, `gravecord/account-<id>`), which is what makes
Switch Accounts work in the browser.

## What the wasm port had to change (architecture notes)

- **One module tree.** `app/src/lib.rs` holds every module; `main.rs` is a 12-line desktop bin.
  `run_client()` starts the same `Shell` the desktop does, with a unit network handle.
- **Facades, not ports.** `dc-http` and `reqwest` are path dependencies on `dc-http-web` /
  `reqwest-web`; those crates re-export the real crates on native and provide fetch-backed
  implementations on wasm. Call sites are unchanged.
- **No runtime, no threads.** tokio is only used for channels; the session future runs on
  `wasm_bindgen_futures::spawn_local`, and `spawn_blocking` goes through `app/src/blocking.rs`
  (inline on wasm). `tokio::time` is replaced by `app/src/net_time.rs` (gloo timers) and
  `std::time::Instant`/`SystemTime` by `crate::clock` (`web_time`), because both panic on
  wasm32-unknown-unknown.
- **Gateway.** The browser asks for an uncompressed socket (no `compress=zstd-stream`) and
  decodes ETF/JSON frames directly; the native zstd inflater is cfg'd out. The voice gateway is
  not used yet (see gaps).
- **Fonts.** The official `gg sans`/`gg mono` are decoded from `.woff2` at runtime on desktop
  with `wuff`, which a page cannot run. The decoded faces are bundled in
  `app-web/fonts/gg/` and registered by `run_client`.
- **Icons.** The desktop's `AssetSource` reads `app/assets`; the page has no folder, so
  `app/build.rs` embeds the tree (1,259 files, ~1.6 MB) and `run_client` installs an
  `EmbeddedAssets` source.
- **Images.** URLs built for `cdn.discordapp.com` / `media.discordapp.net` are rewritten to the
  instance CDN (`pin::MEDIA_HOST`), and Discord web assets to the local proxy, in
  `dc-http-web::fetch_public*`. The 16 MiB wasm stack is set in `build-real-web.bat`.
- **Sounds.** `sounds.rs` keeps its API; on wasm the `web_sound` backend decodes with the
  browser's `decodeAudioData` and plays through WebAudio (gain per sound, `stop` via the source
  node). Custom plugin sound files and capture-run traces stay desktop-only.

## Known gaps

- **Voice/WebRTC:** a browser engine exists (`app/src/voice_web.rs`): voice gateway identify →
  `select_protocol` with `protocol: "webrtc"` and an SDP offer → server SDP answer →
  `RTCPeerConnection` with `setup=passive`, mic capture (listen-only when the mic is denied),
  heartbeats and speaking updates. **Not usable against the current instance yet:** joining a
  voice channel reaches the voice gateway, but the server did not complete the browser handshake
  during testing (`createOffer`/SDP/ICE stage), so the UI shows "Disconnected". Desktop voice
  (`dc-voice`, UDP/RTP) is unaffected and remains the working path.
- **Screen share / camera / clips:** native capture and encoders are not in the wasm graph.
- **Notifications, tray, hotkeys, credential keyring:** not available in a page.
- Large builds and the 190 MB debug wasm are expected; a release wasm build is not wired yet.
- The UI persists `storage.json` in memory only (no filesystem); account tokens are the part
  that persists, via `localStorage`.

## Troubleshooting

| Symptom | Cause / fix |
|---|---|
| `it looks like the Rust project ... different bindgen format` | `wasm-bindgen-cli` version ≠ crate. Install 0.2.130. |
| `rustc-LLVM ERROR: IO failure on output stream: no space on device` | Disk full. Clean `%LOCALAPPDATA%\Mozilla\sccache`, `target/debug`, old wasm artifacts. |
| `sccache: error ... Failed to read response header` | sccache server died; the script sets `RUSTC_WRAPPER=` already, or run `sccache --stop-server`. |
| Canvas stays 1×1, console repeats `RefCell already borrowed` | A panic trapped inside the launch draw (left the App borrow set). Look for the first `panicked` line; a wasm-unsafe thread / tokio call is the usual cause. |
| `Format error decoding Jpeg ... Illegal start bytes:3C21` | An asset URL returned HTML (404 page). Check the proxy upstream / path rewrite. |
| `time not implemented on this platform` | A `std::time::Instant::now()`/`SystemTime::now()` slipped into a wasm path; use `crate::clock`. |
| `memory access out of bounds` at first draw | wasm stack too small; build with the 16 MiB `link-arg`. |
| `there is no reactor running` | `tokio::time`/`spawn_blocking` on wasm; use `net_time`/`blocking`. |
| Images/icons blank | Check `performance.getEntriesByType('resource')` for `cdn.rory` vs `cdn.discordapp.com`; ensure the URL rewrite is active and the dev proxy is up. |

## Verified state (2026-12-07)

- Logged-in client in Chromium: gateway READY, guilds/channels, message history and sending,
  DMs, avatars/guild icons/channel icons/emoji sheets, `gg sans`/`gg mono`, copy/paste, sign-in
  card and `#t=` links, and UI sounds decoded/played through WebAudio (verified: the `mute`
  sound fetched and played, `2ch 48000Hz`).
- Zero panics in normal use; the wasm checks that caught the remaining traps were: the clock
  panics, `spawn_blocking`, the gateway's zstd inflater, thread-spawning save paths, and the
  1 MiB stack.
