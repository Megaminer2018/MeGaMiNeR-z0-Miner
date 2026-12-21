# MeGaMiNeR Z0 Miner

## V3.0.1 Beta

**Rust powered. NVIDIA CUDA accelerated. Built for reliable QPoW mining.**

MeGaMiNeR is a compact NVIDIA GPU miner for the Z0 Network. It combines the
QPoW mining engine with a live terminal dashboard, per-GPU share accounting,
and monitoring for hashrate, power, temperature, clocks, and pool activity.

## Downloads

| Platform | Package |
|---|---|
| Windows 10/11 x64 | [ZIP package](https://github.com/Megaminer2018/MeGaMiNeR-z0-Miner/releases/download/v3.0.1-beta/MeGaMiNeR-Z0-Miner-v3.0.1-beta-windows-x64.zip) |
| Linux x86-64 | [tar.gz package](https://github.com/Megaminer2018/MeGaMiNeR-z0-Miner/releases/download/v3.0.1-beta/MeGaMiNeR-Z0-Miner-v3.0.1-beta-linux-x86_64.tar.gz) |
| HiveOS x86-64 | [tar.gz package](https://github.com/Megaminer2018/MeGaMiNeR-z0-Miner/releases/download/v3.0.1-beta/megaminer-z0-3.0.1_beta.tar.gz) |

The separate SHA-256 files are available on the [release page](https://github.com/Megaminer2018/MeGaMiNeR-z0-Miner/releases/tag/v3.0.1-beta).

## Features

- NVIDIA CUDA QPoW mining with multi-GPU support.
- Live terminal dashboard with per-GPU and combined hashrate.
- Accepted, rejected, and stale share counts, including GPU attribution.
- GPU power, efficiency, temperature, fan, clock, and VRAM statistics when available.
- Pool connection status, share latency, and mining activity.
- Automatic pool reconnection.
- HiveOS integration with registered Z0 Worker ID, direct address, and persistent wallet-file configuration.
- Transparent 2% developer mining-time fee.

The miner does not change GPU clocks, voltage, or power limits. Set hardware
profiles with your operating system's GPU tools. Fan readings that are not
provided by the hardware are displayed as `0%`.

## Linux

Extract the Linux archive, set your registered Z0 Worker ID and rig name, then
start the miner:

```bash
export Z0_ACCOUNT='z0wYourRegisteredWorkerId.my-rig'
./start-miner.sh
```

To configure a direct payout address instead:

```bash
./z0-miner --engine cuda --network main --address 'z01YOUR_FULL_ADDRESS' --rig my-rig
```

Run `./z0-miner --help` to see the available options.

## Windows

Install a compatible NVIDIA driver, extract the Windows ZIP, then set your
registered worker and run the included launcher:

```bat
set Z0_ACCOUNT=z0wYourRegisteredWorkerId.my-rig
start-miner.cmd
```

The package includes the CUDA NVRTC runtime libraries. Windows mining requires
a compatible CUDA GPU and NVIDIA driver.

## HiveOS

Use the custom miner name `megaminer-z0`. Configure the flight sheet fields as
shown below, or import the [example flight sheet JSON](hive/megaminer-z0-flight-sheet.json).

![HiveOS flight sheet input example](docs/hiveos-flight-sheet-v3.0.1.svg)

The miner URL is:

```text
https://github.com/Megaminer2018/MeGaMiNeR-z0-Miner/releases/download/v3.0.1-beta/megaminer-z0-3.0.1_beta.tar.gz
```

The example uses `%WAL%.%WORKER_NAME%` as the wallet and worker template and
`--algorithm Z0` as the extra configuration argument. The wallet field accepts
a registered Z0 Worker ID or a full Z0 payout address. Alternatively, pass a
full address with `--z0-address` or store it persistently at
`/hive-config/z0-wallet.txt`.

To create the persistent wallet file on HiveOS:

```bash
printf '%s\n' 'z01YOUR_FULL_Z0_ADDRESS' | sudo tee /hive-config/z0-wallet.txt >/dev/null
```

The installer preserves this file during miner upgrades.

## Compatibility

MeGaMiNeR requires an NVIDIA GPU and compatible NVIDIA driver. Pool endpoint
discovery selects the QPoW endpoint. Do not use SHA256D or Scrypt endpoints for
QPoW mining.

- Version: 3.0.1 Beta
- Algorithm: QPoW
- Network: Z0

**MeGaMiNeR — Performance through precision.**
