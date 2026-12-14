#!/usr/bin/env bash
# sdkm 官方安装脚本（macOS / Linux）：
# 下载最新 Release 产物，安装到 ~/.sdkm（或 $SDKM_HOME），升级时原地覆盖二进制、保留已装 SDK。
# 用法: curl -fsSL https://raw.githubusercontent.com/borenchan/sdkmate/master/scripts/install.sh | bash
set -euo pipefail

REPO="borenchan/sdkmate"
INSTALL_DIR="${SDKM_HOME:-$HOME/.sdkm}"

# 平台/架构检测：Linux 选 musl 全静态产物，不依赖宿主 glibc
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
if [ "$platform" = "linux" ]; then
  asset="sdkm-linux-${arch}-musl.tar.gz"
else
  asset="sdkm-macos-${arch}.tar.gz"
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
# 先写暂存文件再原子替换，避免中断留下半截二进制
cp "$tmp/.sdkm/sdkm" "$INSTALL_DIR/sdkm.new"
chmod +x "$INSTALL_DIR/sdkm.new"
mv -f "$INSTALL_DIR/sdkm.new" "$INSTALL_DIR/sdkm"

echo ""
echo "Installed sdkm $tag to $INSTALL_DIR"
echo "Next steps:"
echo "  1. $INSTALL_DIR/sdkm init        # set up PATH and shell integration"
echo "  2. sdkm install java 21          # install your first SDK"