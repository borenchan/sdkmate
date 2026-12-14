# sdkm 官方安装脚本（Windows）：
# 默认安装 desktop 版（CLI + GUI）；设 $env:SDKM_CLI='1' 只装 CLI。
# 安装到 ~\.sdkm（或 $env:SDKM_HOME），升级时原地覆盖二进制、保留已装 SDK。
# 用法: irm https://raw.githubusercontent.com/borenchan/sdkmate/master/scripts/install.ps1 | iex
#       $env:SDKM_CLI='1'; irm .../install.ps1 | iex
$ErrorActionPreference = 'Stop'
# 关闭进度条：PS 5.1 的 IWR 进度渲染会把下载拖慢几十倍
$ProgressPreference = 'SilentlyContinue'
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12

$Repo = 'borenchan/sdkmate'
$InstallDir = if ($env:SDKM_HOME) { $env:SDKM_HOME } else { Join-Path $HOME '.sdkm' }
$CliOnly = $env:SDKM_CLI -and $env:SDKM_CLI -notin '0','false'

# 架构检测：当前 Release 仅提供 x86_64；32 位 PowerShell 在 64 位系统会把
# PROCESSOR_ARCHITECTURE 报成 x86，需同时看 PROCESSOR_ARCHITEW6432
if ($env:PROCESSOR_ARCHITECTURE -ne 'AMD64' -and $env:PROCESSOR_ARCHITEW6432 -ne 'AMD64') {
    Write-Error "Unsupported arch: $env:PROCESSOR_ARCHITECTURE (only x86_64 is published)"
    exit 1
}

# 取最新版本号：跟随 releases/latest 重定向取最终 URL，不走 API（避免未认证限流）
# PS 5.1 的 BaseResponse 是 HttpWebResponse；PS 7+ 是 HttpResponseMessage
$resp = Invoke-WebRequest "https://github.com/$Repo/releases/latest" -UseBasicParsing
$base = $resp.BaseResponse
$finalUri = if ($PSVersionTable.PSVersion.Major -lt 6) { $base.ResponseUri } else { $base.RequestMessage.RequestUri }
$tag = ($finalUri.AbsolutePath -split '/')[-1]
if (-not $tag -or $tag -notmatch '^v') { Write-Error "Failed to resolve latest release tag (got: $tag)"; exit 1 }

$asset = if ($CliOnly) { 'sdkm-windows-x86_64.zip' } else { 'sdkm-desktop-windows-x86_64.zip' }
$url = "https://github.com/$Repo/releases/download/$tag/$asset"
$tmp = Join-Path ([IO.Path]::GetTempPath()) ("sdkm-install-" + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Force $tmp | Out-Null
try {
    Write-Host "Downloading $asset ($tag) ..."
    Invoke-WebRequest $url -OutFile (Join-Path $tmp $asset) -UseBasicParsing

    # 压缩包内是 .sdkm\ 目录：先解到临时目录，只覆盖二进制，不动已有 config/store
    Expand-Archive (Join-Path $tmp $asset) -DestinationPath $tmp -Force
    New-Item -ItemType Directory -Force $InstallDir | Out-Null
    # 按变体确定应有的二进制：desktop 必须含 GUI，缺失即报错（不静默装成半套）
    $bins = if ($CliOnly) { @('sdkm.exe') } else { @('sdkm.exe','sdkm-gui.exe') }
    foreach ($bin in $bins) {
        $src = Join-Path $tmp ".sdkm\$bin"
        if (-not (Test-Path $src)) { Write-Error "Expected binary '$bin' missing from archive $asset"; exit 1 }
        # 先写暂存文件再原子替换，避免中断留下半截二进制
        $staging = Join-Path $InstallDir "$bin.new"
        Copy-Item $src $staging -Force
        Move-Item -Force $staging (Join-Path $InstallDir $bin)
    }
    # --cli 时清掉可能残留的 GUI，避免半 desktop 状态（self update 会误判为组合包）
    if ($CliOnly) { Remove-Item (Join-Path $InstallDir 'sdkm-gui.exe') -Force -ErrorAction SilentlyContinue }
}
finally {
    Remove-Item -Recurse -Force $tmp -ErrorAction SilentlyContinue
}

Write-Host ''
Write-Host "Installed sdkm $tag to $InstallDir"
Write-Host 'Next steps:'
Write-Host "  1. Run '$InstallDir\sdkm.exe init' in an elevated (admin) terminal"
Write-Host '  2. sdkm install java 21'
if (-not $CliOnly) { Write-Host '  3. sdkm-gui                      # launch the desktop GUI' }