# MeGaMiNeR Z0 Miner 4.0.1

Mine Z0 with NVIDIA CUDA and follow each GPU from its first job to its accepted shares. The Rust terminal dashboard puts pool acknowledgments, clocks, power and temperature beside each device’s hashrate. GPU settings are read-only.

**Choose your Z0 pool.** Connect to Official Z0, miners.science, AriaPool, InnovPool, Rabid Pool or HimPool using the [pool setup table](docs/POOL_CONFIGURATION.md). The miner includes QUIC and Stratum networking, the CUDA engine and NVIDIA runtime compiler. Install the appropriate NVIDIA driver on the host, then extract the package for your platform. [Drivers and Linux prerequisites](docs/NVIDIA_DRIVERS.md)

## Source and customization

MeGaMiNeR extends [Z0 Network’s Rust miner](https://github.com/z0-Network/z0-Miner) and [Quantus Network’s mining engines](https://github.com/Quantus-Network/quantus-miner). Version 4.0.1 retains the upstream CUDA kernel and proof-of-work core. MeGaMiNeR changes the Rust worker logic and adds a dashboard, GPU health monitoring, fee tracking and HiveOS integration.

[Find the code to customize](https://github.com/Megaminer2018/MeGaMiNeR-z0-Miner/blob/main/docs/SOURCES.md) · [Browse dependency sources](https://github.com/Megaminer2018/MeGaMiNeR-z0-Miner/blob/main/docs/DEPENDENCIES.md) · [View the V4.0.0 baseline](https://github.com/Megaminer2018/MeGaMiNeR-z0-Miner/tree/ed974246123137f451c8b682e6832d4a3797eba8) · [Read the attribution notice](https://github.com/Megaminer2018/MeGaMiNeR-z0-Miner/blob/ed974246123137f451c8b682e6832d4a3797eba8/NOTICE)

## What changes in V4

If the pool repeats the same active job, the CUDA workers keep their place. They can switch when the pool sends replacement work. You can also check every visible GPU against the miner’s CPU reference before connecting to a pool. From the extracted Linux directory run `LD_LIBRARY_PATH=./lib ./z0-miner selftest`. On Windows run `.\z0-miner.exe selftest` from the extracted folder. Each passing device prints its PCI address and the number of reference vectors checked.

### Fewer interruptions and clearer measurements

An exact repeat of the active job now causes **zero search restarts**, down from one per repeat. The GPU continues the work it already has. A new target or replacement job still takes effect. How often a pool repeats jobs determines how often this saves a restart.

Use the one-hour or six-hour hashrate to check sustained throughput. Compare pool-accepted user work over the same elapsed time and share difficulty when tuning a rig. The Devices panel pairs each GPU’s local MH/s with its power and temperature so you can see which card contributes work efficiently. MH/s/W uses GPU board power. A plug-in meter measures power for the whole rig.

Choose your operator from the [pool setup guide](docs/POOL_CONFIGURATION.md). It lists the recommended main connection, wallet format and HiveOS fields for each pool.

## Installation

1. Choose the Windows x64 ZIP, HiveOS custom miner or Linux x86-64 archive from the [release page](https://github.com/Megaminer2018/MeGaMiNeR-z0-Miner/releases). Download the matching SHA-256 file and verify the archive before extracting it.
2. On Windows, extract the complete [Windows ZIP](https://github.com/Megaminer2018/MeGaMiNeR-z0-Miner/releases/download/v4.0.1/MeGaMiNeR-Z0-Miner-v4.0.1-windows-x64.zip) and follow the [Windows setup guide](packaging/windows/WINDOWS.md). On HiveOS, use the [illustrated flight sheet guide](docs/HIVEOS_CONFIGURATION.md). On Linux, open the extracted directory and run the following, replacing the example with your registered Z0 Worker ID and rig name.

   ```sh
   Z0_ACCOUNT='z0wYourRegisteredWorkerId.my-rig' ./start-miner.sh
   ```

3. Check that each GPU has its own row, the pool is online and accepted shares increase. Press S for statistics or D for extended GPU information.

![HiveOS Custom configuration window showing the miner name, wallet template, pool URL and extra arguments](docs/hiveos-flight-sheet.png)

The screenshot shows an older, truncated installation URL. Use the complete versioned address below for **Installation URL**:

```text
https://github.com/Megaminer2018/MeGaMiNeR-z0-Miner/releases/download/v4.0.1/megaminer-z0-4.0.1.tar.gz
```

The neon startup banner adapts to the terminal’s color palette and stays visible for 30 seconds while the miner connects and starts work. Press a key to open the dashboard early. Use `--no-banner` to go straight to the dashboard.

## Reading the dashboard

| Control | Action |
|---|---|
| S / P / L | Statistics, pool or activity log |
| D / left or right arrow | Inspect a GPU or switch devices |
| G / I / E | Graphs, system information or diagnostic export |
| C / H | Cycle neon, black and white, and grayscale, or open help |
| Space / End | Pause activity scrolling or return to live events. Mining continues. |
| R / Q | Restart or quit after confirmation |

MH/s measures local work rate. MH/s/W divides that rate by GPU-reported watts. Compare accepted work over similar periods and pool difficulty when assessing efficiency. Use a wall meter for whole-system energy. Set your electricity rate with `--electricity-cost 0.08` for eight cents per kWh. The default is $0.10/kWh.

The fixed developer fee uses 2% of active mining time. Statistics show user and developer durations and shares separately. Shares have varying difficulty, so their count ratio will vary. Unavailable sensors display N/A. HiveOS may display zero for an unavailable fan reading.

Read the [installation and rollback guide](docs/INSTALLATION.md), [configuration reference](docs/CONFIGURATION.md), and [driver guide](docs/NVIDIA_DRIVERS.md). The packages include the upstream licenses and attribution in LICENSE, LICENSE.upstream, NOTICE, quantus/LICENSE and docs/LICENSE.LACT.

## Monitoring GPU health

A pool connection can remain online while a GPU has stopped completing searches. **ONLINE / DEGRADED** means at least one worker needs attention. Check the miner log for the affected device. Healthy GPUs can continue submitting shares. The miner retries a returned GPU error after one, two and four seconds. If every worker fails or stalls, the miner exits so the supervisor can restart it. The fee clock counts completed search intervals and counts overlapping GPUs once.
