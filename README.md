# gravecord-web

> **Roadmap: a webapp for a [Spacebar](https://github.com/spacebarchat)-compatible
> server.** Phase 0 (this repo today): the verified build workflow for the
> Windows client + the GPUI-on-wasm proof of concept. Phase 1: fork gravecord
> to a wasm target — text/presence web client against a self-hosted Spacebar
> server. Desktop plugins and OS-integration features (tray, hotkeys, game
> detection, overlay) are out of scope. Details under *Roadmap* below.

GPUI-on-WebAssembly web port + the **full, verified build workflow** for both
targets:

| target | status (verified 2026-12-05) |
|---|---|
| Windows desktop build of gravecord (from source) | ✅ builds, runs, login window renders |
| Web — single-threaded (<http://127.0.0.1:8080/index.html>) | ✅ renders, interactive |
| Web — multithreaded (<http://127.0.0.1:8080/mt.html>) | ✅ renders, interactive, SharedArrayBuffer live |

## Scope: what is and is not on the web

[gravecord](https://github.com/LoreanXavier/gravecord) is a native Windows
Discord client: its ~20 `dc-*` crates wrap WASAPI, Media Foundation, WebView2
COM, named pipes, Credential Manager, system hotkeys — **there is no wasm path
for the application itself**, and no amount of patching changes that. What
*does* build to wasm is its UI framework, **GPUI** (Zed's renderer). So this
repository contains:

- a **working GPUI web application** (`web-demo/`) built against the same
  pinned Zed commit gravecord vendors, in two variants (single-threaded and
  multithreaded), as the proof-of-web for the framework layer;
- **the complete build workflow and documentation** for gravecord on Windows
  (`desktop/` + the sections below), which is where the real work was.

### "Can't the real client just build for wasm?" — the actual wall

Attempted, 2026-12-05: `cargo build --target wasm32-unknown-unknown -p
gravecord` (with `getrandom`'s `js` feature enabled and the MSVC toolchain
present). Three dependency-level walls, in order:

1. `getrandom` — refused on wasm without its `js` feature. Flippable:
   `getrandom = { version = "0.2.17", features = ["js"] }`.
2. `aho-corasick` — builds C code through the `cc` crate; the MSVC host
   toolchain cannot target `wasm32-unknown-unknown` (no wasm sysroot).
3. `mio` — **refuses the target outright**, inside the crate itself:
   `compile_error!("This wasm target is unsupported by mio. If using Tokio,
   disable the net feature.")` — this comes from gravecord's
   tokio/wreq-based networking, whose `net` feature is not droppable from the
   outside.

Behind those sit the `dc-*` crates' direct Win32 calls (WASAPI, Media
Foundation, WebView2, Credential Manager), which have no wasm equivalent at
all. Making the client itself web-runnable is a re-architecture (browser
WebTransport/WebRTC transport, WebCodecs media, IndexedDB credential store),
not a build-flag change.

Three of those blockers are structural, not effort:

1. **CORS**: Discord's API and Gateway send no browser CORS headers, so a page
   cannot call Discord directly — a relay proxy would be required, which
   contradicts gravecord's "talks only to Discord, no gravecord server" design.
2. **No UDP, no custom TLS**: the voice stack (RTP/UDP + DAVE) and wreq's
   Chrome-ClientHello TLS stack cannot exist behind `fetch()`/`WSS`.
3. **No OS surface**: global push-to-talk, tray, game detection, overlay,
   credential store — browsers deliberately do not expose these.

Zed itself, with a full company behind gpui, keeps gpui's wasm platform as an
experiment/demo surface rather than a product — the same tier this repository
targets.

## Roadmap: targeting Spacebar instead

### Milestone 1 status (2026-12-05): text client, transport proven

The fork is under `web-fork/` (see its README). What is built and verified:

- `app-web` — a wasm binary crate in the gravecord workspace; the page paints
  in a real browser (WebGL fallback when WebGPU is unavailable).
- `dc-webhttp` — the browser `fetch`/WebSocket transport replacing `dc-http`'s
  Chromium TLS stack, with `dc-http`'s 429 retry semantics.
- Login flow verified end to end against a mock Spacebar-shaped API:
  `GET /users/@me` → `signed in as …`, `GET /users/@me/guilds` → guild list,
  rendered through GPUI.
- `dc-gateway` ported to wasm (WebSocket transport, `gateway_url` config,
  ruzstd decompression), `dc-intl` on ruzstd, `dc-auth` on localStorage.
- Desktop unaffected: `cargo check` passes for the changed crates and for
  `gravecord` itself under vcvars64.

Not yet: the gateway connection (next step), a token-login UI, voice.

That wall holds against **discord.com** — where the server, the voice fleet,
and the whole TLS story belong to someone else. The project this repository
is actually pointed at is a **self-hosted
[Spacebar](https://github.com/spacebarchat) server**: an AGPL-3.0,
Discord-compatible platform (API + Gateway + CDN **+ WebRTC** + admin
dashboard) that you control end to end. Talking to your own server dissolves
all three structural blockers:

| Blocker against discord.com | Against a self-hosted Spacebar server |
|---|---|
| Discord sends no CORS headers | your API server sets them (or front it with the same proxy the REST client uses) |
| TLS fingerprinting / no UDP | browser uses plain WSS/fetch; voice rides the server's WebRTC path instead of raw RTP |
| no OS surface | tray/hotkeys/overlay/game-detect are desktop-only features, dropped by scope |

### Phase 1 — text/presence web client (the achievable 80%)

Fork gravecord with a wasm workspace target; keep `dc-state`, `dc-markdown`,
`dc-intl`, `dc-tokens` and the app's UI screens; replace the platform-coupling
crates:

- **`dc-gateway` transport**: native WebSocket → WSS. The ETF/zstd-stream
  framing is pure Rust (`ruzstd` for decompression — no C toolchain on wasm).
- **`dc-http`**: wreq/tokio stack → `fetch` bindings behind the same client
  surface; `X-Super-Properties` headers are set client-side already.
- **`dc-auth`**: Credential Manager → IndexedDB (note the
  token-in-browser-storage threat model in the fork's README).
- **Drop from the web target**: `dc-winaudio`, `dc-webhost`, `dc-rpc`,
  `dc-overlay`, `dc-hotkey`, `dc-detect`, `dc-setup`, `dc-release`, the
  328-plugin registry, and the UI paths those drive.
- **Reuse verbatim**: the vendored, patched GPUI (the `Instant` fix + WebGPU
  boot in `patches/zed-wasm.patch`), embedded fonts, and this repository's
  COOP/COEP serve recipe.

### Phase 2 — voice and screen share

Browsers still cannot emit raw RTP, so voice is not a wasm port but a server-side
piece: Spacebar's server already ships a WebRTC path, so the fork's voice
engine becomes WebAudio capture + a Spacebar voice session bridged to the
browser's media tracks (DAVE E2EE ports unchanged — `libcrux` is pure Rust and
wasm-clean). Screen share uses `getDisplayMedia` into the same path.

### Phase 3 — out of scope permanently

Game detection, the in-game overlay, named-pipe Rich Presence, global
push-to-talk, tray/single-instance: these are things a sandboxed page cannot
do, not things a port can do.

### Licensing note

The client fork stays gravecord-licensed (GPL-3.0-or-later) plus this repo's
MIT demo code. Spacebar's **server** is AGPL-3.0: that obliges anyone
operating or modifying the server, not clients that merely talk to it.

## Repository layout

```
web-demo/            the web port (Rust -> wasm32, HTML host, COOP/COEP server)
  fonts/             embedded IBM Plex Sans + Lilex (OFL), registered at runtime
  pkg-single/        built single-threaded output (wasm + JS glue)  [artifact]
  pkg-mt/            built multithreaded output (wasm + JS glue)    [artifact]
```
patches/zed-wasm.patch    this repo's wasm patch on top of the pinned Zed checkout
patches/gpui.patch        gravecord's own patch for that Zed revision (required)
scripts/setup-vendor.ps1  clones Zed at the pinned rev and applies both patches
desktop/build-vcvars.bat gravecord Windows build wrapper (MSVC environment)
desktop/repair-windows-sdk.ps1  fixes the SDK registration this machine had broken
LICENSE / NOTICE
```

## Web: quick start

Prerequisites:

```powershell
rustup toolchain install nightly-2026-10-14-x86_64-pc-windows-msvc
rustup target add wasm32-unknown-unknown --toolchain nightly-2026-10-14-x86_64-pc-windows-msvc
rustup component add rust-src --toolchain nightly-2026-10-14-x86_64-pc-windows-msvc
cargo install wasm-bindgen-cli --version 0.2.130
```

Build (GPUI is pinned to Zed `b5cd310b3b54dfc659fcc06453e6358843dfe216`):

```powershell
pwsh -File scripts/setup-vendor.ps1
cd web-demo

# multithreaded (default: real web-worker threads via SharedArrayBuffer)
cargo build --target wasm32-unknown-unknown --release
wasm-bindgen target/wasm32-unknown-unknown/release/gpui_web_demo.wasm --out-dir pkg-mt --target web

# single-threaded
cargo build --target wasm32-unknown-unknown --release --no-default-features
wasm-bindgen target/wasm32-unknown-unknown/release/gpui_web_demo.wasm --out-dir pkg-single --target web
```

Serve with cross-origin isolation (required for threads/WebGPU):

```powershell
python web-demo/serve.py   # http://127.0.0.1:8080 -> /index.html, /mt.html
```

The toolchain pin (`rust-toolchain.toml`) and the wasm link flags
(`.cargo/config.toml`: atomics, bulk-memory, shared memory, TLS exports,
`build-std`) mirror Zed's own `gpui_web/examples/hello_web` recipe.

## Desktop: build gravecord from source (Windows)

```powershell
git clone https://github.com/LoreanXavier/gravecord gravecord
cd gravecord
git clone https://github.com/zed-industries/zed vendor/zed
git -C vendor/zed checkout b5cd310b3b54dfc659fcc06453e6358843dfe216
git -C vendor/zed apply ../patches/gpui.patch   # gravecord's own patch
desktop\build-vcvars.bat ..\gravecord            # from this repo's root
```

`build-vcvars.bat` sources `vcvars64.bat` (VS 2022 BuildTools, SDK
10.0.22621.0) and sets the extras every build script on this project needs:

- `LIBCLANG_PATH` — LLVM's libclang (bindgen/BoringSSL)
- `CMAKE_GENERATOR=Visual Studio 17 2022` — without it cmake picks the newest
  VS instance (a VS 18 Insiders on this machine) and fails on the missing SDK
- `VCINSTALLDIR` / `WindowsSdkDir` / `WindowsSDKVersion` — bindgen's libclang
  has no auto-discovery on this machine and panics on `stdlib.h` without them

Then run (release builds require the **portable layout** — `gravecord.exe`
next to `app/assets`; the "search up from cwd" fallback is debug-only):

```powershell
Copy-Item app\assets target\release\app\assets -Recurse
.\target\release\gravecord.exe
```

Prerequisites and gotchas, all discovered the hard way:

| requirement | note |
|---|---|
| VS 2022 BuildTools + **Desktop development with C++** | without `cl.exe`/`link.exe` nothing builds |
| Windows 10 SDK **10.0.22621.0** | this machine had the files but broken registration → `desktop\repair-windows-sdk.ps1` (elevated): registers `InstalledSDKs` (both views), the 64-view `Microsoft SDKs\Windows\v10.0` key, and restores `Kits\10\sdkmanifest.xml` |
| cmake ≥ 4, NASM | NASM's path must not contain "Microsoft" (cmake then picks the wrong runtime settings) — a WinGet default tripwire |
| LLVM with `libclang` | for bindgen |
| Rust 1.98.1 (pinned by gravecord) | `rustup toolchain install 1.98.1-x86_64-pc-windows-msvc` |
| PATH order | Git's `usr\bin\link.exe` shadows MSVC's `link.exe` in a plain shell — build inside vcvars (the wrapper does this) |

## Faster future builds

`~/.cargo/config.toml` on the reference machine:

```toml
[build]
rustc-wrapper = "sccache"          # rebuilds on cache hits (7s vs 23m observed)

[target.x86_64-pc-windows-msvc]
linker = "lld-link.exe"            # LLVM's MSVC-compatible linker

[net]
git-fetch-with-cli = true
```

## Why `patches/zed-wasm.patch` exists

The pinned Zed tree mostly shims time through `scheduler::Instant`
(`web_time::Instant` on wasm), but `gpui/src/window.rs`'s draw path calls
`std::time::Instant::now()` directly, which panics on wasm32-unknown-unknown
("*time not implemented on this platform*"). The patch routes those through
`scheduler::Instant`. On the web there are also no system fonts, so
`web-demo/src/lib.rs` registers embedded IBM Plex Sans + Lilex and pins the
tree to that family.

## Artifacts

`web-demo/pkg-single/` and `web-demo/pkg-mt/` contain the built
`wasm-bindgen` output (~16 MB each) so the pages run without a Rust build.
Rebuilding overwrites them. Note that static hosts cannot set
`Cross-Origin-Opener/Embedder-Policy`, so serve locally with `serve.py` —
the multithreaded page needs that isolation.

## License

Demo code: MIT (`LICENSE`). Third-party notices, including OFL'd fonts and
Apache-2.0'd GPUI: `NOTICE`. gravecord itself is GPL-3.0-or-later and is not
redistributed here.