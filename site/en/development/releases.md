# Releases

## Version sources

The version tag must match the version in:

- `package.json`.
- `src-tauri/Cargo.toml`.
- `src-tauri/tauri.conf.json`.

Commit the source and lockfiles before tagging.

```sh
git tag v0.1.0
git push origin v0.1.0
```

## Release workflow

The release workflow builds tagged installers:

| Platform | Architecture          | Assets                      |
| -------- | --------------------- | --------------------------- |
| Linux    | x64                   | AppImage and Debian package |
| Windows  | x64                   | MSI installer               |
| macOS    | Apple silicon (arm64) | DMG                         |

Installers are uploaded to a draft. The workflow publishes the draft after all matrix
builds succeed. A failed build leaves the draft available for a rerun.

Tags such as `v0.1.0-rc.1` publish prereleases.

## Package managers

Stable releases also reach two package manager channels:

- **Homebrew**: the publish job rewrites `Casks/hissabeth.rb` in
  [yihtseu/homebrew-tap](https://github.com/yihtseu/homebrew-tap) with the new version and
  the DMG's SHA-256. It authenticates with the `HOMEBREW_TAP_TOKEN` secret, a PAT with
  write access to the tap repository.
- **WinGet**: the publish job runs
  [winget-releaser](https://github.com/vedantmgoyal9/winget-releaser) to open a pull
  request at `microsoft/winget-pkgs` for `yihtseu.Hissabeth`. It needs the `WINGET_TOKEN`
  secret, a classic PAT with `public_repo` and `workflow` scopes, and a fork of
  `microsoft/winget-pkgs` under the token owner's account.
- **Ubuntu PPA**: Launchpad accepts signed source uploads only, so the publish job
  repacks the release-built `.deb` as a Debian source package with
  `scripts/ppa/build-source.sh`, signs it and uploads it with `dput` to
  `ppa:yihtseu/hissabeth` for the `resolute`, `noble` and `jammy` series, building and
  uploading one series at a time. Uploads go through `upload.ppa.launchpad.net`,
  configured in `scripts/ppa/dput.cf`, because the default `ppa.launchpad.net`
  endpoint intermittently aborts uploads with a 550 error. Series the archive already
  has, as reported by `scripts/ppa/is-published.sh`, are skipped, so rerunning a
  release uploads only the missing ones. It needs the
  `PPA_GPG_PRIVATE_KEY` secret (ASCII-armored) and, if the key has one,
  `PPA_GPG_PASSPHRASE`. The key's public part must be registered on the Launchpad
  account that owns the PPA.

Prereleases skip both channels.

The first WinGet submission is manual, because the package does not exist in
`microsoft/winget-pkgs` yet: after publishing the first stable release, generate the
manifests with [Komac](https://github.com/russellbanks/Komac) or `wingetcreate` from the
`.msi` asset URL, open the pull request, and sign the Microsoft CLA when the bot asks.
Every later version is submitted by the workflow.

## Signing

Windows signing and macOS signing and notarization are currently unconfigured. Release
notes and the [download page](/en/download) explain how to open an unsigned build.

## Documentation site deployment

The Cloudflare Pages project `hissabeth-site` is connected to the repository and serves
www.hissabeth.org. Whenever `site/**`, `package.json` or `bun.lock` changes on `main`, it
runs `bun install --frozen-lockfile && bun run site:build` and publishes `site/dist`. Other
branches get preview deployments. The build command, output directory and watched paths
live in the Pages project settings, not in the repository.

## Web version deployment

Cloudflare Workers Builds deploys bench.hissabeth.org from `main`, configured in the
Cloudflare dashboard rather than in GitHub Actions. The Worker is named `hissabeth-bench`,
as in `wrangler.jsonc`, which serves `dist/` as static assets with single-page fallback on
the `bench.hissabeth.org` custom domain. The build settings are:

| Setting         | Value                          |
| --------------- | ------------------------------ |
| Build command   | `bash scripts/build-bench.sh`  |
| Deploy command  | `npx wrangler deploy`          |
| Preview command | `npx wrangler versions upload` |

`public/_headers` caches hashed assets for a year and revalidates the page, service
worker and manifest.

## License data

`bun run licenses` regenerates the Rust and JavaScript license manifests used by the
About page. `bun run licenses:check` fails when the committed manifests are out of date.
