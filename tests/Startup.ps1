# Exercise the actual uploaded installer on a disposable GitHub Windows runner.
# Never install over a developer's own profile.
$ErrorActionPreference = 'Stop'
if ($env:GITHUB_ACTIONS -ne 'true' -or $env:RUNNER_ENVIRONMENT -ne 'github-hosted') {
    throw 'Run the installation test on an isolated GitHub-hosted Windows runner.'
}
$dir = Join-Path $env:LOCALAPPDATA 'Programs\Minazuki'
$profileDir = Join-Path $env:LOCALAPPDATA 'Minazuki'
$log = Join-Path $profileDir 'app.log'
$exe = Join-Path $dir 'Minazuki.exe'
if ((Test-Path $dir) -or (Test-Path $profileDir)) { throw 'Expected a clean profile' }
$begin = Get-Date
$installer = (Resolve-Path '.\Minazuki-Setup.exe').Path
Write-Host "SMOKE Installer SHA-256 $((Get-FileHash $installer).Hash)"
$setup = Start-Process -FilePath $installer -ArgumentList '/S' -PassThru
if (!$setup.WaitForExit(30000) -or $setup.ExitCode -ne 0) { throw 'Installer failed' }
Write-Host "SMOKE Installed $((Get-Item $exe).VersionInfo.FileVersion) SHA-256 $((Get-FileHash $exe).Hash)"
Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes

function Show-Diagnostics($process) {
    if (Test-Path $log) { Get-Content $log -Tail 40 }
    if (!$process.HasExited -and $process.MainWindowHandle -ne [IntPtr]::Zero) {
        $root = [Windows.Automation.AutomationElement]::FromHandle($process.MainWindowHandle)
        $items = $root.FindAll([Windows.Automation.TreeScope]::Descendants, [Windows.Automation.Condition]::TrueCondition)
        $items | Select-Object -First 20 | ForEach-Object { Write-Host "SMOKE UI $($_.Current.Name)" }
    }
    Get-WinEvent -FilterHashtable @{LogName='Application';StartTime=$begin} -ErrorAction SilentlyContinue |
        Where-Object { $_.Message -match 'Minazuki\.exe' } | Select-Object -First 3 -ExpandProperty Message
}
$process = Start-Process -FilePath $exe -PassThru
try {
    $limit = (Get-Date).AddSeconds(30)
    $lastTitle = $null
    do {
        Start-Sleep -Milliseconds 400
        $process.Refresh()
        if ($process.HasExited) { throw "Exited at launch with code $($process.ExitCode)" }
        $title = $process.MainWindowTitle
        if ($lastTitle -ne $title) { Write-Host "SMOKE Window '$title'"; $lastTitle = $title }
        if ($title -like '*Wallpaper settings*') {
            Start-Sleep -Seconds 3
            $process.Refresh()
            if (!$process.HasExited -and $process.Responding -and $process.MainWindowTitle -like '*Wallpaper settings*') { break }
        }
    } while ((Get-Date) -lt $limit)
    Show-Diagnostics $process
    if ($process.HasExited -or $process.MainWindowTitle -notlike '*Wallpaper settings*' -or !$process.Responding) {
        throw 'No responsive wallpaper settings window'
    }
    $stop = Start-Process -FilePath $exe -ArgumentList '--exit' -PassThru
    if (!$stop.WaitForExit(12000) -or $stop.ExitCode -ne 0 -or !$process.WaitForExit(5000)) { throw 'Graceful exit failed' }
    Write-Host 'SMOKE Installed app opened settings and closed normally.'
} catch {
    Show-Diagnostics $process
    throw
} finally {
    if (!$process.HasExited) { Stop-Process -Id $process.Id -Force }
}
