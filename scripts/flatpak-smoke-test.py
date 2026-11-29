#!/usr/bin/env python3
"""Real Flatpak integration check against an isolated local remote; requires flatpak on PATH."""
import os, subprocess, tempfile, json
from pathlib import Path
repo=Path(__file__).resolve().parent.parent; root=Path(tempfile.mkdtemp(prefix='flatpak-real-', dir=repo/'target'))
env=dict(os.environ, HOME=str(root), XDG_CONFIG_HOME=str(root/'config'), XDG_DATA_HOME=str(root/'data'), XDG_CACHE_HOME=str(root/'cache'))
for k in ('APPDIR','APPIMAGE','ARGV0'):env.pop(k,None)
def run(args):
 p=subprocess.run(args,env=env,text=True,stdout=subprocess.PIPE,stderr=subprocess.STDOUT)
 print(p.stdout[-3000:]); p.check_returncode(); return p.stdout.strip()
f=lambda *args:run(['flatpak',*args])
remote=root/'repo'
runtime=root/'runtime'; (runtime/'usr').mkdir(parents=True);(runtime/'files').mkdir()
(runtime/'metadata').write_text('[Runtime]\nname=org.example.LamRuntime\nruntime=org.example.LamRuntime/x86_64/stable\nsdk=org.example.LamRuntime/x86_64/stable\n')
f('build-export','--runtime',str(remote),str(runtime),'stable')
app=root/'app';(app/'files/bin').mkdir(parents=True)
(app/'metadata').write_text('[Application]\nname=org.example.LamApp\nruntime=org.example.LamRuntime/x86_64/stable\nsdk=org.example.LamRuntime/x86_64/stable\ncommand=lam-test\n')
(app/'files/bin/lam-test').write_text('#!/bin/sh\nexit 0\n');(app/'files/bin/lam-test').chmod(0o755)
f('build-finish',str(app))
f('build-export',str(remote),str(app),'stable')
f('remote-add','--user','--no-gpg-verify','lam-fixture',remote.as_uri())
config=root/'config/linux-app-manager';config.mkdir(parents=True)
(config/'sources.json').write_text(json.dumps([{'id':'flatpak-test','name':'Flatpak test','kind':'flatpak','origin':{'type':'flatpak','remote':'lam-fixture','app':'org.example.LamApp','system':False}}]))
lam=str(repo/'target/debug/linux-app-manager')
run([lam,'--install','flatpak-test'])
first=f('info','--user','--show-commit','org.example.LamApp')
assert 'Up to date' in run([lam,'--list'])
(app/'files/bin/lam-test').write_text('#!/bin/sh\n# new revision\nexit 0\n')
f('build-export',str(remote),str(app),'stable')
assert '→' in run([lam,'--list'])
run([lam,'--install','flatpak-test'])
second=f('info','--user','--show-commit','org.example.LamApp')
assert first!=second
assert 'Up to date' in run([lam,'--list'])
f('uninstall','--user','--noninteractive','-y','org.example.LamApp')
print('PASS real Flatpak install, commit-based update detection, update, uninstall; isolated home:',root)
