"""Test the extracted miner's startup colors inside GNU Screen, without contacting a pool."""
import argparse
import os
from pathlib import Path
import re
import subprocess
import tempfile


def check(binary, screen):
    with tempfile.TemporaryDirectory() as directory:
        root = Path(directory)
        sockets = root / "sockets"
        sockets.mkdir(mode=0o700)
        env = dict(os.environ, TERM="xterm-256color", SCREENDIR=str(sockets))
        for option in ("COLORTERM", "NO_COLOR", "Z0_COLOR"):
            env.pop(option, None)
        # The CUDA-only package exits after rendering when asked for an unavailable backend.
        args = [str(binary), "--engine", "wgpu", "--network", "test", "--pool", "127.0.0.1:1",
                "--pool-cert-sha256", "00" * 32, "--token", "fixture", "--account", "example.test"]
        for label, term, overrides, extra in (
            ("legacy", "screen", {}, []),
            ("inherited", "screen", {"COLORTERM": "truecolor"}, []),
            ("indexed", "screen-256color", {}, []),
            ("truecolor", "screen", {"Z0_COLOR": "truecolor"}, []),
            ("disabled", "screen", {}, ["--no-color"]),
            ("no-color-env", "screen", {"NO_COLOR": "1"}, []),
            ("mono", "screen", {"Z0_COLOR": "mono"}, []),
        ):
            log = root / f"{label}.log"
            subprocess.run([screen, "-c", "/dev/null", "-T", term, "-L", "-Logfile", str(log),
                            "-DmS", label, "sh", "-c", '"$@"; sleep 0.15', "_", *args, *extra],
                           check=True, cwd=root, env={**env, **overrides}, timeout=10)
            output = log.read_bytes()
            assert b"ZZZZZZZZZZZ" in output and b"[BOOT]" in output, label
            if label in ("legacy", "inherited"):
                codes = set(re.findall(rb"\x1b\[1;(3[0-7])m", output))
                assert codes == {b"33", b"34", b"35", b"36", b"32"}, (label, codes)
                assert b"\x1b[1;36m+" in output and b"\x1b[1;32m  [BOOT]" in output
                assert b"\x1b[0m" in output and b"38;" not in output
            elif label == "indexed":
                assert b"\x1b[1;38;5;" in output
            elif label == "truecolor":
                assert b"\x1b[1;38;2;0;201;237m+" in output
            else:
                assert b"\x1b[" not in output, label
        piped = subprocess.run(args, cwd=root, env=env, capture_output=True, timeout=10)
        assert b"[BOOT]" in piped.stderr and b"\x1b[" not in piped.stderr and not piped.stdout
        print("GNU Screen splash passed: five standard colors, 256/truecolor, explicit monochrome and plain logs.")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("binary", type=Path)
    parser.add_argument("--screen", default="screen")
    options = parser.parse_args()
    check(options.binary.resolve(strict=True), options.screen)
