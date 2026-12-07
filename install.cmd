@echo off
rem Wang Windows installer entrypoint.
rem Double-click or run from CMD. This launches install.ps1 with an explicit
rem -ExecutionPolicy Bypass so the default Restricted policy cannot block the
rem script before it starts. The Bypass applies to this one process only.
setlocal
set "SCRIPT=%~dp0install.ps1"
if not exist "%SCRIPT%" set "SCRIPT=%~dp0scripts\install.ps1"
powershell.exe -NoProfile -ExecutionPolicy Bypass -File "%SCRIPT%" %*
endlocal
