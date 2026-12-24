# MeGaMiNeR Z0 Miner 3.1.7

Mine Z0 with NVIDIA CUDA and follow each GPU from its first job to its accepted shares. The Rust terminal dashboard puts pool acknowledgments, clocks, power and temperature beside each device’s hashrate. GPU settings are read-only.

## Quick start

1. Choose the Windows x64 ZIP, HiveOS custom miner or Linux x86-64 archive from the [release page](https://github.com/Megaminer2018/MeGaMiNeR-z0-Miner/releases). Download the matching SHA-256 file and verify the archive before extracting it.
2. On Windows, extract the complete [Windows ZIP](https://github.com/Megaminer2018/MeGaMiNeR-z0-Miner/releases/download/v3.1.7/MeGaMiNeR-Z0-Miner-v3.1.7-windows-x64.zip) and follow the [Windows setup guide](packaging/windows/WINDOWS.md). On HiveOS, use the [illustrated flight sheet guide](docs/HIVEOS_CONFIGURATION.md). On Linux, open the extracted directory and run the following, replacing the example with your registered Z0 Worker ID and rig name.

   ```sh
   Z0_ACCOUNT='z0wYourRegisteredWorkerId.my-rig' ./start-miner.sh
   ```

3. Check that each GPU has its own row, the pool is online and accepted shares increase. Press S for statistics or D for extended GPU information.

![HiveOS Custom configuration window showing the miner name, wallet template, pool URL and extra arguments](docs/hiveos-flight-sheet.png)

The screenshot shows an older, truncated installation URL. For **Installation URL**, copy the complete v3.1.7 address below:

```text
https://github.com/Megaminer2018/MeGaMiNeR-z0-Miner/releases/download/v3.1.7/megaminer-z0-3.1.7.tar.gz
```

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
