# MeGaMiNeR Z0 Miner v3.0.1 Beta

V3.0.1 corrects HiveOS custom-miner package naming. The HiveOS archive is
`megaminer-z0-3.0.1_beta.tar.gz` and contains exactly the `megaminer-z0/`
directory expected by the HiveOS installer. The mining engine, QPoW algorithm,
and GPU settings are unchanged.

## Packages

- `MeGaMiNeR-Z0-Miner-v3.0.1-beta-windows-x64.zip`
- `MeGaMiNeR-Z0-Miner-v3.0.1-beta-linux-x86_64.tar.gz`
- `megaminer-z0-3.0.1_beta.tar.gz`

HiveOS installation URL:

`https://github.com/Megaminer2018/MeGaMiNeR-z0-Miner/releases/download/v3.0.1-beta/megaminer-z0-3.0.1_beta.tar.gz`

## HiveOS flight sheet fields

![Graphical HiveOS flight sheet input example](https://raw.githubusercontent.com/Megaminer2018/MeGaMiNeR-z0-Miner/v3.0.1-beta/docs/hiveos-flight-sheet-v3.0.1.svg)

The figure is a field-by-field guide, not a captured HiveOS screen. The
importable JSON flight sheet is in `hive/megaminer-z0-flight-sheet.json`.

## Verification

- Rust 1.99.0 regression tests and Linux CUDA release/package build passed CI.
- Windows CUDA build, non-GPU regression tests, package and checksum passed CI.
  Live Windows GPU mining has not been tested.
- Linux/HiveOS and Windows package checksum sidecars are verified by CI before
  release publication.
- A user-provided B450-01 dashboard capture after 5 minutes 34 seconds showed
  308.60 MH/s combined, 69.41 W, 4.45 MH/s/W, 70 accepted shares, 0 rejected,
  0 stale and 0 unattributed shares. The two GPUs showed 154.25 and 154.35
  MH/s, 34.28 and 35.13 W, 56 and 63 C, and 1800/810 MHz core/memory clocks.
  The displayed fan values were 0%.
- That capture is not a 30-minute stability test and does not verify clean
  restart, developer-share scheduling, physical fan operation, or concurrent
  XMRig status. These results are not claimed as verified.
- The reported B450-01 NVIDIA driver 595.91.07 exceeds the CUDA 13.2 Linux
  minimum driver 595.45.04 listed in the
  [NVIDIA CUDA 13.2 release notes](https://docs.nvidia.com/cuda/archive/13.2.0/cuda-toolkit-release-notes/).

The separate `v3.0.1-beta-hiveos-test` prerelease remains available as a
test-only rollback point. V1.0.0 Alpha, V1.0.1 Alpha, V2.0 Alpha artifacts,
and V3.0.0 Beta are preserved.
