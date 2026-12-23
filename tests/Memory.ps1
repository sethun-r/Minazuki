# Compare the same built-in scene in two fresh test processes. Include WebView2
# descendants and exclude cargo, the sampler and the Windows desktop.
$ErrorActionPreference = 'Stop'
function Measure-Renderer([string]$Kind) {
    $env:MINAZUKI_BACKEND = $Kind
    $marker = Join-Path $env:TEMP ("minazuki-{0}.pid" -f [guid]::NewGuid())
    $env:MINAZUKI_SAMPLE = $marker
    $runner = Start-Process -FilePath cargo -NoNewWindow -PassThru -ArgumentList 'test --locked --release --target x86_64-pc-windows-msvc --bin Minazuki renderer_memory -- --ignored --nocapture'
    try {
        $limit = (Get-Date).AddSeconds(60)
        while (!(Test-Path $marker)) {
            if ($runner.HasExited -or (Get-Date) -gt $limit) { throw "$Kind renderer did not start" }
            Start-Sleep -Milliseconds 150
        }
        $rootId = [int](Get-Content -Raw $marker)
        $samples = foreach ($sample in 1..5) {
            $procs = Get-CimInstance Win32_Process -Property ProcessId,ParentProcessId,Name
            $ids = @($rootId)
            do {
                $children = @($procs | Where-Object { $_.ParentProcessId -in $ids -and $_.ProcessId -notin $ids })
                foreach ($child in $children) { $ids += $child.ProcessId }
            } while ($children.Count -gt 0)
            $browsers = @($procs | Where-Object { $_.ProcessId -in $ids -and $_.Name -eq 'msedgewebview2.exe' })
            if (($Kind -eq 'web') -ne ($browsers.Count -gt 0)) { throw "$Kind has unexpected WebView2 process count" }
            $counters = @(Get-CimInstance Win32_PerfRawData_PerfProc_Process | Where-Object { $_.IDProcess -in $ids })
            if ($rootId -notin $counters.IDProcess -or $counters.Count -lt $ids.Count) {
                Write-Host "Waiting for process counters for $Kind"
            } else {
                $mib = [math]::Round(($counters | Measure-Object WorkingSetPrivate -Sum).Sum / 1MB, 1)
                if ($mib -le 0) { throw 'Invalid memory reading' }
                Write-Host "RAM sample $Kind $mib MiB with $($browsers.Count) WebView2 processes"
                $mib
            }
            Start-Sleep -Milliseconds 600
        }
        if ($samples.Count -lt 3) { throw 'Too few complete memory samples' }
        $median = @($samples | Sort-Object)[[math]::Floor($samples.Count / 2)]
        Write-Host "MEMORY $Kind 1920x1080 private working set median $median MiB"
    } finally {
        Remove-Item -LiteralPath $marker -Force -ErrorAction SilentlyContinue
        Remove-Item Env:MINAZUKI_SAMPLE,Env:MINAZUKI_BACKEND -ErrorAction SilentlyContinue
        if (!$runner.WaitForExit(20000) -or $runner.ExitCode -ne 0) { throw "$Kind rendering test failed" }
    }
}
Measure-Renderer native
Measure-Renderer web
