param([Parameter(Mandatory)][string]$Tag)
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
$work = (New-Item -Type Directory "$env:RUNNER_TEMP/uk-$([guid]::NewGuid())").FullName
$app = "$work\Test App"
$setup = "$PWD\local\Ultimate-Karaoke-x64-Setup.exe"
function Run-Checked($program, $arguments) {
    $p = Start-Process $program -ArgumentList $arguments -PassThru -Wait
    if ($p.ExitCode -ne 0) {
        Get-ChildItem "$work/data" -Recurse -Filter "*.log" -ErrorAction SilentlyContinue | ForEach-Object { Get-Content $_ -Tail 30 }
        throw "$program failed with $($p.ExitCode)"
    }
}
Run-Checked $setup "/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /DIR=`"$app`""
if ((Get-Content "$app/VERSION") -ne "$Tag $(git rev-parse HEAD)") { throw 'Incorrect installed version' }
$env:PATH = "$app;$env:PATH"
$env:PYTHONNOUSERSITE = '1'
$env:PYTHONDONTWRITEBYTECODE = '1'
& "$app/ffmpeg.exe" -version
& "$app/ffprobe.exe" -version
& "$app/yt-dlp.exe" --version
& "$app/python/python.exe" -c 'import ctypes, torchcodec, whisperx, demucs, onnxruntime, fastapi; ctypes.CDLL("libmpv-2.dll"); ctypes.CDLL("portaudio.dll")'
$python = "$app/python/python.exe"
$port = & $python -c 'import socket; s=socket.socket(); s.bind(("127.0.0.1",0)); print(s.getsockname()[1])'
$engine = Start-Process $python -WorkingDirectory "$app/backend" -ArgumentList "main.py --data-dir `"$work/engine`" --port $port --ask-before-downloads --hold-on-refusal" -PassThru -NoNewWindow
try {
    foreach ($attempt in 1..60) {
        if ($engine.HasExited) { throw 'Engine exited before health check' }
        try {
            $health = Invoke-RestMethod "http://127.0.0.1:$port/api/health" -TimeoutSec 2
            if ($health.status -eq 'ok' -and $health.pid -eq $engine.Id -and $health.asks_before_downloads) { break }
        } catch { }
        if ($attempt -eq 60) { throw 'Engine health check timed out' }
        Start-Sleep 1
    }
} finally {
    if (!$engine.HasExited) { $engine.Kill($true); $engine.WaitForExit() }
}
New-Item -Type Directory "$work/data/settings" -Force | Out-Null
'{"port":18979,"autoStart":false}' | Set-Content "$work/data/settings/songbook.json"
Run-Checked "$app/ultimate-karaoke.exe" "--data-dir `"$work/data`" --check `"$work/results`" --check-part smoke --check-seconds 90"
$report = Get-Content "$work/results/check.json" -Raw | ConvertFrom-Json
$report | ConvertTo-Json -Depth 4
if ($report.version -ne $Tag.Substring(1) -or $report.problems.Count) { throw 'Desktop check failed' }
if ($report.video.Count -ne 2 -or ($report.video | Where-Object shown -lt 1)) { throw 'Native frame check failed' }
# Exercise upgrade in the same folder and make sure user data survives.
'previous' | Set-Content "$app/VERSION"
Run-Checked $setup "/UPDATE /VERYSILENT /SUPPRESSMSGBOXES /NORESTART /DIR=`"$app`""
if ((Get-Content "$app/VERSION") -ne "$Tag $(git rev-parse HEAD)") { throw 'Upgrade failed' }
Run-Checked "$app/unins000.exe" '/VERYSILENT /SUPPRESSMSGBOXES /NORESTART'
if (Test-Path "$app/ultimate-karaoke.exe") { throw 'Uninstall failed' }
if (!(Test-Path "$work/data/settings/songbook.json")) { throw 'Settings lost' }
