#!/usr/bin/env bash
# Report whether a source version is already in a Launchpad PPA. Launchpad
# answers a re-upload of a version it already has with a 550 "already exists"
# error, so the release workflow asks this before building a series.
#
# Usage: is-published.sh <owner>/<ppa> <source-name> <series> <source-version>
#
# Exit status:
#   0  the archive has the version, in any state (Pending included)
#   1  it does not
#   2  Launchpad could not be queried
set -euo pipefail

archive=$1
source_name=$2
series=$3
version=$4

owner=${archive%%/*}
ppa=${archive#*/}
url="https://api.launchpad.net/1.0/~${owner}/+archive/ubuntu/${ppa}"

if ! response=$(curl -fsS --max-time 30 -G "$url" \
        --data-urlencode "ws.op=getPublishedSources" \
        --data-urlencode "source_name=${source_name}" \
        --data-urlencode "exact_match=true" \
        --data-urlencode "version=${version}" \
        --data-urlencode "distro_series=https://api.launchpad.net/1.0/ubuntu/${series}"); then
    echo "is-published: could not query ${url}" >&2
    exit 2
fi

if ! total=$(python3 -c 'import json, sys; print(json.load(sys.stdin)["total_size"])' \
        <<<"$response"); then
    echo "is-published: unexpected response from ${url}" >&2
    exit 2
fi

if [ "$total" -gt 0 ]; then
    exit 0
fi
exit 1
