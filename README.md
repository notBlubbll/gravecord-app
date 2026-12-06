# gravecord-app

A **Spacebar-targeted fork of [gravecord](https://github.com/LoreanXavier/gravecord)**, the
native desktop Discord client written in Rust on GPUI — plus the wasm web client for the
same Spacebar-compatible server.

Upstream builds on **Windows and Linux** (Linux experimental; macOS unsupported). This fork
is built and verified on Windows here, and its changes are target-agnostic apart from the
wasm-specific ones.

> **Status: early.** The desktop client runs against the public Spacebar instance and the
> web client builds and renders; see each folder's README for the verified state.

## Two targets, one fork

```
desktop/   the Windows client: build workflow + the fork's desktop-side changes
web/       the wasm web client (GPUI on wasm) + the framework demo
patches/   the fork's diff against gravecord, and the pinned Zed patches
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
git -C gravecord apply ..\patches\gravecord-fork.patch
desktop\build-vcvars.bat ..\gravecord
```

**Web** (see `web/README.md`):

```powershell
pwsh -File scripts/setup-vendor.ps1
cd web/demo && cargo build --target wasm32-unknown-unknown --release
```

## Verified (2026-12-06)

- Desktop release binary: Spacebar endpoints compiled in, title **Spacebar**, starts clean,
  login POST goes to the Spacebar instance (no Discord API string remains).
- Web wasm: builds on stable Rust 1.98.1, shell renders in a real browser, REST + gateway
  transport verified against the live instance (IDENTIFY → READY needs a valid token).

## Licensing

Fork code: see `LICENSE` (MIT) and `NOTICE`. gravecord is GPL-3.0-or-later; GPUI (Zed) is
Apache-2.0; the embedded fonts are OFL. Spacebar's server is AGPL-3.0 (binds server
operators, not clients).
