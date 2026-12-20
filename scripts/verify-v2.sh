#!/usr/bin/env bash
# DEV02-only release gates. Live operations are deliberately separate.
set -euo pipefail
cd "$(dirname "$0")/.."
[[ $(hostname -s) == dev02 ]] || { echo 'V2 checks require DEV02' >&2; exit 1; }
export CARGO_INCREMENTAL=0
unset RUSTC_WRAPPER
export CARGO_TARGET_DIR="$PWD/target"
cargo test --release --locked --no-default-features --features cuda
./package.sh
bash hive/test.sh
source hive/h-manifest.conf
archive="$CUSTOM_NAME-$CUSTOM_VERSION.tar.gz"
(cd dist && sha256sum -c "$archive.sha256")
cmp target/release/z0-miner <(tar -xOf "dist/$archive" "$CUSTOM_NAME/z0-miner")
git diff --exit-code 84f1275 -- quantus src/proto.rs src/tls.rs LICENSE LICENSE.upstream NOTICE
git diff --check HEAD
