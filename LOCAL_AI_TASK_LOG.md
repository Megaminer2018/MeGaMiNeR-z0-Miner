# DEV02 Local AI Task Log

## 2026-12-20: Qwen tool permissions and Rust scratch verification

- **Client/model:** Qwen Code 0.30.3 with local Ollama `qwen3-coder:30b-32k`
  (30.5B Q4_K_M). The wrapper checked Ollama `/api/tags` and `/api/ps`, used
  `http://127.0.0.1:11434/v1`, a placeholder key, isolated environment, and
  invalid outbound proxy endpoints. No cloud model was used.
- **Delegated task:** independently create a Rust 2021 crate under
  `/tmp/megaminer-qwen-scratch`, pin Rust 1.99.0, implement valid/invalid GPU
  share identification, and run `cargo +1.99.0 test --offline`.
- **Agent result:** Qwen created `Cargo.toml`, `rust-toolchain.toml`, and
  `src/lib.rs`; its two tests passed. Native verification with
  `RUSTC_WRAPPER='' CARGO_INCREMENTAL=0 CARGO_BUILD_JOBS=1 cargo +1.99.0 test
  --offline --manifest-path /tmp/megaminer-qwen-scratch/Cargo.toml` also passed
  2/2 tests. An initial native attempt hit the host sccache incremental guard;
  the retained compiler environment resolved it.
- **Project regression:** `RUSTC_WRAPPER='' CARGO_INCREMENTAL=0
  CARGO_BUILD_JOBS=1 CARGO_TARGET_DIR=target-rust199-verify cargo +1.99.0 test
  --locked --release --workspace --all-targets` passed 40/40 tests, including
  the new invalidated-queue GPU attribution regression.
- **Inference telemetry:** the Qwen coding call generated at approximately
  46.67–57.12 tokens/s in Ollama timing records. During generation, an NVML
  sample showed 47% and 49% GPU utilization, 9,767 MiB and 10,455 MiB used,
  and 49.02 W and 50.20 W. These are inference measurements, not mining data.
- **Visible terminals:** GNOME/VTE windows showed Qwen scratch work, test output,
  Ollama/GPU telemetry, and HTOP. The existing GNOME Terminal NVTOP window is
  labeled `DEV02 GPU Monitor - NVTOP`. Completed task windows were closed; live
  monitors remain open. No XFCE was installed and no desktop settings changed.

## Aider connectivity and metadata check

- **Client/model:** Aider 0.86.2 using local Ollama Qwen3-Coder through
  `scripts/local-ai aider`.
- **Result:** received a task-specific response over local Ollama `/api/chat`.
  Ollama recorded 183 generated tokens at 91.04 tokens/s. No attempted
  `raw.githubusercontent.com` metadata request appeared for this invocation;
  Aider was given the local metadata file, `LITELLM_LOCAL_MODEL_COST_MAP=True`,
  `--no-check-update`, and `--no-analytics`. The Aider response described an
  incorrect metadata schema, so it is not accepted as schema validation; the
  local file format was checked against the installed Aider documentation.

## Persistent Qwen permissions and limitations

- Qwen's actual tool identifiers are configured in `.qwen/settings.json` and
  `scripts/local-ai-qwen-settings.json`: `glob`, `list_directory`,
  `grep_search`, `read_file`, `write_file`, `edit`, and `run_shell_command`.
  Cargo shell approvals are exact offline commands; read-only Git and selected
  diagnostic commands are explicit. `task`, `web_fetch`, `sudo`, `curl`, and
  `wget` are denied. Qwen uses `auto`; no YOLO mode was used.
- Qwen Code's bwrap confinement probe failed because the host prohibits
  unprivileged user namespaces. Docker is installed but the DEV02 user cannot
  access its daemon. No security changes or privilege escalation were made.
  Auto mode, exact shell-command rules, sanitized environment, offline Cargo,
  and the local-only model URL were retained. The kernel sandbox is not active.
- **Cloud fallback:** none.
- **Mining acceptance:** not run during GPU inference. The Qwen model must be
  unloaded and GPU availability checked before the 30-minute mainnet run.

## 2026-12-20: Fan fallback review and final acceptance

- After the owner requested `0` for unavailable fan values, Qwen Code 0.30.3
  with local `qwen3-coder:30b-32k` reviewed only `src/miner/telemetry.rs`,
  `hive/h-stats.sh`, and `hive/test.sh`. It found the requested changes and
  test expectations already present, made no further edits, and wrote
  `target/local-ai/fan-fallback-review.md`. No cloud call occurred.
- The local model was unloaded before mining. A 30-minute DEV02 run and clean
  restart smoke then completed with pool-accepted user and developer shares;
  details and artifacts are recorded in `V2_ACCEPTANCE.md`.
- Fan regression verification: Rust release suite 41/41; HiveOS stats null to
  zero plus numeric preservation test passed; isolated CUDA release build
  succeeded. The original binary used for the completed acceptance run was
  preserved. The updated binary was not run on GPU because the owner supplied
  a new pre-test clock profile after that run had already started.
- **Cloud fallback:** none. **Mining GPU use during inference:** none.

## 2026-12-20: V3.0 Beta release preflight

- **Aider 0.86.2 / local Qwen3-Coder 30B:** reviewed the exact Linux package
  script and GitHub Actions release workflow supplied in the prompt. It
  identified that the package script hard-coded its version. The script now
  reads the `z0-miner` version from Cargo metadata. Its concern about Windows
  NVRTC files was checked against the workflow's required two-DLL presence
  test; it remains a native runner verification gate.
- **Native verification:** workflow YAML and job dependency checks passed;
  shell syntax checks passed; the existing Rust 1.99 release build reports
  `z0-miner 3.0.0-beta`. Linux and HiveOS archives were generated and both
  SHA-256 sidecars verified. The HiveOS wallet, upgrade, locking, validation,
  fan statistics and CLI tests passed in an isolated staging directory.
- **Release path:** a push to the V3 branch runs both native package jobs; the
  public prerelease is published only when both pass. The release action
  creates the release tag at `${{ github.sha }}`, the full commit SHA.
- **Cloud fallback:** none. No new mining acceptance test was run.
