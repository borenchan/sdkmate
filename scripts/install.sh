#!/usr/bin/env bash
# sdkm 官方安装脚本（macOS / Linux）：
# 默认安装 desktop 版（CLI + GUI）；--cli 只装 CLI（Linux 走 musl 全静态，零依赖）。
# 安装到 ~/.sdkm（或 $SDKM_HOME），升级时原地覆盖二进制、保留已装 SDK。
# 用法: curl -fsSL https://raw.githubusercontent.com/borenchan/sdkmate/master/scripts/install.sh | bash
#       curl -fsSL .../install.sh | bash -s -- --cli
set -euo pipefail

REPO="borenchan/sdkmate"
INSTALL_DIR="${SDKM_HOME:-$HOME/.sdkm}"

CLI_ONLY=0
for arg in "$@"; do
  case "$arg" in
    --cli) CLI_ONLY=1 ;;
    -h|--help) echo "usage: install.sh [--cli]"; exit 0 ;;
    *) echo "Unknown option: $arg" >&2; exit 1 ;;
  esac
done

# 平台/架构检测
os="$(uname -s)"
arch="$(uname -m)"
case "$os" in
  Darwin) platform="macos" ;;
  Linux)  platform="linux" ;;
  *) echo "Unsupported OS: $os" >&2; exit 1 ;;
esac
case "$arch" in
  x86_64|amd64)  arch="x86_64" ;;
  aarch64|arm64) arch="aarch64" ;;
  *) echo "Unsupported arch: $arch" >&2; exit 1 ;;
esac

# 选产物：desktop 用 gnu 包（GUI 依赖图形栈）；--cli 的 Linux 用 musl 全静态
if [ "$platform" = "linux" ]; then
  if [ "$CLI_ONLY" = 1 ]; then
    asset="sdkm-linux-${arch}-musl.tar.gz"
  else
    asset="sdkm-desktop-linux-${arch}-gnu.tar.gz"
  fi
else
  if [ "$CLI_ONLY" = 1 ]; then
    asset="sdkm-macos-${arch}.tar.gz"
  else
    asset="sdkm-desktop-macos-${arch}.tar.gz"
  fi
fi

# 取最新版本号：跟随 releases/latest 重定向，不走 API（避免未认证限流）
tag="$(curl -fsSLI --http1.1 --retry 3 --connect-timeout 30 -o /dev/null -w '%{url_effective}' "https://github.com/$REPO/releases/latest" | sed 's|.*/tag/||')"
case "$tag" in
  v*) ;;
  *) echo "Failed to resolve latest release tag (got: $tag)" >&2; exit 1 ;;
esac

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
echo "Downloading $asset ($tag) ..."
curl -fsSL --http1.1 --retry 3 --connect-timeout 30 "https://github.com/$REPO/releases/download/$tag/$asset" -o "$tmp/$asset"

# 压缩包内是 .sdkm/ 目录：先解到临时目录，只覆盖二进制，不动已有 config/store
tar -xzf "$tmp/$asset" -C "$tmp"
mkdir -p "$INSTALL_DIR"
# 按变体确定应有的二进制：desktop 必须含 GUI，缺失即报错（不静默装成半套）
if [ "$CLI_ONLY" = 1 ]; then bins="sdkm"; else bins="sdkm sdkm-gui"; fi
for bin in $bins; do
  if [ ! -f "$tmp/.sdkm/$bin" ]; then
    echo "Expected binary '$bin' missing from archive $asset" >&2; exit 1
  fi
  # 先写暂存文件再原子替换，避免中断留下半截二进制
  cp "$tmp/.sdkm/$bin" "$INSTALL_DIR/$bin.new"
  chmod +x "$INSTALL_DIR/$bin.new"
  mv -f "$INSTALL_DIR/$bin.new" "$INSTALL_DIR/$bin"
done
# --cli 时清掉可能残留的 GUI，避免半 desktop 状态（self update 会误判为组合包）
if [ "$CLI_ONLY" = 1 ]; then
  rm -f "$INSTALL_DIR/sdkm-gui"
fi

echo ""
echo "Installed sdkm $tag to $INSTALL_DIR"
echo "Next steps:"
echo "  1. $INSTALL_DIR/sdkm init        # set up PATH and shell integration"
echo "  2. sdkm install java 21          # install your first SDK"
if [ "$CLI_ONLY" != 1 ]; then
  echo "  3. sdkm-gui                      # launch the desktop GUI"
fi