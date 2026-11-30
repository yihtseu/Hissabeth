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

## Signing

Windows signing and macOS signing and notarization are currently unconfigured. Release
notes and the [download page](/en/download) explain how to open an unsigned build.

## Documentation site deployment

The Pages workflow builds `site/` with VitePress and uploads `site/dist` whenever `site/**`
or the workflow changes on `main`. It uses the repository Pages settings; set
`SITE_BASE` in the workflow only if the site is served under a subpath instead of the
custom domain.

## License data

`bun run licenses` regenerates the Rust and JavaScript license manifests used by the
About page. `bun run licenses:check` fails when the committed manifests are out of date.
