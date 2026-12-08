# 测试

## 前端

```sh
bun run test
```

Vitest 在 `src/` 中运行单元测试，使用 jsdom。构建期类型检查单独运行：

```sh
bun run typecheck
bun run lint
bun run format:check
```

## Rust 库

```sh
cargo test --manifest-path src-tauri/Cargo.toml --no-default-features --lib
```

CI 还会检查 Linux 桌面目标。无界面构建省略 Tauri 外壳，保留光学引擎和服务。

## 光学参考语料

参考语料位于 `src-tauri/tests/oracle/cases`，同时在 Rust 内和通过
`hissabeth --engine --run` 运行。每个用例自成一体，无需外部检出。

进程内运行：

```sh
cargo test --manifest-path src-tauri/Cargo.toml --no-default-features --test oracle
```

加上无界面前 CLI 路径：

```sh
cargo test --manifest-path src-tauri/Cargo.toml --no-default-features --test oracle oracle_ -- --include-ignored --nocapture
```

语料覆盖解析薄透镜和厚透镜、胶合双分离、反射镜，以及 Kingslake 与 Johnson 和
Sasián Cooke 三片式讲义中的公开处方。

## 用例格式

用例给出内联原生 `prescription.system`。公开的模型玻璃处方使用其参考条件
20 °C 与 101325 Pa。检查使用工具的实参：

- `geometric_mtf` 用 `frequency`（周期/毫米）选择采样。
- `exact` 直接比较计数和字符串。
- `tight` 默认 `abs = 1e-12, rel = 1e-9`。
- `loose` 默认 `abs = 1e-6, rel = 1e-3`。

数值上限为 `max(abs, rel * |expected|)`，可逐检查覆盖。任一检查失败都会让运行失败。

## 文档站点

`bun run site:build` 本身不做类型检查；`bun run typecheck` 覆盖主题。VitePress 构建会
在死链和错误 Markdown 上失败，这是站点有效的集成检查。
