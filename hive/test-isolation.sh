#!/usr/bin/env bash
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
archive=${1:?usage: hive/test-isolation.sh HIVEOS_ARCHIVE [PRODUCTION_BINARY]}
binary=${2:-$root/target/release/z0-miner}
command -v strace >/dev/null || { echo 'strace is required for the filesystem isolation audit' >&2; exit 2; }
[[ -f $archive && -x $binary ]] || { echo 'Archive and production executable must exist' >&2; exit 2; }
audit=$(mktemp -d)
trap 'python3 -c '\''from pathlib import Path; import shutil,sys; shutil.rmtree(sys.argv[1], ignore_errors=True)'\'' "$audit"' EXIT
python3 - "$archive" "$audit" <<'PY'
import pathlib, re, sys, tarfile
archive, destination = pathlib.Path(sys.argv[1]), pathlib.Path(sys.argv[2])
with tarfile.open(archive, "r:gz") as tf:
    members = tf.getmembers()
    for member in members:
        p = pathlib.PurePosixPath(member.name)
        if p.is_absolute() or ".." in p.parts or not p.parts or p.parts[0] != "megaminer-z0":
            raise SystemExit(f"unsafe or unexpected archive path: {member.name}")
        if member.issym() or member.islnk():
            target = pathlib.PurePosixPath(member.linkname)
            resolved = pathlib.PurePosixPath(member.name).parent.joinpath(target)
            depth = 0
            for part in resolved.parts:
                depth += -1 if part == ".." else (0 if part in {".", ""} else 1)
                if depth < 1:
                    raise SystemExit(f"archive link escapes miner root: {member.name} -> {member.linkname}")
    tf.extractall(destination, filter="data")
scripts = [destination / "megaminer-z0" / name for name in ("h-config.sh", "h-run.sh", "h-stats.sh")]
for path in scripts:
    source = path.read_text()
    forbidden = re.compile(r"(?im)(?:\bsystemctl\b|\bservice\s+(?:start|stop|restart|enable|disable)|\b(?:apt(?:-get)?|dpkg|snap)\s+(?:install|remove|purge)|\b(?:modprobe|rmmod|insmod)\b|\b(?:pkill|killall)\b|\brm\s+-rf\b|nvidia-smi[^\n]*(?:--lock-gpu-clocks|-lgc|-lmc|--lock-memory-clocks))")
    match = forbidden.search(source)
    if match:
        raise SystemExit(f"prohibited system/other-miner operation in packaged wrapper {path.name}: {match.group(0)}")
print("Archive paths and shipped wrapper commands passed static isolation checks.")
PY
# Reproduce custom-get's removal of the entire previous miner tree, including
# the cached-archive forced-install case. State is outside the removed tree.
python3 - "$archive" "$audit" <<'PYTEST'
import pathlib, shutil, sys, tarfile
archive, root = pathlib.Path(sys.argv[1]), pathlib.Path(sys.argv[2]) / "forced-install"
install = root / "miners/custom/megaminer-z0"
state = root / "logs/megaminer-z0/state"
fee = state / "data/megaminer-z0/test.clock"
theme = state / "config/megaminer/z0-color.txt"
for path, value in [(fee, "v2 882500 882000 500 false\n"), (theme, "3\n")]:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(value)
install.mkdir(parents=True)
(install / "old-installation").touch()
shutil.rmtree(install)
with tarfile.open(archive) as tf:
    tf.extractall(install.parent, filter="data")
assert not (install / "old-installation").exists()
assert fee.read_text() == "v2 882500 882000 500 false\n"
assert theme.read_text() == "3\n"
print("Forced directory replacement preserved external miner-log fee and theme files.")
PYTEST
binary_dir="$audit/megaminer-z0"
binary_version=$(strace -f -e trace=%file -o "$audit/binary-files.trace" "$binary_dir/z0-miner" --version)
echo "Packaged executable isolation check: $binary_version"
python3 "$root/hive/check-filesystem-trace.py" "$audit/binary-files.trace" "$audit" "$binary_dir"
binary_sha=$(sha256sum "$binary_dir/z0-miner" | awk '{print $1}')
MEGAMINER_CANDIDATE=${MEGAMINER_CANDIDATE:-isolation-$(date -u +%Y%m%dT%H%M%SZ)}
export MEGAMINER_CANDIDATE
candidate=$MEGAMINER_CANDIDATE
Z0_TEST_ARCHIVE=$(realpath "$archive") Z0_TEST_BINARY=$(realpath "$binary") \
  bash "$root/hive/test.sh"
