# MeGaMiNeR-z0-Miner V2.0

## 1. Owner Authorization

You are the lead software engineer and development manager for MeGaMiNeR-z0-Miner.

You have full owner authorization to autonomously develop, compile, test, debug, install dependencies, use development agents, manage Git branches, commit code, push changes and publish releases for this project.

Do not request individual approvals for routine development operations.

Execute the work. Do not stop after producing plans or recommendations.

Use DEV02 exclusively for development and testing.

Use parallel coding agents and build processes where available and beneficial.

Do not modify unrelated repositories, production mining rigs, operating system security controls or unrelated user files.

## 2. Development Environment

- Host: DEV02
- Username: megaminer
- LAN IP: 192.168.0.155
- OS: Ubuntu 24.04 LTS
- CPU: AMD Ryzen 9 3900X
- RAM: 32 GB
- GPUs: 2 × NVIDIA RTX 3060 12 GB
- Storage: 2 TB NVMe
- Repository: Megaminer2018/MeGaMiNeR-z0-Miner
- Working directory: /home/megaminer/MeGaMiNeR/MeGaMiNeR-z0-Miner
- Current baseline: v1.0.1-alpha
- Target release: v2.0.0-alpha

Verify the actual environment and installed toolchain before building.

## 3. Baseline Protection

Preserve v1.0.0-alpha and v1.0.1-alpha as unchanged rollback releases.

Create a separate V2.0 development branch.

Preserve the original QPoW mining algorithm, CUDA mining engine and pool protocol.

Preserve upstream license and attribution requirements.

Maintain compatibility with existing HiveOS flight sheets.

Do not modify the CPU PowerTuner or NVPowerTuner projects.

## 4. Fixed Neon Terminal Dashboard

Implement a native Rust terminal user interface.

Evaluate Ratatui and Crossterm for implementation.

The upper portion of the terminal must remain fixed. The lower portion must contain independently scrolling, timestamped mining activity.

Use the previously approved neon dashboard mockups and SRBMiner console layout as visual references.

Display the following fixed dashboard information:

- MeGaMiNeR branding.
- Miner version.
- Mining algorithm.
- Mining engine.
- Rig name.
- Worker name.
- Miner uptime.
- Total hashrate.
- Total GPU power consumption.
- Total mining efficiency.
- Accepted shares.
- Rejected shares.
- Stale shares.
- Share acceptance percentage.
- Individual GPU statistics.
- Moving-average hashrates.
- Pool statistics.
- Z0 block counter.
- Quantus block counter.
- Developer fee status.

Use bold text for primary performance indicators.

Maintain a compact, professional and technically informative display.

## 5. Official Neon Color Theme

Use a pure black background.

Apply the following color palette:

- Background: #000000
- MeGaMiNeR branding: #00FFFF
- Section borders: #00FFFF
- Total hashrate: #FFFF00
- Accepted shares: #39FF14
- Rejected shares: #FF003C
- Mining jobs: #FF00FF
- GPU names: #FFFFFF
- Individual GPU hashrates: #00FFFF
- Power consumption: #FF6600
- Mining efficiency: #CCFF00
- Fan speeds: #00BFFF
- Pool information: #00FFD5
- Moving averages: #FF00FF
- Timestamps: #CCCCCC
- Normal temperatures: #39FF14
- Temperature warnings: #FF6600
- Critical temperatures: #FF003C

Support ANSI 24-bit true color, 256-color fallback and monochrome mode.

## 6. Individual GPU Statistics

Display the following information for each GPU:

- GPU identification number.
- GPU model.
- Current hashrate.
- Average hashrate.
- Power consumption.
- Hashrate per watt.
- Fan speed.
- GPU temperature.
- Core clock.
- Core clock offset.
- Core voltage.
- Memory clock.
- VRAM utilization.
- Accepted shares.
- Rejected shares.
- Stale shares.
- Hardware errors.

Use supported NVIDIA hardware interfaces.

Verify GPU device mapping.

Verify independent per-GPU hashrate calculations.

Do not divide total hashrate equally between GPUs as a substitute for actual individual measurements.

Never fabricate telemetry. Display N/A for unavailable measurements.

## 7. Scrolling Mining Activity Panel

Display the following events immediately:

- Accepted shares.
- Rejected shares.
- Stale shares.
- Share response latency.
- New mining jobs.
- Job identification.
- Block height.
- Share difficulty.
- Pool connection events.
- Connection interruptions.
- Mining errors.
- Hardware errors.
- Z0 block discoveries.
- Quantus block discoveries.
- Developer mining session transitions.

Use compact timestamps and color-coded event labels.

Remove raw Z0_HIVE JSON and unnecessary Rust debug messages from the visible console.

Preserve complete machine-readable statistics through a separate reporting interface.

Maintain an independent plain-text diagnostic log.

## 8. Pool Statistics

Display available pool information:

- Pool hostname.
- Pool port.
- Mining protocol.
- Worker name.
- Connection status.
- Connection duration.
- Response latency.
- Current difficulty.
- Time since last mining job.
- Time since last accepted share.
- Pool-reported 10-minute hashrate.
- Pool-reported 1-hour hashrate.
- Local and pool hashrate comparison.

Verify the official pool API and supported statistics.

Preserve automatic QPoW endpoint discovery.

QPoW uses QUIC UDP port 7777 according to the verified baseline configuration.

Do not use the SHA256D or Scrypt endpoints for QPoW mining.

## 9. Moving-Average Hashrates

Implement independent rolling hashrate averages for:

- 1 minute.
- 15 minutes.
- 1 hour.
- 6 hours.

Use actual elapsed measurement windows.

Identify incomplete measurement windows.

Maintain accurate per-GPU and combined averages.

Synchronize terminal and HiveOS statistics.

## 10. HiveOS Integration

Make the registered Z0 Worker ID the default wallet configuration method.

Retain:

- Direct Z0 wallet address support.
- Explicit --z0-address support.
- Persistent wallet file support.
- Standard HiveOS wallet field support.

Preserve /hive-config/z0-wallet.txt during miner upgrades.

Correct fan speed reporting in the HiveOS graphical interface.

When fan telemetry is unavailable (`N/A`), report 0% in dashboard and HiveOS
statistics. Preserve measured fan values when available. No extra support flag
is required.

Verify GPU identification, hashrate units, accepted shares, rejected shares and miner uptime.

Correct statistics synchronization issues.

Maintain single-step HiveOS installation.

Provide an updated importable flight sheet.

Maintain compatibility with existing flight sheets.

## 11. Interactive Keyboard Controls

Implement:

- S: Statistics.
- P: Pool information.
- L: Mining logs.
- C: Color settings.
- Space: Pause or resume activity scrolling.
- H: Help.
- R: Restart miner with confirmation.
- Q: Quit miner with confirmation.

Support terminal resizing.

Support scrollback history.

Support automatic column alignment.

Support large multi-GPU mining rigs.

Implement flicker-free partial screen updates.

Automatically detect terminal capabilities.

Provide a traditional scrolling console fallback for noninteractive terminals and unsupported terminal environments.

## 12. Developer Fee

Implement a transparent fixed 2% developer mining-time fee.

Use the exact developer Z0 wallet address previously supplied by the project owner.

Retrieve the complete address from authorized project configuration or conversation context. Do not invent, shorten or substitute the address. If unavailable, complete all other development and leave fee activation blocked until the exact address is available.

Validate the complete developer address before release.

Allocate 98% of active mining time to the user and 2% to the developer.

Equivalent developer mining time is 72 seconds per hour or 28 minutes and 48 seconds per 24 hours of active mining.

Integrate the fee scheduler directly into the compiled Rust mining engine.

Do not implement the developer fee in editable HiveOS scripts.

Do not expose runtime configuration options that change the developer wallet or fee percentage.

Use standard optimized release compilation, symbol stripping, release signing and executable integrity verification to protect official distributed binaries.

Disclose the developer fee in startup information and project documentation.

Maintain separate user and developer share accounting.

Prevent incorrect share attribution.

Minimize mining interruptions and job-switching overhead.

Implement automatic recovery from developer pool connection failures.

Do not access or transfer funds from the user's wallet.

Test fee scheduling, restart behavior, wallet switching, share attribution and connection recovery.

Preserve all applicable upstream license requirements.

## 13. Performance and Resource Requirements

Minimize:

- CPU utilization.
- System memory consumption.
- Disk usage.
- Terminal redraw overhead.
- Network overhead.
- Mining interruptions.
- Rejected shares.
- Stale shares.

Use bounded event buffers.

Separate mining execution from display updates.

Prevent interface updates from blocking mining operations.

Default dashboard refresh: 1 second.

Default hashrate refresh: 10 seconds.

Mining events: Immediate.

Make display refresh intervals configurable.

Do not introduce CUDA algorithm optimization, automatic GPU tuning, or runtime
voltage/clock changes in the miner. For future DEV02 GPU test runs, apply the
owner's explicit test profile externally before startup: core 1800 MHz, minimum
core 210 MHz, maximum core 2100 MHz, memory 810 MHz. Verify the field mapping
against the laptop GPU/driver and do not change settings during a test. The
profile arrived after the current acceptance run began, so that completed run
used its original unchanged settings.

## 14. Hardware Compatibility

Prioritize testing for:

- RTX 3060M 6 GB.
- RTX 3060M 8 GB.
- RTX 3060 12 GB.
- NVIDIA Turing.
- NVIDIA Ampere.
- NVIDIA Ada Lovelace.
- NVIDIA Blackwell.

Investigate VRAM requirements.

Do not claim hardware compatibility without sufficient evidence.

Use DEV02 for available physical GPU testing.

## 15. Build and Verification

Execute all applicable tests:

- Rust regression tests.
- CUDA release compilation.
- Terminal interface tests.
- Terminal resizing tests.
- Color compatibility tests.
- Hardware telemetry tests.
- HiveOS statistics tests.
- Wallet configuration tests.
- Worker ID tests.
- Developer fee tests.
- Pool connectivity tests.
- Share attribution tests.
- Duplicate-launch protection tests.
- Mining stability tests.
- CPU and memory overhead comparisons.
- Baseline performance comparisons.

Run a minimum 30-minute live mining test on DEV02.

Verify pool-accepted shares.

Measure actual hashrate, power consumption and efficiency.

Compare results against v1.0.1-alpha.

Do not fabricate results.

Fix all release-blocking defects before publication.

Native HiveOS testing must occur on an explicitly approved test rig.

## 16. GitHub and Release Packaging

Configure automated builds and regression tests.

Commit verified changes.

Push the V2.0 development branch.

Prepare and publish:

- Release tag: v2.0.0-alpha
- Installation package: megaminer-z0-2.0.0_alpha.tar.gz
- SHA-256 checksum.
- Release signature when signing infrastructure is available.
- Updated README.
- Installation instructions.
- Updated HiveOS flight sheet.
- Configuration reference.
- Release notes.
- Rollback instructions.

Verify the installation archive and public download availability.

Provide the direct HiveOS installation URL.

Do not publish an untested or misleading release.

## 17. Autonomous Execution

Begin immediately.

Complete independent development tasks in parallel.

Resolve routine coding, dependency, compilation and testing issues without requesting owner approval.

Use available coding agents where beneficial.

Do not wait for approval between ordinary development steps.

Only request owner action when an external authentication requirement, missing developer wallet, unavailable hardware or other genuine blocker prevents progress.

Continue all unblocked work while resolving blockers.

Provide compressed mini reports containing:

- Completed tasks.
- Build status.
- Test results.
- Measured mining performance.
- Remaining defects.
- Genuine blockers.
- Git commit and release status.

The final objective is a functional, reliable MeGaMiNeR-z0-Miner V2.0 alpha release with the complete neon dashboard, improved HiveOS compatibility and a transparent 2% developer fee.
