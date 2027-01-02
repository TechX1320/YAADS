"""Build a portable x64 package. Run with Python 3.11+ after cargo build --release."""
from pathlib import Path
from zipfile import ZipFile, ZIP_DEFLATED
import hashlib
import os
import sys
import tomllib

root = Path(__file__).resolve().parents[1]
exe = Path(sys.argv[1]) if len(sys.argv)>1 else root/'target/release/yaads.exe'
version = tomllib.loads((root/'Cargo.toml').read_text())['package']['version']
dest = root/'dist'/f'YAADS-{version}-Windows-x64.zip'
dest.parent.mkdir(exist_ok=True)
cargo = Path(os.environ.get('CARGO_HOME',Path.home()/'.cargo'))
licenses = []
for entry in tomllib.loads((root/'Cargo.lock').read_text())['package']:
    if 'source' not in entry:
        continue
    name = f"{entry['name']}-{entry['version']}"
    sources = list((cargo/'registry/src').glob('*/'+name))
    if not sources:
        continue
    folder = sources[0]
    license_files = [x for x in folder.iterdir() if x.is_file() and x.name.upper().startswith(('LICENSE','COPYING','NOTICE'))]
    if not license_files:
        raise RuntimeError(f'Inspect license manually for {name}')
    licenses.append(f'{name}   https://crates.io/crates/{entry["name"]}/{entry["version"]}')
    licenses.extend(x.read_text(encoding='utf-8',errors='replace') for x in sorted(license_files))

files = [exe, *sorted((root/'windows').glob('*.cmd')), root/'windows/START-HERE.txt',
         root/'docs/FIELD-GUIDE.md',root/'docs/RESEARCH.md']
with ZipFile(dest,'w',compression=ZIP_DEFLATED,compresslevel=9) as z:
    for f in files:
        data = f.read_bytes()
        if f.suffix in ('.txt','.cmd'):
            data = data.replace(b'\r\n',b'\n').replace(b'\n',b'\r\n')
        z.writestr(f.name,data)
    z.writestr('THIRD-PARTY.txt','\n\n'.join(licenses))
    z.writestr('SHA256SUMS.txt',hashlib.sha256(exe.read_bytes()).hexdigest()+'  yaads.exe\n')
with ZipFile(dest) as z:
    assert z.testzip() is None
    assert z.read("yaads.exe")==exe.read_bytes()
print(dest,hashlib.sha256(dest.read_bytes()).hexdigest())
