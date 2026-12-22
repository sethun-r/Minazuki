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
            if ($output -match 'Exception|Power detection unavailable') { throw 'Startup error in app.log' }
            if ($title -like '*Wallpaper settings*' -and $output -match 'Settings ready\.' -and $process.Responding) { break }
        } while ((Get-Date) -lt $limit)
        Start-Sleep -Seconds 2
        $process.Refresh()
        if ($process.HasExited -or $process.MainWindowTitle -notlike '*Wallpaper settings*' -or !$process.Responding -or $output -notmatch 'Settings ready\.') {
            throw 'No responsive wallpaper settings window'
        }
        Write-Host "SMOKE $output"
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
git archive --format=zip -o $archive 0770515afab23a2b41c027825a17ae1544ad8513 Minazuki-Setup.exe
if ($LASTEXITCODE -ne 0) { throw 'Could not retrieve the v1.1 fixture' }
Expand-Archive -LiteralPath $archive -DestinationPath $legacyDir
$legacy = Join-Path $legacyDir 'Minazuki-Setup.exe'
if ((Get-FileHash $legacy).Hash -ne 'c1ecfef8435a0299cf65a5b16e8b7b9a459cbbeca27669d02536be777b0ab32d') { throw 'Unexpected v1.1 fixture' }
Install-PackageUnderTest $legacy
$old = Start-Process -FilePath $exe -PassThru
$limit = (Get-Date).AddSeconds(12)
while ((Get-AppLog) -notmatch 'TrimEnd\(Char\)' -and (Get-Date) -lt $limit) { Start-Sleep -Milliseconds 400 }
if ($old.HasExited -or (Get-AppLog) -notmatch 'TrimEnd\(Char\)') { throw 'Expected the v1.1 startup failure' }
Write-Host 'SMOKE Reproduced the v1.1 failure before settings opened.'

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
Test-SettingsWindow
Test-SettingsWindow -FromTray
if ((Get-FileHash $settings).Hash -ne $hash -or (Get-FileHash $paper).Hash -ne $paperHash) { throw 'Upgrade changed existing files' }
Write-Host 'SMOKE Upgrade preserved settings and wallpaper bytes.'
