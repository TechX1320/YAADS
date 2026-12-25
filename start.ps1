# YAADS per-user launcher. Works as a script or pasted into Windows PowerShell.
& {
    $ErrorActionPreference = 'Stop'
    $ProgressPreference = 'SilentlyContinue'
    if ($env:OS -ne 'Windows_NT' -or $PSVersionTable.PSVersion -lt [version]'5.1') {
        throw 'Use Windows PowerShell 5.1 or PowerShell 7 on Windows.'
    }
    $hostExe = Join-Path $env:SystemRoot 'System32\cscript.exe'
    if (!(Test-Path -LiteralPath $hostExe)) { throw 'Windows Script Host is required.' }
    $revision = '6272c5cdc227914fee264b68dfa4a2107dbe19b5'
    $digest = 'c27ce34b4680ce19e23654028031792b63dc97f51d2b43cd21d275c9e121d4ed'
    $base = Join-Path $env:LOCALAPPDATA 'YAADS'
    $stage = Join-Path $base ([guid]::NewGuid().ToString('N'))
    $scriptFile = Join-Path $base 'Toolkit.js'
    $localAdb = Join-Path $base 'platform-tools\adb.exe'
    $oldTls = [Net.ServicePointManager]::SecurityProtocol
    try {
        [Net.ServicePointManager]::SecurityProtocol = $oldTls -bor [Net.SecurityProtocolType]::Tls12
        [void][IO.Directory]::CreateDirectory($stage)
        if (!(Test-Path -LiteralPath $scriptFile) -or (Get-FileHash -LiteralPath $scriptFile -Algorithm SHA256).Hash -ne $digest) {
            Write-Host 'Downloading YAADS from TechX1320/YAADS...'
            $fresh = Join-Path $stage 'Toolkit.js'
            Invoke-WebRequest -UseBasicParsing -Uri "https://raw.githubusercontent.com/TechX1320/YAADS/$revision/Toolkit.js" -OutFile $fresh
            if ((Get-FileHash -LiteralPath $fresh -Algorithm SHA256).Hash -ne $digest) {
                throw 'YAADS checksum mismatch. Stopping before launch.'
            }
            Move-Item -LiteralPath $fresh -Destination $scriptFile -Force
        }
        $onPath = Get-Command adb.exe -CommandType Application -ErrorAction SilentlyContinue
        if (!$onPath -and !(Test-Path -LiteralPath $localAdb) -and !(Test-Path -LiteralPath (Join-Path $base 'adb.exe'))) {
            Write-Host 'ADB is missing. YAADS can download Android SDK Platform-Tools directly from Google.'
            Write-Host 'Read the Android SDK license at https://developer.android.com/studio/terms'
            if ((Read-Host 'Type ACCEPT if you agree to the license and want to download Platform-Tools') -cne 'ACCEPT') {
                Write-Host 'Cancelled. You can also install Platform-Tools yourself and add adb.exe to PATH.'
                return
            }
            $zip = Join-Path $stage 'tools.zip'
            Invoke-WebRequest -UseBasicParsing -Uri 'https://dl.google.com/android/repository/platform-tools-latest-windows.zip' -OutFile $zip
            Expand-Archive -LiteralPath $zip -DestinationPath $stage
            $toolsDir = Join-Path $stage 'platform-tools'
            if (!(Test-Path -LiteralPath (Join-Path $toolsDir 'adb.exe'))) { throw 'Missing adb.exe in Google archive.' }
            if (Test-Path -LiteralPath (Join-Path $base 'platform-tools')) { throw "Check incomplete installation in $base\platform-tools." }
            Move-Item -LiteralPath $toolsDir -Destination $base
        }
        Write-Host "YAADS files and backups live in $base"
        Push-Location -LiteralPath $base
        try {
            & $hostExe '//nologo' $scriptFile
            if ($LASTEXITCODE -ne 0) { throw 'YAADS stopped. Check the message above.' }
        } finally { Pop-Location }
    } finally {
        [Net.ServicePointManager]::SecurityProtocol = $oldTls
        if (Test-Path -LiteralPath $stage) { Remove-Item -LiteralPath $stage -Recurse -Force }
    }
}
