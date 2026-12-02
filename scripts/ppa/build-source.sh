#!/usr/bin/env bash
# Repack the release-built .deb as a Debian source package for one Ubuntu
# series. Launchpad PPAs accept signed source uploads only, so the Tauri-built
# payload is shipped inside the source package and Launchpad rebuilds it.
#
# Usage: build-source.sh <hissabeth_amd64.deb> <version> <series> <outdir>
set -euo pipefail

deb=$1
version=$2
series=$3
outdir=$4

script_dir=$(cd "$(dirname "$0")" && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

pkg="hissabeth-${version}"
mkdir -p "$work/$pkg/debian"
dpkg-deb -x "$deb" "$work/$pkg/payload"
depends=$(dpkg-deb -f "$deb" Depends)

awk -v deps="$depends" '{ gsub(/@DEPENDS@/, deps); print }' \
    "$script_dir/debian/control" > "$work/$pkg/debian/control"
install -m 755 "$script_dir/debian/rules" "$work/$pkg/debian/rules"
cp "$script_dir/debian/copyright" "$work/$pkg/debian/copyright"

cat > "$work/$pkg/debian/changelog" <<EOF
hissabeth (${version}-1~${series}1) ${series}; urgency=medium

  * Release ${version}.

 -- yihtseu <yihtseu@users.noreply.github.com>  $(date -R)
EOF

mkdir -p "$outdir"
# Every series of one release must share one orig tarball byte for byte; reuse
# the one already built when looping over series.
orig="hissabeth_${version}.orig.tar.gz"
if [ -f "$outdir/$orig" ]; then
    cp "$outdir/$orig" "$work/$orig"
else
    tar -czf "$work/$orig" -C "$work" --exclude="$pkg/debian" "$pkg"
fi
(
    cd "$work/$pkg"
    debuild -S -sa -us -uc
)
mv "$work"/hissabeth_* "$outdir/"
