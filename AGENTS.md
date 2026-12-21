# MeGaMiNeR development workflow on DEV02

## Machine and model check

Run project build and live mining acceptance tests only on DEV02. Verify
`hostname -s`, `rustc -V`, `cargo -V`, `nvcc -V`, and
`nvidia-smi -L` before a release build. Check Ollama through
`http://127.0.0.1:11434/api/tags` and `/api/ps`. The verified local models
are Qwen3-Coder 30B Q4_K_M (`qwen3-coder:30b-32k`, also 64k and default tags),
Qwen4 35B-A3B Q4_K_M (`qwen4:35b-a3b-q4_K_M`), and Moondream 1B.
Only one large model should be resident at a time on the two 12 GiB cards.
Wait for Ollama to unload the previous model before launching a new job.

Verified local clients are Qwen Code 0.30.3, Aider 0.86.2, Ollama 0.40.22,
llama.cpp server build 13360, and Strata 0.1.81. Use the pinned local model
through `scripts/local-ai`. Its isolated environment disables network proxies
and writes in `target/local-ai`. It verifies that the selected model is local
and active. It serializes inference jobs with a lock. It invokes Qwen Code or
Aider in proposal-only mode. Treat generated shell and code as untrusted input.
Review patches, apply narrowly, and run native Cargo/CUDA tests.

## Execution order

1. Use Qwen3-Coder 30B for routine code, test and documentation proposals.
2. Use Qwen4 35B-A3B for independent review and difficult debugging, after
   Qwen3-Coder has unloaded.
3. Use local Cargo, rustfmt, nvcc and the installed test utilities for builds.
4. Monitor memory, GPU load, VRAM and Ollama process state in
   `target/local-ai/usage`. Stop only the development miner before inference.
5. Use Codex for architecture decisions, defects local models cannot resolve,
   and final release checks. Aim for at least 90% local task execution where
   the workflow works.
6. Do not modify production rigs or other repositories. Keep V1 alpha tags
   unchanged. Complete local implementation before restarting the 30-minute
   DEV02 acceptance test.
7. Do not publish until every release gate in `V2_ACCEPTANCE.md` passes.

## Verified local inference

Qwen Code 0.30.3 and Aider 0.86.2 both made requests to local Ollama in this
session using Qwen3-Coder 30B Q4_K_M. Qwen3-Coder reached 20.7 GB VRAM and
occupied both GPUs during inference. Measured RAM available was about 27 GB.
GPU utilization peaked at 100% during generation and returned to idle between
calls. Aider returned a usable HiveOS statistics implementation proposal.
Generated Rust tests and CUDA smoke-test proposals need independent correction
and native verification before adoption. Model presence and successful API
response do not establish that every proposed change is correct.

## Enforced local-first and visible-terminal policy

- Before any coding, debugging, code analysis, documentation, or test-writing
  delegation, check the installed local models and clients. Use local Qwen3-Coder
  30B through `scripts/local-ai qwen` for routine work, and use Aider through
  `scripts/local-ai aider` for a second scoped task or review. Use Qwen4 35B-A3B
  through `scripts/local-ai review` for independent review or a difficult defect
  only after Qwen3-Coder has unloaded. Never load both large models together.
- Verify a local task by observing the selected Ollama model as local and
  resident, confirming the client returned a task-specific result, recording
  that result, and checking applied code with native tools. Do not count model
  installation, a successful health check, or a generic response as delegation
  completion. Keep generated changes as proposals until reviewed.
- Qwen Code is pinned operationally to installed 0.30.3 through
  `scripts/local-ai`. Its persistent project permissions live in
  `.qwen/settings.json` and are mirrored into the isolated local Qwen profile
  from `scripts/local-ai-qwen-settings.json`. Use the installed identifiers
  `glob`, `grep_search`, `read_file`, `write_file`, `edit`, and
  `run_shell_command`. `edit` is Qwen's canonical replace/edit tool. Routine
  workspace file operations are available in `auto` approval mode. Shell
  approvals are exact offline Cargo commands, read-only Git commands, and
  explicit local GPU diagnostics; never add a blanket shell allow rule. Keep
  `task` and `web_fetch` denied, use `CARGO_NET_OFFLINE=true`, and do not use
  YOLO mode. The wrapper runs Qwen from the checkout root for project tasks and
  `/tmp/megaminer-qwen-scratch` for isolated coding/toolchain smoke tasks.
- Keep Ollama on `127.0.0.1:11434`; pass only a placeholder API key, disable
  telemetry, set invalid outbound proxies, and verify the selected model is
  local and resident before calling it. Aider receives a checked-in local model
  metadata file plus `--no-check-update` and `--no-analytics`, avoiding its
  optional remote model metadata/update lookups. Never permit cloud fallback.
- Qwen's current `tools.executionSandbox` bwrap capability probe fails on this
  DEV02 kernel because unprivileged user namespaces are prohibited; Docker is
  installed but this user cannot access its daemon. Do not request privilege or
  change host security. Therefore, do not use YOLO. Use `auto` mode, exact
  allow rules for offline Cargo and read-only diagnostics, denied network/sudo
  command families, and sanitized environment only. Record this limitation in
  the task log; do not claim the kernel sandbox is active.
- Aider uses `--no-check-update`, `--no-analytics`, and
  `LITELLM_LOCAL_MODEL_COST_MAP=True` where supported. Keep outbound proxies
  pointed at the closed localhost port and verify the actual inference endpoint
  is Ollama. Record any blocked metadata lookup as a non-inference request; do
  not permit network fallback.
- During local inference, keep a visible model/GPU monitor showing the selected
  Ollama model, residency, VRAM and GPU utilization. Capture token throughput
  from `ollama run --verbose` or Ollama's `eval_count`/`eval_duration`; label
  whether a measurement is a warm-up or the delegated coding request.
- Keep routine implementation and review on DEV02. Codex is for project
  management, orchestration, complex unresolved engineering issues, and final
  verification. Use cloud models only when local clients/models are unavailable
  or a documented local attempt cannot resolve a specific complex blocker. Log
  the reason and scope of any cloud fallback. Do not send routine tasks to
  cloud coding agents.
- Keep labeled visible terminal windows on the active desktop for local AI
  work, compilation/tests, live miner execution, `nvtop`, and `htop`. Show live
  output while each task runs. Close task terminals after completion unless
  they are still showing a useful active monitor; preserve their logs and
  artifacts under `target/local-ai/` or the test output directory. Reuse an
  existing window where possible and avoid duplicate miners or monitors. The active
  desktop and installed terminal emulator may differ from XFCE; report that
  limitation and use the visible terminal already available rather than
  changing the desktop environment.
- Never run GPU-intensive AI inference during CUDA mining acceptance tests.
  Before mining, unload local models and verify GPU/VRAM is available. During
  mining, use lightweight CPU-only orchestration and native telemetry tools.
- Keep terminal-driven mining tests in the terminal foreground. Do not launch
  the miner as a background job: Bash can pass an ignored SIGINT disposition,
  and GNU `timeout` without `--foreground` can put a TUI miner in a background
  process group that stops on SIGTTIN. Use `timeout --foreground` for timed
  runs. For thermal limits, use a separate visible watcher that sends Ctrl-C
  through the controlling terminal at the configured stop threshold.
- For future DEV02 GPU mining tests, apply the owner's requested profile before
  starting either RTX 3060M: core clock 1800 MHz, minimum core 210 MHz, maximum
  core 2100 MHz, and memory clock 810 MHz. Never change clocks during an active
  test. Verify the laptop GPU/driver interface supports the requested values
  before applying them; if the field meanings do not map unambiguously to the
  supported NVIDIA controls, do not guess or start the next test until resolved.
  A test already running when this instruction arrived remains on its original
  settings and must be reported as such.
- Record each delegated task, client, exact local model, task-specific outcome,
  and native verification in `LOCAL_AI_TASK_LOG.md`. Record cloud fallback as
  “none” when local resources handled the task. Do not start or resume the V2.0
  mining acceptance test until this local delegation check is complete. Do not
  implement the deferred V2.1 change order.

## HiveOS custom miner package naming contract

- HiveOS derives the custom miner identity by stripping the final hyphenated
  version component from the installation archive basename. Keep the version
  component free of hyphens and use exactly `<CUSTOM_NAME>-<CUSTOM_VERSION>.tar.gz`.
- The tar archive must contain exactly one top-level directory named
  `<CUSTOM_NAME>`, matching the manifest, install path, and custom miner
  selector. For this project that identity is `megaminer-z0` and the version
  is underscore-normalized, such as `3.0.1_beta`; never package a versioned
  or differently cased top-level directory.
- Run `hive/test-package-contract.sh` on every HiveOS package. It reproduces
  HiveOS filename parsing, verifies the extracted root, executable bits, and
  shell syntax. Do not publish a package unless this test passes.
- HiveOS packages must be installed and live-mining validated on a dedicated
  approved test rig. Do not install, restart, or modify production rigs.
