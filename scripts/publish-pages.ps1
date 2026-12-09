# Builds and (optionally) publishes the GitHub Pages demo of the web client.
#
#   pwsh -File scripts/publish-pages.ps1            # build pages-out/ only
#   pwsh -File scripts/publish-pages.ps1 -Publish   # build + force-push the `pages` branch
#
# Requires: the release wasm from gravecord's build-web-release.bat, wasm-bindgen 0.2.130
# (prefers %TEMP%\wb130\bin\wasm-bindgen.exe), git, and gh authenticated for the mirror.
param(
    [string]$Repo = 'C:\Users\User\Desktop\EXPERIMENTS\DISCORD\CLIENT\gravecord',
    [string]$Mirror = 'C:\Users\User\Desktop\EXPERIMENTS\DISCORD\CLIENT\gravecord-web',
    [string]$Out = '',
    [switch]$Publish
)

$ErrorActionPreference = 'Stop'
if (-not $Out) { $Out = Join-Path $Mirror 'pages-out' }

$wasm = Join-Path $Repo 'target\wasm32-unknown-unknown\release\gravecord.wasm'
if (-not (Test-Path $wasm)) {
    throw "release wasm missing: $wasm - run build-web-release.bat first"
}

Remove-Item $Out -Recurse -Force -ErrorAction SilentlyContinue
New-Item -ItemType Directory $Out | Out-Null

$wb = Join-Path $env:TEMP 'wb130\bin\wasm-bindgen.exe'
if (-not (Test-Path $wb)) { $wb = 'wasm-bindgen' }

& $wb $wasm --out-dir $Out --target web --no-typescript
if ($LASTEXITCODE -ne 0) { throw 'wasm-bindgen failed' }

# Gzip the wasm. GitHub Pages cannot set Content-Encoding, so the page fetches this file and
# decompresses it with DecompressionStream before WebAssembly.compile.
$raw = Join-Path $Out 'gravecord_bg.wasm'
$gzPath = "$raw.gz"
$input = [IO.File]::OpenRead($raw)
$output = [IO.File]::Create($gzPath)
$gzip = New-Object IO.Compression.GZipStream($output, [IO.Compression.CompressionLevel]::Optimal, $true)
$input.CopyTo($gzip)
$gzip.Dispose(); $output.Dispose(); $input.Dispose()
Remove-Item $raw

Copy-Item (Join-Path $Mirror 'pages\index.html') (Join-Path $Out 'index.html') -Force
Copy-Item (Join-Path $Mirror 'pages\sw.js') (Join-Path $Out 'sw.js') -Force
# The page reads this for instance flags (legacy 2FA); it is the mirror's editable instance file.
Copy-Item (Join-Path $Mirror 'patches\rebrand\spacebar.json') (Join-Path $Out 'instance.json') -Force
# Version the wasm URL so the page's force-cache fetch picks up each publish.
$stamp = (Get-FileHash $gzPath -Algorithm SHA256).Hash.Substring(0, 8).ToLower()
$htmlPath = Join-Path $Out 'index.html'
$html = [IO.File]::ReadAllText($htmlPath, [Text.Encoding]::UTF8)
$html = $html.Replace('"./gravecord_bg.wasm.gz"', '"./gravecord_bg.wasm.gz?v=' + $stamp + '"')
[IO.File]::WriteAllText($htmlPath, $html, (New-Object Text.UTF8Encoding($false)))

Copy-Item (Join-Path $Mirror 'pages\sw.js') (Join-Path $Out 'sw.js') -Force
New-Item -ItemType File (Join-Path $Out '.nojekyll') -Force | Out-Null

# Mirror the local asset-proxy cache (Discord icons/emoji sprites the client fetches through
# WEBAPP_ASSET_ROOT) so the static site serves them same-origin. Cache names are
# "<sha256(name)[:16]>-<name>"; the public path is /assets/<name> or /content-assets/<name>.
$cache = Join-Path $env:LOCALAPPDATA 'gravecord\asset-proxy'
foreach ($route in @('assets', 'content-assets')) {
    $dir = Join-Path $cache $route
    if (-not (Test-Path $dir)) { continue }
    $dest = Join-Path $Out $route
    New-Item -ItemType Directory $dest -Force | Out-Null
    Get-ChildItem $dir -File | ForEach-Object {
        $name = $_.Name
        $public = if ($name.Length -gt 17 -and $name[16] -eq '-') { $name.Substring(17) } else { $name }
        Copy-Item $_.FullName (Join-Path $dest $public) -Force
    }
    "mirrored $((Get-ChildItem $dest -File | Measure-Object).Count) $route assets"
}

$rawMb = [math]::Round((Get-Item $wasm).Length / 1MB, 1)
$gzMb = [math]::Round((Get-Item $gzPath).Length / 1MB, 1)
"pages build: wasm $rawMb MB -> $gzMb MB gzip ($([math]::Round((Get-Item $gzPath).Length / (Get-Item $wasm).Length * 100))%)"
Get-ChildItem $Out -Recurse -File | ForEach-Object { "  $([math]::Round($_.Length/1MB,2)) MB  $($_.Name)" }

if (-not $Publish) {
    "dry run: serve $Out and open index.html; re-run with -Publish to push"
    return
}

if ((Get-Item $gzPath).Length -gt 100MB) {
    throw 'compressed wasm exceeds the GitHub 100 MiB file limit'
}

$work = Join-Path $env:TEMP 'gravecord-pages-work'
try { git -C $Mirror worktree remove --force $work 2>$null | Out-Null } catch { }
Remove-Item $work -Recurse -Force -ErrorAction SilentlyContinue
git -C $Mirror worktree add --detach $work | Out-Null

try {
    $branch = 'pages-build-' + (Get-Date -Format 'yyyyMMddHHmmss')
    git -C $work checkout --orphan $branch | Out-Null
    git -C $work rm -rf . 2>$null | Out-Null
    Get-ChildItem $work -Force | Where-Object { $_.Name -ne '.git' } | Remove-Item -Recurse -Force
    Copy-Item (Join-Path $Out '*') $work -Recurse -Force
    git -C $work add -A
    git -C $work -c user.name='gravecord web' -c user.email='web@gravecord.local' commit -m "pages: gravecord web demo $(Get-Date -Format 'yyyy-MM-dd HH:mm')" | Out-Null
    git -C $work push origin "HEAD:pages" --force
    if ($LASTEXITCODE -ne 0) { throw 'git push to the pages branch failed' }
}
finally {
    try { git -C $Mirror worktree remove --force $work 2>$null | Out-Null } catch { }
}

# Point Pages at the branch (idempotent: PUT when it already exists, POST on first enable).
$existing = $null
try { $existing = gh api repos/notBlubbll/gravecord-app/pages 2>$null } catch { $existing = $null }
if ($existing) {
    gh api -X PUT repos/notBlubbll/gravecord-app/pages -f 'source[branch]=pages' -f 'source[path]=/' | Out-Null
} else {
    gh api -X POST repos/notBlubbll/gravecord-app/pages -f 'source[branch]=pages' -f 'source[path]=/' | Out-Null
}
"published: https://notblubbll.github.io/gravecord-app/"
