@echo off
setlocal EnableExtensions DisableDelayedExpansion
title VITrainer Launch
set "VITRAINER_BUNDLE_DIR=%~dp0"
set "VITRAINER_SCRIPT_PATH=%~dp0tools\VITrainer-Update.cmd"
set "VITRAINER_ARG1=/launch"
set "VITRAINER_ARG2=%~dp0."
set "VITRAINER_ARG3="
set "VITRAINER_NONINTERACTIVE=0"
set "PSModulePath="
"%SystemRoot%\System32\WindowsPowerShell\v1.0\powershell.exe" -NoProfile -ExecutionPolicy Bypass -Command "$ErrorActionPreference='Stop'; $src=[System.IO.File]::ReadAllText($env:VITRAINER_SCRIPT_PATH); $m='#__VITRAINER_'+'PS_START__'; $i=$src.IndexOf($m); if($i -lt 0){throw 'Installer payload marker missing'}; & ([scriptblock]::Create($src.Substring($i+$m.Length)))"
exit /b %ERRORLEVEL%
