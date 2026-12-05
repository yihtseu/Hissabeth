#!/usr/bin/env bash
# Builds the PWA into dist/ for bench.hissabeth.org. Cloudflare Workers Builds
# runs this as the build command; its image has Bun and Node but no Rust, so
# the Rust toolchain and wasm-bindgen are installed here when missing.
# Set VITE_HISSABETH_GATEWAY_URL as a build variable to enable the assistant.
set -euo pipefail
cd "$(dirname "$0")/.."

export PATH="$HOME/.cargo/bin:$PATH"
if ! command -v rustup >/dev/null; then
    curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs |
        sh -s -- -y --profile minimal --default-toolchain stable
fi
rustup target add wasm32-unknown-unknown

# The CLI must match the wasm-bindgen crate in Cargo.lock exactly.
version=$(grep -A1 '^name = "wasm-bindgen"$' src-tauri/Cargo.lock | sed -n 's/^version = "\(.*\)"$/\1/p')
if [ "$(wasm-bindgen --version 2>/dev/null | cut -d' ' -f2)" != "$version" ]; then
    case "$(uname -s)-$(uname -m)" in
        Linux-x86_64) target=x86_64-unknown-linux-musl ;;
        Linux-aarch64) target=aarch64-unknown-linux-gnu ;;
        Darwin-arm64) target=aarch64-apple-darwin ;;
        Darwin-x86_64) target=x86_64-apple-darwin ;;
        *) cargo install wasm-bindgen-cli --version "$version" --locked && target= ;;
    esac
    if [ -n "${target:-}" ]; then
        name="wasm-bindgen-$version-$target"
        curl -sSfL "https://github.com/wasm-bindgen/wasm-bindgen/releases/download/$version/$name.tar.gz" |
            tar -xz -C "$HOME/.cargo/bin" --strip-components=1 "$name/wasm-bindgen"
    fi
fi

bun install --frozen-lockfile
bun run build:pwa
