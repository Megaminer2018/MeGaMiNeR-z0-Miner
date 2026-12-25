# NVIDIA drivers for 4.0.1

The V4.0.0 Linux binary ran on two Ampere RTX 3060 Laptop GPUs using NVIDIA driver 620.73.04 and bundled NVRTC 13.5.79. Use this driver and runtime as the reference configuration for V4.0.1 testing. Its minimum supported driver is pending validation. Older driver compatibility and Windows hardware operation remain unverified.

1. Open a terminal and run `nvidia-smi -L`. Confirm each intended GPU appears.
2. Run `nvidia-smi` and record the driver version. The CUDA version shown here describes driver capability. The archive supplies its own NVRTC runtime.
3. If an update is necessary, record the current driver and save the working system configuration. Use your distribution or HiveOS driver installer and select a version it supports for your GPU.
4. After the update, repeat both checks, start the miner and confirm an accepted share. To roll back, use the same installer to select the saved working driver.

Sensor support varies by GPU, firmware and driver. Keep system libraries and the archive's lib directory separate.

## Source and customization

[NVIDIA telemetry](https://github.com/Megaminer2018/MeGaMiNeR-z0-Miner/blob/964998a5a8ca43c93e862dcd6e85659815800c5e/src/miner/nvidia_read.rs) · [CUDA runtime integration](https://github.com/Megaminer2018/MeGaMiNeR-z0-Miner/blob/964998a5a8ca43c93e862dcd6e85659815800c5e/quantus/crates/engine-cuda/src/lib.rs) · [Customization guide, upstream credits and dependencies](https://github.com/Megaminer2018/MeGaMiNeR-z0-Miner/blob/main/docs/SOURCES.md)
