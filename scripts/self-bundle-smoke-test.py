#!/usr/bin/env python3
"""Verify the built AppImage installs and updates its complete bundle in an isolated home."""
import os, subprocess, tempfile, json, shutil, hashlib
from pathlib import Path
repo=Path(__file__).resolve().parent.parent; root=Path(tempfile.mkdtemp(prefix='self-bundle-',dir=repo/'target'))
env=dict(os.environ,HOME=str(root),XDG_CONFIG_HOME=str(root/'config'),XDG_DATA_HOME=str(root/'data'),XDG_CACHE_HOME=str(root/'cache'),TMPDIR=str(root/'tmp'),APPIMAGE_EXTRACT_AND_RUN='1')
(root/'tmp').mkdir()
for name in ('APPDIR','APPIMAGE','ARGV0','LD_LIBRARY_PATH'):env.pop(name,None)
image=root/'manager-0.1.21.AppImage';shutil.copy2(repo/'dist/LinuxAppManager-x86_64.AppImage',image)
original=Path.home()/'.local/share/linux-app-manager/app/usr/bin/linux-app-manager'
before=hashlib.sha256(original.read_bytes()).hexdigest() if original.exists() else None
def run(args):
 p=subprocess.run([str(a) for a in args],env=env,cwd='/tmp',capture_output=True,text=True,timeout=60)
 print(p.stdout.strip());assert p.returncode==0,p.stderr
 return p
run([image,'--install-self'])
wrapper=root/'.local/bin/linux-app-manager';bundle=root/'data/linux-app-manager/app'
assert (bundle/'usr/lib/libadwaita-1.so.0').is_file()
image.rename(root/'hidden-release')
run([wrapper,'--help'])
print('PASS installed bundle starts with the source AppImage hidden')
releases=root/'releases';releases.mkdir();shutil.copy2(root/'hidden-release',releases/'manager-0.1.22.AppImage')
config=root/'config/linux-app-manager';(config/'sources.json').write_text(json.dumps([{'id':'com.procomputation.LinuxAppManager','name':'App Manager','kind':'appimage','package':'linux-app-manager','origin':{'type':'local','path':str(releases)}}]))
run([wrapper,'--install','com.procomputation.LinuxAppManager'])
assert (config/'versions/com.procomputation.LinuxAppManager').read_text()=='0.1.22'
assert wrapper.read_text().startswith('#!/bin/sh')
assert (bundle/'usr/lib/libadwaita-1.so.0').is_file()
shutil.rmtree(releases)
run([wrapper,'--help'])
assert (hashlib.sha256(original.read_bytes()).hexdigest() if original.exists() else None)==before
print('PASS self-update retained launcher and libraries; real installed copy unchanged')
print('Artifacts:',root)
