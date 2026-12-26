# MeGaMiNeR Z0 source and customization guide

The [v4.0.1 source tag](https://github.com/Megaminer2018/MeGaMiNeR-z0-Miner/tree/v4.0.1) identifies the source of this release. The matching source archive includes the Rust miner, CUDA kernel, HiveOS scripts, desktop launchers, dependency lockfile and license notices. Installing a platform package is sufficient for mining.

MeGaMiNeR builds on the open-source [Z0 miner](https://github.com/z0-Network/z0-Miner/tree/f8e739e25091576f234e69983d4efab10f2171db) and [Quantus mining engines](https://github.com/Quantus-Network/quantus-miner/tree/003cfbd40dff34a0e26c11730189928c8011ad6b). Rust runs the client, worker management and dashboard. The NVIDIA mining kernel is CUDA C++. The repository also includes CPU and WGSL code. The release builds select the CUDA feature.

## What changed

| Component | MeGaMiNeR V4.0.1 | Upstream comparison |
|---|---|---|
| NVIDIA mining kernel | [mining.cu](https://github.com/Megaminer2018/MeGaMiNeR-z0-Miner/blob/v4.0.1/quantus/crates/engine-cuda/src/kernels/mining.cu) | Identical to [Z0 v1.0.0](https://github.com/z0-Network/z0-Miner/blob/f8e739e25091576f234e69983d4efab10f2171db/quantus/crates/engine-cuda/src/kernels/mining.cu) and [Quantus](https://github.com/Quantus-Network/quantus-miner/blob/003cfbd40dff34a0e26c11730189928c8011ad6b/crates/engine-cuda/src/kernels/mining.cu) |
| Proof-of-work core | [pow-core](https://github.com/Megaminer2018/MeGaMiNeR-z0-Miner/blob/v4.0.1/quantus/crates/pow-core/src/lib.rs) | Identical to [Z0 v1.0.0](https://github.com/z0-Network/z0-Miner/blob/f8e739e25091576f234e69983d4efab10f2171db/quantus/crates/pow-core/src/lib.rs) and [Quantus](https://github.com/Quantus-Network/quantus-miner/blob/003cfbd40dff34a0e26c11730189928c8011ad6b/crates/pow-core/src/lib.rs) |
| Rust CUDA wrapper | [engine-cuda](https://github.com/Megaminer2018/MeGaMiNeR-z0-Miner/blob/v4.0.1/quantus/crates/engine-cuda/src/lib.rs) | Differs from both [Z0](https://github.com/z0-Network/z0-Miner/blob/f8e739e25091576f234e69983d4efab10f2171db/quantus/crates/engine-cuda/src/lib.rs) and [Quantus](https://github.com/Quantus-Network/quantus-miner/blob/003cfbd40dff34a0e26c11730189928c8011ad6b/crates/engine-cuda/src/lib.rs) |
| Worker and session logic | [miner.rs](https://github.com/Megaminer2018/MeGaMiNeR-z0-Miner/blob/v4.0.1/src/miner.rs) | Compare [Z0 worker logic](https://github.com/z0-Network/z0-Miner/blob/f8e739e25091576f234e69983d4efab10f2171db/src/miner.rs) |
| Pool protocol and transport | [messages](https://github.com/Megaminer2018/MeGaMiNeR-z0-Miner/blob/v4.0.1/src/proto.rs) · [TLS](https://github.com/Megaminer2018/MeGaMiNeR-z0-Miner/blob/v4.0.1/src/tls.rs) | Compare [Z0 messages](https://github.com/z0-Network/z0-Miner/blob/f8e739e25091576f234e69983d4efab10f2171db/src/proto.rs), [Z0 TLS](https://github.com/z0-Network/z0-Miner/blob/f8e739e25091576f234e69983d4efab10f2171db/src/tls.rs) and [Quantus QUIC](https://github.com/Quantus-Network/quantus-miner/blob/003cfbd40dff34a0e26c11730189928c8011ad6b/crates/quic-transport/src/lib.rs) |
| CPU reference and optional GPU engine | [CPU](https://github.com/Megaminer2018/MeGaMiNeR-z0-Miner/blob/v4.0.1/quantus/crates/engine-cpu/src/lib.rs) · [GPU](https://github.com/Megaminer2018/MeGaMiNeR-z0-Miner/blob/v4.0.1/quantus/crates/engine-gpu/src/lib.rs) | [Quantus CPU](https://github.com/Quantus-Network/quantus-miner/blob/003cfbd40dff34a0e26c11730189928c8011ad6b/crates/engine-cpu/src/lib.rs) · [Quantus GPU](https://github.com/Quantus-Network/quantus-miner/blob/003cfbd40dff34a0e26c11730189928c8011ad6b/crates/engine-gpu/src/lib.rs) |
| Read-only NVIDIA telemetry | [NVIDIA reader](https://github.com/Megaminer2018/MeGaMiNeR-z0-Miner/blob/v4.0.1/src/miner/nvidia_read.rs) | The optional rail-status interface references [LACT nvapi.rs](https://github.com/ilya-zlobintsev/LACT/blob/caffe2075c26bd0b662569d4614fd71a20fb8f36/lact-daemon/src/server/gpu_controller/nvidia/nvapi.rs) by Ilya Zlobintsev |

Z0 v1.0.0 is a comparison point. The [upstream notice](https://github.com/Megaminer2018/MeGaMiNeR-z0-Miner/blob/v4.0.1/NOTICE) identifies Quantus revision `003cfbd`. Git blob IDs for the matching kernel and core are `061b79ec8eb20fa816cac184976e2ad866a24b6c` and `e4abf6d49e2445b2d1b2fb1b88084d7768d4beae`. File identity applies only to the named files. You can inspect the [changes since v3.2.0](https://github.com/Megaminer2018/MeGaMiNeR-z0-Miner/compare/v3.2.0...v4.0.0).

V4.0.0 restricted mainnet routing to the official site. V4.0.1 supports independent QUIC discovery and explicit Stratum endpoints. The selected operator supplies the account and credits accepted work. See [pool configuration](POOL_CONFIGURATION.md).

## Where to customize

| Goal | Start here | Check after editing |
|---|---|---|
| Adjust the splash or dashboard | [banner](https://github.com/Megaminer2018/MeGaMiNeR-z0-Miner/blob/v4.0.1/src/miner/banner.rs) · [UI](https://github.com/Megaminer2018/MeGaMiNeR-z0-Miner/blob/v4.0.1/src/miner/ui.rs) | [Startup tests](https://github.com/Megaminer2018/MeGaMiNeR-z0-Miner/blob/v4.0.1/tests/banner_startup.rs) and narrow terminal layouts |
| Change device reporting | [telemetry](https://github.com/Megaminer2018/MeGaMiNeR-z0-Miner/blob/v4.0.1/src/miner/telemetry.rs) · [monitor](https://github.com/Megaminer2018/MeGaMiNeR-z0-Miner/blob/v4.0.1/src/miner/monitor.rs) · [health](https://github.com/Megaminer2018/MeGaMiNeR-z0-Miner/blob/v4.0.1/src/miner/health.rs) | Missing sensors, per-device attribution and stalled workers |
| Change CLI defaults or job handling | [CLI](https://github.com/Megaminer2018/MeGaMiNeR-z0-Miner/blob/v4.0.1/src/miner/cli.rs) · [endpoint discovery](https://github.com/Megaminer2018/MeGaMiNeR-z0-Miner/blob/v4.0.1/src/miner/endpoint.rs) · [engines](https://github.com/Megaminer2018/MeGaMiNeR-z0-Miner/blob/v4.0.1/src/miner/engines.rs) | [Client tests](https://github.com/Megaminer2018/MeGaMiNeR-z0-Miner/blob/v4.0.1/src/miner/tests.rs) and [pipeline tests](https://github.com/Megaminer2018/MeGaMiNeR-z0-Miner/blob/v4.0.1/src/miner/pipeline_tests.rs). The v4.0.0 mainnet client requires the official QPoW endpoint. |
| Audit the 2% developer fee | [schedule and saved state](https://github.com/Megaminer2018/MeGaMiNeR-z0-Miner/blob/v4.0.1/src/miner/fee.rs) · [configured recipient](https://github.com/Megaminer2018/MeGaMiNeR-z0-Miner/blob/v4.0.1/src/miner/developer.txt) · [session switching](https://github.com/Megaminer2018/MeGaMiNeR-z0-Miner/blob/v4.0.1/src/miner/cli.rs) | Measure active time and separate user and developer shares. Raw share counts vary with difficulty. |
| Customize HiveOS | [manifest](https://github.com/Megaminer2018/MeGaMiNeR-z0-Miner/blob/v4.0.1/hive/h-manifest.conf) · [configuration](https://github.com/Megaminer2018/MeGaMiNeR-z0-Miner/blob/v4.0.1/hive/h-config.sh) · [launcher](https://github.com/Megaminer2018/MeGaMiNeR-z0-Miner/blob/v4.0.1/hive/h-run.sh) · [statistics](https://github.com/Megaminer2018/MeGaMiNeR-z0-Miner/blob/v4.0.1/hive/h-stats.sh) | [Package contract](https://github.com/Megaminer2018/MeGaMiNeR-z0-Miner/blob/v4.0.1/hive/test-package-contract.sh) and [stats tests](https://github.com/Megaminer2018/MeGaMiNeR-z0-Miner/blob/v4.0.1/hive/test-stats.sh) |
| Change desktop startup | [Linux](https://github.com/Megaminer2018/MeGaMiNeR-z0-Miner/blob/v4.0.1/packaging/linux/start-miner.sh) · [Windows](https://github.com/Megaminer2018/MeGaMiNeR-z0-Miner/blob/v4.0.1/packaging/windows/start-miner.cmd) | Verify argument forwarding and launch from a path containing spaces. |

## Build a local customization

Use a separate branch. For example, to change the banner, edit `src/miner/banner.rs` after checkout. The commands below follow the [Linux CI workflow](https://github.com/Megaminer2018/MeGaMiNeR-z0-Miner/blob/v4.0.1/.github/workflows/verify.yml). Install Git and Rust with rustup first. Cargo reads the [pinned toolchain](https://github.com/Megaminer2018/MeGaMiNeR-z0-Miner/blob/v4.0.1/rust-toolchain.toml).

```bash
git clone https://github.com/Megaminer2018/MeGaMiNeR-z0-Miner.git
cd MeGaMiNeR-z0-Miner
git switch -c local/banner v4.0.1
git hash-object quantus/crates/engine-cuda/src/kernels/mining.cu
git hash-object quantus/crates/pow-core/src/lib.rs
cargo test --locked --release --workspace --all-targets --no-default-features --features cuda
cargo build --locked --release --workspace --no-default-features --features cuda
./target/release/z0-miner --version
```

Compare the two hashes before editing. On a supported NVIDIA host with the driver and NVRTC available, run `./target/release/z0-miner selftest` before connecting to a pool. Keep wallet values, tokens and machine-specific settings outside your fork.

## Downloads and verification

See [download and attestation verification](VERIFICATION.md) for the release archives and exact source binding. The [previous stable release](https://github.com/Megaminer2018/MeGaMiNeR-z0-Miner/releases/tag/v4.0.0) remains available for rollback.


## Dependencies and credits

- [Cargo manifest](https://github.com/Megaminer2018/MeGaMiNeR-z0-Miner/blob/v4.0.1/Cargo.toml) · [locked dependency versions](https://github.com/Megaminer2018/MeGaMiNeR-z0-Miner/blob/v4.0.1/Cargo.lock) · [Quantus workspace](https://github.com/Megaminer2018/MeGaMiNeR-z0-Miner/blob/v4.0.1/quantus/Cargo.toml) · [version-by-version dependency sources](DEPENDENCIES.md). The lockfile pins [Quantus chain qpow-math](https://github.com/Quantus-Network/chain/blob/5ea94cb1e5347b12d091b6fa9f9234ceb897ec42/qpow-math/src/lib.rs).
- [NVIDIA NVRTC](https://docs.nvidia.com/cuda/nvrtc/index.html) compiles CUDA code at runtime. [NVML](https://docs.nvidia.com/deploy/nvml-api/latest/index.html) supplies device readings. NVIDIA distributes these components under its own terms. See the [NVIDIA SDK license](https://docs.nvidia.com/cuda/eula/index.html).
- Read the [project MIT license](https://github.com/Megaminer2018/MeGaMiNeR-z0-Miner/blob/v4.0.1/LICENSE), [upstream Apache 2.0 terms](https://github.com/Megaminer2018/MeGaMiNeR-z0-Miner/blob/v4.0.1/LICENSE.upstream), [Quantus license](https://github.com/Megaminer2018/MeGaMiNeR-z0-Miner/blob/v4.0.1/quantus/LICENSE), [NOTICE](https://github.com/Megaminer2018/MeGaMiNeR-z0-Miner/blob/v4.0.1/NOTICE) and [LACT license](https://github.com/Megaminer2018/MeGaMiNeR-z0-Miner/blob/v4.0.1/docs/LICENSE.LACT). V4.0.1 Cargo metadata links to this project and its component notices. The Z0 and Quantus source retains its upstream terms. Preserve applicable notices and mark your modifications when distributing a fork.
- [Z0 network documentation](https://z0.network/docs/) · [official pool setup](https://pool.z0.network/start) · [report an issue](https://github.com/Megaminer2018/MeGaMiNeR-z0-Miner/issues). Redact account identifiers and secrets before posting logs.
