# Run from Windows PowerShell or PowerShell 7, in an x64 Rust/MSVC development environment.
param([switch]$KeepMenuDll, [string]$InnoCompiler, [switch]$InstallerOnly)
$ErrorActionPreference='Stop'
if ($InstallerOnly -and !$InnoCompiler) { throw 'Specify -InnoCompiler for the installer.' }
Push-Location $PSScriptRoot
try {
    cargo build --workspace --release --locked
    if ($LASTEXITCODE) {throw 'Rust build failed.'}
    & ./package-menu.ps1
    $files = @('Install-Menu.cmd','Remove-Menu.cmd','Install-Menu.ps1','README.md','README.en.md','THIRD-PARTY-NOTICES.txt')
    Copy-Item -LiteralPath $files -Destination 'dist' -Force
    foreach ($asset in 'assets/app.png','docs/images/GlassZip-showcase.jpg','docs/images/appearance.webp','docs/images/smart.webp') {
        $dest = Join-Path 'dist' $asset
        New-Item -ItemType Directory -Force -Path (Split-Path -Parent $dest) | Out-Null
        Copy-Item -LiteralPath $asset -Destination $dest -Force
        $files += $asset
    }
    foreach ($bin in 'GlassZip.exe','glasszip_icons.dll','glasszip_shell.dll') {
        $dest = Join-Path 'dist' $bin
        if ($KeepMenuDll -and $bin -in 'glasszip_shell.dll','glasszip_icons.dll' -and (Test-Path -LiteralPath $dest)) { continue }
        if (!(Test-Path -LiteralPath $dest) -or (Get-FileHash $dest).Hash -ne (Get-FileHash "target/release/$bin").Hash) {
            Copy-Item -LiteralPath "target/release/$bin" -Destination $dest -Force
        }
    }
    New-Item -ItemType Directory -Force -Path 'dist/engine' | Out-Null
    $components = @('engine/7z.exe','engine/7z.dll','engine/License.txt','engine/Notices.txt')
    Copy-Item -LiteralPath $components -Destination 'dist/engine' -Force
    New-Item -ItemType Directory -Force -Path 'dist/engine/standard' | Out-Null
    $standard = @('engine/standard/7z.exe','engine/standard/7z.dll','engine/standard/License.txt')
    Copy-Item -LiteralPath $standard -Destination 'dist/engine/standard' -Force
    $components += $standard
    if ($InnoCompiler) {
        & $InnoCompiler /Q 'installer/GlassZip.iss'
        if ($LASTEXITCODE) {throw 'Installer build failed.'}
    }
    if ($InstallerOnly) { return }
    $files += @('GlassZip.exe','glasszip_icons.dll','glasszip_shell.dll','GlassZip.Menu.msix') + $components
    $version = (Get-Item -LiteralPath 'dist/GlassZip.exe').VersionInfo.ProductVersion
    $zip = "GlassZip-$version-win-x64.zip"
    Push-Location 'dist'
    try {
        $tmp = [guid]::NewGuid().ToString() + '.zip'
        & ./engine/7z.exe a -tzip -mm=Deflate -mx=7 -sccUTF-8 -- $tmp @files
        if ($LASTEXITCODE) {throw 'Packaging failed.'}
        & ./engine/7z.exe t -sccUTF-8 -- $tmp
        if ($LASTEXITCODE) {throw 'Archive verification failed.'}
        Move-Item -LiteralPath $tmp -Destination $zip -Force
        Get-FileHash -LiteralPath $zip
    } finally { Pop-Location }
} finally { Pop-Location }


