# MeGaMiNeR-z0-Miner v2.0.0-alpha development build

CUDA baseline for Z0 mainnet. No developer fee, tuning or clock controls.
The v1 [DEV02 mainnet test](BASELINE.md) passed. Native HiveOS installation remains unverified.

Based on [z0 Network v1.0.0](https://github.com/z0-Network/z0-Miner/tree/f8e739e25091576f234e69983d4efab10f2171db).
See UPSTREAM.md, LICENSE.upstream and NOTICE for upstream documentation and Apache 2.0 terms.
MeGaMiNeR adds HiveOS scripts and optional per-device progress counters.
The CUDA kernels, nonce search and QUIC share protocol are unchanged.

## Build on Linux x86-64

With Rust and Cargo installed, run the following from the repository root.

```sh
CARGO_INCREMENTAL=0 cargo test --release --locked --no-default-features --features cuda
./package.sh
(cd dist && sha256sum -c megaminer-z0-2.0.0_alpha.tar.gz.sha256)
target/release/z0-miner devices
bash hive/test.sh
target/release/z0-miner benchmark --engine cuda --duration 5 --warmup 1
```

## HiveOS custom miner

The links below are for v1.0.1-alpha. The V2 flight sheet targets an unpublished release. Use the local archive for development checks.

[Installation archive](https://github.com/Megaminer2018/MeGaMiNeR-z0-Miner/releases/download/v1.0.1-alpha/megaminer-z0-1.0.1_alpha.tar.gz) · [Flight sheet JSON](https://github.com/Megaminer2018/MeGaMiNeR-z0-Miner/releases/download/v1.0.1-alpha/megaminer-z0-flight-sheet.json) · [Rollback release](https://github.com/Megaminer2018/MeGaMiNeR-z0-Miner/releases/tag/v1.0.0-alpha)

Requires Linux x86-64, glibc 2.34+, NVIDIA driver, NVRTC and builtins,
Bash, curl, jq, flock and nvidia-smi. Use all visible NVIDIA GPUs in PCI order.

Copy the JSON into Flight Sheets → Import from Clipboard. Select your farm's
Z0 wallet after import. Keep `%WAL%.%WORKER_NAME%` and `--algorithm Z0`.
Use a worker name of 1–32 letters, digits, underscores or hyphens.

| Method | HiveOS wallet value | Extra arguments |
| --- | --- | --- |
| Persistent file | `Z0_PLACEHOLDER` | `--algorithm Z0` |
| Explicit address | `Z0_PLACEHOLDER` | `--algorithm Z0 --z0-address YOUR_FULL_Z0_ADDRESS` |
| Direct | Full mainnet address | `--algorithm Z0` |
| Registered | Official pool worker ID starting with `z0w` | `--algorithm Z0` |

Replace YOUR_FULL_Z0_ADDRESS with the public payout address. Never use a private key.
For persistent mode run this once in a HiveOS root Bash shell, then paste the address.

```bash
(set -eu; umask 077; read -rp 'Full Z0 address: ' a; [[ $a =~ ^z01[a-z0-9]+$ ]]; f=$(mktemp /hive-config/.z0-wallet.XXXXXX); printf '%s\n' "$a" > "$f"; mv -fT "$f" /hive-config/z0-wallet.txt)
```

The wrapper reads /hive-config/z0-wallet.txt on every start in persistent mode.
Upgrades replace the miner directory and leave that file in place. Keep the
flight sheet for explicit addresses and worker IDs. An explicit address takes
precedence over the file. A conflicting real wallet and explicit address block
startup. A placeholder without a usable wallet source cannot start mining.
The official pool must confirm the registration and payout status before launch.
The rollback version requires a real wallet or registered worker ID in HiveOS.

## Release checks

Run `bash hive/test.sh` after packaging. It uses a temporary installation and
simulates invalid payouts, pool outages, directory replacement and GPU ordering.
For v1.0.1-alpha, DEV02 ran all four methods on two RTX 3060 Laptop GPUs against the official pool.
The file test redirected /hive-config into a temporary directory on Ubuntu.
The pool recorded 139 shares across four short runs. The last periodic reports
showed 37, 31, 33 and 33 accepted shares respectively for direct, registered,
explicit and persistent modes, with zero rejections. HiveOS receives per-GPU
H/s, total kH/s, PCI bus numbers and accepted/rejected counters. Stale samples
expire after 60 seconds. No wallet is included in the archive.
