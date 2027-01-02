@echo off
setlocal
if not exist "%LOCALAPPDATA%\YAADS\Studio" (
    echo Run a scan first.
    pause
    exit /b 1
)
start "" "%SystemRoot%\explorer.exe" "%LOCALAPPDATA%\YAADS\Studio"
