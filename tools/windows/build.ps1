param([Parameter(Mandatory)][string]$Tag)
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
Set-Location "$PSScriptRoot/../.."
$version = (Get-Content apps/desktop/src-tauri/tauri.conf.json -Raw | ConvertFrom-Json).version
if ($Tag -notmatch '^v\d+\.\d+\.\d+(-[0-9A-Za-z.-]+)?$' -or ($Tag.Split('-')[0] -ne "v$version")) { throw 'Invalid release tag' }
$work = (New-Item -Type Directory "local/win-$([guid]::NewGuid())").FullName
$app = (New-Item -Type Directory "$work/app").FullName
function Fetch($url, $name, $hash) {
    $file = "$work/$name"
    curl.exe -fsSL --retry 3 $url -o $file
    if ((Get-FileHash $file).Hash -ne $hash) { throw "Invalid checksum for $name" }
}
Push-Location packages
npm ci --no-audit --no-fund
Pop-Location
Push-Location apps/desktop
npm ci --no-audit --no-fund
npm run build
Pop-Location
cargo build --release --locked --features tauri/custom-protocol --manifest-path apps/desktop/src-tauri/Cargo.toml
Copy-Item apps/desktop/src-tauri/target/release/ultimate-karaoke.exe $app
# App-local C++ runtime for the native renderer and Python extensions.
$vswhere = "${env:ProgramFiles(x86)}/Microsoft Visual Studio/Installer/vswhere.exe"
$vs = & $vswhere -latest -products '*' -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
$crt = Get-Item "$vs/VC/Redist/MSVC/*/x64/Microsoft.VC*.CRT" | Sort-Object FullName -Descending | Select-Object -First 1
if (!$crt) { throw 'No x64 Visual C++ redistributable found' }
Copy-Item "$($crt.FullName)/*.dll" $app
"$Tag $(git rev-parse HEAD)" | Set-Content "$app/VERSION" -Encoding ascii
git archive --format=tar -o "$work/backend.tar" HEAD creator/backend
New-Item -Type Directory "$app/backend" | Out-Null
& "$env:SystemRoot/System32/tar.exe" -xf "$work/backend.tar" -C "$app/backend" --strip-components=2

Fetch 'https://github.com/shinchiro/mpv-winbuild-cmake/releases/download/20261210/mpv-dev-x86_64-20261210-git-afd386480c.7z' mpv.7z 9f7cb0c52e4e1297aa5ab2e33fe59273b81646a8d93b9361042d8d4c875d3af5
7z e "$work/mpv.7z" "-o$app" -r libmpv-2.dll
# TorchCodec 0.7 requires the FFmpeg 7 DLLs.
Fetch 'https://github.com/FFmpeg-Builds/FFmpeg-Builds/releases/download/autobuild-2026-07-31-14-10/ffmpeg-n7.1.5-12-g1fdbca85aa-win64-gpl-shared-7.1.zip' ffmpeg.zip 3e61e96b44bce30f0fad9fc31955be7fe4d6690d6a5a2b65c62494e262f8369e
7z e "$work/ffmpeg.zip" "-o$app" -r '*.dll' ffmpeg.exe ffprobe.exe
Fetch 'https://github.com/yt-dlp/yt-dlp/releases/download/2026.12.12/yt-dlp.exe' yt-dlp.exe 4ecf269cf8d492df9a1e5c8b52658a2b531bb18cb7739045229707fa3d8c76b6
Move-Item "$work/yt-dlp.exe" $app
$wheel = (Invoke-RestMethod https://pypi.org/pypi/sounddevice/0.5.3/json).urls | Where-Object filename -like '*win_amd64.whl'
Fetch $wheel.url audio.zip f55ad20082efc2bdec06928e974fbcae07bc6c405409ae1334cefe7d377eb687
7z e "$work/audio.zip" "-o$work" -r libportaudio64bit.dll
Move-Item "$work/libportaudio64bit.dll" "$app/portaudio.dll"

uv python install --no-bin --install-dir "$work/managed" cpython-3.12.16-windows-x86_64-none
Move-Item "$work/managed/cpython-3.12.16-windows-x86_64-none" "$app/python"
$site = "$app/python/Lib/site-packages"
Move-Item $site "$work/original"
uv pip install --no-config --link-mode copy --python "$app/python/python.exe" --target $site -r creator/backend/requirements-lock/win32-x86_64-py3.12.txt --extra-index-url https://download.pytorch.org/whl/cpu --index-strategy unsafe-best-match
'import os, sys; _media = os.add_dll_directory(os.path.dirname(os.path.dirname(sys.executable)))' | Set-Content "$site/sitecustomize.py"
Get-ChildItem "$app/python" -Recurse -Filter '*.pyc' | Remove-Item
$compiler = "${env:ProgramFiles(x86)}/Inno Setup 6/ISCC.exe"
& $compiler /Qp "/DSource=$app" "/DRelease=$Tag" "/O$PWD/local" tools/windows/setup.iss
