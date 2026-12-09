# gravecord-app

A **Spacebar-targeted fork of [gravecord](https://github.com/LoreanXavier/gravecord)**, the
native desktop Discord client written in Rust on GPUI — plus the wasm web client for the
same Spacebar-compatible server.

Upstream builds on **Windows and Linux** (Linux experimental; macOS unsupported). This fork
is built and verified on Windows here, and its changes are target-agnostic apart from the
wasm-specific ones.

> **Status: early.** The desktop client runs against the public Spacebar instance and the
> web client builds and renders; see each folder's README for the verified state.

> **Live web demo:** <https://notblubbll.github.io/gravecord-app/> — the real client compiled
> to WebAssembly, running against `rory.server.spacebar.chat`.

## Three targets, one fork

```
desktop/   the Windows client: build workflow + the fork's desktop-side changes
web/       the wasm web client (GPUI on wasm) + the framework demo
android/   the Rust Spacebar core (cdylib) + a minimal Gradle APK that loads it
patches/   the fork's diff against gravecord, the pinned Zed patches, and rebrand/ (JSON profiles)
scripts/   vendor setup for the pinned GPUI checkout
```

### Endpoints are a compile-time switch

Both targets read their server from **`crates/dc-proto/build.rs`**, which generates the
endpoint constants at build time:

| Variable | Default (public Spacebar `rory` instance) |
|---|---|
| `SPACEBAR_API_BASE` | `https://api.rory.server.spacebar.chat/api/v9` |
| `SPACEBAR_GATEWAY` | `wss://gateway.rory.server.spacebar.chat:443` |
| `SPACEBAR_CDN` | `cdn.rory.server.spacebar.chat` |
| `SPACEBAR_MEDIA_HOST` | defaults to `SPACEBAR_CDN` (Spacebar serves media on its CDN) |
| `SPACEBAR_ORIGIN` | `https://discordapp.com` - the **web-asset** host (fonts, icons, sounds), not the API. A loopback `http://` origin is allowed: the web build points it at `serve-web.py`, which proxies the assets same-origin (see `web/README.md`) |
| `SPACEBAR_APP_TITLE` | `Spacebar` (window title + Windows resource metadata) |

A wrong value fails the build; no source edits, no drift. REST, gateway WebSocket, CDN
media and the app name all follow the switch.

## Quick start

**Desktop** (Windows, see `desktop/README.md` for the toolchain):

```bat
git clone https://github.com/LoreanXavier/gravecord gravecord
git -C gravecord checkout f7666cf6
:: the fork patch is diffed against f7666cf6 (the 0.5.4 tip)
git -C gravecord apply ..\patches\gravecord-fork.patch
desktop\build-vcvars.bat ..\gravecord
```

**Web** (the real client on wasm; full details in [`web/README.md`](web/README.md)):

```bat
:: in the gravecord checkout, with the fork patch applied and the pinned vendor tree set up
git -C gravecord checkout f7666cf6
git -C gravecord apply ..\patches\gravecord-fork.patch
gravecord\build-real-web.bat
:: then, from the gravecord checkout:
::   python serve-web.py
::   open http://127.0.0.1:8081/index-app.html
```

A plain clone lands on the newest release; this patch is diffed against `f7666cf6` (the 0.5.4 tip), so check that commit out first. The 44 MB `upstream-nightly/gravecord-setup.exe` the merge carries is a build artifact and is deliberately not part of the patch.

The page signs in with a token (`#t=<token>`) or the built-in email/password/token card;
tokens are kept in `localStorage`. Requirements, settings and failure modes are listed in
[`web/README.md`](web/README.md) — in particular the `wasm-bindgen-cli` **0.2.130** pin and the
16 MiB wasm stack the real UI needs.

## Web demo (GitHub Pages)

<https://notblubbll.github.io/gravecord-app/> — the real client as a static site. The release
wasm is gzipped (64.9 MB → 21.1 MB) and decompressed in the page with `DecompressionStream`,
then compiled and handed to wasm-bindgen's async init. Password and token sign-in both work.

The page lives in `pages/`; `scripts/publish-pages.ps1 -Publish` rebuilds it from the release
wasm, mirrors the asset-proxy cache, and force-pushes a single `pages` branch, so the wasm never
enters `master`'s history. A small service worker gives the demo its own CDN cache namespace
(`_cb=pages`) because the instance's CDN caches media without `Vary: Origin`.

## Android

`android/` holds the Rust `spacebar-core` cdylib (dc-proto, optional dc-state) and a minimal
Gradle app that loads it. The native core builds with cargo-ndk against the NDK, then Gradle
packages it into a debug APK:

```bat
android\build.ps1
android\apk\gradlew.bat assembleDebug
```

`build.ps1` auto-detects the NDK and writes `jniLibs/arm64-v8a/libspacebar_core.so`; the Gradle
8.13 app needs JDK 21 (`JAVA_HOME`), not 25. The APK lands in `android/apk-out/` with the `.so`
packaged for arm64-v8a. See `android/README.md` for the SDK/NDK setup.

## Verified (2026-12-09)

- **0.5.4 rebase** (`f7666cf6`): the wasm client builds (171.3 MB, bound to 202.9 MB with
  wasm-bindgen 0.2.130) and renders the full UI on WebGPU and WebGL2 — DM history and composer,
  zero `cdn.discordapp.com` requests. Desktop `cargo check -p gravecord` is green.
- Desktop release binary (0.5.4, 139 MB): Spacebar endpoints compiled in, title **Spacebar**, starts and connects to the instance.
- Web: the **real client** (not the demo shell) runs in Chromium against the instance —
  gateway READY, guilds/channels, message history and sending, DMs, avatars and icons, real
  `gg sans` fonts, copy/paste, and account tokens persisted in `localStorage`.
- Web gaps: voice/WebRTC (engine written, the instance's voice server does not complete the
  browser handshake yet), screen share/camera, tray/hotkeys and native notifications are not
  usable in the browser build (see `web/README.md`).

## Licensing

Fork code: see `LICENSE` (MIT) and `NOTICE`. gravecord is GPL-3.0-or-later; GPUI (Zed) is
Apache-2.0; the embedded fonts are OFL. Spacebar's server is AGPL-3.0 (binds server
operators, not clients).
