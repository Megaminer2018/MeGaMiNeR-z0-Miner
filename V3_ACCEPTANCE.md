# MeGaMiNeR 3.0.0 Beta acceptance

## Build and package gates

- [x] Rust 1.99.0 release binary reports `z0-miner 3.0.0-beta`.
- [x] Linux x86-64 CUDA build and non-GPU workspace tests pass on DEV02.
- [ ] Windows MSVC x64 CUDA-feature build and non-GPU tests pass on Windows runner.
- [x] Linux package includes startup script, README, licenses and NVRTC runtime.
- [x] HiveOS package passes `hive/test.sh` and `hive/test-stats.sh`.
- [ ] Windows ZIP includes the executable, startup script, README, licenses and NVRTC DLLs.
- [x] SHA-256 sidecars verify for Linux and HiveOS archives.
- [x] V1.0.1 rollback package and prior V2 archives retain their pre-release SHA-256 values.

## Runtime evidence

- [x] DEV02 RTX 3060 Laptop GPUs support and read back locked 1800/810 MHz.
- [x] Fan-corrected Linux binary completed a 299-second smoke: 66 accepted,
  0 rejected, 0 stale, 0 unattributed; GPU shares 37/29; fan values 0/0.
- [x] Final smoke sample: 158.54/150.16 MH/s; 46.56/46.79 W; 62.00/80.28 C.
- [x] HiveOS wrapper simulation started, stopped and restarted twice with the
  registered worker; no miner remained after the stops.
- [ ] Native HiveOS installation is not tested.
- [ ] Windows live GPU mining is not tested.

## Release identity

- Version: `3.0.0-beta`
- Tag: `v3.0.0-beta`
- Linux package: `MeGaMiNeR-Z0-Miner-v3.0.0-beta-linux-x86_64.tar.gz`
- HiveOS package: `MeGaMiNeR-Z0-Miner-v3.0.0-beta-hiveos.tar.gz`
- Windows package: `MeGaMiNeR-Z0-Miner-v3.0.0-beta-windows-x64.zip`
- Linux binary SHA-256: `4c6d8347c7e9606022bae2063747251e9ce10ea8fa99249d1a1ff227c5df013f`
- Linux package SHA-256: `b694e3f7388b30dbf705effc120cce5d2dfb82ebf1dcb30f3468d67e6101ad39`
- HiveOS package SHA-256: `3deea655a26e6a786152763e18bf212c4edb0ed0e3ce0b2b942e9851b9ff264a`
- Publication: requested; branch workflow creates the public prerelease after both native platform jobs pass.
