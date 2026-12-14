class Sdkm < Formula
  desc "Cross-platform SDK version manager with desktop GUI (Java, Node.js, Python, Maven, Go...)"
  homepage "https://github.com/borenchan/sdkmate"
  version "@VER@"
  license "Apache-2.0"

  # 与纯 CLI 版 sdkm-cli 都产出 bin/sdkm，不能共存
  conflicts_with "sdkm-cli", because: "both install the sdkm binary; use sdkm-cli for the CLI-only edition"

  on_macos do
    if Hardware::CPU.arm?
      url "https://github.com/borenchan/sdkmate/releases/download/v@VER@/sdkm-desktop-macos-aarch64.tar.gz"
      sha256 "@SHA_DMAC_ARM@"
    else
      url "https://github.com/borenchan/sdkmate/releases/download/v@VER@/sdkm-desktop-macos-x86_64.tar.gz"
      sha256 "@SHA_DMAC_X64@"
    end
  end

  on_linux do
    # desktop 用 gnu 包：GUI 依赖图形栈（glibc >= 2.35）；无图形/老系统请用 sdkm-cli
    if Hardware::CPU.arm?
      url "https://github.com/borenchan/sdkmate/releases/download/v@VER@/sdkm-desktop-linux-aarch64-gnu.tar.gz"
      sha256 "@SHA_DLINUX_ARM@"
    else
      url "https://github.com/borenchan/sdkmate/releases/download/v@VER@/sdkm-desktop-linux-x86_64-gnu.tar.gz"
      sha256 "@SHA_DLINUX_X64@"
    end

    # GUI 运行时库（ldd 实测 + 渲染所需）；brew 装到自身前缀，wrapper 用 LD_LIBRARY_PATH 指过去
    depends_on "libxcb"
    depends_on "libxkbcommon"
    depends_on "libxau"
    depends_on "libxdmcp"
    depends_on "libbsd"
    depends_on "libmd"
    depends_on "wayland"
    depends_on "fontconfig"
    depends_on "freetype"
    depends_on "vulkan-loader"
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
    # 压缩包内 .sdkm/ 目录包裹两个二进制；真身放 libexec，bin 暴露 wrapper
    libexec.install ".sdkm/sdkm", ".sdkm/sdkm-gui"

    # home 默认指向 brew 持久目录（brew upgrade 不丢已装 SDK）；用户自设 SDKM_HOME 优先
    (bin/"sdkm").write <<~SH
      #!/bin/bash
      export SDKM_HOME="${SDKM_HOME:-#{var}/sdkm}"
      exec "#{libexec}/sdkm" "$@"
    SH
    chmod 0755, bin/"sdkm"

    # GUI wrapper：把 brew 前缀的 lib 加进搜索路径（Linux 生效、macOS 无害），确保找到 depends_on 装的库
    (bin/"sdkm-gui").write <<~SH
      #!/bin/bash
      export SDKM_HOME="${SDKM_HOME:-#{var}/sdkm}"
      export LD_LIBRARY_PATH="#{HOMEBREW_PREFIX}/lib${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
      exec "#{libexec}/sdkm-gui" "$@"
    SH
    chmod 0755, bin/"sdkm-gui"
  end

  post_install_steps do
    mkdir_p "sdkm", base: :var
  end

  def caveats
    <<~EOS
      Desktop edition (CLI + GUI). Run `sdkm init` to set up PATH and shell integration.
      Launch the GUI with `sdkm-gui`.
      SDK data lives in #{var}/sdkm (override with SDKM_HOME).
      Use `brew upgrade sdkm` instead of `sdkm self update`.
      CLI-only edition: brew install borenchan/tap/sdkm-cli
    EOS
  end

  test do
    system bin/"sdkm", "--version"
  end
end