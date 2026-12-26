# Changelog

## 4.0.1

- Choose a Z0 QPoW pool in the flight sheet or command line. HTTPS discovery connects to the selected operator’s QUIC lane. Stratum endpoints accept the pool’s account, worker name and mining password.
- Connect to Rabid Pool with its issued worker ID or HimPool with its short Z0 address. The miner handles HimPool’s initial and replacement jobs.
- Download the compiled miner for Windows, Linux or HiveOS with its CUDA runtime compiler included. Matching source, per-file SHA-256 checksums and a release manifest are available for independent verification.

## 4.0.0

[Source and upstream credits](https://github.com/Megaminer2018/MeGaMiNeR-z0-Miner/blob/main/docs/SOURCES.md) · [Changes since 3.2.0](https://github.com/Megaminer2018/MeGaMiNeR-z0-Miner/compare/v3.2.0...v4.0.0)

- Workers continue an existing search when the pool repeats the same active job. Replacement jobs still trigger a switch.
- Run the new `selftest` command to compare every visible CUDA GPU with CPU reference results before mining.

# Changes in 3.2.0

- The neon Z0 splash stays visible for 30 seconds in HiveOS Screen while the miner connects and starts work. Press a key to open the dashboard early.
- GPU workers recover independently after device errors. The dashboard reports degraded operation when a worker stops completing searches.
- NVIDIA telemetry reuses its monitoring handle across samples. The developer fee remains 2% of active mining time.
- Linux x86-64 and HiveOS packages target GLIBC 2.35 and newer.

# Changes in 3.1.11

- The neon startup splash uses bright cyan, blue, magenta, yellow and green in standard HiveOS Screen sessions.

# Changes in 3.1.10

- The startup banner stays on screen for 30 seconds while mining starts. Press a key to open the dashboard early, or use `--no-banner`.

# Changes in 3.1.9

- The startup logo uses the active terminal width, including resized HiveOS Screen sessions.
- Includes the telemetry, GPU worker recovery and active-time corrections below.

# Changes in 3.1.8

- Reuse the NVIDIA management library across telemetry samples.
- Supervise GPU workers separately and report degraded operation.
- Meter user and developer active time using completed searches.

# Changes in 3.1.7

- The Devices table shows configured clock locks and offsets first. When settings are missing, an A suffix identifies a reading from the NVIDIA driver.
- Extended GPU Info separates configured and measured clocks. Voltage and hotspot temperature appear when the driver provides a reading for that device.
- The statistics view separates user and developer active time and acknowledged work. The activity log can pause independently while mining continues.
- HiveOS stores theme and fee checkpoints under the miner log directory. The upgrade guide covers migration from older installations.
