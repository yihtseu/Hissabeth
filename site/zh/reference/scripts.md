# 批处理脚本

批处理是在一次工作区锁内运行多条命令的唯一方式，也是 `hissabeth --engine --run`
读取的格式。

## 请求

```json
{
    "steps": [
        { "command": "system_get", "args": {} },
        {
            "command": "optimize",
            "args": {
                "variables": [{ "kind": "radius", "surface": 1 }],
                "operands": [{ "kind": "rms_spot" }]
            }
        }
    ],
    "rollback": true,
    "revision": 42
}
```

| 字段       | 必需 | 含义                                 |
| ---------- | ---- | ------------------------------------ |
| `steps`    | 是   | 带参数的有序命令。                   |
| `rollback` | 否   | 失败时回滚，默认 `true`。            |
| `revision` | 否   | 起始修订；过期值会让整个批处理失败。 |

每个步骤是 `{ "command": string, "args": object }`。修改步骤继承当前步骤修订，
因此从已知修订开始的批处理内部保持一致。

## 报告

```json
{
    "ok": true,
    "results": [{ "index": 0, "command": "system_get", "ok": true, "result": {} }],
    "failed": null,
    "revision": 43
}
```

失败会在第一个错误处停止。失败步骤报告为 `ok: false`，带 `code`、`error` 和可选的
`details`；除非 `rollback` 为 false，之前的步骤会回滚。

## 规则

- 历史、工作区控制、`capabilities`、交付物和嵌套 `batch` 命令不能放入批处理。
- 不带 `apply` 的修改仍然只是预览；除非提交，否则不需要修订。
- 不要把 `op_id` 放在步骤上，放在批处理上；重放会返回记录的结果。
- 文件写入有日志。回滚的批处理会删除它创建的文件并恢复它替换的文件。

## 幂等重试

```json
{
    "steps": [{ "command": "autofocus", "args": {} }],
    "revision": 42,
    "op_id": "focus-after-edit-2026-11-30"
}
```

成功运行后再次提交相同 `op_id`，会直接返回记录的结果，而不会重新运行步骤。
