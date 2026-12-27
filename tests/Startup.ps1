# Only for a fresh Windows runner. Never install over a developer's own profile.
$ErrorActionPreference = 'Stop'
if ($env:GITHUB_ACTIONS -ne 'true' -or $env:RUNNER_ENVIRONMENT -ne 'github-hosted') {
    throw 'Run the installation test on an isolated GitHub-hosted Windows runner.'
}
$dir = Join-Path $env:LOCALAPPDATA 'Programs\Minazuki'
$profileDir = Join-Path $env:LOCALAPPDATA 'Minazuki'
$log = Join-Path $profileDir 'app.log'
$exe = Join-Path $dir 'Minazuki.exe'
$settings = Join-Path $profileDir 'settings.json'
if ((Test-Path $dir) -or (Test-Path $profileDir)) { throw 'Expected a clean profile' }
$begin = Get-Date
$installer = (Resolve-Path '.\Minazuki-Setup.exe').Path

function Install-PackageUnderTest($file) {
    Write-Host "SMOKE Installer SHA-256 $((Get-FileHash $file).Hash)"
    $setup = Start-Process -FilePath $file -ArgumentList '/S' -PassThru
    if (!$setup.WaitForExit(30000) -or $setup.ExitCode -ne 0) { throw 'Installer failed' }
    Write-Host "SMOKE Installed $((Get-Item $exe).VersionInfo.FileVersion) SHA-256 $((Get-FileHash $exe).Hash)"
}

function Get-AppLog {
    if (Test-Path $log) { return [IO.File]::ReadAllText($log) }
    return ''
}

function Test-SettingsWindow([switch]$FromTray) {
    $prior = (Get-AppLog).Length
    if ($FromTray) {
        $process = Start-Process -FilePath $exe -ArgumentList '--startup' -PassThru
        Start-Sleep -Seconds 3
        $opener = Start-Process -FilePath $exe -PassThru
        if (!$opener.WaitForExit(8000) -or $opener.ExitCode -ne 0) { throw 'Second launch failed' }
    } else {
        $process = Start-Process -FilePath $exe -PassThru
    }
    try {
        $limit = (Get-Date).AddSeconds(30)
        $lastTitle = $null
        do {
            Start-Sleep -Milliseconds 400
            $process.Refresh()
            if ($process.HasExited) { throw "Exited at launch with code $($process.ExitCode)" }
            $title = $process.MainWindowTitle
            if ($lastTitle -ne $title) { Write-Host "SMOKE Window '$title'"; $lastTitle = $title }
            $output = (Get-AppLog).Substring($prior)
            if ($output -match 'Exception|Settings error|Could not read settings|Minazuki stopped') { throw 'Startup error in app.log' }
            if ($title -like '*Wallpaper settings*' -and $output -match 'Settings ready\. Minazuki 2\.2\.1' -and $process.Responding) { break }
        } while ((Get-Date) -lt $limit)
        Start-Sleep -Seconds 2
        $process.Refresh()
        if ($process.HasExited -or $process.MainWindowTitle -notlike '*Wallpaper settings*' -or !$process.Responding -or $output -notmatch 'Settings ready\. Minazuki 2\.2\.1') {
            throw 'No responsive wallpaper settings window'
        }
        Write-Host "SMOKE $output"
        if (!$FromTray) {
            $beforeClose = (Get-AppLog).Length
            if (!$process.CloseMainWindow()) { throw 'Could not close settings' }
            $limit = (Get-Date).AddSeconds(10)
            do {
                Start-Sleep -Milliseconds 200
                $process.Refresh()
                if ($process.HasExited) { throw 'Closing settings exited the app' }
            } while ($process.MainWindowHandle -ne 0 -and (Get-Date) -lt $limit)
            if ($process.MainWindowHandle -ne 0) { throw 'Settings remained visible after close' }
            $again = Start-Process -FilePath $exe -PassThru
            if (!$again.WaitForExit(8000) -or $again.ExitCode -ne 0) { throw 'Reopen failed' }
            $limit = (Get-Date).AddSeconds(30)
            do {
                Start-Sleep -Milliseconds 300
                $process.Refresh()
                if ($process.HasExited) { throw 'Process exited while reopening' }
                $ready = $process.MainWindowTitle -like '*Wallpaper settings*' -and (Get-AppLog).Substring($beforeClose) -match 'Settings ready' -and $process.Responding
            } while (!$ready -and (Get-Date) -lt $limit)
            if (!$ready) { throw 'Could not reopen settings from the running instance' }
            Write-Host 'SMOKE Closed to tray, then reopened the same process.'
        }
        $stop = Start-Process -FilePath $exe -ArgumentList '--exit' -PassThru
        if (!$stop.WaitForExit(12000) -or $stop.ExitCode -ne 0 -or !$process.WaitForExit(5000)) { throw 'Graceful exit failed' }
        Write-Host "SMOKE Opened settings and closed normally. From tray = $FromTray"
    } catch {
        if (Test-Path $log) { Get-Content $log -Tail 18 }
        Get-WinEvent -FilterHashtable @{LogName='Application';StartTime=$begin} -ErrorAction SilentlyContinue |
            Where-Object { $_.Message -match 'Minazuki\.exe' } | Select-Object -First 3 -ExpandProperty Message
        throw
    } finally {
        if (!$process.HasExited) { Stop-Process -Id $process.Id -Force }
    }
}

# Keep the actual released binary as the migration fixture.
$legacyDir = Join-Path $env:RUNNER_TEMP 'Minazuki-v2'
New-Item -ItemType Directory -Path $legacyDir -Force | Out-Null
$legacy = Join-Path $legacyDir 'Minazuki-Setup.exe'
$ProgressPreference = 'SilentlyContinue'
Invoke-WebRequest -UseBasicParsing -Uri 'https://github.com/sethun-r/Minazuki/releases/download/v2.2.0/Minazuki-Setup.exe' -OutFile $legacy
if ((Get-FileHash $legacy).Hash -ne '1b150f4c32138efb0cda752cd640c82ab1889b76029746d1a50f668265a3c162') { throw 'Unexpected v2.2.0 fixture' }
Install-PackageUnderTest $legacy
$old = Start-Process -FilePath $exe -PassThru
$limit = (Get-Date).AddSeconds(30)
while ((Get-AppLog) -notmatch 'Settings ready' -and (Get-Date) -lt $limit) { Start-Sleep -Milliseconds 400 }
if ($old.HasExited -or (Get-AppLog) -notmatch 'Settings ready') { throw 'Could not start v2.2.0' }
Write-Host 'SMOKE Started v2.2.0 before live upgrade.'

# Exercise file preservation and the installer's existing-instance shutdown.
$id = 'aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa'
$paper = Join-Path $profileDir "Wallpapers\$id\index.html"
New-Item -Type Directory -Force -Path (Split-Path $paper) | Out-Null
Set-Content $paper '<!doctype html><title>Local wallpaper</title>' -Encoding UTF8
@{papers=@(@{id=$id;name='Kept';entry='index.html';mouseInteraction=$false;brightness=81});silentPaper=$id;turboPaper=$id;performancePaper=$id} |
    ConvertTo-Json -Depth 4 | Set-Content $settings -Encoding UTF8
$hash = (Get-FileHash $settings).Hash
$paperHash = (Get-FileHash $paper).Hash
$expected = (Get-FileHash 'target\payload\Minazuki.exe').Hash
Write-Host "SMOKE Upgrading from $legacy to $installer. Expected app SHA-256 $expected"
if ((Get-Item 'target\payload\Minazuki.exe').VersionInfo.ProductVersion -ne '2.2.1') { throw 'Wrong build payload' }
Install-PackageUnderTest $installer
if (!$old.WaitForExit(5000)) { throw 'The previous process did not exit' }
if ((Get-Item $exe).VersionInfo.ProductVersion -ne '2.2.1') { throw 'Wrong Rust version' }
foreach ($oldFile in 'NAudio.Core.dll','NAudio.Wasapi.dll','Microsoft.Web.WebView2.Core.dll','Microsoft.Web.WebView2.WinForms.dll','Minazuki.exe.config','runtimes\win-x64\native\WebView2Loader.dll') {
    if (Test-Path (Join-Path $dir $oldFile)) { throw "Left a v1 dependency on disk. $oldFile" }
}
if ((Get-FileHash $exe).Hash -ne $expected) { throw 'Unexpected installed binary' }
if (Test-Path (Join-Path $dir 'Minazuki.next')) { throw 'Replacement was not finalized' }
foreach ($asset in 'web\ui\index.html','web\ui\settings.js','web\wallpaper\js\player.js') {
    if ((Get-FileHash (Join-Path $dir $asset)).Hash -ne (Get-FileHash (Join-Path 'target\payload' $asset)).Hash) { throw "Stale installed asset $asset" }
}
Write-Host 'SMOKE Verified native payload and v1 cleanup.'
Test-SettingsWindow
Test-SettingsWindow -FromTray
if ((Get-FileHash $settings).Hash -ne $hash -or (Get-FileHash $paper).Hash -ne $paperHash) { throw 'Upgrade changed existing files' }
Write-Host 'SMOKE Upgrade preserved settings and wallpaper bytes.'
