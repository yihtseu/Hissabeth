# 无界面与 CI

## 构建引擎

```sh
cargo build --manifest-path src-tauri/Cargo.toml --no-default-features
```

产物是 `src-tauri/target/debug/hissabeth`（加 `--release` 则使用 release 目录）。

## 运行批处理脚本

```sh
src-tauri/target/debug/hissabeth --engine --run script.json
```

脚本是一个 `batch` 请求：

```json
{
    "steps": [
        { "command": "system_get", "args": {} },
        {
            "command": "optimize",
            "args": {
                "variables": [{ "kind": "radius", "surface": 1 }],
                "operands": [{ "kind": "rms_spot" }],
                "apply": false
            }
        }
    ],
    "rollback": true
}
```

引擎把报告打印为 JSON，并按 `outcome` 退出。报告在每个 `bench_lab_check` 步骤的
`verdicts` 下列出全部断言、中继检查和实验台问题，包含数值、单位、目标、容差、
允许范围、支路和断点。

## 退出码

| 退出码 | `outcome`        | 含义                                                                 |
| ------ | ---------------- | -------------------------------------------------------------------- |
| 0      | `pass`           | 所有步骤运行完成，所有实验台检查通过。                               |
| 1      | `fail`           | 断言、中继检查或实验台问题失败。                                     |
| 2      | `indeterminate`  | 没有失败，但断言依据无法判定目标。                                   |
| 3      | `incomplete`     | 没有失败，但有数值未计算。                                           |
| 64     | `usage_error`    | 脚本缺失、不可读或无效；路径范围错误；未知工具；过期修订；参数无效。 |
| 65     | `unsimulatable`  | 某个步骤拒绝输入或无法计算。                                         |
| 70     | `internal_error` | 无法打开工作区。                                                     |

## CI 模式

使用固定的工作区目录和固定种子：

```sh
export HISSABETH_DATA_DIR="$PWD/.hissabeth-ci"
cargo build --manifest-path src-tauri/Cargo.toml --no-default-features --release
src-tauri/target/release/hissabeth --engine --run ci/design.json
```

提交 `ci/design.json`，不要提交工作区目录。会修改项目的批处理需要当前修订；可以
让 `batch` 读取，或传入前一个 `system_get` 步骤的修订。

## 文件访问

`--allow-path` 限定本次运行可以触碰的路径。范围外路径是 `usage_error`；工具路径
超出智能体范围则是 `file_access_denied`。
