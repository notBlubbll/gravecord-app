# Build spacebar-core for Android and lay the .so out as jniLibs/<abi>/.
#
# Examples:
#   .\build.ps1 -DryRun                      # show exactly what would run
#   .\build.ps1                             # arm64-v8a, release
#   .\build.ps1 -Targets arm64-v8a,x86_64    # device + emulator
#   .\build.ps1 -Debug                      # debug build
#
# The NDK is auto-detected from -Ndk, ANDROID_NDK_HOME, ANDROID_NDK_ROOT,
# C:\Android\android-ndk-*, or %LOCALAPPDATA%\Android\Sdk\ndk\*.

[CmdletBinding()]
param(
    [string[]]$Targets = @('arm64-v8a'),
    [int]$Platform = 21,
    [string]$Ndk,
    [ValidateSet('debug', 'release')]
    [string]$Profile = 'release',
    # Where the ABI subdirectories are written. Defaults to the Gradle app module's jniLibs.
    [string]$OutDir = 'apk/src/main/jniLibs',
    [switch]$DryRun
)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $MyInvocation.MyCommand.Path

$abiToTriple = @{
    'arm64-v8a'   = 'aarch64-linux-android'
    'armeabi-v7a' = 'armv7-linux-androideabi'
    'x86'         = 'i686-linux-android'
    'x86_64'      = 'x86_64-linux-android'
}

foreach ($target in $Targets) {
    if (-not $abiToTriple.ContainsKey($target)) {
        throw "Unknown ABI '$target'. Use one of: $($abiToTriple.Keys -join ', ')"
    }
}

function Resolve-Ndk {
    if ($Ndk) { return $Ndk }
    foreach ($candidate in @($env:ANDROID_NDK_HOME, $env:ANDROID_NDK_ROOT)) {
        if ($candidate -and (Test-Path $candidate)) { return $candidate }
    }
    $roots = @('C:\Android', (Join-Path $env:LOCALAPPDATA 'Android\Sdk\ndk'))
    foreach ($dir in $roots) {
        if (-not (Test-Path $dir)) { continue }
        $found = Get-ChildItem $dir -Directory -Filter 'android-ndk-*' -ErrorAction SilentlyContinue |
            Sort-Object Name -Descending | Select-Object -First 1
        if ($found) { return $found.FullName }
        $latest = Get-ChildItem $dir -Directory -ErrorAction SilentlyContinue |
            Sort-Object Name -Descending | Select-Object -First 1
        if ($latest) { return $latest.FullName }
    }
    return $null
}

$ndkPath = Resolve-Ndk
if (-not $ndkPath) {
    throw "Android NDK not found. Install it, or pass -Ndk <path>, or set ANDROID_NDK_HOME."
}

$missingTargets = @()
foreach ($target in $Targets) {
    $triple = $abiToTriple[$target]
    $installed = rustup target list --installed
    if ($installed -notcontains $triple) { $missingTargets += $triple }
}
if ($missingTargets.Count -gt 0) {
    throw "Missing Rust targets: $($missingTargets -join ', '). Run: rustup target add $($missingTargets -join ' ')"
}

$ndkArgs = @()
foreach ($target in $Targets) { $ndkArgs += @('-t', $target) }
$ndkArgs += @('-P', "$Platform", '-o', $OutDir, 'build')
if ($Profile -eq 'release') { $ndkArgs += '--release' }

Write-Host "NDK:      $ndkPath"
Write-Host "Targets:  $($Targets -join ', ') (API $Platform)"
Write-Host "Command:  cargo ndk $($ndkArgs -join ' ')"

if ($DryRun) { return }

$env:ANDROID_NDK_HOME = $ndkPath
Push-Location $root
try {
    cargo ndk @ndkArgs
    if ($LASTEXITCODE -ne 0) { throw "cargo ndk failed with exit code $LASTEXITCODE" }
    Write-Host "`nOutput:"
    Get-ChildItem (Join-Path $root $OutDir) -Recurse -Filter '*.so' |
        ForEach-Object { Write-Host ("  {0}  ({1:N0} bytes)" -f $_.FullName, $_.Length) }
}
finally {
    Pop-Location
}
