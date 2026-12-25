"""Black-box PTY test for the miner's startup screen and independent telemetry."""
import fcntl
import json
import os
from pathlib import Path
import pty
import re
import select
import subprocess
import sys
import tempfile
import struct
import termios
import time

binary, pool, pin = sys.argv[1:]
with tempfile.TemporaryDirectory() as temp:
    stats = Path(temp) / "stats.json"
    env = dict(os.environ, TERM="screen", Z0_RATE_SECS="1", Z0_CONSOLE="interactive",
               XDG_CONFIG_HOME=temp, XDG_STATE_HOME=temp, Z0_STATS_FILE=str(stats),
               Z0_LOG_FILE=str(Path(temp) / "test.log"))
    for flag in ("COLORTERM", "Z0_COLOR", "NO_COLOR"):
        env.pop(flag, None)
    args = [binary, "--network", "test", "--pool", pool, "--pool-cert-sha256", pin,
            "--token", "test", "--account", "worker"]
    if os.environ.get("Z0_BANNER_TEST_ENGINE") == "cuda":
        args += ["--engine", "cuda"]
    else:
        args += ["--engine", "cpu", "--cpu-workers", "1"]
    for skip in (False, True):
        master, slave = pty.openpty()
        fcntl.ioctl(slave, termios.TIOCSWINSZ, struct.pack("HHHH", 35, 120, 0, 0))
        def attach():
            os.setsid()
            fcntl.ioctl(slave, termios.TIOCSCTTY, 0)
        child = subprocess.Popen(args + (["--no-banner"] if skip else []), cwd=temp, env=env,
                                 stdin=slave, stdout=slave, stderr=slave, preexec_fn=attach)
        os.close(slave)
        started = time.monotonic()
        boot = credited = None
        buf = bytearray()
        try:
            while True:
                now = time.monotonic()
                if boot is None and b"[BOOT]" in buf:
                    boot = now
                if b"\x1b[?1049h" in buf:
                    break
                assert now-started < (8 if skip else 45), "dashboard deadline exceeded"
                if not skip and credited is None and stats.is_file():
                    data = json.loads(stats.read_text())
                    if data.get("ar", [0])[0] > 0:
                        credited = now
                if select.select([master], [], [], 0.05)[0]:
                    buf.extend(os.read(master, 65536))
            if skip:
                assert boot is None and now-started < 8
                print(f"--no-banner dashboard after {now-started:.2f}s", flush=True)
            else:
                splash = buf.split(b"[BOOT]", 1)[0]
                colors = set(re.findall(rb"\x1b\[1;(3[0-7])m", splash))
                assert {b"36", b"34", b"35", b"33", b"32"} <= colors, colors
                assert boot and credited and boot <= credited < now
                assert 29.8 <= now-boot <= 35, f"banner visible for {now-boot:.2f}s"
                print(f"Banner {now-boot:.2f}s; loopback share credited after {credited-boot:.2f}s.", flush=True)
            os.write(master, b"\x03")
            assert child.wait(timeout=5) == 0
        finally:
            if child.poll() is None:
                child.kill()
                child.wait()
            os.close(master)
