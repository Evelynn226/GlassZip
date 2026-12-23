# Windows PowerShell 5.1, Windows 11 x64. Per-user registration for local testing.
[CmdletBinding()]
param([switch]$UninstallOwned, [switch]$Remove, [switch]$Check, [string]$PackageOnly)
$ErrorActionPreference = 'Stop'
$dir = $PSScriptRoot
if (!(Test-Path -LiteralPath (Join-Path $dir 'GlassZip.exe'))) {
    $dir = Join-Path $dir 'dist'
}
$exe = Join-Path $dir 'GlassZip.exe'
$msix = Join-Path $dir 'GlassZip.Menu.msix'
$identity = [Security.Principal.WindowsIdentity]::GetCurrent()
function Get-GlassZipMenu {
    Get-AppxPackage -Name GlassZip.Menu | Where-Object { $_.PackageFamilyName -eq 'GlassZip.Menu_cjajkmge0m9ew' }
}
function Test-GlassZipLocation($package) {
    $manager = [Windows.Management.Deployment.PackageManager,Windows.Management.Deployment,ContentType=WindowsRuntime]::new()
    $location = $manager.FindPackageForUser('', $package.PackageFullName).EffectiveExternalPath
    if ($location -ne $dir) {
        throw "GlassZip.Menu is registered in $location. Remove the menu from that directory before moving."
    }
}
function Set-GlassZipDesktop([string]$argument) {
    $proc = Start-Process -FilePath $exe -ArgumentList $argument -WindowStyle Hidden -Wait -PassThru
    if ($proc.ExitCode) {throw "GlassZip $argument failed. See %USERPROFILE%\.glasszip\last-error.txt"}
}

if ($PackageOnly) {
    if ($identity.User.Value -ne $PackageOnly) { throw 'Use the same Windows account for UAC and menu registration.' }
    Add-AppxPackage -Path $msix -ExternalLocation $dir -AllowUnsigned
    return
}
$pkg = Get-GlassZipMenu
if ($UninstallOwned) {
    if ($pkg) {
        try { Test-GlassZipLocation $pkg } catch { return }
        Remove-AppxPackage -Package $pkg.PackageFullName
    }
    return
}
if ($pkg) { Test-GlassZipLocation $pkg }
if ($Remove) {
    Set-GlassZipDesktop '--unregister'
    if ($pkg) { Remove-AppxPackage -Package $pkg.PackageFullName }
    Write-Output 'GlassZip menu removed.'
    return
}
foreach ($file in @($exe, $msix, (Join-Path $dir 'glasszip_shell.dll'), (Join-Path $dir 'glasszip_icons.dll'), (Join-Path $dir 'engine\7z.dll'), (Join-Path $dir 'engine\7z.exe'), (Join-Path $dir 'engine\standard\7z.dll'), (Join-Path $dir 'engine\standard\7z.exe'))) {
    if (!(Test-Path -LiteralPath $file -PathType Leaf)) {throw "Missing file: $file"}
}
if (!$pkg -and !$Check) {
    Write-Host 'Installing the unsigned local Windows 11 menu package for this account. Please confirm UAC.'
    $argsList = '-NoProfile -ExecutionPolicy Bypass -File "{0}" -PackageOnly "{1}"' -f $PSCommandPath, $identity.User.Value
    $proc = Start-Process -FilePath "$env:SystemRoot\System32\WindowsPowerShell\v1.0\powershell.exe" -ArgumentList $argsList -Verb RunAs -WindowStyle Hidden -Wait -PassThru
    if ($proc.ExitCode) { throw 'Package installation failed. Use an administrator account, confirm UAC, and check Windows package installation policy.' }
    $pkg = Get-GlassZipMenu
}
if (!$pkg -or $pkg.Status -ne 'Ok') {throw 'Windows 11 menu package is missing or not ready.'}
Test-GlassZipLocation $pkg
if (!$Check) { Set-GlassZipDesktop '--register' }
if ((Get-ItemPropertyValue 'HKCU:\Software\GlassZip' 'MenusEnabled') -ne 1) { throw 'Menu is disabled in GlassZip settings.' }
$pkg | Select-Object Name, Version, Status
Write-Host "GlassZip menu ready. Reopen File Explorer to refresh. Location: $dir"
