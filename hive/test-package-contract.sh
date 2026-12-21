#!/usr/bin/env bash
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
source "$root/hive/h-manifest.conf"
archive=${1:?pass the built HiveOS archive}
[[ ${archive##*/} == "$CUSTOM_ARCHIVE" ]] || { echo 'Archive filename differs from CUSTOM_ARCHIVE' >&2; exit 1; }
[[ $CUSTOM_ARCHIVE == "$CUSTOM_NAME-$CUSTOM_VERSION.tar.gz" ]] || { echo 'Archive name must be miner-version.tar.gz' >&2; exit 1; }
[[ $CUSTOM_VERSION != *-* ]] || { echo 'HiveOS archive version must not contain hyphens' >&2; exit 1; }
stem=${CUSTOM_ARCHIVE%.tar.gz}
version=${stem##*-}
detected_miner=${stem%-"$version"}
[[ $detected_miner == "$CUSTOM_NAME" && $version == "$CUSTOM_VERSION" ]] || {
    echo "HiveOS installer would detect '$detected_miner' version '$version', expected '$CUSTOM_NAME' '$CUSTOM_VERSION'" >&2
    exit 1
}
mapfile -t roots < <(tar -tzf "$archive" | awk -F/ 'NF {print $1}' | sort -u)
[[ ${#roots[@]} == 1 && ${roots[0]} == "$CUSTOM_NAME" ]] || {
    printf 'Archive root must be exactly %s; got: %s\n' "$CUSTOM_NAME" "${roots[*]}" >&2
    exit 1
}
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
tar -xzf "$archive" -C "$work"
dir="$work/$CUSTOM_NAME"
source "$dir/h-manifest.conf"
[[ $CUSTOM_NAME == megaminer-z0 && $CUSTOM_VERSION == 3.0.1_beta ]] || { echo 'Unexpected Hive manifest identity' >&2; exit 1; }
[[ -s "$dir/docs/hiveos-flight-sheet-v3.0.1.svg" ]] || { echo 'Missing graphical HiveOS flight sheet guide' >&2; exit 1; }
for file in h-run.sh h-config.sh h-stats.sh z0-miner; do
    [[ -x "$dir/$file" ]] || { echo "Missing executable bit: $CUSTOM_NAME/$file" >&2; exit 1; }
done
for file in h-run.sh h-config.sh h-stats.sh; do bash -n "$dir/$file"; done
echo "HiveOS package contract passed: $CUSTOM_ARCHIVE -> $CUSTOM_NAME/"
