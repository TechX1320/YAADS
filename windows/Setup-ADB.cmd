@echo off
setlocal
cd /d "%~dp0"
echo This optional step downloads Android SDK Platform-Tools from Google.
echo If adb.exe is already installed you can close this window.
echo Review the terms at https://developer.android.com/studio/terms
"%SystemRoot%\System32\WindowsPowerShell\v1.0\powershell.exe" -NoProfile -Command ^
 "$ErrorActionPreference = 'Stop';" ^
 "if ((Read-Host 'Type ACCEPT to accept the terms and download') -cne 'ACCEPT') { exit 0 };" ^
 "$base = Join-Path $env:LOCALAPPDATA 'YAADS'; $dest = Join-Path $base 'platform-tools';" ^
 "if (Test-Path -LiteralPath $dest) { throw 'Existing installation preserved. Check your YAADS platform-tools directory.' };" ^
 "$tmp = Join-Path $base ([Guid]::NewGuid().ToString('N')); [void][IO.Directory]::CreateDirectory($tmp);" ^
 "try { [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12;" ^
 "$zip = Join-Path $tmp 'platform-tools.zip';" ^
 "Invoke-WebRequest -UseBasicParsing -Uri 'https://dl.google.com/android/repository/platform-tools-latest-windows.zip' -OutFile $zip;" ^
 "Expand-Archive -LiteralPath $zip -DestinationPath $tmp;" ^
 "if (!(Test-Path -LiteralPath (Join-Path $tmp 'platform-tools\adb.exe'))) {throw 'Missing adb.exe'};" ^
 "Move-Item -LiteralPath (Join-Path $tmp 'platform-tools') -Destination $dest; Write-Host 'Ready. Run Start-YAADS.cmd.'" ^
 "} finally {Remove-Item -LiteralPath $tmp -Recurse -Force}"
pause
