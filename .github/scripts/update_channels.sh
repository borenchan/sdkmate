#!/usr/bin/env bash
# 把最新 release 同步到 homebrew-tap / scoop-bucket（尽力而为的分发步骤）。
# 由独立 workflow 在主 release 完成后触发：本脚本失败不影响发布本身。
# 两个渠道互相隔离；版本相同则幂等跳过。
# 环境变量: GH_TOKEN(读 sdkmate) CHANNELS_TOKEN(写分发仓库) DRY_RUN=1(只提交不推送)
set -uo pipefail

REPO="borenchan/sdkmate"
WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT

TAG="$(gh release view --repo "$REPO" --json tagName --jq .tagName)" || { echo "cannot read latest release" >&2; exit 1; }
VER="${TAG#v}"
echo "latest release: $TAG"

# 下载 5 个产物计算 sha256（不依赖 API digest 字段）
gh release download "$TAG" --repo "$REPO" --dir "$WORK/assets" \
  --pattern "sdkm-macos-*.tar.gz" \
  --pattern "sdkm-linux-*-musl.tar.gz" \
  --pattern "sdkm-windows-x86_64.zip" || exit 1

sha() { sha256sum "$WORK/assets/$1" | cut -d' ' -f1; }
SHA_MAC_ARM="$(sha sdkm-macos-aarch64.tar.gz)"
SHA_MAC_X64="$(sha sdkm-macos-x86_64.tar.gz)"
SHA_LINUX_ARM="$(sha sdkm-linux-aarch64-musl.tar.gz)"
SHA_LINUX_X64="$(sha sdkm-linux-x86_64-musl.tar.gz)"
SHA_WIN="$(sha sdkm-windows-x86_64.zip)"

# bot 提交身份（noreply 邮箱带用户 ID 才能正确归属）
BOT_ID="$(gh api /users/sdkmate-bot%5Bbot%5D --jq .id 2>/dev/null || echo 0)"

# 模板用占位符 + sed 替换，避免 heredoc 展开 Ruby/bash/JSON 里的特殊字符
render() {
  sed -e "s|@VER@|$VER|g" \
      -e "s|@SHA_MAC_ARM@|$SHA_MAC_ARM|g" \
      -e "s|@SHA_MAC_X64@|$SHA_MAC_X64|g" \
      -e "s|@SHA_LINUX_ARM@|$SHA_LINUX_ARM|g" \
      -e "s|@SHA_LINUX_X64@|$SHA_LINUX_X64|g" \
      -e "s|@SHA_WIN@|$SHA_WIN|g" "$1"
}

# 同步单个仓库：clone → 渲染覆盖 → 有变化才提交推送
sync_repo() {
  local repo="$1" path="$2" template="$3"
  local dir="$WORK/$(basename "$repo")"
  # clone 网络抖动重试（对 CI 无影响，主要是本机弱网环境）
  local i
  for i in 1 2 3; do
    if git clone --depth 1 "https://x-access-token:${CHANNELS_TOKEN}@github.com/${repo}.git" "$dir"; then
      break
    fi
    rm -rf "$dir"
    [ "$i" = 3 ] && { echo "[$repo] clone failed after 3 attempts" >&2; return 1; }
    sleep 2
  done
  render "$template" > "$dir/$path"
  git -C "$dir" add -A
  if git -C "$dir" diff --cached --quiet; then
    echo "[$repo] already up to date ($VER)"
    return 0
  fi
  git -C "$dir" \
    -c user.name="sdkmate-bot[bot]" \
    -c user.email="${BOT_ID}+sdkmate-bot[bot]@users.noreply.github.com" \
    commit -q -m "feat: sdkm ${VER}"
  if [ "${DRY_RUN:-0}" = "1" ]; then
    echo "[$repo] DRY_RUN: committed, push skipped"
    git -C "$dir" show --stat HEAD | head -8
    return 0
  fi
  git -C "$dir" push -q origin main && echo "[$repo] pushed $VER"
}

SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
fail=0
sync_repo borenchan/homebrew-tap Formula/sdkm.rb "$SCRIPT_DIR/templates/sdkm.rb.tpl" || fail=1
sync_repo borenchan/scoop-bucket bucket/sdkm.json "$SCRIPT_DIR/templates/sdkm.json.tpl" || fail=1

if [ "$fail" -ne 0 ]; then
  echo "one or more channels failed (release itself is unaffected)" >&2
fi
exit "$fail"