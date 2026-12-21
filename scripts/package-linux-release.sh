#!/usr/bin/env bash
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
binary=${1:-$root/target/release/z0-miner}
output=${2:-$root/dist}
cuda_lib=${CUDA_LIB_DIR:-${CUDA_PATH:+$CUDA_PATH/lib64}}
cuda_lib=${cuda_lib:-/usr/local/cuda/lib64}
[[ -x $binary ]] || { echo "Missing executable: $binary" >&2; exit 2; }
[[ -d $cuda_lib ]] || { echo "Missing CUDA library directory: $cuda_lib" >&2; exit 2; }
mkdir -p "$output"
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
version=$(cargo metadata --no-deps --format-version 1 | python3 -c 'import json,sys; print(next(p["version"] for p in json.load(sys.stdin)["packages"] if p["name"] == "z0-miner"))')
copy_licenses() {
  local dest=$1
  mkdir -p "$dest/quantus"
  install -m 0644 "$root/LICENSE" "$root/LICENSE.upstream" "$root/NOTICE" "$dest/"
  install -m 0644 "$root/quantus/LICENSE" "$dest/quantus/LICENSE"
  install -m 0644 "$root/README.md" "$dest/README.md"
}
copy_nvrtc() {
  local dest=$1 found=0 f
  mkdir -p "$dest/lib"
  for f in "$cuda_lib"/libnvrtc.so* "$cuda_lib"/libnvrtc-builtins.so*; do
    [[ -f $f ]] || continue
    cp -a "$f" "$dest/lib/"
    found=1
  done
  [[ $found == 1 ]] || { echo "NVRTC libraries not found in $cuda_lib" >&2; exit 3; }
}
linux="$work/MeGaMiNeR-Z0-Miner-v$version-linux-x86_64"
mkdir -p "$linux"
install -m 0755 "$binary" "$linux/z0-miner"
install -m 0755 "$root/packaging/linux/start-miner.sh" "$linux/start-miner.sh"
copy_licenses "$linux"
copy_nvrtc "$linux"
(cd "$linux" && sha256sum z0-miner > z0-miner.sha256 && sha256sum lib/libnvrtc.so* lib/libnvrtc-builtins.so* > runtime-libraries.sha256)
tar --sort=name --owner=0 --group=0 --numeric-owner -C "$work" -czf "$output/MeGaMiNeR-Z0-Miner-v$version-linux-x86_64.tar.gz" "$(basename "$linux")"
(cd "$output" && sha256sum "MeGaMiNeR-Z0-Miner-v$version-linux-x86_64.tar.gz" > "MeGaMiNeR-Z0-Miner-v$version-linux-x86_64.tar.gz.sha256")

hive="$work/megaminer-z0"
mkdir -p "$hive"
install -m 0755 "$binary" "$hive/z0-miner"
install -m 0755 "$root/hive/h-run.sh" "$root/hive/h-config.sh" "$root/hive/h-stats.sh" "$hive/"
install -m 0644 "$root/hive/h-manifest.conf" "$root/hive/megaminer-z0-flight-sheet.json" "$hive/"
copy_licenses "$hive"
copy_nvrtc "$hive"
(cd "$hive" && sha256sum z0-miner > z0-miner.sha256 && sha256sum lib/libnvrtc.so* lib/libnvrtc-builtins.so* > runtime-libraries.sha256)
tar --sort=name --owner=0 --group=0 --numeric-owner -C "$work" -czf "$output/MeGaMiNeR-Z0-Miner-v$version-hiveos.tar.gz" megaminer-z0
(cd "$output" && sha256sum "MeGaMiNeR-Z0-Miner-v$version-hiveos.tar.gz" > "MeGaMiNeR-Z0-Miner-v$version-hiveos.tar.gz.sha256")
ls -lh "$output/MeGaMiNeR-Z0-Miner-v$version-linux-x86_64.tar.gz" "$output/MeGaMiNeR-Z0-Miner-v$version-hiveos.tar.gz"
