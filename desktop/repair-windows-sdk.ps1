Requires elevation (HKLM writes + Program Files write).
Repairs a machine whose Windows SDK 10.0.22621.0 files exist but whose
registration is broken. Symptoms: MSB8036 "The Windows SDK version
10.0.22621.0 was not found" from any cmake/MSBuild project.

Run as Administrator:
  powershell -ExecutionPolicy Bypass -File desktop\repair-windows-sdk.ps1
$ErrorActionPreference = "Stop"
if (-not ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) {
    throw "must run elevated"
}

# 1. Register the SDK in both registry views (MSBuild enumerates these).
foreach ($parent in @(
    "HKLM:\SOFTWARE\WOW6432Node\Microsoft\Microsoft SDKs\InstalledSDKs",
    "HKLM:\SOFTWARE\Microsoft\Microsoft SDKs\InstalledSDKs")) {
    $k = Join-Path $parent "10.0.22621.0"
    New-Item -Path $k -Force | Out-Null
    New-ItemProperty -Path $k -Name "InstallationFolder" -Value "C:\Program Files (x86)\Windows Kits\10\" -PropertyType String -Force | Out-Null
    New-ItemProperty -Path $k -Name "ProductVersion" -Value "10.0.22621.0" -PropertyType String -Force | Out-Null
}

# 2. Add the 64-bit view key that UAP.props reads for WindowsSdkDir.
$w = "HKLM:\SOFTWARE\Microsoft\Microsoft SDKs\Windows\v10.0"
New-Item -Path $w -Force | Out-Null
New-ItemProperty -Path $w -Name "InstallationFolder" -Value "C:\Program Files (x86)\Windows Kits\10\" -PropertyType String -Force | Out-Null
New-ItemProperty -Path $w -Name "ProductVersion" -Value "10.0.22621.0" -PropertyType String -Force | Out-Null

# 3. Restore the manifest UAP.props uses to locate the SDK root.
$manifest = @'
<?xml version="1.0" encoding="utf-8"?>
<sdkmanifest xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" xmlns:xsd="http://www.w3.org/2001/XMLSchema">
  <sdkbuildinfo RoundingIncrement="0" BuildLabEx="22621.1" FullVersion="10.0.22621.0" />
</sdkmanifest>
'@
Set-Content -Path "C:\Program Files (x86)\Windows Kits\10\sdkmanifest.xml" -Value $manifest -Encoding utf8
Write-Host "Windows SDK 10.0.22621.0 registration repaired"