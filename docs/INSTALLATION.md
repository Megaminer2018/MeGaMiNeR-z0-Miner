# Installation

## Before installation

1. Confirm that the computer has a supported NVIDIA GPU and driver. Follow
   [NVIDIA driver requirements](NVIDIA_DRIVERS.md).
2. Download the package for the correct platform from the V3.1.7 release.
3. Verify its SHA-256 checksum before extraction.

## Linux x86-64

1. Download `MeGaMiNeR-Z0-Miner-v3.1.7-linux-x86_64.tar.gz` and its `.sha256`
   file into the same folder.
2. Verify the archive:

   ```bash
   sha256sum -c MeGaMiNeR-Z0-Miner-v3.1.7-linux-x86_64.tar.gz.sha256
   ```

3. Extract it, enter the extracted directory, then set your registered Z0
   Worker ID and optional worker name:

   ```bash
   tar -xzf MeGaMiNeR-Z0-Miner-v3.1.7-linux-x86_64.tar.gz
   cd MeGaMiNeR-Z0-Miner-v3.1.7-linux-x86_64
   export Z0_ACCOUNT='z0wYourRegisteredWorkerId.my-rig'
   ./start-miner.sh
   ```

4. Press `I` for System Info and `Esc` to return to the dashboard. Press `C`
   to cycle themes. The selected theme is saved for the next run.

## HiveOS

1. Open the farm's **Flight Sheets** page and create or edit your Z0 flight
   sheet.
2. Select **Custom miner** and enter `megaminer-z0` as the miner name.
3. Set the installation URL and wallet template as shown in the
   [HiveOS configuration guide](HIVEOS_CONFIGURATION.md).
4. Save and apply the flight sheet. HiveOS installs the package and starts the
   miner.

## Upgrade or roll back

Keep the previous archive, checksum and startup settings. On Linux extract each version into its own folder. Quit the miner with Q and confirm before starting the other version. On HiveOS save a copy of the working flight sheet. See the HiveOS guide for checkpoint migration before switching its installation URL. Check the version at startup and wait for an accepted share.
