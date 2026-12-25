import tempfile
import subprocess
import sys
from pathlib import Path

script=Path(__file__).resolve().with_name('release-manifest.py')
with tempfile.TemporaryDirectory() as temp:
    folder=Path(temp)
    names=['MeGaMiNeR-Z0-Miner-v4.0.1-windows-x64.zip','MeGaMiNeR-Z0-Miner-v4.0.1-source.tar.gz','MeGaMiNeR-Z0-Miner-v4.0.1-linux-x86_64.tar.gz','megaminer-z0-4.0.1.tar.gz']
    for name in names:
        (folder/name).write_bytes(name.encode())
    def run(mode,commit='1'*40):
        return subprocess.run([sys.executable,script,mode,folder,'4.0.1',commit],capture_output=True).returncode
    assert run('write')==0 and run('verify')==0
    assert run('verify','2'*40)!=0
    original=(folder/names[2]).read_bytes()
    (folder/names[2]).write_bytes(bytes([original[0]^1])+original[1:])
    assert run('verify')!=0
    (folder/names[2]).write_bytes(original)
    (folder/'extra').touch()
    assert run('verify')!=0
    (folder/'extra').unlink()
    (folder/names[0]).unlink()
    assert run('verify')!=0
print('Manifest control, commit mismatch, same-size tamper, extra asset and missing asset checks passed')
