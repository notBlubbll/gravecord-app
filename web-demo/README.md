# gravecord — build & run recipes (this machine)

Everything below was verified working on 2026-12-05.

## Prerequisites (already installed)

| Tool | Notes |
|---|---|
| Git, rustup (1.98.1 msvc installed) | workspace pins 1.98.1 via `rust-toolchain.toml` |
| VS 2022 BuildTools + VC++ tools | MSVC 14.44.35207; installed via elevated `vs_installer modify` |
| Windows 10 SDK 10.0.22621.0 | **registration was broken — see `SDK-REPAIR` below** |
| cmake 4.5.1, nasm 3.02 | via scoop; nasm path contains no "Microsoft" |
| LLVM 23.1.5 (`LIBCLANG_PATH`) | `C:\Users\User\scoop\apps\llvm\current\lib` |
| wasm-bindgen CLI 0.2.130 | `cargo install wasm-bindgen-cli --version 0.2.130` |
| sccache + lld-link | enabled in `~/.cargo/config.toml` (all future builds faster) |

### Environment every build shell needs

```powershell
$env:LIBCLANG_PATH  = "C:\Users\User\scoop\apps\llvm\current\lib"
$env:CMAKE_GENERATOR = "Visual Studio 17 2022"
```

Simplest: use the provided wrapper (gravecord/build-vcvars.bat) which sources
`vcvars64.bat 10.0.22621.0` first and sets all of the above:

```cmd
build-vcvars.bat        # -> cargo build --release -p gravecord, log in build.log
```

## Desktop

```powershell
# run from repo root so target/release lands beside app/assets
Copy-Item app\assets target\release\app\assets -Recurse -Force   # portable layout
.\target\release\gravecord.exe
```

Release builds require the **portable layout** (`gravecord.exe` next to
`app/assets`); the "search up from cwd" fallback only applies to debug builds.
A second already-installed copy (`%LOCALAPPDATA%\Programs\gravecord`) triggers
the single-instance handoff — a fresh build exits to it; stop it first to test.

## SDK-REPAIR (why builds were impossible)

`HKLM\SOFTWARE\WOW6432Node\Microsoft\Microsoft SDKs\InstalledSDKs` was empty and
`HKLM\SOFTWARE\Microsoft\Microsoft SDKs\Windows\v10.0` (64-bit view) was missing
while `Kits\10\sdkmanifest.xml` was absent. Three fixes applied:

1. Registered `InstalledSDKs\10.0.22621.0` (both registry views).
2. Wrote the 64-view `Microsoft SDKs\Windows\v10.0` key (InstallationFolder, ProductVersion=10.0.22621.0). The WOW view pointed at a nonexistent 10.0.26100.
3. Restored `C:\Program Files (x86)\Windows Kits\10\sdkmanifest.xml`.

## Web (GPUI on wasm)

Two variants live in `web-demo/`, sharing one crate via Cargo features:

| variant | page | toolchain | notes |
|---|---|---|---|
| single-threaded | `index.html` | nightly (build-std) | no threads; simple |
| multithreaded | `mt.html` | nightly (build-std) | atomics + shared memory; needs COOP/COEP |

```powershell
cd web-demo

# multithreaded (default features)
cargo build --target wasm32-unknown-unknown --release
wasm-bindgen target/wasm32-unknown-unknown/release/gpui_web_demo.wasm --out-dir pkg-mt --target web

# single-threaded
cargo build --target wasm32-unknown-unknown --release --no-default-features
wasm-bindgen target/wasm32-unknown-unknown/release/gpui_web_demo.wasm --out-dir pkg-single --target web

# serve with cross-origin isolation (required for SharedArrayBuffer/WebGPU)
python serve.py     # http://127.0.0.1:8080
```

### Web-specific source fixes (vendored GPUI)

`vendor/zed` is patched on top of the pinned commit + `patches/gpui.patch`:

- `crates/gpui/src/window.rs` — draw-path calls switched from `std::time::Instant`
  to `scheduler::Instant` (which is `web_time::Instant`); `std::time::Instant`
  panics on `wasm32-unknown-unknown` ("time not implemented").
- Fonts: `web-demo/src/lib.rs` registers embedded IBM Plex Sans + Lilex TTFs
  (`vendor/zed/assets/fonts`) and pins the tree to `IBM Plex Sans`, because
  `.SystemUIFont` has no fallback available on wasm.

## gravecord-the-app is not wasm-able

The app itself (dc-* crates) hard-depends on Windows-only APIs (WASAPI, Media
Foundation, WebView2 COM, named pipes, Credential Manager). The web port
targets the GPUI framework, which does support wasm.