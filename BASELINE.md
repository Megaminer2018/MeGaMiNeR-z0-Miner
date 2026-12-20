# DEV02 mainnet baseline

On 2026-12-20 UTC, the Ubuntu 24.04 development host mined on the official Z0
mainnet pool for 1,800 seconds after both CUDA devices began reporting work.
The packaged binary matched the tested binary. No tuning or fee was active.

| Device | MH/s | W | MH/s/W | Mean °C | Core MHz | Memory MHz | Mean VRAM MiB |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| RTX 3060 Laptop 0 | 163.34 | 65.76 | 2.48 | 79.12 | 1922 | 7001 | 5850 |
| RTX 3060 Laptop 1 | 144.28 | 49.90 | 2.89 | 85.98 | 1745 | 7001 | 6292 |

Combined mean 307.62 MH/s at 115.66 W GPU power, or 2.66 MH/s/W.
System CPU averaged 7.10% and RAM 7.80 GiB of 31.25 GiB. VRAM and RAM
include other applications. GPU 1 reported software thermal throttling and
a separate spot check reached 89.28°C. No clock or power settings were changed.

The first 1,800 seconds of miner uptime showed 202 accepted shares.
The final periodic log at 1,810 seconds showed 203 and a subsequent pool
lookup confirmed 204 cumulative shares. No rejects, stale messages,
errors or reconnections were logged. No separate pool stale counter was available.
The pool's rolling ten-minute estimate averaged 296.66 MH/s over samples
after warmup and was 367.11 MH/s at shutdown.

The HiveOS scripts were tested with the live log and simulated flight sheet
inputs on Ubuntu. Installation on a HiveOS rig remains unverified.
Requires Linux x86-64, glibc 2.34+, NVIDIA driver and NVRTC with builtins.
