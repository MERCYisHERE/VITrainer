@echo off
setlocal EnableExtensions
title VISE - VI Script Extender 1-Click Installer
set "PS_EXE=%SystemRoot%\System32\WindowsPowerShell\v1.0\powershell.exe"
if not exist "%PS_EXE%" set "PS_EXE=powershell.exe"
rem Keep Windows PowerShell 5.1 from importing PowerShell 7 modules.
set "PSModulePath="
if not exist "%~dp0Install-VISE.ps1" (
    echo [ERROR] Install-VISE.ps1 was not found next to Install-VISE.cmd.
    echo Extract the entire ZIP, then run Install-VISE.cmd from that folder.
    pause
    exit /b 2
)
set "VISE_NONINTERACTIVE=0"
for %%F in (/install --install -install /uninstall --uninstall -uninstall /help --help -h) do (
    if /I "%~1"=="%%F" set "VISE_NONINTERACTIVE=1"
)
if "%~1"=="/?" set "VISE_NONINTERACTIVE=1"
"%PS_EXE%" -NoProfile -ExecutionPolicy Bypass -File "%~dp0Install-VISE.ps1" %*
set "VISE_EXIT=%ERRORLEVEL%"
if not "%VISE_EXIT%"=="0" if "%VISE_NONINTERACTIVE%"=="0" (
    echo.
    echo [ERROR] VISE Installer exited with code %VISE_EXIT%.
    pause
)
exit /b %VISE_EXIT%
