# Windows x64 setup

1. Install a compatible NVIDIA display driver and confirm your card appears in `nvidia-smi -L`.
2. Download the ZIP and matching SHA-256 file. In PowerShell, run `Get-FileHash .\MeGaMiNeR-Z0-Miner-v4.0.0-windows-x64.zip -Algorithm SHA256` and compare the result with the checksum file.
3. Extract the entire ZIP into a new folder. Keep the two NVIDIA runtime DLLs alongside the executable.
4. Open Command Prompt in the extracted folder. Replace the example account with your registered Z0 Worker ID and rig name:

```bat
set "Z0_ACCOUNT=z0wYourRegisteredWorkerId.my-rig"
start-miner.cmd
```

Use `z0-miner.exe --help` to inspect options. Check the GPU rows and wait for a pool-accepted share. Live Windows GPU mining has not yet been verified for this version.

## Source and customization

[Windows build](https://github.com/Megaminer2018/MeGaMiNeR-z0-Miner/blob/ed974246123137f451c8b682e6832d4a3797eba8/.github/workflows/windows-400.yml) · [launcher](https://github.com/Megaminer2018/MeGaMiNeR-z0-Miner/blob/ed974246123137f451c8b682e6832d4a3797eba8/packaging/windows/start-miner.cmd) · [Customization guide, upstream credits and dependencies](https://github.com/Megaminer2018/MeGaMiNeR-z0-Miner/blob/main/docs/SOURCES.md)
