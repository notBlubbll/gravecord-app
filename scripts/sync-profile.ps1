# Copies the editable rebrand profile from the mirror into a gravecord checkout.
#
#   pwsh -File scripts/sync-profile.ps1 -Repo ..\gravecord
#
# The checkout's profiles/spacebar.json is what dc-proto/build.rs and
# tools/rebrand.py read.
param(
    [string]$Repo = '..\gravecord',
    [string]$Profile = ''
)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
if (-not $Profile) { $Profile = Join-Path $root 'patches\rebrand\spacebar.json' }
if (-not (Test-Path $Profile)) { throw "profile missing: $Profile" }

$dest = Join-Path $Repo 'profiles\spacebar.json'
if (-not (Test-Path (Split-Path -Parent $dest))) { throw "not a gravecord checkout: $Repo" }
Copy-Item $Profile $dest -Force
"copied $Profile -> $dest"
