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
source "$root/hive/h-manifest.conf"
hive_version=${version//-/_}
[[ $CUSTOM_VERSION == "$hive_version" ]] || { echo "Hive manifest version $CUSTOM_VERSION does not match $version" >&2; exit 4; }
[[ $CUSTOM_ARCHIVE == "$CUSTOM_NAME-$CUSTOM_VERSION.tar.gz" ]] || { echo "Hive archive must be named $CUSTOM_NAME-$CUSTOM_VERSION.tar.gz" >&2; exit 4; }
copy_licenses() {
  local dest=$1
  mkdir -p "$dest/quantus"
  install -m 0644 "$root/LICENSE" "$root/LICENSE.upstream" "$root/NOTICE" "$dest/"
  install -m 0644 "$root/quantus/LICENSE" "$dest/quantus/LICENSE"
  install -m 0644 "$root/README.md" "$root/CHANGELOG.md" "$dest/"
  mkdir -p "$dest/docs"
  install -m 0644 "$root/docs/SOURCES.md" "$root/docs/DEPENDENCIES.md" "$root/docs/POOL_CONFIGURATION.md" "$root/docs/VERIFICATION.md" "$root/docs/LICENSE.LACT" "$root/docs/CONFIGURATION.md" "$root/docs/INSTALLATION.md" "$root/docs/HIVEOS_CONFIGURATION.md" "$root/docs/NVIDIA_DRIVERS.md" "$dest/docs/"
  mkdir -p "$dest/packaging/windows"
  install -m 0644 "$root/packaging/windows/WINDOWS.md" "$dest/packaging/windows/"
  install -m 0644 "$root/docs/hiveos-flight-sheet.png" "$dest/docs/"
  install -m 0644 "$root/docs/hiveos-flight-sheet-v${version}.svg" "$dest/docs/"
}
copy_nvrtc() {
  local dest=$1 found=0 f
  mkdir -p "$dest/lib"
  for f in "$cuda_lib"/libnvrtc.so* "$cuda_lib"/libnvrtc-builtins.so*; do
    [[ -f $f ]] || continue
    cp -a "$f" "$dest/lib/"
    found=1
  done
  if [[ -n ${NVRTC_LICENSE_FILE:-} ]]; then
    install -m 0644 "$NVRTC_LICENSE_FILE" "$dest/NVIDIA-LICENSE.txt"
  fi
  [[ $found == 1 ]] || { echo "NVRTC libraries not found in $cuda_lib" >&2; exit 3; }
}
write_build_info() {
  local dest=$1
  {
    printf 'source_commit=%s\n' "${MEGAMINER_SOURCE_COMMIT:-$(git -C "$root" rev-parse HEAD)}"
    printf 'rustc=%s\n' "$(rustc +1.99.0 -V)"
    printf 'cargo=%s\n' "$(cargo +1.99.0 -V)"
    printf 'cuda_toolkit=%s\n' "$(if command -v nvcc >/dev/null; then nvcc -V; fi | sed -n 's/.*release \([^,]*\),.*/\1/p' | tail -1)"
    printf 'backend_flags=--no-default-features --features cuda\n'
    printf 'production_flags=cargo +1.99.0 rustc --locked --release --bin z0-miner --no-default-features --features cuda -- -C linker=scripts/jammy-linker\n'
    printf 'release_profile=opt-level=3,lto=thin,codegen-units=1,strip=true\n'
    printf 'executable_sha256=%s\n' "$(sha256sum "$dest/z0-miner" | awk '{print $1}')"
  } > "$dest/build-info.txt"
}
linux="$work/MeGaMiNeR-Z0-Miner-v$version-linux-x86_64"
mkdir -p "$linux"
install -m 0755 "$binary" "$linux/z0-miner"
write_build_info "$linux"
install -m 0755 "$root/packaging/linux/start-miner.sh" "$linux/start-miner.sh"
copy_licenses "$linux"
copy_nvrtc "$linux"
(cd "$linux" && sha256sum z0-miner > z0-miner.sha256 && sha256sum lib/libnvrtc.so* lib/libnvrtc-builtins.so* > runtime-libraries.sha256)
tar --sort=name --owner=0 --group=0 --numeric-owner -C "$work" -czf "$output/MeGaMiNeR-Z0-Miner-v$version-linux-x86_64.tar.gz" "$(basename "$linux")"
(cd "$output" && sha256sum "MeGaMiNeR-Z0-Miner-v$version-linux-x86_64.tar.gz" > "MeGaMiNeR-Z0-Miner-v$version-linux-x86_64.tar.gz.sha256")

hive="$work/$CUSTOM_NAME"
mkdir -p "$hive"
install -m 0755 "$binary" "$hive/z0-miner"
write_build_info "$hive"
install -m 0755 "$root/hive/h-run.sh" "$root/hive/h-config.sh" "$root/hive/h-stats.sh" "$hive/"
install -m 0644 "$root/hive/h-manifest.conf" "$root/hive/megaminer-z0-flight-sheet.json" "$hive/"
copy_licenses "$hive"
copy_nvrtc "$hive"
(cd "$hive" && sha256sum h-run.sh h-config.sh h-stats.sh > hive-scripts.sha256 && sha256sum z0-miner > z0-miner.sha256 && sha256sum lib/libnvrtc.so* lib/libnvrtc-builtins.so* > runtime-libraries.sha256)
tar --sort=name --owner=0 --group=0 --numeric-owner -C "$work" -czf "$output/$CUSTOM_ARCHIVE" "$CUSTOM_NAME"
(cd "$output" && sha256sum "$CUSTOM_ARCHIVE" > "$CUSTOM_ARCHIVE.sha256")
ls -lh "$output/MeGaMiNeR-Z0-Miner-v$version-linux-x86_64.tar.gz" "$output/$CUSTOM_ARCHIVE"
