<div align="center">

<img src="site/public/app-icon.png" alt="Hissabeth" width="96" />

# Hissabeth

**面向序列光路镜头与自由空间激光实验台的桌面光学设计工作台。**<br />
基于 Rust、Tauri 与 Vue 构建——内置阻尼最小二乘（DLS）优化、蒙特卡洛公差分析、可选 `wgpu` GPU 计算后端以及带修订号保护的 MCP 智能体。

[![CI](https://github.com/yihtseu/Hissabeth/actions/workflows/ci.yml/badge.svg)](https://github.com/yihtseu/Hissabeth/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/yihtseu/Hissabeth?include_prereleases)](https://github.com/yihtseu/Hissabeth/releases)
[![License: GPL-3.0-or-later](https://img.shields.io/badge/license-GPL--3.0--or--later-blue.svg)](LICENSE.md)

[文档](https://www.hissabeth.org/zh/guide/) ·
[下载](https://www.hissabeth.org/zh/download) ·
[网页版](https://bench.hissabeth.org/) ·
[Releases](https://github.com/yihtseu/Hissabeth/releases) ·
[English](README.md) | **简体中文**

</div>

<p align="center">
  <img src="site/public/screenshots/layout-zh-CN.png" alt="Hissabeth 光学布局与序列处方编辑器" width="100%" />
</p>

<table>
  <tr>
    <td width="50%" align="center">
      <img src="site/public/screenshots/bench-3d-zh-CN.png" alt="三维自由空间激光实验台视图" width="100%" /><br />
      <sub><b>自由空间激光实验台</b> — 二维台面与三维实体渲染</sub>
    </td>
    <td width="50%" align="center">
      <img src="site/public/screenshots/spot-zh-CN.png" alt="点列图与光学分析" width="100%" /><br />
      <sub><b>光学分析</b> — 点列图、衍射、MTF 与 PSF</sub>
    </td>
  </tr>
</table>

---

## 简介

桌面应用与 AI 智能体操作的是同一个已保存项目。你可以直接在桌面工作区中编辑处方，
也可以让智能体进行分析、优化与修改——每次写入都受修订号保护，双方不会静默覆盖彼此的改动。

### 核心能力

- **序列光路与材料** — 支持有限距与无穷远共轭、球面与偶次/奇次非球面、复曲面和
  Zernike Fringe 矢高面型、序列反射镜、三维倾斜/偏心坐标断点、间距求解及多重结构；
  支持按需安装厂商 AGF 玻璃库、项目级 AGF 导入以及带温压环境修正的 `nd:vd` 模型玻璃。
- **光学分析与 GPU 衍射加速** — 一阶参数、光线追迹检查、点列图、几何 MTF、光线与 OPD
  曲线、场曲、畸变、波前、FFT 与惠更斯 PSF/MTF、Zernike 拟合、高斯光束与光纤耦合；
  默认提供 f64 CPU 引擎，并支持基于 `wgpu`（Vulkan / Metal / DX12）的 GPU 计算加速，
  可在 `Auto` / `GPU` / `CPU` 之间切换。
- **优化与公差分析** — 原生阻尼最小二乘（DLS）优化（可选变量与评价函数操作数）、
  灵敏度排序，以及带随机种子和可选自动对焦补偿的蒙特卡洛公差分析。
- **自由空间激光实验台** — 统一的二维台面与三维实体硬件视图、隐线三维工程图、
  从序列处方实例化的镜组、反射镜、分光镜、探测器、分支功率核算、遮挡与净空检查、
  复数场传播、模态读出、线性光学网络导出、对准可恢复性分析、实验室核查，
  以及蓝图 / SOP / DXF / STL / BOM 导出。
- **桌面工作区与格式交换** — 草稿式编辑（`Ctrl+S` 应用）、当前修订分析、多项目管理、
  工作区撤销/重做与光学差异对比、中英双语界面，以及通过 **文件 → 导入 / 导出** 交换
  Hissabeth 原生 JSON、ZMX 与 Geopter JSON。
- **AI 智能体与 MCP** — 应用内集成 Codex 与 Claude Code 对话，通过带修订检查的代理服务接入外部
  MCP 客户端（支持 `op_id` 幂等重放与结果新鲜度校验），并支持应用内按需安装的 ChatGPT
  登录用于纯文本对话。

## 快速开始

### 下载安装包

预构建安装包发布在 [GitHub Releases](https://github.com/yihtseu/Hissabeth/releases)
与 [下载页](https://www.hissabeth.org/zh/download)：

| 平台    | 架构                  | 安装包格式                |
| ------- | --------------------- | ------------------------- |
| Linux   | x64                   | AppImage 与 Debian 安装包 |
| Windows | x64                   | MSI 安装包                |
| macOS   | Apple Silicon (arm64) | DMG 磁盘映像              |

Hissabeth 不随安装包捆绑厂商 AGF 玻璃库；你可以在桌面端的 **玻璃库** 窗口中安装厂商目录，
或在项目中导入本地 AGF 文件。

### 网页版

[bench.hissabeth.org](https://bench.hissabeth.org/) 在浏览器中以可安装、可离线使用的
PWA 运行 Hissabeth。光学引擎是编译为 WebAssembly 的同一套 Rust 代码，在 Web Worker
中本地运行；项目、偏好设置和导入的玻璃库保存在浏览器的 IndexedDB 中。玻璃库通过从各厂商
网站下载的 AGF 或 ZIP 文件导入（拖入窗口或一次性选中）。网页版不提供 GPU 计算、MCP 服务、
无界面引擎以及应用内的 Codex 与 Claude Code 智能体；托管助手暂未开放。

### 从源码构建

安装 [Bun](https://bun.com/)、新版 Rust 工具链以及对应平台的 Tauri 原生依赖。在 Debian 系
Linux 上执行：

```sh
sudo apt-get update
sudo apt-get install -y libwebkit2gtk-4.1-dev libappindicator3-dev librsvg2-dev \
    patchelf libssl-dev libgtk-3-dev
```

在仓库根目录执行：

```sh
bun install
bun run tauri dev      # 开发模式启动桌面应用
bun run tauri build    # 构建原生安装包（输出至 src-tauri/target）
```

打开 **编辑** 修改光学规格或表面表，按 **Ctrl+S** 应用草稿，然后切换到 **光学布局**
查看序列镜头或自由空间实验台。所有分析视图均基于已保存修订计算。

构建网页版（需要 Rust 的 `wasm32-unknown-unknown` 目标和与 `Cargo.lock` 版本一致的
`wasm-bindgen` CLI）：

```sh
bun run build:pwa      # 将 WebAssembly 后端和 PWA 构建到 dist/
bun run build:bench    # 缺失时还会安装 Rust 目标和 wasm-bindgen
```

中英双语 VitePress 文档站位于 `site/`（英文 `/en/`、中文 `/zh/`）：

```sh
bun run site:dev
bun run site:build
```

## AI 智能体、MCP 与无界面模式

### 应用内助手

1. 安装 Node.js 22+ 或 Bun，以及已完成认证的 Codex 或 Claude Code CLI。
2. 打开 **助手**，选择智能体和模型。
3. 发送请求前先应用或撤销尚未保存的桌面草稿。

MCP 写入完成后，桌面端会自动刷新已保存视图。可选的 ChatGPT 登录会在应用内按需安装
OpenAI DevKit 组件，用于不含工作区工具的纯文本对话。

如需连接外部 Codex 或 Claude Code 客户端，请打开 **工具 → 智能体连接** 注册已安装的客户端。

### 无界面运行与 MCP 接入

构建不带 Tauri 桌面的无界面可执行文件，并启动常驻代理服务：

```sh
cargo build --manifest-path src-tauri/Cargo.toml --no-default-features
src-tauri/target/debug/hissabeth --engine
```

在 MCP 客户端中以 `--mcp` 启动同一可执行文件（stdio 传输）：

```json
{
    "mcpServers": {
        "hissabeth": {
            "command": "/absolute/path/to/src-tauri/target/debug/hissabeth",
            "args": ["--mcp"]
        }
    }
}
```

在两个进程中设置相同的 `HISSABETH_DATA_DIR` 即可指向同一工作区。通过 MCP 调用时，
先调用 `workspace_status`，编辑前先调用 `system_get`，并在每次写入时携带最新修订号。
被拒绝的调用会在 `structuredContent.error` 中返回稳定的 `code`（如 `invalid_arguments`、
`revision_conflict`、`file_access_denied`、`lab_check_failed` 等）及结构化字段。

<details>
<summary><b>批处理脚本与 CI 退出码</b>（<code>hissabeth --engine --run script.json</code>）</summary>

`hissabeth --engine --run script.json` 运行 `batch` 脚本（格式见
[src-tauri/tests/scripts/bench_smoke.json](src-tauri/tests/scripts/bench_smoke.json)），
输出 JSON 报告并按 `outcome` 返回退出码。每个 `bench_lab_check` 步骤会在 `verdicts`
中列出每条断言、中继检查和实验室问题的实测值、单位、目标、容差、`allowed_range`、分支与断点。

| 退出码 | `outcome`        | 含义                                                                               |
| ------ | ---------------- | ---------------------------------------------------------------------------------- |
| 0      | `pass`           | 所有步骤执行完毕，且全部实验室检查通过。                                           |
| 1      | `fail`           | 存在断言、中继检查或实验室问题未通过。                                             |
| 2      | `indeterminate`  | 无失败项，但某断言依据无法判定目标是否满足。                                       |
| 3      | `incomplete`     | 无失败项，但有数值未能计算（不可达、截断或缺少输入）。                             |
| 64     | `usage_error`    | 脚本缺失/无效、`--allow-path` 错误、未知工具、参数无效或冲突、修订过旧或路径越界。 |
| 65     | `unsimulatable`  | 某步骤拒绝输入或无法完成计算。                                                     |
| 70     | `internal_error` | 无法打开工作区。                                                                   |

</details>

## 开发与验证

[CI 工作流](.github/workflows/ci.yml) 在推送到 `main` 和 Pull Request 时于
**Linux、Windows 和 macOS** 上并行运行 `rust`、`mcp`、`oracle` 和 `frontend` 四个任务：

```sh
cargo test --manifest-path src-tauri/Cargo.toml --no-default-features --lib
cargo test --manifest-path src-tauri/Cargo.toml --no-default-features --test batch_script
bun run typecheck
bun run test
bun run lint
bun run format:check
bun run build
```

### 光学参考验证（Oracle 语料库）

[Oracle 语料库](src-tauri/tests/oracle/cases) 目前在 Rust 进程内和
`hissabeth --engine --run` 下通过 **66/70 项检查（14 个用例）**，其中 4 项 Geopter
光瞳对比为预期失败（`xfail`）。语料库覆盖解析薄/厚透镜、胶合双合透镜、反射镜、
Mach-Zehnder 条纹与 Hong-Ou-Mandel 干涉仪实验台、冻结的 Geopter C++ 快照，以及
[Kingslake & Johnson §2.5](https://www.sciencedirect.com/science/article/pii/B9780123743015000061)
与
[Sasián 的 Cooke 三片镜讲义](https://wp.optics.arizona.edu/jsasian/wp-content/uploads/sites/33/2016/03/L20_OPTI517_Cooke_triplet.pdf)
中的公开处方。

<details>
<summary><b>本地运行 Oracle 语料库与用例格式</b></summary>

若本地尚未拉取 `reference/upstream`，先获取固定提交的处方与 AGF 数据：

```sh
git clone --filter=blob:none --no-checkout https://github.com/heterophyllus/Geopter reference/upstream
git -C reference/upstream sparse-checkout set example data/AGF
git -C reference/upstream checkout --detach 0edfbf52fcf0e3fc660e5ae33c354fd7a6be80d7
```

进程内运行，或使用第二条命令同时验证无界面 CLI 路径：

```sh
cargo test --manifest-path src-tauri/Cargo.toml --no-default-features --test oracle
cargo test --manifest-path src-tauri/Cargo.toml --no-default-features --test oracle oracle_ -- --include-ignored --nocapture
```

每个用例支持内联原生 `prescription.system` 或相对于 `reference/upstream` 的 Geopter
`prescription.file`。检查项沿用对应工具的参数（`geometric_mtf` 额外接受单位为
cycles/mm 的 `frequency`）。`exact` 直接比较计数与字符串；`tight` 默认
`abs = 1e-12, rel = 1e-9`；`loose` 默认 `abs = 1e-6, rel = 1e-3`，数值限值为
`max(abs, rel * |expected|)` 并支持单项覆写。非预期失败以及 `xfail` 项的非预期通过均会使测试失败。

</details>

<details>
<summary><b>发布与文档站部署流程</b></summary>

[Release 工作流](.github/workflows/release.yml) 为带版本标签的提交构建 Linux x64、
Windows x64 与 macOS Apple Silicon 安装包。标签版本号必须与 `package.json`、
`src-tauri/Cargo.toml` 和 `src-tauri/tauri.conf.json` 保持一致：

```sh
git tag v0.1.0
git push origin v0.1.0
```

安装包会先上传至草稿发布，所有矩阵构建全部成功后自动公开；类似 `v0.1.0-rc.1`
的标签会发布为预发布版本。Windows 代码签名与 macOS 签名/公证目前尚未配置。

[Pages 工作流](.github/workflows/pages.yml) 会在 `main` 分支的 `site/**`
或工作流文件变更时自动构建并发布文档站。

</details>

## 致谢

光学实现参考了 [heterophyllus/Geopter](https://github.com/heterophyllus/Geopter)
（提交 `0edfbf52fcf0e3fc660e5ae33c354fd7a6be80d7`）。Geopter 版权归 Hiiragi（2021）所有，
其 GPL 许可证保留于 [LICENSE.md](LICENSE.md)。

## 名称与图标声明

本项目名称与应用图标为基于《重返未来：1999》角色的非官方同人创作。该角色、名称及相关美术作品的一切权利归深蓝互动（© BLUEPOCH CO., LTD.）所有。Hissabeth 为非商业项目，与深蓝互动无隶属、认可或赞助关系。

`public/`、`site/public/` 与 `src-tauri/icons/` 目录下的图标文件不受本项目开源许可证覆盖；如权利人提出要求，将予以移除或替换。

## 许可证

除[名称与图标声明](#名称与图标声明)中所述的图标文件外，Hissabeth 基于 GNU 通用公共许可证第 3 版或更高版本（GPL-3.0-or-later）发布。完整文本见 [LICENSE.md](LICENSE.md)。
