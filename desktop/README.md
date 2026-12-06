# desktop/ — the desktop client

The desktop target is gravecord built from source with this fork's patch applied. Built and
verified on **Windows** here; upstream also builds on **Linux** (experimental, X11 verified
upstream, Wayland/Vulkan untested), and the patch below is target-agnostic. Only macOS is
unsupported upstream. The patch (`patches/gravecord-fork.patch`) carries the desktop-side
changes:

- **Endpoints from the build script** (`crates/dc-proto/build.rs` + `pin.rs`): REST,
  gateway, CDN/media host and the app title come from the `SPACEBAR_*` variables, defaulting
  to the public Spacebar instance. See the root README for the table.
- **Login follows the pin** (`dc-auth/src/api.rs`): `LOGGED_OUT_API_BASE`/`ORIGIN` derive
  from the pin — the login POST and the logged-out bootstrap used to be hardcoded to
  `discord.com`, which is why Discord's captcha appeared.
- **Media follows the pin** (`app/src/ui/cdn.rs`, `settings/voice_camera/background.rs`):
  avatars, icons, banners, emoji and attachments fetch from the configured CDN/media host
  (Spacebar serves them on its CDN; there is no `media.` subdomain).
- **Routes instead of Discord URLs** (`dm_profile`, `inventory_popout`, `inventory_feed`):
  the token never travels to `discord.com`.
- **Title**: `SPACEBAR_APP_TITLE` (default **Spacebar**) drives the window title (including
  the late `sync_window_title` pass) and the Windows resource metadata.
- **Gateway wasm transport** (`dc-gateway`): used by the web target; the desktop path is
  unchanged.

`SPACEBAR_ORIGIN` intentionally stays on Discord's web build: it is the host of the
**web assets** the client mirrors at runtime (fonts, icon SVGs, spinners, intl catalogs),
not the API.

## Build (Windows, x64)

Prerequisites: VS 2022 BuildTools with the C++ workload, Windows SDK 10.0.22621, CMake,
NASM (path must not contain "Microsoft"), LLVM/libclang, Git, rustup (the repo pins
1.98.1-x86_64-pc-windows-msvc).

```bat
git clone https://github.com/LoreanXavier/gravecord gravecord
git -C gravecord clone https://github.com/zed-industries/zed vendor/zed
git -C gravecord/vendor/zed checkout b5cd310b3b54dfc659fcc06453e6358843dfe216
git -C gravecord/vendor/zed apply ../patches/gpui.patch
git -C gravecord apply ..\patches\gravecord-fork.patch
desktop\build-vcvars.bat ..\gravecord
```

`build-vcvars.bat` sources `vcvars64.bat` (which fixes the Git `link.exe` shadowing and the
`INCLUDE`/`LIB` paths) and sets the bindgen/cmake variables the BoringSSL build needs. Run
the binary from the repo root so it finds `app\assets` (or copy `app\assets` next to the
exe — release builds require the portable layout).

`repair-windows-sdk.ps1` (elevated) fixes a machine whose Windows SDK 10.0.22621 is
installed but unregistered (`MSB8036`). Run it only if the build reports that.

## Run

```bat
target\release\gravecord.exe
```

Log in with your account **on the Spacebar instance** (the public `rory` instance has no
Discord captcha). Debug logs: run with `--log <file>`.

## Verified (2026-12-06)

Release binary built, started clean (no panic log), window titled **Spacebar**, outbound
connections to the Spacebar API host; `discord.com/api/v9` absent from the binary.
