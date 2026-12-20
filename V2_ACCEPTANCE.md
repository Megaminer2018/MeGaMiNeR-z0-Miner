# V2.0 acceptance checklist

Source: [V2_REQUIREMENTS.md](V2_REQUIREMENTS.md), 17-section owner specification.
Current base is development/v2-alpha at 7febc2b. V1 release tags are unchanged.

## Evidence so far

- [x] Exact prior specification saved as V2_REQUIREMENTS.md.
- [x] DEV02 identity and toolchain verified. Ubuntu 24.04, Rust 1.100.1,
  CUDA 13.5, two RTX 3060 Laptop GPUs with 12 GiB each.
- [x] Full owner-supplied Z0 address recovered from authorized session and
  accepted by the official pool registration API.
- [x] Dashboard implementation and screenshot at
  docs/evidence/dev02-dashboard.png. Captured at 1440x802.
- [x] Native CUDA release compiled before handover.
- [x] 36 Rust tests passed, including fee scheduling and account transition tests.
- [x] Short live dual-GPU run submitted accepted shares. Captured dashboard had
  322.49 MH/s, 120.71 W and 46 accepted, 0 rejected at its sample.
- [x] Local Qwen Code and Aider connected to Ollama Qwen3-Coder 30B. See AGENTS.md.
- [x] Qwen4 35B-A3B is installed locally. Independent Qwen4 review not yet run.
- [x] DEV02 live run exceeded 30 minutes. Final observed uptime 2,314 s,
  local rate 297.27 MH/s, 288 accepted user shares, 0 rejects. Pool row for
  v2accept showed 285 credited at the last external sample. The 3-share
  difference reflects timing of the snapshots.
- [x] Fee scheduler accounted 2,276,119 ms user and 35,999 ms developer
  active work (within 1 ms of 98/2 for total active time). Separate pool rig
  mmfee-d40937c1821e had 33 credited shares and v2accept had 285 at the
  supplied pool snapshot. Both rigs pay the same owner-authorized address,
  and are distinguished by worker name.
- [ ] Pool stale counter is unavailable through the pool worker API used here.
- [ ] Native HiveOS test is unavailable on Ubuntu DEV02. No production rig used.
- [ ] No release has been published.

## Remaining release gates

- [ ] Review all changed Rust and HiveOS scripts. Check fee connection failure,
  persisted phase, user recovery, exact 2% active-time accounting, and no
  cross-account shares. Review the supplied developer address for valid mainnet
  format before compiling it into a release.
- [ ] Test keyboard controls, terminal resizing, ANSI true color, 256 color,
  monochrome, scrollback, pause, confirmation, restart and quit.
- [ ] Compare per-GPU rates to PCI bus IDs; verify separate counters, fan N/A,
  temperature, clocks, VRAM, power, and efficiency. Core offset and voltage
  must remain N/A where NVIDIA exposes no supported measurement.
- [ ] Verify rolling 1m/15m/1h/6h rates over complete elapsed intervals.
- [ ] Verify event log and bounded queue while ensuring diagnostic logs remain
  separate from terminal output. Check GUI stats field mapping and share counts.
- [x] Rust workspace tests 36/36 and release workspace build passed. HiveOS
  fixture tests and deterministic archive checksum passed. Live DEV02 QPoW
  exceeded 30 minutes with two GPUs, accepted user and developer shares, and
  zero rejected shares. Pool does not expose stale counts through this API.
  Final live sample 297.27 MH/s. This run was validated by log and dashboard.
- [ ] Compare with v1.0.1-alpha under matched conditions. Record incomplete
  tests plainly.
- [ ] Verify package, SHA-256, executable integrity, documentation and flight
  sheet. Release signing is unavailable because DEV02 has no GPG secret key.
- [ ] Commit and push development/v2-alpha. Publish v2.0.0-alpha after
  final archive verification. Keep V1 tags intact.

## Local model proposals

Qwen Code and Aider were verified against local Ollama. Aider returned a
plausible JSON file-based HiveOS stats proposal. It has not replaced the
current log-based script. Aider also proposed fee tests with invalid assumptions
about monotonic elapsed time. Qwen's long-window and documentation jobs did not
complete within the bounded attempt. A CUDA smoke-test proposal incorrectly
used device APIs in a kernel and was rejected. No unverified local model
proposal was added to production sources.

Use [AGENTS.md](AGENTS.md) for the local inference workflow and
[scripts/local-ai](scripts/local-ai) for isolated proposal-only invocations.
