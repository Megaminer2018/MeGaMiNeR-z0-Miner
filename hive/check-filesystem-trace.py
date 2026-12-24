#!/usr/bin/env python3
"""Fail if traced miner activity modifies paths outside an isolated test root."""
import pathlib
import re
import sys

trace, allowed_root, cwd = map(pathlib.Path, sys.argv[1:4])
allowed_root, cwd = allowed_root.resolve(), cwd.resolve()
open_re = re.compile(r'\b(?:open|openat|openat2|creat)\([^\n]*?"([^"]+)"[^\n]*?\)\s+=\s+(-?\d+)(?:<[^>]*>)?')
mutation_re = re.compile(r'\b(?:mkdir|mkdirat|rmdir|unlink|unlinkat|rename|renameat|renameat2|link|linkat|symlink|symlinkat|chmod|fchmod|fchmodat|truncate)\([^\n]*?"([^"]+)"')
bad = []
for line in trace.read_text(errors="replace").splitlines():
    path = None
    match = open_re.search(line)
    if match and int(match.group(2)) >= 0 and re.search(r'O_(?:WRONLY|RDWR|CREAT|TRUNC|APPEND)', line):
        path = match.group(1)
    else:
        match = mutation_re.search(line)
        if match and re.search(r'=\s+0\s*$', line):
            path = match.group(1)
    if path is not None:
        resolved = (pathlib.Path(path) if path.startswith("/") else cwd / path).resolve()
        if str(resolved) in {"/dev/null", "/dev/zero"}:
            continue
        if resolved != allowed_root and allowed_root not in resolved.parents:
            bad.append(f"{line} -> {resolved}")
if bad:
    print("HiveOS isolation failure: runtime wrote outside the extracted miner/test root:", *bad, sep="\n", file=sys.stderr)
    raise SystemExit(1)
