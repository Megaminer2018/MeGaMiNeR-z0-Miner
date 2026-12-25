"""Bind the complete release asset set to a version and reviewed commit."""
import argparse
import hashlib
import json
import re
from pathlib import Path


def build(directory, version, commit, write):
    if not re.fullmatch(r'[0-9]+\.[0-9]+\.[0-9]+', version) or not re.fullmatch('[0-9a-f]{40}', commit):
        raise ValueError('invalid release identity')
    prefix = f'MeGaMiNeR-Z0-Miner-v{version}'
    filenames = {f'{prefix}-windows-x64.zip', f'{prefix}-linux-x86_64.tar.gz',
                 f'{prefix}-source.tar.gz', f'megaminer-z0-{version}.tar.gz'}
    found = {p.name for p in directory.iterdir()} - {'release-manifest.json','SHA256SUMS'}
    checksum_names = {name + '.sha256' for name in filenames}
    allowed = filenames if write else filenames | checksum_names
    if found != allowed:
        raise ValueError('unexpected or missing release assets')
    entries = []
    for name in sorted(filenames):
        path = directory/name
        if path.is_symlink() or not path.is_file() or not path.stat().st_size:
            raise ValueError(f'invalid artifact {name}')
        with path.open('rb') as file:
            digest = hashlib.sha256()
            for chunk in iter(lambda: file.read(1 << 20), b''):
                digest.update(chunk)
        entries.append(dict(name=name, bytes=path.stat().st_size, sha256=digest.hexdigest()))
        checksum = directory/(name + '.sha256')
        content = f"{digest.hexdigest()}  {name}\n".encode()
        if write:
            checksum.write_bytes(content)
        elif checksum.is_symlink() or checksum.read_bytes() != content:
            raise ValueError('per-archive checksum mismatch')
        entries.append(dict(name=checksum.name, bytes=len(content), sha256=hashlib.sha256(content).hexdigest()))
    return dict(version=version, source_commit=commit, assets=entries)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('mode', choices=['write','verify'])
    parser.add_argument('directory', type=Path)
    parser.add_argument('version')
    parser.add_argument('commit')
    args = parser.parse_args()
    manifest = build(args.directory, args.version, args.commit, args.mode == 'write')
    files = {'release-manifest.json': json.dumps(manifest, indent=2)+'\n',
             'SHA256SUMS': ''.join(f"{r['sha256']}  {r['name']}\n" for r in manifest['assets'])}
    for name, content in files.items():
        path = args.directory/name
        if args.mode == 'write':
            path.write_bytes(content.encode())
        elif path.read_bytes() != content.encode():
            raise SystemExit(f'{name} does not match the release assets')


if __name__ == '__main__':
    main()
