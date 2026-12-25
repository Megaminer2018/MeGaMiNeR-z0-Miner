# Configure Your Electricity Cost

This guide applies to MeGaMiNeR V4.0.0. For supported NVIDIA drivers, see
[NVIDIA driver requirements](NVIDIA_DRIVERS.md).

The miner uses your electricity rate to estimate GPU electricity cost. Enter the price in dollars per kilowatt-hour (USD/kWh). If your
provider charges 8 cents per kWh, enter `0.08`, not `8`.

| Electricity rate | Configuration value |
|---|---:|
| 5 cents/kWh | `0.05` |
| 6 cents/kWh | `0.06` |
| 7.5 cents/kWh | `0.075` |
| 8 cents/kWh | `0.08` |
| 10 cents/kWh | `0.10` |
| 12 cents/kWh | `0.12` |
| 15 cents/kWh | `0.15` |
| 20 cents/kWh | `0.20` |

## Setting details

- **Name:** `--electricity-cost` (or environment setting
  `Z0_ELECTRICITY_COST_PER_KWH`).
- **Purpose:** Sets the price used by the System Info (`I`) view's estimated
  electricity cost.
- **Default:** `$0.10/kWh` when neither setting is provided.
- **Supported values:** `$0` through `$1000` per kWh, inclusive. Zero is
  accepted.
- **Units:** Dollars per kilowatt-hour (USD/kWh).
- **Where it applies:** Linux/Windows CLI and HiveOS **Extra config arguments**.
  The environment setting remains supported for existing launch scripts.
- **Precedence:** Explicit `--electricity-cost` command-line input wins over
  `Z0_ELECTRICITY_COST_PER_KWH`, which wins over the default.
- **Invalid input:** Negative, non-numeric, NaN, infinite, and values over
  `$1000/kWh` are rejected before mining starts. Correct the value and restart.
- **Restart:** Start or restart the miner after changing the value. The running
  process reads it when it starts.
- **Calculation:** Uses the sum of GPU-reported power and miner uptime. It does
  not include the CPU, motherboard, fans, PSU losses or other system power.

## Linux: set the rate for one launch

1. Open a terminal in the folder where you extracted the Linux package.
2. Enter this command for 8 cents per kWh:

   ```bash
   export Z0_ELECTRICITY_COST_PER_KWH=0.08
   ```

3. Check the value:

   ```bash
   echo "$Z0_ELECTRICITY_COST_PER_KWH"
   ```

   The terminal should print `0.08`.

4. Start the miner from that same terminal with the supported rate argument:

   ```bash
   ./start-miner.sh --electricity-cost 0.08
   ```

This setting is temporary. It ends when you close the terminal or restart the
computer. In the miner, press `I` and check the rate shown in System Info.

## Linux: save the rate for future launches

The included `start-miner.sh` script passes environment settings to the miner.
To keep your rate when you launch with this script:

1. Open the extracted package folder in a terminal.
2. Open the startup script in a text editor:

   ```bash
   nano start-miner.sh
   ```

3. Add this line immediately before the final line that starts `exec`:

   ```bash
   export Z0_ELECTRICITY_COST_PER_KWH=0.08
   ```

4. Save with `Ctrl+O`, press `Enter`, then exit with `Ctrl+X`.
5. Run `./start-miner.sh`. Press `I` and check for `rate $0.08/kWh`.

To change the rate, edit the number on the `export` line, save, and restart the
miner. To restore the default, remove that line, save, and restart. If the
variable is set only in a terminal, enter `unset Z0_ELECTRICITY_COST_PER_KWH`
before starting the miner to use the default.

If you use the environment method above, the value lasts only for that
terminal. To save a rate in the included launcher, put this line before its
final `exec` line:

```bash
export Z0_ELECTRICITY_COST_PER_KWH=0.08
```

Save the script and restart the miner. To restore the default, remove the line
and restart. `--electricity-cost` can also be placed on the launcher's `exec`
line; remove that option to return to the environment setting or default.

For example, `8` means `$8.00/kWh`; use `0.08` for 8 cents. Invalid input is
reported as an error; the miner does not silently start with a different rate.

## HiveOS

In the HiveOS **Extra config arguments** field, enter:

```text
--algorithm Z0 --electricity-cost 0.08
```

The wallet template remains `%WAL%.%WORKER_NAME%`. Save and apply the flight
sheet, then restart the miner if needed. Press `I` and check for `rate
$0.08/kWh`. These flight-sheet arguments persist when the sheet is reapplied.
See the [step-by-step HiveOS guide](HIVEOS_CONFIGURATION.md) and example
[`hive/megaminer-z0-flight-sheet.json`](https://github.com/Megaminer2018/MeGaMiNeR-z0-Miner/blob/v4.0.0/hive/megaminer-z0-flight-sheet.json).

## Example estimate

A rig drawing 150 W continuously at `$0.08/kWh` has estimated electricity costs
of about:

- `$0.29` per day.
- `$8.64` per 30-day month.
- `$105.12` per year.

These are estimates based on the stated GPU power draw. They are not a full
electricity bill estimate because total system power and changing GPU loads are
not included.

## Other miner settings

Use these options when starting the Linux or Windows miner. For the exact
options supported by the executable you have installed, run `./z0-miner --help`
on Linux or `z0-miner.exe --help` on Windows. Restart the miner after changing
startup options. Confirm the active account, pool, engine and GPU rows in the
dashboard. HiveOS users must use only the settings accepted by the HiveOS
wrapper; it rejects arbitrary CLI arguments.

| Setting | Purpose and default | Supported values / exact input | Check or troubleshoot |
|---|---|---|---|
| `--account` | Registered worker identity; no default. | `<worker-id>.<rig>`; example `--account z0wYourWorkerId.my-rig`. | Check the worker name in the dashboard. If registration fails, verify the worker ID and rig characters. |
| `--address` / `Z0_ADDRESS` | Z0 payout address; no default. | Full mainnet address; example `--address z01YOUR_FULL_ADDRESS --rig my-rig`. `--account` and `--address` cannot be used together. | Check pool worker and payout registration. Correct an invalid or refused address. |
| `--rig` | Rig label for direct-address registration; default is the miner's built-in rig name. | Letters, numbers, `_` and `-`; example `--rig my-rig`. | Check the worker label shown in the dashboard and pool. |
| `--network` | Selects default network and pool; default `main`. | `main`, `test` or `dev`; example `--network main`. | Check the pool line. Use `main` for Z0 mainnet mining. |
| `--engine` | Selects the mining engine; default is automatic selection. | `auto`, `cuda`, `wgpu` or `cpu`; example `--engine cuda`. | Check Engine in System Info. If a GPU is missing, check `devices` and the NVIDIA driver. |
| `--devices` | Selects GPU indices; default is all discrete GPUs selected by the engine. | Comma-separated device indices from `z0-miner devices`; example `--devices 0,1`. | Run `z0-miner devices` and compare listed indices with dashboard GPU rows. |
| `--cpu-workers` | Adds CPU workers; default is none with a GPU engine and all logical cores with CPU-only mode. | Positive worker count; example `--cpu-workers 2`. | Check CPU load. Use a lower count or omit the option if CPU use is too high. |
| `--gpu-batch` | Sets nonces per GPU launch; default CUDA `8388608`, wgpu `4194304`. | Positive integer; example `--gpu-batch 8388608`. Alias: `--cuda-batch`. | Check stability and accepted shares. Restore the engine default if the GPU reports errors. |
| `--gpu-throttle-ms` | Pauses between GPU launches; default `0` ms. | Zero or a positive number of milliseconds; example `--gpu-throttle-ms 10`. | Check hashrate and desktop responsiveness. Remove the option to restore zero. |
| `--allow-integrated` | Allows integrated GPUs when a discrete GPU is present; default off. | Add `--allow-integrated` to enable. | Check the GPU rows and selected device indices. Remove the option to disable. |
| `--pool-site` / `--pool` | The v4.0.0 mainnet client requires the official Z0 site and QPoW endpoint. | Example website: `--pool-site https://pool.z0.network`; direct QUIC address: `--pool mine.z0.network:7777`. | Check Pool and connection status. Do not use SHA256D or Scrypt endpoints for QPoW. |
| `--pool-cert-sha256` / `--pool-cert-sha256-file` | Supplies the pool certificate fingerprint; default is discovered from the pool site. | A 64-character hex fingerprint or a file containing it. The options conflict. | Check pool connection errors and compare the fingerprint with the pool's published value. |
| `--token` / `Z0_POOL_TOKEN` / `--token-file` | Supplies a pool miner token when required; no default. | Use the pool-issued token or a file containing it. The direct and file options conflict. | Keep the token private. If authentication fails, obtain a current token from the pool. |
| `--reconnect-secs` | Wait between reconnect attempts; default `5` seconds. | Non-negative integer; `0` exits instead of reconnecting. | Check connection events. Restore `5` if automatic recovery is desired. |
| `--no-banner` | Hides the startup banner; default off. | Add `--no-banner`. | Restart and confirm the banner is absent. Remove the option to show it. |
| `--no-color` | Disables colored banner output; default off. | Add `--no-color`; `NO_COLOR` also disables color. | Restart and confirm plain output. Remove the option to restore automatic colors. |
| `--electricity-cost` / `Z0_ELECTRICITY_COST_PER_KWH` | Sets the electricity price used in the System Info estimate; default `$0.10/kWh`. | `0` through `1000` USD/kWh; example `--electricity-cost 0.08`. The CLI argument takes precedence over the environment setting. | Press `I` and confirm the active rate. Negative, invalid, non-finite or over-limit values stop startup with an error. |

To see the exact launch syntax for your package, use its `--help` command. Do
not add settings listed here to HiveOS Extra config arguments unless
`hive/h-config.sh` explicitly accepts them.

### Mining statistics and hardware details

The `S` view shows elapsed active user and developer mining time. The achieved
percentage is developer active milliseconds divided by total active milliseconds.
`cycle_ms` is the current position within the 30-minute fee cycle; `active_ms`
contains user and developer cumulative durations. `session_active_ms` is time
since this miner process started. Legacy cycle-only files keep the cycle but
cannot recover historical durations. The next developer countdown is measured
in active mining time. Reconnects and fee pool failures can delay the countdown.

Accepted target work uses the target belonging to each acknowledged share. The
local effective hashrate estimate divides the sum of inverse target probabilities
by active user mining time. It assumes uniformly distributed 512-bit QPoW outputs
and may differ from the pool's accounting. User and developer work are separate;
share count ratios do not measure the fee.

`Space` pauses the visible activity log while mining continues. `End` resumes
live activity. `C` cycles neon, black and white, then visible grayscale.
`MV` is measured GPU core voltage in millivolts. On Linux, the optional NVAPI
voltage rail query is read-only and has been tested on the development Ampere
GPUs. Other fields remain unavailable when their driver queries fail. `D` shows
static hardware specifications and measured clocks separately. HiveOS lock
values stay in their original units (e.g. LMEM 405 and NVIDIA memory 810 MHz).

The Linux optional NVAPI primary thermal-channel query exposes hotspot and
memory temperatures when the driver reports a mapped channel. The tested Ampere
GPUs returned a valid hotspot channel and no memory-temperature channel.
The memory-temperature display also uses NVIDIA's NVML field when available.

### OC columns when HiveOS settings are absent

LCC and LMC show verified HiveOS lock settings when present. Otherwise the
miner displays the measured graphics and memory clocks with an `A` suffix,
for example `2002A` or `7001A`. CCO and MCO use the configured offsets when
present, otherwise the NVIDIA driver offset reading, also marked `A` (for
example `0A`). An unsupported driver query remains N/A. The extended view
shows configured and measured clocks separately. All values are read-only.

GPU worker recovery is automatic. A returned device error has a bounded retry budget. Keep the normal HiveOS file descriptor limit for this release.

## Source and customization

[Command-line options](https://github.com/Megaminer2018/MeGaMiNeR-z0-Miner/blob/ed974246123137f451c8b682e6832d4a3797eba8/src/miner/cli.rs) · [fee schedule](https://github.com/Megaminer2018/MeGaMiNeR-z0-Miner/blob/ed974246123137f451c8b682e6832d4a3797eba8/src/miner/fee.rs) · [Customization guide, upstream credits and dependencies](https://github.com/Megaminer2018/MeGaMiNeR-z0-Miner/blob/main/docs/SOURCES.md)
