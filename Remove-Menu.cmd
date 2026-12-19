@echo off
setlocal
"%SystemRoot%\System32\WindowsPowerShell\v1.0\powershell.exe" -NoProfile -ExecutionPolicy Bypass -File "%~dp0Install-Menu.ps1" -Remove
if errorlevel 1 echo GlassZip menu removal did not finish. Please see the error above.
pause
