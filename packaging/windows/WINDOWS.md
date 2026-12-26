# Windows x64 setup

1. Install a compatible NVIDIA display driver and confirm your card appears in `nvidia-smi -L`.
2. Download the ZIP and matching SHA-256 file. In PowerShell, run `Get-FileHash .\MeGaMiNeR-Z0-Miner-v4.0.1-windows-x64.zip -Algorithm SHA256` and compare the result with the checksum file.
3. Extract the entire ZIP into a new folder. Keep the two NVIDIA runtime DLLs alongside the executable.
4. Open Command Prompt in the extracted folder. Replace the example account with your registered Z0 Worker ID and rig name:

```bat
set "Z0_ACCOUNT=z0wYourRegisteredWorkerId.my-rig"
start-miner.cmd
```

Use `z0-miner.exe --help` to inspect options. Check the GPU rows and wait for a pool-accepted share. For independent pools, choose the URL, account format and password in the [pool setup table](../../docs/POOL_CONFIGURATION.md). For driver and sensor requirements, see [Drivers and runtime requirements](../../docs/NVIDIA_DRIVERS.md).

## Source and customization

[Windows build](https://github.com/Megaminer2018/MeGaMiNeR-z0-Miner/blob/v4.0.1/.github/workflows/release-candidate.yml) · [launcher](https://github.com/Megaminer2018/MeGaMiNeR-z0-Miner/blob/v4.0.1/packaging/windows/start-miner.cmd) · [Customization guide, upstream credits and dependencies](https://github.com/Megaminer2018/MeGaMiNeR-z0-Miner/blob/main/docs/SOURCES.md)
