# Testing

## Frontend

```sh
bun run test
```

Vitest runs the unit tests in `src/`. The suite uses jsdom. Build-time type checks are
separate:

```sh
bun run typecheck
bun run lint
bun run format:check
```

## Rust library

```sh
cargo test --manifest-path src-tauri/Cargo.toml --no-default-features --lib
```

CI also checks the Linux desktop target. The headless build omits the Tauri shell and
keeps the optical engine and service.

## Optical reference corpus

The oracle corpus lives in `src-tauri/tests/oracle/cases`. It currently passes **54/58
checks across 12 cases** in Rust and through `hissabeth --engine --run`. Four Geopter
pupil comparisons are expected failures.

Run it in-process:

```sh
cargo test --manifest-path src-tauri/Cargo.toml --no-default-features --test oracle
```

Add the headless CLI path:

```sh
cargo test --manifest-path src-tauri/Cargo.toml --no-default-features --test oracle oracle_ -- --include-ignored --nocapture
```

The corpus covers analytic thin and thick lenses, a cemented doublet, mirrors, and
published prescriptions from Kingslake and Johnson and Sasián's Cooke triplet lecture.

## Case format

A case accepts an inline native `prescription.system` or a Geopter `prescription.file`
relative to `reference/upstream`. Checks use the tool's arguments:

- `geometric_mtf` takes `frequency` in cycles/mm.
- `exact` compares counts and strings directly.
- `tight` defaults to `abs = 1e-12, rel = 1e-9`.
- `loose` defaults to `abs = 1e-6, rel = 1e-3`.

The numeric limit is `max(abs, rel * |expected|)` with per-check overrides. Unexpected
failures and unexpected passes of `xfail` checks fail the run.

If `reference/upstream` is absent, fetch the pinned prescriptions:

```sh
git clone --filter=blob:none --no-checkout https://github.com/heterophyllus/Geopter reference/upstream
git -C reference/upstream sparse-checkout set example
git -C reference/upstream checkout --detach 0edfbf52fcf0e3fc660e5ae33c354fd7a6be80d7
```

## Documentation site

`bun run site:build` type-checks nothing by itself; `bun run typecheck` covers the theme.
The VitePress build fails on dead links and bad Markdown, which is the site's useful
integration check.
