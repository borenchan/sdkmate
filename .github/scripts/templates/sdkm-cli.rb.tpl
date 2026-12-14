class SdkmCli < Formula
  desc "Cross-platform SDK version manager, CLI-only (Java, Node.js, Python, Maven, Go...)"
  homepage "https://github.com/borenchan/sdkmate"
  version "@VER@"
  license "Apache-2.0"

  # 与 desktop 版 sdkm 都产出 bin/sdkm，不能共存
  conflicts_with "sdkm", because: "both install the sdkm binary; use sdkm for the desktop edition"

  on_macos do
    if Hardware::CPU.arm?
      url "https://github.com/borenchan/sdkmate/releases/download/v@VER@/sdkm-macos-aarch64.tar.gz"
      sha256 "@SHA_MAC_ARM@"
    else
      url "https://github.com/borenchan/sdkmate/releases/download/v@VER@/sdkm-macos-x86_64.tar.gz"
      sha256 "@SHA_MAC_X64@"
    end
  end

  on_linux do
    # musl 全静态产物：不依赖宿主 glibc 版本
    if Hardware::CPU.arm?
      url "https://github.com/borenchan/sdkmate/releases/download/v@VER@/sdkm-linux-aarch64-musl.tar.gz"
      sha256 "@SHA_LINUX_ARM@"
    else
      url "https://github.com/borenchan/sdkmate/releases/download/v@VER@/sdkm-linux-x86_64-musl.tar.gz"
      sha256 "@SHA_LINUX_X64@"
    end
  end

  # 压缩包只含隐藏目录 .sdkm/，brew 默认 stage 用 Dir["*"] 判空 archive
  # 匹配不到点前缀目录会误报 "Empty archive"；这里手动解包跳过该检查。
  # 必须 chdir 到独立临时目录再解包：原版 stage 的 Dir.chdir 被覆盖掉，
  # 若在调用方 cwd 解包会污染当前目录（从 repo 跑 brew 时曾误删根文件）
  def stage(*_args, **_opts, &_block)
    require "tmpdir" # brew 未全局加载 tmpdir，Dir.mktmpdir 需显式 require
    Dir.mktmpdir("sdkm-stage") do |dir|
      self.buildpath = Pathname.new(dir)
      Dir.chdir(dir) do
        system "tar", "xzf", active_spec.downloader.cached_location.to_s
        _block.call
      end
    end
  ensure
    self.buildpath = nil
  end

  def install
    # 压缩包内 .sdkm/ 目录包裹二进制；真身放 libexec，bin 暴露 wrapper
    libexec.install ".sdkm/sdkm"

    # home 默认指向 brew 持久目录（brew upgrade 不丢已装 SDK）；用户自设 SDKM_HOME 优先
    (bin/"sdkm").write <<~SH
      #!/bin/bash
      export SDKM_HOME="${SDKM_HOME:-#{var}/sdkm}"
      exec "#{libexec}/sdkm" "$@"
    SH
    chmod 0755, bin/"sdkm"
  end

  post_install_steps do
    mkdir_p "sdkm", base: :var
  end

  def caveats
    <<~EOS
      CLI-only edition. Run `sdkm init` to set up PATH and shell integration.
      SDK data lives in #{var}/sdkm (override with SDKM_HOME).
      Use `brew upgrade sdkm-cli` instead of `sdkm self update`.
      For the desktop (GUI) edition: brew install borenchan/tap/sdkm
    EOS
  end

  test do
    system bin/"sdkm", "--version"
  end
end