# Installation

## Before installation

1. Confirm that the computer has a supported NVIDIA GPU and driver. Follow
   [NVIDIA driver requirements](NVIDIA_DRIVERS.md).
2. Download the package for the correct platform from the V4.0.1 release.
3. Verify its SHA-256 checksum before extraction.

Choose the wallet format, pool URL, port and password from the [pool setup table](POOL_CONFIGURATION.md). Each platform package includes the mining program and NVIDIA runtime compiler. The separate source archive is for readers who want to inspect or build the program.

## Linux x86-64

1. Download `MeGaMiNeR-Z0-Miner-v4.0.1-linux-x86_64.tar.gz` and its `.sha256`
   file into the same folder.
2. Verify the archive:

   ```bash
   sha256sum -c MeGaMiNeR-Z0-Miner-v4.0.1-linux-x86_64.tar.gz.sha256
   ```

3. Extract it, enter the extracted directory, then set your registered Z0
   Worker ID and optional worker name:

   ```bash
   tar -xzf MeGaMiNeR-Z0-Miner-v4.0.1-linux-x86_64.tar.gz
   cd MeGaMiNeR-Z0-Miner-v4.0.1-linux-x86_64
   export Z0_ACCOUNT='z0wYourRegisteredWorkerId.my-rig'
   ./start-miner.sh
   ```

4. Press `I` for System Info and `Esc` to return to the dashboard. Press `C`
   to cycle themes. The selected theme is saved for the next run.

For another pool, use the [standalone connection examples](POOL_CONFIGURATION.md). The official and independent pools may issue different account IDs.

## Windows x64

Open the [Windows setup guide](../packaging/windows/WINDOWS.md) for ZIP verification, driver setup and pool login.

## HiveOS

1. Open your farm in HiveOS and select **Flight Sheets**. Create or edit the Z0 flight sheet.
2. Select **Custom miner**, then **Setup Miner Config**. Use the field guide below.

![HiveOS Custom configuration window showing the miner name, wallet template, pool URL and extra arguments](hiveos-flight-sheet.png)

The screenshot shows an older, truncated installation URL. Copy **Installation URL** from the table below.

| Field | Enter |
|---|---|
| Custom miner name | `megaminer-z0` |
| Installation URL | `https://github.com/Megaminer2018/MeGaMiNeR-z0-Miner/releases/download/v4.0.1/megaminer-z0-4.0.1.tar.gz` |
| Hash algorithm | Leave unselected |
| Wallet and worker template | `%WAL%.%WORKER_NAME%` |
| Pool URL | `https://pool.z0.network` |
| Pass | Leave blank |
| Extra config arguments | `--algorithm Z0` |

3. Save the miner configuration and the flight sheet, then apply the sheet to your rig. Open the mining screen and check the version, pool connection and first accepted share.

For a first install, upgrade, or rollback, see [wallet setup and state migration](HIVEOS_CONFIGURATION.md).

## Upgrade or roll back

Keep the previous archive, checksum and startup settings. On Linux extract each version into its own folder. Quit the miner with Q and confirm before starting the other version. On HiveOS save a copy of the working flight sheet. See the HiveOS guide for checkpoint migration before switching its installation URL. Check the version at startup and wait for an accepted share.

## Monitoring GPU health

A pool connection can remain online while a GPU has stopped completing searches. **ONLINE / DEGRADED** means at least one worker needs attention. Check the miner log for the affected device. Healthy GPUs can continue submitting shares. The miner retries a returned GPU error after one, two and four seconds. If every worker fails or stalls, the miner exits so the supervisor can restart it. The fee clock counts completed search intervals and counts overlapping GPUs once.

### Linux C library

The Linux x86-64 package targets GLIBC 2.35 and newer. To check your installation, run `getconf GNU_LIBC_VERSION`. Keep the distribution's own C library installed. Use the package for your platform and keep the bundled CUDA runtime libraries alongside the miner.

## Source and customization

[Linux build](https://github.com/Megaminer2018/MeGaMiNeR-z0-Miner/blob/v4.0.1/scripts/build-linux-release.sh) · [package contents](https://github.com/Megaminer2018/MeGaMiNeR-z0-Miner/blob/v4.0.1/scripts/package-linux-release.sh) · [Customization guide, upstream credits and dependencies](https://github.com/Megaminer2018/MeGaMiNeR-z0-Miner/blob/main/docs/SOURCES.md)
