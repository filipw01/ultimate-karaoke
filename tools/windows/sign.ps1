param([Parameter(Mandatory)][string]$Tag, [switch]$TestKey)
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
$work = (New-Item -Type Directory "$env:RUNNER_TEMP/key-$([guid]::NewGuid())").FullName
$setup = "$PWD/local/Ultimate-Karaoke-x64-Setup.exe"
try {
    curl.exe -fsSL --retry 3 https://github.com/jedisct1/minisign/releases/download/2.0.1/minisign-2.0.1-win64.zip -o "$work/tool.zip"
    if ((Get-FileHash "$work/tool.zip").Hash -ne 'c96dba875b7b8ad9c0e5f1341182ee1854f03f8b0315dfd7faa39a9770297bf9') { throw 'Invalid Minisign checksum' }
    Expand-Archive "$work/tool.zip" "$work/tool"
    $tool = "$work/tool/minisign-win64/x86_64/minisign.exe"
    if ($TestKey) {
        & $tool -G -E -W -s "$work/key" -p "$work/pub"
        "UK_TEST_PUBLIC_KEY=$([Convert]::ToBase64String([IO.File]::ReadAllBytes("$work/pub")))" >> $env:GITHUB_ENV
    } else {
        $manual = $env:GITHUB_EVENT_NAME -eq 'workflow_dispatch' -and $env:GITHUB_REF -eq 'refs/heads/main'
        $tagged = $env:GITHUB_EVENT_NAME -eq 'push' -and $env:GITHUB_REF -ceq "refs/tags/$Tag"
        if (!$env:SIGNING_KEY -or !($manual -or $tagged)) { throw 'Missing release key or wrong branch' }
        [IO.File]::WriteAllText("$work/key", $env:SIGNING_KEY.Trim() + "`n")
        Remove-Item Env:SIGNING_KEY
        $public = (Get-Content apps/desktop/src-tauri/tauri.conf.json -Raw | ConvertFrom-Json).plugins.updater.pubkey
        [IO.File]::WriteAllBytes("$work/pub", [Convert]::FromBase64String($public))
    }
    $version = $Tag.Substring(1)
    & $tool -S -s "$work/key" -m $setup -x "$work/signature" -t "version:$version"
    & $tool -V -p "$work/pub" -m $setup -x "$work/signature"
    $signature = [Convert]::ToBase64String([IO.File]::ReadAllBytes("$work/signature"))
    @{version=$version; signature=$signature} | ConvertTo-Json | Set-Content local/windows-x86_64.json
} finally {
    Remove-Item -LiteralPath $work -Recurse -Force
}
