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
"$Tag $(git rev-parse HEAD)" | Set-Content "$app/VERSION" -Encoding ascii
git archive --format=tar -o "$work/backend.tar" HEAD creator/backend
New-Item -Type Directory "$app/backend" | Out-Null
& "$env:SystemRoot/System32/tar.exe" -xf "$work/backend.tar" -C "$app/backend" --strip-components=2

Fetch 'https://github.com/shinchiro/mpv-winbuild-cmake/releases/download/20261210/mpv-dev-x86_64-20261210-git-afd386480c.7z' mpv.7z 9f7cb0c52e4e1297aa5ab2e33fe59273b81646a8d93b9361042d8d4c875d3af5
7z e "$work/mpv.7z" "-o$app" -r libmpv-2.dll
Fetch 'https://github.com/GyanD/codexffmpeg/releases/download/8.0.1/ffmpeg-8.0.1-full_build-shared.zip' ffmpeg.zip e4a40b46e3a3f3e5f2ed28352bd1fd6c733ae3808a8743682ef7f0d4e20c7d51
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
Get-Content creator/backend/requirements-lock/linux-x86_64-py3.12.txt | Where-Object { $_ -notmatch '^(uvloop|triton)==' } | Set-Content "$work/requirements.txt"
uv pip install --no-config --link-mode copy --python "$app/python/python.exe" --target $site -r "$work/requirements.txt" --extra-index-url https://download.pytorch.org/whl/cpu --index-strategy unsafe-best-match
'import os, sys; _media = os.add_dll_directory(os.path.dirname(os.path.dirname(sys.executable)))' | Set-Content "$site/sitecustomize.py"
Get-ChildItem "$app/python" -Recurse -Filter '*.pyc' | Remove-Item
$compiler = "${env:ProgramFiles(x86)}/Inno Setup 6/ISCC.exe"
& $compiler /Qp "/DSource=$app" "/DRelease=$Tag" "/O$PWD/local" tools/windows/setup.iss
