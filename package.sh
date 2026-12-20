#!/usr/bin/env bash
set -eu
cd "$(dirname "$0")"
cargo build --release --locked --no-default-features --features cuda
source hive/h-manifest.conf
mkdir -p dist
archive="$CUSTOM_NAME-$CUSTOM_VERSION.tar.gz"
tar -czf "dist/$archive" --transform="s,^,$CUSTOM_NAME/," LICENSE LICENSE.upstream quantus/LICENSE NOTICE -C target/release z0-miner -C ../../hive h-run.sh h-config.sh h-stats.sh h-manifest.conf
cd dist
sha256sum "$archive" > "$archive.sha256"
