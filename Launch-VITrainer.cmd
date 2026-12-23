@echo off
setlocal
"%~dp0tools\VITrainer-Update.exe" /launch "%~dp0."
exit /b %ERRORLEVEL%
