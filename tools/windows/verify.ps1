param([Parameter(Mandatory)][string]$Tag)
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
$work = (New-Item -Type Directory "$env:RUNNER_TEMP/uk-$([guid]::NewGuid())").FullName
$app = "$work\Test App"
$setup = "$PWD\local\Ultimate-Karaoke-x64-Setup.exe"
function Run-Checked($program, $arguments) {
    $p = Start-Process $program -ArgumentList $arguments -PassThru -Wait
    if ($p.ExitCode -ne 0) { throw "$program failed with $($p.ExitCode)" }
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
New-Item -Type Directory "$work/data/settings" -Force | Out-Null
'{"port":18979,"autoStart":false}' | Set-Content "$work/data/settings/songbook.json"
Run-Checked "$app/ultimate-karaoke.exe" "--data-dir `"$work/data`" --check `"$work/results`" --check-part smoke --check-seconds 90"
$report = Get-Content "$work/results/check.json" -Raw | ConvertFrom-Json
$report
if ($report.version -ne $Tag.Substring(1) -or $report.problems.Count) { throw 'Desktop check failed' }
Run-Checked "$app/unins000.exe" '/VERYSILENT /SUPPRESSMSGBOXES /NORESTART'
if (Test-Path "$app/ultimate-karaoke.exe") { throw 'Uninstall failed' }
