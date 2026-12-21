# MeGaMiNeR Z0 Miner 3.0.1 Beta

V3.0.1 corrects the HiveOS custom-miner package naming contract. The HiveOS
archive is `megaminer-z0-3.0.1_beta.tar.gz`; it contains exactly the
`megaminer-z0/` directory, matching HiveOS's parsed custom miner name.

## Packages

- `MeGaMiNeR-Z0-Miner-v3.0.1-beta-windows-x64.zip`
- `MeGaMiNeR-Z0-Miner-v3.0.1-beta-linux-x86_64.tar.gz`
- `megaminer-z0-3.0.1_beta.tar.gz`

The HiveOS flight sheet uses this URL:

`https://github.com/Megaminer2018/MeGaMiNeR-z0-Miner/releases/download/v3.0.1-beta-hiveos-test/megaminer-z0-3.0.1_beta.tar.gz`

## Compatibility and validation

- Rust toolchain: 1.99.0.
- Mining engine and QPoW algorithm are unchanged.
- The B450-01-reported NVIDIA driver 595.91.07 exceeds NVIDIA's CUDA 13.2
  minimum Linux driver version 595.45.04. See the [CUDA 13.2 release notes](https://docs.nvidia.com/cuda/archive/13.2.0/cuda-toolkit-release-notes/).
- HiveOS archive-name parsing, extracted directory, manifest identity, launcher
  executable permissions, and statistics scripts are covered by automated
  package tests.
- The test package is published separately under `v3.0.1-beta-hiveos-test`;
  final V3.0.1 publication is held pending live HiveOS installation and share
  verification.
- Native B450-01 installation and XMRig coexistence are not performed by this
  development session; the rig is a production miner.

## Rollback

The published V1.0.0 Alpha, V1.0.1 Alpha, and V3.0.0 Beta releases remain
unchanged. The existing V2.0 Alpha rollback artifacts remain preserved.
