# 发布

## 版本来源

版本标签必须与以下文件中的版本一致：

- `package.json`。
- `src-tauri/Cargo.toml`。
- `src-tauri/tauri.conf.json`。

打标签前先提交源码和锁文件。

```sh
git tag v0.1.0
git push origin v0.1.0
```

## 发布工作流

发布工作流为标签构建安装包：

| 平台    | 架构                | 资源                  |
| ------- | ------------------- | --------------------- |
| Linux   | x64                 | AppImage 和 Debian 包 |
| Windows | x64                 | MSI 安装包            |
| macOS   | Apple 芯片（arm64） | DMG                   |

安装包上传到草稿。所有矩阵构建成功后，工作流发布草稿。构建失败会保留草稿以便重跑。

`v0.1.0-rc.1` 之类的标签发布预发布版。

## 签名

Windows 签名以及 macOS 签名和公证目前尚未配置。发布说明和[下载页](/zh/download)
解释了如何打开未签名构建。

## 文档站点部署

`main` 上 `site/**` 或工作流变化时，Pages 工作流用 VitePress 构建 `site/` 并上传
`site/dist`。它使用仓库的 Pages 设置；只有当站点部署在子路径而不是自定义域名下时，
才需要在工作流中设置 `SITE_BASE`。

## 许可数据

`bun run licenses` 重新生成关于页使用的 Rust 和 JavaScript 许可清单。
`bun run licenses:check` 在提交的清单过期时失败。
