# MeGaMiNeR Z0 Miner

## V3.0.1 Beta

**Rust-powered. NVIDIA CUDA accelerated. Built for reliable QPoW mining.**

MeGaMiNeR is a compact GPU miner for the Z0 Network. It combines the upstream
QPoW engine with a Rust terminal dashboard, per-GPU share accounting and live
telemetry for hashrate, power, temperature and clocks.

## Platform packages

| Platform | Package | Verification |
|---|---|---|
| Windows 10/11 x64 | `MeGaMiNeR-Z0-Miner-v3.0.1-beta-windows-x64.zip` | Windows CUDA build, non-GPU tests and package passed CI. Live GPU mining remains unverified. |
| Linux x86-64 | `MeGaMiNeR-Z0-Miner-v3.0.1-beta-linux-x86_64.tar.gz` | Rust 1.99.0 CUDA package build passed in CI. |
| HiveOS x86-64 | `megaminer-z0-3.0.1_beta.tar.gz` | CI package and HiveOS naming checks passed; public test asset is available below. |

The Linux archive is marked `linux-x86_64`. The HiveOS archive keeps the
HiveOS-required `<custom miner>-<version>.tar.gz` form, so it is named
`megaminer-z0-3.0.1_beta.tar.gz`. The public test-only prerelease is
[v3.0.1-beta-hiveos-test](https://github.com/Megaminer2018/MeGaMiNeR-z0-Miner/releases/tag/v3.0.1-beta-hiveos-test).
The production Beta release is [v3.0.1-beta](https://github.com/Megaminer2018/MeGaMiNeR-z0-Miner/releases/tag/v3.0.1-beta).

## Features

- CUDA multi-GPU QPoW mining with automatic pool reconnects.
- A compact terminal dashboard with live mining events.
- Separate accepted, rejected and stale share counters, including per-GPU attribution.
- Per-GPU hashrate, power, efficiency, temperature, clocks and VRAM statistics.
- Transparent 2% developer mining-time fee on mainnet.
- HiveOS custom miner wrapper, registered worker-ID support and persistent wallet file support.
- Rust 1.99.0 release build with upstream license and attribution files retained.

Fan sensors that return no value are reported as `0%` in the miner and HiveOS
statistics.

## Linux installation

Extract the Linux archive and set the registered Z0 worker ID and rig name:

```bash
export Z0_ACCOUNT='z0wYourRegisteredWorkerId.my-rig'
./start-miner.sh
```

The script invokes the supported CLI as:

```bash
./z0-miner --engine cuda --network main --account "$Z0_ACCOUNT"
```

For direct payout-address configuration, use the supported CLI flags:

```bash
./z0-miner --engine cuda --network main --address 'z01YOUR_FULL_ADDRESS' --rig my-rig
```

List the complete options with `./z0-miner --help`. The miner uses the official
pool's validated QPoW endpoint discovery; do not substitute a SHA256D or
Scrypt endpoint.

## Windows installation

1. Install a supported NVIDIA display driver. The ZIP includes the NVRTC
   runtime libraries used by the miner; the driver library is provided by the
   NVIDIA driver installation.
2. Extract the Windows x64 ZIP.
3. Set a registered worker and run the included launcher:

```bat
set Z0_ACCOUNT=z0wYourRegisteredWorkerId.my-rig
start-miner.cmd
```

The launcher runs `z0-miner.exe --engine cuda --network main --account
"%Z0_ACCOUNT%"`. Windows compilation is verified separately from live Windows
GPU mining; no Windows GPU runtime result is claimed in this beta.

## HiveOS installation

Use the custom miner `megaminer-z0`. The importable example is
[`hive/megaminer-z0-flight-sheet.json`](hive/megaminer-z0-flight-sheet.json).
The graphical field guide below shows the same values as the JSON example:

![HiveOS flight sheet input example](docs/hiveos-flight-sheet-v3.0.1.svg)

The HiveOS installer parses the final hyphen-delimited filename component as
the version and requires the extracted top directory to match the custom miner
name. V3.0.1 therefore uses `megaminer-z0-3.0.1_beta.tar.gz`, containing the
single `megaminer-z0/` directory. The flight sheet miner URL is:

```text
https://github.com/Megaminer2018/MeGaMiNeR-z0-Miner/releases/download/v3.0.1-beta/megaminer-z0-3.0.1_beta.tar.gz
```

The example uses the HiveOS template `%WAL%.%WORKER_NAME%` and extra
configuration `--algorithm Z0`. The wrapper accepts a registered Z0 Worker ID
in the wallet field, a full address, `--z0-address z01...`, or the persistent
`/hive-config/z0-wallet.txt` file. It validates the payout destination through
the official Z0 pool before mining and preserves the wallet file during an
upgrade.

To configure the persistent wallet on HiveOS:

```bash
printf '%s\n' 'z01YOUR_FULL_Z0_ADDRESS' | sudo tee /hive-config/z0-wallet.txt >/dev/null
```

## Clock profile and measured results

The following is a **measured DEV02 smoke-test configuration**, not a universal
recommendation: two RTX 3060 Laptop GPUs, locked core 1800 MHz and memory
810 MHz. During a 299-second run the final sample showed 158.54 and
150.16 MH/s, 46.56 and 46.79 W, and 62.00 and 80.28 C. Combined sample values
were about 308.70 MH/s, 93.35 W and 3.31 MH/s/W. The run accepted 66 shares,
rejected none, recorded no stale or unattributed shares, and reported fan
values `[0,0]`. These short-run values do not predict other GPUs or longer-term
results.

Other suggested overclock or power-limit profiles are **untested** and are not
included as product defaults. The miner does not change GPU clocks, voltage or
power limits.

## Troubleshooting

- **No NVIDIA GPU found:** confirm that the vendor driver is installed and the
  device appears in `nvidia-smi`.
- **CUDA runtime library missing:** install the NVIDIA CUDA runtime/NVRTC
  libraries for the toolkit version used by the build.
- **Pool connection fails:** check the network connection and registered Z0
  worker ID or full payout address.
- **Shares rejected:** verify GPU stability and pool configuration.

## Release details

- Version: `3.0.1-beta`
- Algorithm: QPoW
- Network: Z0
- Windows live GPU mining: unverified
- Release publication: gated on Linux/HiveOS and Windows CI plus verification
  of all three package checksums

**MeGaMiNeR — Performance through precision.**
