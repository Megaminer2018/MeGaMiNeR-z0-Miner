# MeGaMiNeR-z0-Miner v1.0.0-alpha

CUDA baseline for Z0 mainnet. No developer fee, tuning or clock controls.
The [DEV02 mainnet test](BASELINE.md) passed. Native HiveOS installation remains unverified.

Based on [z0 Network v1.0.0](https://github.com/z0-Network/z0-Miner/tree/f8e739e25091576f234e69983d4efab10f2171db).
See UPSTREAM.md, LICENSE.upstream and NOTICE for upstream documentation and Apache 2.0 terms.
MeGaMiNeR adds HiveOS scripts and optional per-device progress counters.
The CUDA kernels, nonce search and QUIC share protocol are unchanged.

## Build on Linux x86-64

With Rust and Cargo installed, run the following from the repository root.

```sh
cargo test --release --locked --no-default-features --features cuda
./package.sh
(cd dist && sha256sum -c megaminer-z0-1.0.0_alpha.tar.gz.sha256)
target/release/z0-miner devices
```

## HiveOS custom miner

The DEV02 binary requires glibc 2.34+, NVIDIA drivers, NVRTC and its builtins.
The scripts use Bash, jq and nvidia-smi. Use all visible NVIDIA GPUs in PCI order.
Copy [the flight sheet](hive/megaminer-z0-flight-sheet.json) into HiveOS Flight Sheets → Import from Clipboard.
Select a Z0 wallet before saving. Use the full mainnet address or the short worker
ID registered to that address at https://pool.z0.network. The wallet ID in the
template is a placeholder scoped to your farm. No wallet is bundled.

The template is `%WAL%.%WORKER_NAME%`. Use 1–32 letters, digits, underscores or
hyphens for the worker name. The wrapper accepts `--algorithm Z0` and runs the
single Z0 CUDA engine. The miner obtains its lane and certificate pin from the
official mainnet pool. Run `bash hive/test.sh` after packaging to test argument handling.

Check the log for increasing shares sent and ok counts. Only accepted pool
acknowledgments increment ok. Z0_HIVE lines carry per-device H/s and share
counts every ten seconds. Stale telemetry expires after 60 seconds.

## Next wrapper preview

The [SRBMiner 3.9.9 release](https://github.com/doktor83/SRBMiner-Multi/releases/tag/3.9.9)
provides HiveOS scripts and a compiled miner. Its launcher checks for duplicate
instances and takes command-line settings. Its stats script queries a local API.
This wrapper uses a per-installation file lock (util-linux flock), accepts only
known arguments and keeps log-based telemetry without a listening port.

To supply an address through extra arguments, use `.%WORKER_NAME%` as the
template and `--algorithm Z0 --z0-address YOUR_FULL_Z0_ADDRESS` as the extra
configuration. Replace the placeholder with a full mainnet address.
Conflicting wallet and argument destinations fail configuration. The published
v1.0.0-alpha only supports the wallet template. The preview has no release URL.
