# Stages the pinned GPUI (Zed) checkout used by web-demo/.
# Usage (from repo root):
#   pwsh -File scripts/setup-vendor.ps1
# Requires: git. Produces vendor/zed at the pinned commit with:
#   1. gravecord's own patch for this Zed revision (patches/gpui.patch)
#   2. the wasm-enabling patch from this repository (patches/zed-wasm.patch)
#   3. the web renderer's layout/readback fixes (patches/render-perf.patch)
#   4. newer-GPUI API shims for upstream 0.5.2's video/image code (patches/gpui-compat.patch)
#   5. the browser image pipeline: decode cap + createImageBitmap decode (patches/web-roadmap-images.patch)
#   6. damage-tracked partial redraw + coalesced atlas uploads (patches/web-roadmap-render.patch)
$ErrorActionPreference = "Stop"
$rev = "b5cd310b3b54dfc659fcc06453e6358843dfe216"
$root = Split-Path -Parent $PSScriptRoot
if (-not (Test-Path "$root\vendor\zed\.git")) {
    git clone https://github.com/zed-industries/zed "$root\vendor\zed"
} else {
    Push-Location "$root\vendor\zed"; git fetch origin; Pop-Location
}
git -C "$root\vendor\zed" checkout -q $rev
git -C "$root\vendor\zed" apply "$root\patches\gpui.patch"
git -C "$root\vendor\zed" apply "$root\patches\zed-wasm.patch"
git -C "$root\vendor\zed" apply "$root\patches\render-perf.patch"
git -C "$root\vendor\zed" apply "$root\patches\gpui-compat.patch"
git -C "$root\vendor\zed" apply "$root\patches\web-roadmap-images.patch"
git -C "$root\vendor\zed" apply "$root\patches\web-roadmap-render.patch"
Write-Host "vendor/zed ready at $rev (all patches applied)"