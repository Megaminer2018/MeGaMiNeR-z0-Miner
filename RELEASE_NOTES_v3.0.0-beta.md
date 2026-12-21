# MeGaMiNeR Z0 Miner 3.0.0 Beta

MeGaMiNeR is a Rust-powered NVIDIA CUDA miner for the Z0 Network and QPoW.
This beta includes the integrated terminal dashboard, multi-GPU mining,
per-GPU share accounting, live GPU and pool statistics, automatic pool
reconnection, and the disclosed 2% developer mining-time fee.

## Packages

- `MeGaMiNeR-Z0-Miner-v3.0.0-beta-windows-x64.zip`
- `MeGaMiNeR-Z0-Miner-v3.0.0-beta-linux-x86_64.tar.gz`
- `MeGaMiNeR-Z0-Miner-v3.0.0-beta-hiveos.tar.gz`

Each archive has a separate SHA-256 sidecar. Linux and HiveOS archives bundle
the NVRTC runtime libraries used by the CUDA engine. The Windows archive
bundles the Windows NVRTC libraries; the NVIDIA display driver remains a host
requirement. Upstream licenses and notices are included.

## Verification

- Rust toolchain: 1.99.0.
- DEV02: Linux x86-64 release build and non-GPU regression suite.
- DEV02 two-GPU smoke: 299 seconds at locked 1800 MHz core / 810 MHz memory;
  66 accepted, 0 rejected, 0 stale, 0 unattributed; reported fan values 0/0.
- HiveOS scripts: worker/address validation, persistent wallet upgrade
  preservation, statistics, and staged stop/restart behavior tested.
- Windows compilation and non-GPU regression tests run on the native Windows
  GitHub Actions runner. Live Windows GPU mining is not verified by this beta.
- Native HiveOS installation is not claimed as tested.

## Measured performance

On DEV02's two RTX 3060 Laptop GPUs, the short locked-clock smoke observed
158.54 and 150.16 MH/s, 46.56 and 46.79 W, and 62.00 and 80.28 C. The combined
sample was about 308.70 MH/s, 93.35 W, and 3.31 MH/s/W. This is one test
condition, not a general performance guarantee. Other GPU clock and power
profiles remain untested suggestions and are not miner defaults.

## Installation

Use the README and the included platform startup script. HiveOS users can
import `hive/megaminer-z0-flight-sheet.json`; the release archive URL is:

`https://github.com/Megaminer2018/MeGaMiNeR-z0-Miner/releases/download/v3.0.0-beta/MeGaMiNeR-Z0-Miner-v3.0.0-beta-hiveos.tar.gz`

## Rollback

Use the preserved V1.0.1 Alpha archive and its original checksum from the
project's prior release. V1.0.0 Alpha and the existing V2.0 Alpha binaries and
archives remain untouched.
