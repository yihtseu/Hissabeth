# 安装

## 包管理器

在 Windows、macOS 和 Ubuntu 上，可以用系统包管理器安装和更新 Hissabeth：

```sh
# Windows
winget install yihtseu.Hissabeth

# macOS
brew install --cask yihtseu/tap/hissabeth

# Ubuntu
sudo add-apt-repository ppa:yihtseu/hissabeth
sudo apt install hissabeth
```

## 安装包

从[下载页](/zh/download)获取对应平台的构建。发布资源包括：

- Windows x64：`.msi` 安装包。
- macOS Apple 芯片（arm64）：`.dmg`。
- Linux x64：AppImage 或 Debian 包（`.deb`）。

安装包目前没有代码签名。下载页说明了各平台打开未签名构建的方法。

## 从源码构建

构建桌面应用需要：

- [Bun](https://bun.com/)，用于前端、脚本和依赖。
- 较新的 Rust 工具链。
- 对应平台的 Tauri 原生构建依赖。

在 Debian 系 Linux 上：

```sh
sudo apt-get update
sudo apt-get install -y libwebkit2gtk-4.1-dev libappindicator3-dev librsvg2-dev \
    patchelf libssl-dev libgtk-3-dev
```

在仓库根目录：

```sh
bun install
bun run tauri dev
```

运行检查并构建发布版应用：

```sh
bun run typecheck
bun run lint
bun run format:check
bun run build
bun run tauri build
```

Tauri 会把 Vue 前端和智能体桥接构建到 `dist`，并把原生产物放在
`src-tauri/target` 下。

## 智能体运行环境

光学工作台本身不需要 Node.js。应用内助手按所选智能体需要：

- Node.js 22 或更高版本，或 Bun。
- 已登录的 Codex 或 Claude Code CLI。

打开 **助手**，选择智能体和模型后发送请求。助手状态面板会报告缺少的运行环境或
认证问题。

## 无界面引擎

同一个 Rust 可执行文件提供无界面引擎和 MCP 服务器：

```sh
cargo build --manifest-path src-tauri/Cargo.toml --no-default-features
src-tauri/target/debug/hissabeth --engine
```

批处理脚本见[无界面与 CI](/zh/agents/headless)，连接编辑器或智能体见
[MCP 客户端](/zh/agents/mcp)。
