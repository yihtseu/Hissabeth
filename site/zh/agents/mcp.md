# MCP 客户端

Hissabeth 通过与桌面引擎相同的可执行文件提供 MCP 工具。

## 启动代理与 MCP 服务器

构建无界面引擎：

```sh
cargo build --manifest-path src-tauri/Cargo.toml --no-default-features
```

保持代理运行：

```sh
src-tauri/target/debug/hissabeth --engine
```

把 MCP 客户端配置为以 stdio 启动同一可执行文件：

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

在两个进程里设置相同的 `HISSABETH_DATA_DIR` 以选定工作区。代理和 MCP 服务器必须共享它。

## 最初的调用

先调用 `workspace_status`，再调用 `system_get`。恢复状态没有活动光学系统；在请求
光学数据前先使用恢复工具。

保留 `system_get` 返回的修订，并在每次修改时传入。被拒绝的调用返回
`structuredContent.error`，带稳定错误码和命名字段：

| 错误码               | 含义                                                    |
| -------------------- | ------------------------------------------------------- |
| `unknown_tool`       | 没有该工具；`details.tool`。                            |
| `not_in_batch`       | 该工具不能放在批处理中。                                |
| `invalid_arguments`  | 参数不符合工具模式。                                    |
| `revision_conflict`  | 工作区已前进；`details.expected` 与 `details.current`。 |
| `file_access_denied` | 路径超出智能体文件范围。                                |
| `lab_check_failed`   | 设置了 `require_pass` 且检查失败。                      |
| `rejected`           | 命令拒绝输入或无法计算。                                |

请按错误码分支，不要匹配消息文本。

## 批处理

`batch` 在一次工作区锁内运行有序命令。可以带起始修订；修改步骤继承当前步骤修订。
它在第一个错误处停止，默认回滚。历史、工作区控制、能力查询、交付物和嵌套批处理
命令不能放入批处理。

给批处理加 `op_id` 可实现幂等重试。重放会返回记录的结果，而不是再次运行。

## 交付物

大型图纸以交付物方式生成：

1. `artifact_start` 启动作业并返回 id。
2. `artifact_status` 轮询 queued、running、done、failed 或 cancelled。
3. `artifact_fetch` 通过 MCP 返回字节：图像作为图像内容，其他文件作为嵌入资源。
4. `artifact_export` 把完成的交付物写到范围内的路径。

交付物只在当前会话有效；缓存超过大小上限后会淘汰最早的已完成项。

## 范围

代理强制执行文件范围。范围外读写以 `file_access_denied` 失败。相对项目路径解析到
工作区项目目录。MCP 服务器绝不会根据客户端的当前目录猜测路径。

## 工具目录

全部工具按用途分组见[工具目录](/zh/reference/tools)。
