"""Exercise the packaged CUDA executable's startup art in real Linux PTYs."""
import errno
import fcntl
import os
from pathlib import Path
import pty
import subprocess
import sys
import struct
import termios


def capture(binary, width):
    master, slave = pty.openpty()
    try:
        fcntl.ioctl(slave, termios.TIOCSWINSZ, struct.pack("HHHH", 30, width, 0, 0))

        def attach_terminal():
            os.setsid()
            fcntl.ioctl(slave, termios.TIOCSCTTY, 0)

        # An unavailable backend ends startup after the banner without mining.
        cmd = [binary, "--network", "test", "--pool", "127.0.0.1:1",
               "--pool-cert-sha256", "00" * 32, "--token", "fixture",
               "--account", "example.test", "--no-color", "--engine", "wgpu"]
        env = dict(os.environ, COLUMNS="80")
        subprocess.run(cmd, stdin=slave, stdout=slave, stderr=slave,
                       env=env, preexec_fn=attach_terminal, timeout=10)
        os.close(slave)
        slave = -1
        chunks = []
        while True:
            try:
                block = os.read(master, 4096)
            except OSError as exc:
                if exc.errno == errno.EIO:
                    break
                raise
            if not block:
                break
            chunks.append(block)
        return b"".join(chunks).decode().splitlines()
    finally:
        if slave >= 0:
            os.close(slave)
        os.close(master)


if __name__ == "__main__":
    binary = str(Path(sys.argv[1]).resolve(strict=True))
    wide = capture(binary, 80)
    rows = [row for row in wide if row.startswith("|") and "ZZ" in row]
    assert len(rows) == 7 and all(len(row) == 60 for row in rows), rows
    assert all(row[33:43] == "00      00" for row in rows[1:-1]), rows
    narrow = capture(binary, 42)
    assert "QPoW / CUDA | QUIC" in narrow and not any("ZZZZZZ" in row for row in narrow), narrow
    print("Packaged banner passed: aligned Z0 at 80 columns and compact startup at 42 columns.")
