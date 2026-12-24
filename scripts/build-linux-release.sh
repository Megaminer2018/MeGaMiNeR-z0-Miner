#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
: "${JAMMY_SYSROOT:?Set JAMMY_SYSROOT to an Ubuntu 22.04 x86-64 libc and libc-dev sysroot}"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$PWD/target}" CARGO_INCREMENTAL=0
export RUSTFLAGS="${RUSTFLAGS:+$RUSTFLAGS }--remap-path-prefix=$HOME=/build --remap-path-prefix=$PWD=/src"
export MEGAMINER_SOURCE_COMMIT="${MEGAMINER_SOURCE_COMMIT:-$(git rev-parse HEAD)}"
cargo +1.99.0 rustc --locked --release --bin z0-miner --no-default-features --features cuda -- -C linker="$PWD/scripts/jammy-linker"
binary="$CARGO_TARGET_DIR/release/z0-miner"
python3 - "$binary" <<'PY'
import os, re, subprocess, sys
from pathlib import Path
p=Path(sys.argv[1])
data=p.read_bytes()
if os.fsencode(Path.home()) in data: raise SystemExit("Local build path in release executable")
info=subprocess.check_output(["readelf","-W","--version-info",p])
versions=[(int(a),int(b)) for a,b in re.findall(rb"GLIBC_(\d+)\.(\d+)",info)]
if not versions or max(versions)>(2,35): raise SystemExit("Unsupported GLIBC requirement")
print("Maximum required GLIBC", ".".join(map(str,max(versions))))
PY
