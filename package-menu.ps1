# Windows 11 x64. Run from a terminal with the Windows SDK available.
$ErrorActionPreference='Stop'
Push-Location $PSScriptRoot
try {
    $makeappx=(Get-ChildItem -Path "${env:ProgramFiles(x86)}\Windows Kits\10\bin\*\x64\makeappx.exe" | Sort-Object FullName | Select-Object -Last 1).FullName
    if (!$makeappx) {throw 'Windows SDK MakeAppx not found.'}
    New-Item -ItemType Directory -Path 'dist' -Force | Out-Null
    & $makeappx pack /d package /p dist/GlassZip.Menu.msix /o /nv
    if($LASTEXITCODE){throw 'MakeAppx failed.'}
} finally {Pop-Location}

