#!/usr/bin/env bash
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root"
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
expected_version=$(cargo metadata --no-deps --format-version 1 | python3 -c 'import json,sys; print(next(p["version"] for p in json.load(sys.stdin)["packages"] if p["name"] == "z0-miner"))')
expected_hive_version=${expected_version//-/_}
[[ $CUSTOM_NAME == megaminer-z0 && $CUSTOM_VERSION == "$expected_hive_version" ]] || { echo 'Unexpected Hive manifest identity' >&2; exit 1; }
guide_version=${CUSTOM_VERSION%%_*}
[[ -s "$dir/docs/hiveos-flight-sheet-v${guide_version}.svg" ]] || { echo 'Missing graphical HiveOS flight sheet guide' >&2; exit 1; }
for file in CONFIGURATION.md INSTALLATION.md HIVEOS_CONFIGURATION.md NVIDIA_DRIVERS.md; do
    [[ -s "$dir/docs/$file" ]] || { echo "Missing user guide: docs/$file" >&2; exit 1; }
done
for file in h-run.sh h-config.sh h-stats.sh z0-miner; do
    [[ -x "$dir/$file" ]] || { echo "Missing executable bit: $CUSTOM_NAME/$file" >&2; exit 1; }
done
for file in h-run.sh h-config.sh h-stats.sh; do bash -n "$dir/$file"; done
(cd "$dir" && sha256sum -c z0-miner.sha256 && sha256sum -c hive-scripts.sha256 && sha256sum -c runtime-libraries.sha256)
[[ $("$dir/z0-miner" --version) == "z0-miner $expected_version" ]] || { echo "Packaged executable version differs" >&2; exit 1; }
echo "HiveOS package contract passed: $CUSTOM_ARCHIVE -> $CUSTOM_NAME/"
