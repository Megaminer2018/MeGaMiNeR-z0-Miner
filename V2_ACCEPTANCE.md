# V2.0 acceptance checklist

Source: [V2_REQUIREMENTS.md](V2_REQUIREMENTS.md), 17-section owner specification.
Current base is development/v2-alpha at 6154ad0; this attribution correction is
uncommitted. V1 release tags are unchanged.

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
- [x] GPU share attribution fix implemented after the review dashboard showed
  22 unattributed shares. The pool verdict contains only a job ID, so the
  client now allows one in-flight share per job, retains queued GPU IDs, ignores
  duplicate/unmatched acknowledgements, and discards queued results from jobs
  invalidated before submission. Tests cover a 78-share low-difficulty startup
  burst across two GPUs, interleaved jobs, stale queued jobs, and duplicate acks.
- [x] Focused release tests passed 4/4; complete no-default-feature release
  workspace suite passed 39/39. CUDA-feature release build passed. These checks
  used compiler stack limits and LTO-disabled test settings after Rust/GCC
  compiler crashes at the host's default stack limit. CUDA kernels are unchanged.
- [x] Rust 1.99.0 pinned in rust-toolchain.toml and CI. A standard optimized
  CUDA release build completed in 2m 03s under the retained stack environment.
  Local binary: 6,080,384 bytes, reports z0-miner 2.0.0-alpha, SHA-256
  4e4b0b07626638442ddbc8c50b079f5d6a4e88e37704f5adefa7cd0a35a3a19d. It is
  retained only in the isolated target directory and is not published.
- [ ] The already-running miner still shows its historical unattributed count;
  it was not restarted or altered. Confirm fresh per-GPU counters on an
  authorized test process after the owner has incorporated the pending changes.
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
- [ ] Compare per-GPU rates to PCI bus IDs; verify separate counters, fan N/A
  maps to 0% in dashboard/HiveOS stats,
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

## DEV02 rerun and fan fallback update — 2026-12-20

- The dedicated local-first run used the already-built Rust 1.99.0 binary
  `target-v2-rust199-release/release/z0-miner`, on GPUs 0 and 1 without changing
  clocks. The 30-minute timeout completed at miner uptime 1,799 seconds, then
  the process reconnected in a separate 89-second smoke run. Both shut down
  cleanly; neither had a connection interruption.
- Final main-run instantaneous rates were GPU 0 165.52 MH/s and GPU 1 132.21
  MH/s (297.73 MH/s combined), 65.27 W and 48.23 W (113.50 W combined), about
  2.62 MH/s/W. Final temperatures were 80.06 C and 86.56 C. Across 39 periodic
  samples, combined hashrate averaged 306.0 MH/s (289.4–324.7), mean power was
  114.0 W, and peak temperatures were 80.2 C and 88.6 C. The device-reported
  slowdown threshold was 102 C. Core clocks varied dynamically; memory clock
  was 7001 MHz. VRAM was about 161 MiB and 312 MiB. Unsupported fan readings
  were still `N/A` in this pre-fix live run.
- Main-run accounting: 244 accepted user shares, 0 rejected, 0 stale; GPU user
  counters were 127 and 117 with 0 unattributed. The 2% fee session lasted
  35,999 ms; developer accounting was 31 accepted, 0 rejected, split 23/8 by
  GPU from the diagnostic log. User active time was 1,761,007 ms. The final
  official pool API snapshot showed 275 cumulative shares on `v2final` and 31
  shares on `mmfee-aa7a1c650c24`; local accounting recorded 244 user shares and
  31 developer shares. The `v2final` pool counter is cumulative, so the final
  snapshot is not a per-run delta. The pool's 10-minute field was unavailable;
  its 1-hour estimate was 150.53 MH/s for `v2final` and 1.63 MH/s for the fee
  rig.
- The 89-second restart smoke connected and accepted 39 user shares (22/17 by
  GPU), with 0 rejects, stales, or unassigned shares. The 30-minute run log had
  no error, CUDA, hardware-error, disconnect, or reconnect markers. Miner CPU
  was 0.7% typically and 1.6% at the highest sample; system memory availability
  stayed above 25.6 GiB. Dashboard captures are
  `target-v2-rust199-release/acceptance/local-first-20261220-run2/dashboard-initial.png`
  and `.../dashboard-pre-shutdown.png`; telemetry is in the adjacent
  `acceptance-telemetry.jsonl`.
- The owner subsequently requested 0 for unavailable fan values. Rust telemetry
  now emits 0 while preserving measured values, and HiveOS `h-stats` normalizes
  null to 0. Rust 1.99 release tests passed 41/41; the current-source HiveOS
  stats test passed; the isolated CUDA release build succeeded in
  `target-v2-fanfix-verify` (6,080,256 bytes, SHA-256
  `c4083730028b620de32769ff4c59f40119b4c9cf20e3e922c44f19278ee727eb`). The
  new binary was not used for another GPU run.
- The owner's clock profile arrived during the already-active acceptance run;
  no clocks were changed during it. Do not start a later GPU test until the
  requested core 1800 MHz / min 210 MHz / max 2100 MHz / memory 810 MHz settings
  are mapped to the supported laptop-GPU controls and applied before startup.
- Workspace-wide `cargo fmt --check` still reports existing formatting diffs
  across unrelated files; no whole-workspace formatting rewrite was applied.
  Changed telemetry Rust files pass `rustfmt --check`, and `git diff --check`
  passes. No commit, push, package publication, or release occurred.
# Current acceptance rerun status — 2026-12-20

- Local-first Qwen/Aider workflow verification: complete; see
  `LOCAL_AI_TASK_LOG.md`.
- Rust 1.99.0 optimized workspace/all-target regression suite: PASS, 40 passed,
  0 failed. This includes the queued-share invalidation regression test.
- The DEV02 30-minute mainnet acceptance run and its clean-restart smoke test
  remain incomplete and must be run after Qwen is unloaded. Do not claim share,
  developer-fee, stability, power, temperature, or pool acceptance from this
  local coding check.
- No alpha release was published.

## DEV02 owner-clock smoke and shutdown verification — 2026-12-20

- NVIDIA driver 620.73.04 exposes both GPUs as RTX 3060 Laptop GPUs. On each
  GPU, `nvidia-smi --query-supported-clocks=memory,graphics` includes the exact
  810 MHz memory / 1800 MHz graphics tuple. The reported graphics range was
  210–2100 MHz. After owner authentication, `nvidia-smi` read back 1800/810 MHz
  on both GPUs. `sudo -n true` returned “a password is required”; password-based
  authorization succeeded through GNOME askpass in the same DEV02 display and
  DBus session. No sudoers or security settings were changed.
- The fan-corrected binary at
  `target-v2-fanfix-verify/release/z0-miner` ran for 299 seconds with a
  foreground `timeout` and a one-second visible 85 C guard. It ended through
  the miner's SIGINT handler; the shell continued to the result summary. At
  the final sample, rates were 158.54 and 150.16 MH/s; power was 46.56 and
  46.79 W; temperatures were 62.00 and 80.28 C. Shares were 66 accepted, 0
  rejected, 0 stale; GPU accepted counters were 37/29, unattributed 0, and
  Hive fan values were `[0,0]`. No developer session fell within this short
  test window. The 1800/810 MHz readback remained in place.
- An initial wrapper attempt launched the miner asynchronously. Its process
  inherited SIGINT as ignored (`/proc/PID/status` SigIgn included SIGINT), so
  the timeout's interrupt did not stop it; the exact PID was then sent
  SIGTERM and exited, releasing its CUDA allocation. A second attempt omitted
  GNU `timeout --foreground` and stopped before mining on SIGTTIN. Both were
  wrapper errors. The corrected foreground test ran successfully; no miner
  source change was needed.
- The staged HiveOS `h-run.sh` was then launched twice with the fan-corrected
  binary and the registered `v2final` worker, each for 25 seconds and stopped
  with SIGTERM (HiveOS-style noninteractive operation). Both runs connected;
  the combined log contains two user-session starts and 64 accepted shares.
  The final run snapshot shows 32 accepted, 0 rejected/stale, GPU counters
  21/11, zero unattributed, and fan values `[0,0]`. The process lock was
  reacquired on restart, and no miner remained afterward. GPU temperature
  stayed below 85 C.
- The initial attempt logs and the corrected smoke artifacts are retained in
  `target-v2-fanfix-verify/smoke-20261220`,
  `target-v2-fanfix-verify/smoke-clean-20261220`, and
  `target-v2-fanfix-verify/hive-stop-restart-20261220`. These are local test
  artifacts, not release files. The V1.0.1 package checksum remains verified.
