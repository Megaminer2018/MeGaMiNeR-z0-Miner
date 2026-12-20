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
