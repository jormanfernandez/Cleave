@echo off
setlocal EnableExtensions
set "unattended="
set "PSModulePath=%SystemRoot%\System32\WindowsPowerShell\v1.0\Modules"
set "language=-ChooseLanguage"
if /i "%~1"=="--sin-pausa" (
    set "unattended=1"
    set "language=-Language es"
    shift /1
)
if /i "%~1"=="en" set "language=-Language en"
if /i "%~1"=="es" set "language=-Language es"
if not "%~1"=="" if /i not "%~1"=="es" if /i not "%~1"=="en" goto usage
echo Cleave - Preparando el editor para Windows x64...
"%SystemRoot%\System32\WindowsPowerShell\v1.0\powershell.exe" -NoLogo -NoProfile -ExecutionPolicy Bypass -File "%~dp0scripts\Build.ps1" -Portable %language%
set "result=%errorlevel%"
if not "%result%"=="0" echo No se pudo compilar Cleave. Revisa el mensaje anterior.
if not defined unattended pause
exit /b %result%
:usage
echo Compilar.cmd [--sin-pausa] [es^|en]
exit /b 2
