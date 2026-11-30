# 构建

## 仓库结构

| 路径               | 内容                                          |
| ------------------ | --------------------------------------------- |
| `src/`             | Vue 桌面界面。                                |
| `src-tauri/`       | Rust 光学引擎、Tauri 外壳和 MCP 服务。        |
| `scripts/`         | 智能体桥接、截图和许可工具。                  |
| `site/`            | 本 VitePress 站点，包含 `en/` 与 `zh/` 文档。 |
| `site/.vitepress/` | 主题、首页组件和站点配置。                    |
| `reference/`       | 可选的固定上游处方，用于验证。                |

## 前置条件

- Bun。
- 较新的 Rust 工具链。
- 对应平台的 Tauri 原生依赖。在 Debian 系 Linux 上：

```sh
sudo apt-get install -y libwebkit2gtk-4.1-dev libappindicator3-dev librsvg2-dev \
    patchelf libssl-dev libgtk-3-dev
```

## 命令

```sh
bun install
bun run tauri dev      # 桌面应用与前端开发服务器
bun run build          # 类型检查、前端构建和智能体桥接
bun run tauri build    # 原生安装包
```

## 文档站点

```sh
bun run site:dev       # VitePress，/en/ 与 /zh/
bun run site:build     # 静态输出到 site/dist
bun run site:preview   # 预览静态构建
```

站点是带自定义主题的 VitePress 项目。首页和下载页是渲染在标准文档布局中的自定义 Vue
组件，其余页面是对应语言目录下的 Markdown。

`SITE_BASE` 设置 VitePress 基础路径，默认 `/`，适用于自定义域名。部署到 github.io
子路径时设为 `/Hissabeth/`。

## 检查

```sh
bun run typecheck
bun run lint
bun run format:check
```

`bun run typecheck` 检查 Vue 应用、Node 脚本、截图脚本和 VitePress 主题。
