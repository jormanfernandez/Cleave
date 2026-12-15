@echo off
setlocal
set "PSModulePath=%SystemRoot%\System32\WindowsPowerShell\v1.0\Modules"
echo Cleave - Preparando el editor para Windows x64...
"%SystemRoot%\System32\WindowsPowerShell\v1.0\powershell.exe" -NoLogo -NoProfile -ExecutionPolicy Bypass -File "%~dp0scripts\Build.ps1" -Portable
set "result=%errorlevel%"
if not "%result%"=="0" echo No se pudo compilar Cleave. Revisa el mensaje anterior.
if /i not "%~1"=="--sin-pausa" pause
exit /b %result%
