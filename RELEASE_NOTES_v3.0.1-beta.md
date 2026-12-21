# MeGaMiNeR Z0 Miner v3.0.1 Beta

V3.0.1 Beta corrects the HiveOS custom miner package name and install
directory. The HiveOS archive is named `megaminer-z0-3.0.1_beta.tar.gz` and
contains the `megaminer-z0/` directory expected by HiveOS.

## Packages

- Windows: `MeGaMiNeR-Z0-Miner-v3.0.1-beta-windows-x64.zip`
- Linux: `MeGaMiNeR-Z0-Miner-v3.0.1-beta-linux-x86_64.tar.gz`
- HiveOS: `megaminer-z0-3.0.1_beta.tar.gz`

Download the packages and SHA-256 files from the [V3.0.1 Beta release page](https://github.com/Megaminer2018/MeGaMiNeR-z0-Miner/releases/tag/v3.0.1-beta).

## HiveOS flight sheet

![HiveOS flight sheet input example](https://raw.githubusercontent.com/Megaminer2018/MeGaMiNeR-z0-Miner/v3.0.1-beta/docs/hiveos-flight-sheet-v3.0.1.svg)

Use the custom miner `megaminer-z0`, wallet and worker template
`%WAL%.%WORKER_NAME%`, and extra configuration `--algorithm Z0`. The miner
URL is:

`https://github.com/Megaminer2018/MeGaMiNeR-z0-Miner/releases/download/v3.0.1-beta/megaminer-z0-3.0.1_beta.tar.gz`

## Notes

- Rust and NVIDIA CUDA based QPoW mining for the Z0 Network.
- The miner does not change GPU clocks, voltage, or power limits.
- Fan readings unavailable from hardware are displayed as `0%`.
- Windows GPU mining requires a compatible NVIDIA driver; results depend on
  the GPU and driver configuration.
- The release includes a transparent 2% developer mining-time fee.

See the [README](https://github.com/Megaminer2018/MeGaMiNeR-z0-Miner/blob/v3.0.1-beta/README.md) for installation and configuration instructions.
