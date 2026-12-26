# Drivers and runtime requirements

The release packages contain the compiled CUDA miner, its pool protocol code, NVIDIA NVRTC 13.5.79 and the matching compiler built-ins. Extract the whole archive. Installing Rust, Git, a separate Stratum client or the full CUDA Toolkit is unnecessary for mining.

| Platform or task | What the host provides |
| --- | --- |
| Linux x86-64 and HiveOS | An NVIDIA GPU with a compatible kernel driver and matching user-space CUDA driver (`libcuda.so.1`). The Linux binary targets GLIBC 2.35 or newer and uses `libgcc_s.so.1`. Keep the archive’s `lib/` directory with the executable. |
| GPU monitoring on Linux | The NVIDIA driver utilities provide `nvidia-smi` and NVML (`libnvidia-ml.so.1`). GNU `timeout` is used for bounded sensor queries. Voltage and extra temperatures depend on driver and card support. Optional sources include `libnvidia-api.so.1` and `nvidia-settings` with access to an X display. Missing sensor readings appear as N/A. |
| Linux standalone launcher and extraction | Bash, GNU coreutils (including `sha256sum`), tar and gzip. The launcher sets the runtime library path for you. |
| HiveOS integration | Bash, coreutils, `awk`, `flock` (util-linux), `jq` for statistics and `curl` with CA certificates for official-pool registration. Standard HiveOS images normally supply these tools. |
| Windows x64 | A compatible NVIDIA display driver and the runtime DLLs from the ZIP alongside `z0-miner.exe`. PowerShell provides `Get-FileHash` for verifying the download. |

Linux driver **620.73.04** is the reference for the bundled runtime. A universal minimum driver version has not been established. On Windows, select the driver offered for your card and Windows version. The CUDA version printed by `nvidia-smi` describes driver capability.

## Check a Linux or HiveOS rig

```sh
uname -m
getconf GNU_LIBC_VERSION
nvidia-smi --query-gpu=name,driver_version --format=csv
command -v bash sha256sum tar gzip timeout
```

Look for `x86_64`, GLIBC 2.35 or later and a row for every intended GPU. On HiveOS also run `command -v awk flock jq curl`. On standalone Ubuntu, missing archive utilities can be installed with `sudo apt install bash coreutils tar gzip`. Use your operating system’s package manager for host libraries.

On Ubuntu, select the distribution’s recommended NVIDIA driver for your GPU in **Additional Drivers** or follow [Ubuntu’s NVIDIA installation guide](https://documentation.ubuntu.com/server/how-to/graphics/install-nvidia-drivers/). On HiveOS, use the driver installer supplied with your image. Record the working driver before upgrading and use the same installer to return to that version if necessary.

After a driver change, repeat the GPU query. In the extracted Linux folder, run `LD_LIBRARY_PATH=./lib ./z0-miner selftest`. On Windows, run `.\z0-miner.exe selftest`. Then connect to your chosen pool and look for an accepted user share. Keep your distribution’s own GLIBC installed.

## Source and customization

[NVIDIA telemetry](https://github.com/Megaminer2018/MeGaMiNeR-z0-Miner/blob/v4.0.1/src/miner/nvidia_read.rs) · [CUDA runtime integration](https://github.com/Megaminer2018/MeGaMiNeR-z0-Miner/blob/v4.0.1/quantus/crates/engine-cuda/src/lib.rs) · [Customization guide, upstream credits and dependencies](https://github.com/Megaminer2018/MeGaMiNeR-z0-Miner/blob/main/docs/SOURCES.md)
