@echo off
setlocal
cd /d "%~dp0"
if not exist "%~dp0yaads.exe" (
    echo Missing yaads.exe. Extract the entire Windows package before starting.
    pause
    exit /b 1
)
"%~dp0yaads.exe" no-root
if errorlevel 1 echo If ADB is missing, use Setup-ADB.cmd or add Google's platform-tools to PATH.
pause
