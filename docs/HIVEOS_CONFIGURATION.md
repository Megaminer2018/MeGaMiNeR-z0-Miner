# HiveOS configuration

The table below configures the official Z0 pool. For other operators, use the [pool-specific wallet, URL and password settings](POOL_CONFIGURATION.md).

The archive includes its HiveOS scripts, engine and runtime libraries. Check [host drivers and command-line tools](NVIDIA_DRIVERS.md) if GPU detection, wallet registration or statistics are missing.

## Enter the flight sheet values

1. Sign in to HiveOS and select your farm.
2. Open **Flight Sheets** and create or edit the Z0 flight sheet.
3. Select **Setup Miner Config** for the Custom miner.
4. Enter these values:

| HiveOS field | Value |
|---|---|
| Miner | Custom |
| Custom miner name | `megaminer-z0` |
| Installation URL | `https://github.com/Megaminer2018/MeGaMiNeR-z0-Miner/releases/download/v4.0.1/megaminer-z0-4.0.1.tar.gz` |
| Hash algorithm | Leave unselected |
| Wallet | Your registered Z0 Worker ID or configured Z0 wallet |
| Wallet and worker template | `%WAL%.%WORKER_NAME%` |
| Pool URL | `https://pool.z0.network` |
| Pass | Leave blank |
| Extra config arguments | `--algorithm Z0` |

![HiveOS Custom configuration window showing the miner name, wallet template, pool URL and extra arguments](hiveos-flight-sheet.png)

The screenshot shows an older, truncated installation URL. Use the complete **Installation URL** in the table above.

5. Save the miner configuration and flight sheet.
6. Apply the flight sheet to the rig. HiveOS starts the miner.
7. Confirm that the dashboard shows the expected worker, pool connection,
   hashrate, and share totals.

To set an electricity rate other than the default `$0.10/kWh`, use the extra
arguments `--algorithm Z0 --electricity-cost 0.08`, replacing `0.08` with your
rate in dollars per kWh. For example, eight cents is `0.08`, not `8`. Save and
apply the flight sheet again. The dashboard's System Info (`I`) view shows the
active rate. The setting estimates GPU electricity cost, not whole-rig power.

## Wallet setup

Use a registered Z0 Worker ID in the wallet field when available. A full Z0
address is also supported by the wallet configuration. The persistent wallet
file `/hive-config/z0-wallet.txt` is preserved during miner upgrades.

## Check the package checksum

On the HiveOS shell, download the `.sha256` file beside the archive and verify
it before installation:

```bash
sha256sum -c megaminer-z0-4.0.1.tar.gz.sha256
```

The checksum file must be downloaded from the same V4.0.1 GitHub release as
the archive.

## Clock and power information

HiveOS writes the configured lock values as `LCLOCK` and `LMEM` in
`/hive-config/nvidia-oc.conf`. The miner displays these as `LCC` and `LMC`.
`CLOCK` and `MEM` are displayed separately as `CCO` and `MCO`. When a configured clock or offset is missing, an A suffix marks the actual NVIDIA clock or driver-reported offset. Extended GPU Info shows configured and measured values separately. A configured memory value of 405 can correspond to a measured 810 MHz.

PL shows a configured limit with C or the effective driver limit with E. MV shows measured core voltage in millivolts when the driver exposes it. A missing measurement appears as N/A.

## Troubleshooting

- If the miner screen exits immediately, check the HiveOS miner log for the
  install directory and manifest errors. The archive root and custom miner
  name must both be `megaminer-z0`.
- If the pool is offline, check internet access and the selected Z0 pool URL.
- If voltage is `N/A`, the current driver or X server may not expose the
  NVIDIA voltage attribute. The miner leaves unavailable values unset.
- If a driver update causes a problem, follow the rollback steps in
  [NVIDIA driver requirements](NVIDIA_DRIVERS.md).

### Keep your theme and developer time when upgrading to 4.0.1

HiveOS removes the previous custom miner directory when it installs a different
archive or when you force installation. This package stores theme and fee checkpoints
inside the miner's own log directory under `state/`, outside that removed tree.
The older miner stored them inside its installation directory or user home.
Before replacing V3.1.5, stop only MeGaMiNeR through HiveOS and copy its existing
state into the new location (run in Hive Shell as the miner's user, or as root
and set ownership to the miner's existing account). Keep the originals until
successful installation.

```bash
cd /hive/miners/custom/megaminer-z0
state=/var/log/miner/megaminer-z0/state
mkdir -p "$state/config/megaminer" "$state/data/megaminer-z0"
if [ -f .config/megaminer/z0-color.txt ]; then
  cp -n .config/megaminer/z0-color.txt "$state/config/megaminer/"
fi
for f in .local/state/megaminer-z0/*.clock; do
  [ -f "$f" ] && cp -n "$f" "$state/data/megaminer-z0/"
done
```

If the old miner uses user-home state, copy its existing `z0-color.txt` and
matching `.clock` file from the miner's home instead, only if no newer
checkpoint exists. The legacy checkpoint contains cycle position only. The
cumulative user/developer durations begin with V3.1.6 and the display labels
this partial history. Subsequent checkpoints store both durations and position.
Use the installed miner account's normal permissions. The log directory must
survive reboot and reinstall for persistence; HiveOS RAM logging or external
log deletion can remove the state. Verify persistence before production use.

After installation, verify the executable and wrapper match the downloaded release:

```bash
cd /hive/miners/custom/megaminer-z0
sha256sum -c z0-miner.sha256
sha256sum -c hive-scripts.sha256
```

The HiveOS installer can rewrite legacy paths in integration scripts; compare
any modified script with the archive before accepting the installation.

If HiveOS shows the miner as online while a GPU is idle, check the dashboard worker status and device log.

## Source and customization

[Flight sheet handling](https://github.com/Megaminer2018/MeGaMiNeR-z0-Miner/blob/v4.0.1/hive/h-config.sh) · [worker registration](https://github.com/Megaminer2018/MeGaMiNeR-z0-Miner/blob/v4.0.1/hive/h-run.sh) · [Customization guide, upstream credits and dependencies](https://github.com/Megaminer2018/MeGaMiNeR-z0-Miner/blob/main/docs/SOURCES.md)
