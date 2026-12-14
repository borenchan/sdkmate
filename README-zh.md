<div align="center">

  <h1 align="center">
    <img src="./assets/logo.png" alt="sdkm" width="200"/>
  </h1>

  <!-- 徽章：社区 -->
  <p>
    <a href="https://github.com/borenchan/sdkmate/stargazers"><img src="https://img.shields.io/github/stars/borenchan/sdkmate?style=social" alt="Stars"/></a>
    <a href="https://github.com/borenchan/sdkmate/network/members"><img src="https://img.shields.io/github/forks/borenchan/sdkmate?style=social" alt="Forks"/></a>
    <a href="https://github.com/borenchan/sdkmate/watchers"><img src="https://img.shields.io/github/watchers/borenchan/sdkmate?style=social" alt="Watchers"/></a>
  </p>

  <!-- 徽章：发布与构建 -->
  <p>
    <a href="https://github.com/borenchan/sdkmate/releases"><img src="https://img.shields.io/github/v/release/borenchan/sdkmate?style=flat-square&label=release&color=green" alt="Release"/></a>
    <a href="https://github.com/borenchan/sdkmate/releases"><img src="https://img.shields.io/github/release-date/borenchan/sdkmate?style=flat-square&label=latest" alt="Release Date"/></a>
    <a href="https://github.com/borenchan/sdkmate/releases"><img src="https://img.shields.io/github/downloads/borenchan/sdkmate/total?style=flat-square&label=downloads&color=brightgreen" alt="Downloads"/></a>
    <a href="https://github.com/borenchan/sdkmate/actions/workflows/release.yml"><img src="https://img.shields.io/github/actions/workflow/status/borenchan/sdkmate/release.yml?branch=master&style=flat-square&label=CI" alt="CI Status"/></a>
  </p>

  <!-- 徽章：项目活跃度 -->
  <p>
    <a href="https://github.com/borenchan/sdkmate/issues"><img src="https://img.shields.io/github/issues/borenchan/sdkmate?style=flat-square&label=issues" alt="Issues"/></a>
    <a href="https://github.com/borenchan/sdkmate/pulls"><img src="https://img.shields.io/github/issues-pr/borenchan/sdkmate?style=flat-square&label=prs" alt="Pull Requests"/></a>
    <a href="https://github.com/borenchan/sdkmate/commits/master"><img src="https://img.shields.io/github/last-commit/borenchan/sdkmate/master?style=flat-square&label=last%20commit" alt="Last Commit"/></a>
    <a href="https://github.com/borenchan/sdkmate/commits/master"><img src="https://img.shields.io/github/commit-activity/m/borenchan/sdkmate?style=flat-square&label=commits%2Fmonth" alt="Commit Activity"/></a>
    <img src="https://img.shields.io/github/repo-size/borenchan/sdkmate?style=flat-square&label=repo%20size" alt="Repo Size"/>
  </p>

  <!-- 徽章：技术栈 -->
  <p>
    <img src="https://img.shields.io/badge/Rust-1.98.0-orange.svg?style=flat-square&logo=rust&logoColor=white" alt="Rust">
    <img src="https://img.shields.io/badge/Platform-Windows%20%7C%20Linux%20%7C%20macOS-blue.svg?style=flat-square&logo=linux&logoColor=white" alt="Platform">
    <img src="https://img.shields.io/badge/License-Apache--2.0-green.svg?style=flat-square" alt="License">
  </p>

  <p>
    <strong>sdkm（简称：时代楷模👀）</strong> 是一款 <strong>纯 Rust</strong> 编写的跨平台 SDK 版本管理器，并内置基于 <a href="https://github.com/zed-industries/zed/tree/main/crates/gpui">GPUI</a> 构建的原生桌面应用，专为全栈工程师打造，一键安装与切换 Java、Node.js、Python、Maven、Go、uv、bun、claude-code、cmake ... 等 40+ 开发工具，<strong>比 sdkman/nvm/jenv/pyenv 更快、更安全、更省心</strong>。
  </p>
  <p>
    <a href="./README.md">English</a> ·
    <strong>中文</strong>
  </p>

  <!-- 快捷入口卡片 -->
  <p>
    <a href="#-快速开始"><img src="https://img.shields.io/badge/🚀_快速开始-4c1?style=for-the-badge&labelColor=333" alt="快速开始"/></a>
    <a href="#-安装"><img src="https://img.shields.io/badge/📥_下载安装-2f81f7?style=for-the-badge&labelColor=333" alt="下载安装"/></a>
    <a href="./docs/usage.md"><img src="https://img.shields.io/badge/📖_使用文档-ff9800?style=for-the-badge&labelColor=333" alt="使用文档"/></a>
    <a href="./skills/SKILL.md"><img src="https://img.shields.io/badge/🤖_Agent_Skill-a855f7?style=for-the-badge&labelColor=333" alt="Agent Skill"/></a>
    <a href="https://github.com/borenchan/sdkmate/issues"><img src="https://img.shields.io/badge/🐛_反馈问题-ea4aaa?style=for-the-badge&labelColor=333" alt="反馈问题"/></a>
  </p>

  <!-- 演示动图 -->
  <br/>

  <img src="./assets/sdkm-demo.gif" alt="sdkm 终端演示动图" width="780"/>

  <p><sub>▲ <strong>sdkm</strong> 实操演示：安装 · 模糊匹配 · 版本切换 · 交互式 TUI · 项目版本管理</sub></p>

  <a href="./assets/example-images/zh/home_p1.jpg"><img src="./assets/example-images/zh/home_p1.jpg" alt="sdkm 桌面应用 - 概览" width="780"/></a>

  <p><sub>▲ <strong>sdkm-gui</strong>：原生桌面应用，可视化 SDK 管理、项目管理、设置与诊断，与 CLI 共用同一套 Rust 核心</sub></p>
</div>

---

## ✨ 核心优势

> **一个工具，替代 nvm + jenv + pyenv + sdkman**——而且更快、更安全、更省心、更跨平台。

<div align="center">
  <table>
    <tr>
      <td width="20%" align="center">
        <h3>🟢 纯绿色便捷分发 · 轻量二进制</h3>
        <p>CLI 单二进制 · 零运行时依赖 · <strong>~4MB</strong><br>拷到 U 盘即用 · 已有 SDK 放进目录即托管</p>
      </td>
      <td width="20%" align="center">
        <h3>🖥️ 原生 GUI</h3>
        <p>基于 GPUI 构建 · 极致轻量的跨平台桌面应用<br>可视化管理系统 · 与 CLI 共用同一套 Rust 核心</p>
      </td>
      <td width="20%" align="center">
        <h3>⚡ 多作用域版本切换</h3>
        <p>全局 · 项目 · 临时三档<br>进目录自动切 · 离开自动还原</p>
      </td>
      <td width="20%" align="center">
        <h3>🛡️ 透明可回滚</h3>
        <p>每步打印 · 任一步失败自动恢复<br>模糊匹配 21→21.x · 相近版本建议</p>
      </td>
      <td width="20%" align="center">
        <h3>🤖 AI Agent 友好</h3>
        <p>自带 skill 文档 · 退出码语义清晰<br>全局生效 + 失败回滚 · 放心调用</p>
      </td>
    </tr>
  </table>
</div>

### 🔥 专为全栈工程师设计

全栈工程师在 Java、Node.js、Python、Go、Maven 等 SDK 版本之间来回切换是常态——以往要同时装 nvm、jenv、pyenv、sdkman 多套脚本工具，各管一摊、互不通气。**sdkm 用一个 Rust 二进制把这件事做完。**

- **🟢 纯绿色，可移植**：单二进制就是全部，不装后台服务。sdkm 的「`HOME`」就是可执行文件所在目录——拷到 U 盘、另一台机器，配置和已装 SDK 一并带走。把已有 JDK / Node / Python 直接放进 `store/` 目录，sdkm 自动发现并托管。
- **⚡ 三种作用域，按需切换**：全局（`switch` 改符号链接与 config，shell hook 每次回车动态重建 PATH——切换后**按回车即生效**，Windows 下 `WM_SETTINGCHANGE` 广播让已开程序可感知）、项目（`use` 写 `.sdkm.toml`，shell hook 进目录自动切、离开还原）、临时（`use --shell` 当前终端覆盖）三种作用域同时支持，同一套机制按需选用。
- **🛡️ 透明可回滚，出错不翻车**：每一步操作都逐步打印做了什么、为什么；`switch` 任一步骤失败自动恢复到切换前状态；`config` 采用原子写入 + 快照回滚，配置文件绝不会写到一半损坏。
- **🦀 Rust 驱动，类型安全更可靠**：由 Rust 编写，所有权与类型系统在编译期消除悬垂指针、缓冲区溢出、数据竞争等整类内存安全问题；相比无类型检查的 bash 脚本，多一层编译期兜底，不易因拼写或空值静默出错。配合原子写入 + 快照回滚，操作失败也不会把环境搞坏。
- **🧩 可扩展，一个工具管所有**：内置 Java / Node.js / Python / Maven / Go / Any Sdk，任何能从 URL 下载解压的工具都能一行命令注册为自定义 SDK。配置按类型校验，改错当场报错——**告别"为每个语言学一套版本管理器"**。
- **🖥️ 跨平台原生 + 交互式 TUI**：Windows / Linux / macOS 全平台一等公民，统一命令统一体验；`sdkm list <sdk> -r` 进入交互式 TUI，方向键浏览远程版本、一键安装/切换，操作极其友好，Windows 下体验同样出色！
- **🤖 AI agent 友好，让 AI 替你管环境**：自带 [agent skill 文档](./skills/SKILL.md)，Claude Code / Codex / openclaw 等 agent 读一遍即可替你装/切 SDK；CLI 进程退出码语义清晰（0 成功 / 1 失败），命令天然适配脚本与 CI，操作失败自动回滚——agent 放心调用。

### 🤖 让 AI Agent 替你管理 SDK

> 2026 年了，嫌 CLI 命令太多不好记？怕有学习成本？那就让 AI Agent 来帮忙！

sdkm 自带一份自包含的 [agent skill 文档](./skills/SKILL.md)——Claude Code、Codex 等 AI 编程助手读一遍就能在你的机器上替你装/切 SDK：它会用 `sdkm install` / `sdkm switch` 直接操作、凭退出码判断成败、失败自动回滚，不卡在交互式提示、不踩 shell 函数的坑。

**安装 skill，任选一种即可（以 Claude Code 为例）：**

- **最简单 · 让 agent 自己装**：在 Claude Code 对话里直接说——

  ```
  帮我安装一个 skill: https://github.com/borenchan/sdkmate/blob/master/skills/SKILL.md
  ```

- **手动复制**：把 `SKILL.md` 放到 `~/.claude/skills/sdkm/SKILL.md`（Windows 为 `%USERPROFILE%\.claude\skills\sdkm\SKILL.md`）即可，全局可用。

装好后**重启 Claude Code 会话**（让它扫描到新 skill），然后直接对 agent 说人话，它会自动触发 sdkm skill 并执行：

```
帮我装个 java 21            → sdkm install java 21
切到 node 20.11.0          → sdkm switch node 20.11.0
看看本地装了哪些 python     → sdkm list
```

### 📊 与同类工具对比

| 核心维度 | **sdkm** | **mise** | **sdkman** | **jvms / jenv / nvm / pyenv** |
| :--- | :---: | :--- | :--- | :--- |
| **多语言统一管理** | ✅ Java/Node/Python/Maven/Go + 自定义 SDK | ✅ node、python、cmake、terraform 等 [hundreds more](https://github.com/jdx/mise?tab=readme-ov-file#what-does-it-do) | ⚠️ 以 Java/JVM 生态为主 | ❌ 单一语言管理器，一个工具只管一种语言（如 [nvm](https://github.com/nvm-sh/nvm?tab=readme-ov-file#node-version-manager---)、[pyenv](https://github.com/pyenv/pyenv?tab=readme-ov-file#simple-python-version-management)） |
| **Windows 原生支持** | ✅ **一等公民**：原生注册表 + 广播通知 | ⚠️ **基础支持**：Windows 下只能用 core/vfox 插件，[可用工具有限](https://mise.jdx.dev/windows.html#windows-support) | ❌ 官方只支持 WSL / Git Bash / Cygwin，[安装文档](https://sdkman.io/install) | ⚠️ Windows 需第三方移植版（如 [nvm-windows](https://github.com/coreybutler/nvm-windows)、[pyenv-win](https://github.com/pyenv-win/pyenv-win)） |
| **已开进程感知切换** | ✅ 全局级切换经 Windows `WM_SETTINGCHANGE` 广播通知已开程序（项目/临时级为 shell 内生效，同其他工具） | ❌ 已开进程不会重新读取 PATH；shims 也不会触发广播 | ❌ 仅当前 Shell 生效，不影响已开进程 | ❌ 仅当前 Shell 生效 |
| **多作用域切换** | ✅ 全局（符号链接 + 系统 PATH）/ 项目（`.sdkm.toml` + hook）/ 临时（`use --shell`）三档全支持，**SDK 运行时零开销** | ✅ 全局 / 项目（`.mise.toml`）/ shell 三档，默认 shims 中间层[官方说明](https://mise.jdx.dev/installing-mise.html#installation) | ⚠️ `sdk use` 仅当前 Shell；需 `sdk default` 才持久，无项目级 pin[使用指南](https://sdkman.io/usage#sdk-use-command) | ⚠️ `.nvmrc` / `.python-version` 项目级 + Shell；全局靠 default，机制不一 |
| **路径透明度 (which/IDE)** | ✅ `which java` 直接指向真实 SDK 路径 | ⚠️ shims 下 `which node` 指向 shim；官方承认“打断 `which`”，需 `mise which` 才能看到真实路径，[设计说明](https://mise.jdx.dev/how-i-use-mise.html#shims-vs-path) | ✅ 路径透明 | ✅ 路径透明（但在 Shell 内部） |
| **模糊版本匹配** | ✅ `21` → 最新 21.x，并给出候选列表建议 | ✅ 支持模糊版本（如 `node = "26"`）及就近匹配 | ❌ 不支持前缀模糊；需要精确版本或手动选择 | ⚠️ 部分工具支持前缀匹配，实现不一 |
| **单文件可移植 / 绿色** | ✅ 单二进制仅**4MB**， 配置目录，可放在 U 盘或任意路径使用 | ⚠️ **100MB+**,需要 shims 目录（`~/.local/share/mise/shims` 或 `%LOCALAPPDATA%\mise\shims`），[安装说明](https://mise.jdx.dev/installing-mise.html#installation) | ❌ 脚本 + 固定安装路径 | ❌ 脚本 + Shell 钩子，依赖 Shell 环境 |
| **操作可回滚** | ✅ 快照自动恢复（项目特性） | ⚠️ 依赖外部手段（如自己备份配置） | ❌ 不提供自动回滚机制 | ❌ 不提供自动回滚机制 |
| **实现语言 / 内存安全** | ⚡ Rust 所有权 + 编译期检查 | ⚡ Rust 所有权 + 编译期检查 | 🐌 Bash / Shell 脚本 | 🐌 Shell / Bash 脚本 |
| **AI agent / 自动化友好** | ✅ 退出码语义清晰；切换后子进程自动继承新环境；行为可预测 | ⚠️ 需理解 shims / PATH 模式差异；非交互环境需选择 shims 或 `mise exec`，[使用建议](https://mise.jdx.dev/how-i-use-mise.html#shims-vs-path) | ⚠️ Shell 函数，跨进程不自动生效 | ⚠️ 切换仅当前 Shell，跨进程不可见；需额外脚本适配 |

> **使用建议**

1. 诚实来讲，sdkm 和 mise 几乎是同类工具，目前生态、功能都不如 mise 成熟。但 sdkm 当下只专注做好一件事：**快速、透明、跨平台体验一致的版本切换。**

2. 如果你已经习惯 mise / sdkman / nvm，并能顺畅工作，完全没必要换工具。sdkm 更适合：**全栈工程师 + Windows 原生 + IDE + AI Agent** 这一组合场景的用户。

---

## 📦 安装

所有渠道默认安装 **desktop 版（CLI + GUI）**；服务器 / 极简环境可选纯 CLI 变体。

**macOS / Linux（Homebrew）**

```bash
brew install borenchan/tap/sdkm          # desktop（CLI + GUI）
brew install borenchan/tap/sdkm-cli      # 纯 CLI（Linux 为 musl 全静态，零依赖）
```

> Linux desktop 用 gnu 包（GUI 需图形栈，glibc ≥ 2.35）；老系统 / 无图形环境请用 `sdkm-cli`。两个 formula 互斥，二选一。

**Windows（Scoop）**

```powershell
scoop bucket add borenchan https://github.com/borenchan/scoop-bucket
scoop install borenchan/sdkm             # desktop（CLI + GUI）
scoop install borenchan/sdkm-cli         # 纯 CLI
```

**一行脚本安装** — 拉取最新 Release 装到 `~/.sdkm`（或 `$SDKM_HOME`）。重复执行即原地升级，config 与已装 SDK 不受影响。默认 desktop，加 CLI 开关则只装 CLI。

```bash
curl -fsSL https://raw.githubusercontent.com/borenchan/sdkmate/master/scripts/install.sh | bash              # macOS / Linux（desktop）
curl -fsSL https://raw.githubusercontent.com/borenchan/sdkmate/master/scripts/install.sh | bash -s -- --cli  # 纯 CLI
```

```powershell
irm https://raw.githubusercontent.com/borenchan/sdkmate/master/scripts/install.ps1 | iex                     # Windows（desktop）
$env:SDKM_CLI='1'; irm https://raw.githubusercontent.com/borenchan/sdkmate/master/scripts/install.ps1 | iex  # 纯 CLI
```

**手动下载** — 前往 [Releases](https://github.com/borenchan/sdkmate/releases) 页面下载对应平台的压缩包：

- **纯 CLI** — `sdkm-<os>-<arch>[-gnu|-musl]`
- **Desktop（CLI + GUI）** — `sdkm-desktop-<os>-<arch>[-gnu]`，同时包含 `sdkm` 与 `sdkm-gui`

解压到任意目录即可（保留 `.sdkm/` 目录结构），进入 `.sdkm/` 目录即可开始使用。首次启动 GUI 时会提供一键初始化引导。

> **⚠️ Windows 用户**：`init`/`switch` 需以管理员权限启动终端运行（写入系统环境变量 `HKEY_LOCAL_MACHINE` + 创建符号链接）。

> **🗑️ 卸载**：先执行 `sdkm self uninstall`（清理环境集成与 SDK 数据需要能运行的二进制），再删除二进制 —— 脚本/压缩包安装手动删文件即可，包管理器安装用 `brew uninstall sdkm` / `scoop uninstall sdkm`（或你装的 `-cli` 变体；它们只删自己的程序文件）。详见 [FAQ · 卸载](./docs/faq.md)。

---

## 🖥️ 桌面应用

不想记命令？sdkm 还提供了一套简单易用的 GUI 页面，基于 [GPUI](https://github.com/zed-industries/zed/tree/main/crates/gpui) 构建，与 CLI 共用同一套 Rust 核心。下载 Desktop 包（`sdkm-desktop-*`）即可同时获得 `sdkm` 和 `sdkm-gui`。

<p align="center"><sub>点击任意截图可查看大图。</sub></p>

<table align="center">
  <tr>
    <td align="center" width="20%"><a href="./assets/example-images/zh/home_p1.jpg"><img src="./assets/example-images/zh/home_p1.jpg" width="170"/></a><br/><sub><strong>概览</strong></sub></td>
    <td align="center" width="20%"><a href="./assets/example-images/zh/sdkm_p2.jpg"><img src="./assets/example-images/zh/sdkm_p2.jpg" width="170"/></a><br/><sub><strong>SDK 管理</strong></sub></td>
    <td align="center" width="20%"><a href="./assets/example-images/zh/project_p3.jpg"><img src="./assets/example-images/zh/project_p3.jpg" width="170"/></a><br/><sub><strong>项目管理</strong></sub></td>
    <td align="center" width="20%"><a href="./assets/example-images/zh/setting_p4.jpg"><img src="./assets/example-images/zh/setting_p4.jpg" width="170"/></a><br/><sub><strong>设置</strong></sub></td>
    <td align="center" width="20%"><a href="./assets/example-images/zh/doctor_p5.jpg"><img src="./assets/example-images/zh/doctor_p5.jpg" width="170"/></a><br/><sub><strong>诊断与维护</strong></sub></td>
  </tr>
</table>

---

## 🚀 快速开始

### 1️⃣ 初始化

```bash
.sdkm\sdkm.exe init          # Windows（首次使用会创建目录结构并注册 PATH）
.sdkm/sdkm init              # Linux / macOS
```

### 2️⃣ 安装或托管已有 SDK

```bash
# 从远程安装（支持模糊匹配，自动切换）
sdkm install java 21              # '21' → 最新 21.x（默认 Eclipse Temurin）
sdkm install java zulu@17         # 换 JDK 供应商：'zulu@17' 等价 '17-zulu'
sdkm install node 20.11.0
sdkm install tomcat 11            # Apache Tomcat（归档全历史）

# 或把已有 SDK 交给 sdkm 托管（无需重新下载）
# 放到 <sdkm所在目录>/store/java/21/ 下，sdkm 自动发现
```

### 3️⃣ 切换版本

```bash
sdkm switch java 17        # 切换到本地已安装的 Java 17
sdkm s node 20.11.0        # 切换到 Node.js 20.11.0
```

### 4️⃣ 交互式浏览

```bash
sdkm list                  # 列出所有已安装 SDK + 当前版本
sdkm list node -r          # 交互式浏览远程 Node.js 版本，按 i 安装、s 切换
sdkm current               # 查看所有 SDK 当前激活版本
```

📖 **完整命令、参数、配置项与自定义 SDK 详见 [详细用法文档](./docs/usage.md)**。

---

## 🐚 多作用域版本切换

sdkm 的版本切换按**作用域**分三种，按优先级从高到低：

- **临时 · 当前终端**：`sdkm use --shell java 21` 设一个临时环境变量，只影响这个 shell 进程，关掉终端即失效。
- **项目 · 某个目录（推荐）**：`sdkm use java 21` 在当前目录写 `.sdkm.toml`，由 shell 钩子在进目录时自动切、离开时自动还原——改完按回车即热更新。
- **全局 · 整个系统**：`sdkm switch java 21` 改符号链接与 `config.toml`，hook 每次回车从 config 动态重建 PATH——**切换后按一下回车即生效**，所有目录都生效。

```bash
sdkm switch java 21                      # 全局：整个系统都用 Java 21
sdkm use java 21                         # 项目：仅当前目录用 Java 21（需先注入 hook）
eval "$(sdkm use --shell java 21)"       # 临时：仅当前终端（优先级最高，覆盖上面两者）
```

> 临时级和项目级靠 shell hook 自动生效；未注入 hook 时只有 `switch`（全局）有效。跑 `sdkm init` 自动注入 hook，支持 bash / zsh / fish / PowerShell。

📖 手动注册 hook、重置 profile、hook 生效机制与流程图见 [详细用法](./docs/usage.md)。

---

## 🎮 命令参考

| 命令 | 别名 | 说明 | 示例 |
|:---|:---|:---|:---|
| `sdkm init` | — | 初始化 sdkm | `sdkm init --force` |
| `sdkm install <SDK> <V>` | `i` | 安装 SDK 版本（模糊匹配，自动切换） | `sdkm i java 21` |
| `sdkm uninstall <SDK> <V>` | `rm`, `un` | 卸载本地 SDK 版本 | `sdkm rm node 16` |
| `sdkm import <SDK> [V] <PATH>` | `link`, `ln` | 导入本地版本目录（默认零拷贝软链，卸载只删链接；`--copy` / `--move`） | `sdkm link python 310 D:\Python310` |
| `sdkm list [SDK] [-r]` | `ls`, `l` | 列出/浏览 SDK 版本（含交互式 TUI） | `sdkm ls node -r` |
| `sdkm switch <SDK> <V>` | `s` | 切换 SDK 版本（全局） | `sdkm s java 21` |
| `sdkm use <SDK> <V>` | — | 项目级 / 临时级（`--shell`）固定版本 | `sdkm use java 21` |
| `sdkm current [SDK]` | `c` | 显示当前版本 | `sdkm c java` |
| `sdkm env [SHELL]` | — | 生成环境变量设置语句（临时切换） | `eval "$(sdkm env bash)"` |
| `sdkm hook [SHELL]` | — | 生成 shell hook 脚本（进目录自动切版本） | `eval "$(sdkm hook bash)"` |
| `sdkm config` | — | 配置管理 | `sdkm config edit` |
| `sdkm self update` | `u` | 升级 sdkm 自身（`--check`/`--rollback`） | `sdkm self u --check` |
| `sdkm self uninstall` | — | 卸载 sdkm（清理环境 + 删 home） | `sdkm self uninstall` |

---

## 🧰 支持的 SDK

| SDK | 支持状态 | 下载源 |
|:---|:---:|:---|
| ☕ **Java (JDK)** | ✅ 已支持 | Eclipse Temurin（默认）· Azul Zulu · Amazon Corretto · BellSoft Liberica |
| 🟢 **Node.js** | ✅ 已支持 | nodejs.org |
| 🐍 **Python** | ✅ 已支持 | astral-sh python-build-standalone |
| 🧶 **Maven** | ✅ 已支持 | Apache Maven (dlcdn) |
| 🐈 **Tomcat** | ✅ 已支持 | Apache Tomcat（归档源，dlcdn 备源） |
| 🔵 **Go** | ✅ 已支持 | go.dev |
| 🚀 **uv / bun / claude-code / cmake / fzf / ripgrep / ... 40+ more** | ✅ 已支持 | GitHub Releases |
| ⚙️ **自定义 SDK** | ✅ 可无限扩展 | 用户配置（任意 URL） |

---

## 🔩 技术栈

| 组件 | 技术 | 说明 |
|:---|:---|:---|
| **语言** | Rust 1.98 | 性能与安全兼得 |
| **CLI 解析** | clap | 优雅的命令行参数处理 |
| **异步运行时** | tokio | 高性能异步 IO |
| **HTTP 客户端** | reqwest | 跨平台 HTTP 请求 |
| **终端输出** | crossterm + indicatif | 彩色终端输出 + 进度条 |
| **配置解析** | toml (serde) | 人性化配置文件格式 |
| **桌面应用** | [GPUI](https://github.com/zed-industries/zed/tree/main/crates/gpui) (gpui-kit) | 原生、GPU 加速的桌面 UI |

---

## 🔧 开发指南

### 环境要求

- Rust 1.98（edition 2024）
- Cargo

### 本地开发

```bash
# 克隆项目
git clone https://github.com/borenchan/sdkmate.git
cd sdkmate

# 构建项目
cargo build --release

# 运行测试
cargo test

# 运行示例
./target/release/sdkm init
./target/release/sdkm list
./target/release/sdkm switch java 21

# 代码规范检查
cargo fmt                                              # 格式化代码
cargo clippy --all-targets --all-features              # 代码检查
```

---

## 🤝 贡献指南

我们欢迎任何形式的贡献！无论是提交 Bug 报告、功能建议，还是直接贡献代码，都非常感谢。

提交 PR 前请先阅读 [CONTRIBUTING.md](./CONTRIBUTING.md)：完整协作流程、[提交规范](./CONTRIBUTING.md#提交规范)（Commit 格式、type/scope、分支命名）与[工程约束](./CONTRIBUTING.md#工程约束)都在那里，本文不再重复。

## 📄 许可证

本项目采用 [Apache-2.0](./LICENSE) 许可证开源。

---

<div align="center">

**如果这个项目对你有帮助，请点个 ⭐ 支持一下！**

Made with ❤️ by the sdkm team

</div>

---

## ☕ 请我喝杯咖啡

如果 sdkm 曾经帮助过你，欢迎请我喝杯咖啡，支持我把它继续做下去。

<p align="center">
  <img src="./assets/donate/wechat.jpg" alt="微信收款码" width="240"/>
  <img src="./assets/donate/aipay.png" alt="支付宝收款码" width="240"/>
</p>

---

## ⭐ Star History

<div align="center">

<a href="https://star-history.dera.page/#borenchan/sdkmate&type=date">
 <picture>
   <source media="(prefers-color-scheme: dark)" srcset="https://star-history.dera.page/svg?repos=borenchan/sdkmate&type=date&theme=dark&legend=top-left" />
   <source media="(prefers-color-scheme: light)" srcset="https://star-history.dera.page/svg?repos=borenchan/sdkmate&type=date&legend=top-left" />
   <img alt="Star History Chart" src="https://star-history.dera.page/svg?repos=borenchan/sdkmate&type=date&legend=top-left" />
 </picture>
</a>

</div>
