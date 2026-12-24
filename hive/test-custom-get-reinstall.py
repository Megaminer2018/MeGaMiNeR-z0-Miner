#!/usr/bin/env python3
"""Execute a supplied HiveOS custom-get in a temporary filesystem tree.
Only its miner root and downloader/ownership operations are substituted.
"""
import os
import pathlib
import subprocess
import sys
import tempfile

archive = pathlib.Path(sys.argv[1]).resolve()
installer = pathlib.Path(sys.argv[2]).resolve()
source = installer.read_text()
assert 'MINER_DIR="/hive/miners/custom"' in source
assert 'rm -rf $MINER_DIR/$miner' in source
with tempfile.TemporaryDirectory(prefix="z0-custom-get-") as temp:
    root = pathlib.Path(temp)
    custom = root / "custom"
    cache = custom / "downloads"
    cache.mkdir(parents=True)
    install = custom / "megaminer-z0"
    state = root / "logs/megaminer-z0/state"
    fee = state / "data/megaminer-z0/test.clock"
    theme = state / "config/megaminer/z0-color.txt"
    for path, value in [(fee, b"v2 882500 882000 500 false\n"), (theme, b"3\n")]:
        path.parent.mkdir(parents=True)
        path.write_bytes(value)
    old = {p: p.read_bytes() for p in (fee, theme)}
    bin_dir = root / "bin"
    bin_dir.mkdir()
    (bin_dir / "colors").touch()
    # The real installer still removes and unpacks the directory. Download
    # is supplied from a verified local archive; chown is a no-op in this test.
    for name, content in [("wget", '#!/bin/bash\ncp "$TEST_ARCHIVE" "$(basename "${@: -1}")"\n'), ("chown", '#!/bin/bash\nexit 0\n')]:
        path = bin_dir / name
        path.write_text(content)
        path.chmod(0o755)
    script = root / "custom-get"
    script.write_text(source.replace('MINER_DIR="/hive/miners/custom"', f'MINER_DIR="{custom}"', 1))
    env = dict(os.environ, PATH=str(bin_dir) + ":" + os.environ["PATH"], TEST_ARCHIVE=str(archive))
    url = "https://fixture.invalid/" + archive.name
    install.mkdir()
    (install / "old-marker").touch()
    subprocess.run(["bash", str(script), url], env=env, check=True, stdout=subprocess.DEVNULL)
    assert not (install / "old-marker").exists()
    assert (install / "z0-miner").is_file()
    (install / "forced-marker").touch()
    assert (cache / archive.name).is_file()
    subprocess.run(["bash", str(script), url, "-f"], env=env, check=True, stdout=subprocess.DEVNULL)
    assert not (install / "forced-marker").exists()
    assert (install / "z0-miner").is_file()
    assert all(p.read_bytes() == value for p, value in old.items())
    print("Upstream custom-get normal replacement and -f reinstall both retained fee and theme state in the miner log directory.")
