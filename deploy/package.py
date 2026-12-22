"""Build the x86_64 deployment archive with an explicit allowlist."""
from pathlib import Path
import os, tarfile, hashlib
os.chdir(Path(__file__).resolve().parent.parent)
files = ['.env.example','.gitignore','.dockerignore','README.md','Caddyfile','compose.yaml',
         'bin/xvpn','backend/Cargo.toml','backend/Cargo.lock','web/index.html',
         'web/package.json','web/package-lock.json','web/tsconfig.json','web/vite.config.ts']
for pattern in ('backend/src/*.rs','backend/migrations/*.sql','web/src/*.vue',
                'web/src/*.ts','web/src/*.css','web/dist/index.html','web/dist/assets/*.js',
                'web/dist/assets/*.css','deploy/*.sh','deploy/*.py','deploy/Dockerfile'):
    files.extend(sorted(str(f) for f in Path('.').glob(pattern)))
assert 'web/dist/index.html' in files and any(f.endswith('.js') for f in files)
dest='xvpn-linux-amd64.tar.gz'
with tarfile.open(dest,'w:gz') as out:
    for f in files:
        assert Path(f).is_file() and not Path(f).is_symlink()
        out.add(f,arcname=f)
with tarfile.open(dest,'r:gz') as src:
    assert src.getnames()==files
    for name in files:
        assert src.extractfile(name).read()==Path(name).read_bytes()
print(len(files),'files',Path(dest).stat().st_size,'bytes',hashlib.sha256(Path(dest).read_bytes()).hexdigest())
