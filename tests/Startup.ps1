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
            if ($title -like '*Wallpaper settings*' -and $output -match 'Settings ready\. Minazuki 2\.0\.0' -and $process.Responding) { break }
        } while ((Get-Date) -lt $limit)
        Start-Sleep -Seconds 2
        $process.Refresh()
        if ($process.HasExited -or $process.MainWindowTitle -notlike '*Wallpaper settings*' -or !$process.Responding -or $output -notmatch 'Settings ready\. Minazuki 2\.0\.0') {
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

# Use the exact previous release from Git history, never a rebuilt approximation.
$legacyDir = Join-Path $env:RUNNER_TEMP 'v11'
$archive = Join-Path $env:RUNNER_TEMP 'v11.zip'
git archive --format=zip -o $archive 99c80680d835b7230a0af5edce50b4770b4f0b76 Minazuki-Setup.exe
if ($LASTEXITCODE -ne 0) { throw 'Could not retrieve the v1.1.1 fixture' }
Expand-Archive -LiteralPath $archive -DestinationPath $legacyDir
$legacy = Join-Path $legacyDir 'Minazuki-Setup.exe'
if ((Get-FileHash $legacy).Hash -ne '054402ce353a22994d96a0f1893e392cc8bd02168accd32b9ec8c33c89b1f222') { throw 'Unexpected v1.1.1 fixture' }
Install-PackageUnderTest $legacy
$old = Start-Process -FilePath $exe -PassThru
$limit = (Get-Date).AddSeconds(30)
while ((Get-AppLog) -notmatch 'Settings ready' -and (Get-Date) -lt $limit) { Start-Sleep -Milliseconds 400 }
if ($old.HasExited -or (Get-AppLog) -notmatch 'Settings ready') { throw 'Could not start v1.1.1' }
Write-Host 'SMOKE Started v1.1.1 before live upgrade.'

# Exercise file preservation and the installer's existing-instance shutdown.
$id = 'aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa'
$paper = Join-Path $profileDir "Wallpapers\$id\index.html"
New-Item -Type Directory -Force -Path (Split-Path $paper) | Out-Null
Set-Content $paper '<!doctype html><title>Local wallpaper</title>' -Encoding UTF8
@{papers=@(@{id=$id;name='Kept';entry='index.html';mouseInteraction=$false});silentPaper=$id;turboPaper=$id;performancePaper=$id} |
    ConvertTo-Json -Depth 4 | Set-Content $settings -Encoding UTF8
$hash = (Get-FileHash $settings).Hash
$paperHash = (Get-FileHash $paper).Hash
Install-PackageUnderTest $installer
if (!$old.WaitForExit(5000)) { throw 'The previous process did not exit' }
if ((Get-Item $exe).VersionInfo.ProductVersion -ne '2.0.0') { throw 'Wrong Rust version' }
foreach ($oldFile in 'NAudio.Core.dll','NAudio.Wasapi.dll','Microsoft.Web.WebView2.Core.dll','Microsoft.Web.WebView2.WinForms.dll','Minazuki.exe.config','runtimes\win-x64\native\WebView2Loader.dll') {
    if (Test-Path (Join-Path $dir $oldFile)) { throw "Left a v1 dependency on disk. $oldFile" }
}
if ((Get-FileHash $exe).Hash -ne (Get-FileHash target\payload\Minazuki.exe).Hash) { throw 'Unexpected installed binary' }
Write-Host 'SMOKE Verified native payload and v1 cleanup.'
Test-SettingsWindow
Test-SettingsWindow -FromTray
if ((Get-FileHash $settings).Hash -ne $hash -or (Get-FileHash $paper).Hash -ne $paperHash) { throw 'Upgrade changed existing files' }
Write-Host 'SMOKE Upgrade preserved settings and wallpaper bytes.'
