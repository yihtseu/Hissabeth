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

## 包管理器

稳定版还会同步到两个包管理器渠道：

- **Homebrew**：publish job 会用新版本号和 DMG 的 SHA-256 重写
  [yihtseu/homebrew-tap](https://github.com/yihtseu/homebrew-tap) 中的
  `Casks/hissabeth.rb`。它使用 `HOMEBREW_TAP_TOKEN` secret 认证，即一个对 tap
  仓库有写权限的 PAT。
- **WinGet**：publish job 运行
  [winget-releaser](https://github.com/vedantmgoyal9/winget-releaser)，为
  `yihtseu.Hissabeth` 向 `microsoft/winget-pkgs` 提交拉取请求。它需要
  `WINGET_TOKEN` secret，即一个带 `public_repo` 和 `workflow` 作用域的经典 PAT，
  并且该 token 所属账号下要有 `microsoft/winget-pkgs` 的 fork。
- **Ubuntu PPA**：Launchpad 只接受带签名的源码包上传，因此 publish job 用
  `scripts/ppa/build-source.sh` 把构建出的 `.deb` 重打包成 Debian 源码包，签名后用
  `dput` 上传到 `ppa:yihtseu/hissabeth`，覆盖 `resolute`、`noble` 和 `jammy` 三个系列，
  每次构建并上传一个系列。上传经由 `scripts/ppa/dput.cf` 配置的
  `upload.ppa.launchpad.net`，因为默认的 `ppa.launchpad.net` 端点会间歇性地以 550
  错误中断上传。`scripts/ppa/is-published.sh` 查出已进入归档的版本会跳过，所以重跑
  发布时只上传缺少的系列。它需要 `PPA_GPG_PRIVATE_KEY` secret（ASCII-armored 格式），
  如果密钥有口令则还需要 `PPA_GPG_PASSPHRASE`。公钥必须登记在拥有该 PPA 的
  Launchpad 账号上。

预发布版会跳过这两个渠道。

首次 WinGet 提交需要手动完成，因为 `microsoft/winget-pkgs` 中还没有这个包：发布第一个
稳定版后，用 [Komac](https://github.com/russellbanks/Komac) 或 `wingetcreate` 根据
`.msi` 资源地址生成清单，提交拉取请求，并在机器人提示时签署 Microsoft CLA。之后的
每个版本都由工作流自动提交。

## 签名

Windows 签名以及 macOS 签名和公证目前尚未配置。发布说明和[下载页](/zh/download)
解释了如何打开未签名构建。

## 文档站点部署

Cloudflare Pages 项目 `hissabeth-site` 连接到本仓库，并提供 www.hissabeth.org。`main` 上
`site/**`、`package.json` 或 `bun.lock` 变化时，它运行
`bun install --frozen-lockfile && bun run site:build` 并发布 `site/dist`；其他分支会得到
预览部署。构建命令、输出目录和监视路径保存在 Pages 项目设置中，不在仓库里。

## 网页版部署

bench.hissabeth.org 由 Cloudflare Workers Builds 从 `main` 部署，在 Cloudflare 控制台
而不是 GitHub Actions 中配置。Worker 名为 `hissabeth-bench`，与 `wrangler.jsonc` 一致；
该文件将 `dist/` 作为静态资源在 `bench.hissabeth.org` 自定义域名上提供，并回退到单页应用。
构建设置：

| 设置     | 值                             |
| -------- | ------------------------------ |
| 构建命令 | `bash scripts/build-bench.sh`  |
| 部署命令 | `npx wrangler deploy`          |
| 预览命令 | `npx wrangler versions upload` |

`public/_headers` 让带哈希的资源缓存一年，页面、Service Worker 和清单每次重新验证。

## 许可数据

`bun run licenses` 重新生成关于页使用的 Rust 和 JavaScript 许可清单。
`bun run licenses:check` 在提交的清单过期时失败。
