#!/usr/bin/env python3
"""Isolated GTK/API/CLI acceptance checks; requires gtk4-broadwayd and debug build."""
import json
import os
from pathlib import Path
import shutil
import socket
import signal
import subprocess
import tempfile
import time
import threading
import urllib.error
import urllib.request

REPO = Path(__file__).resolve().parent.parent
BINARY = Path(os.environ.get('LAM_SMOKE_BINARY', str(REPO / 'target/debug/linux-app-manager')))
ROOT = Path(tempfile.mkdtemp(prefix='smoke-', dir=REPO / 'target'))
(ROOT / 'tmp').mkdir()
ENV = dict(os.environ, TMPDIR=str(ROOT / 'tmp'), HOME=str(ROOT), XDG_CONFIG_HOME=str(ROOT / 'config'),
           XDG_DATA_HOME=str(ROOT / 'data'), XDG_CACHE_HOME=str(ROOT / 'cache'),
           GDK_BACKEND='broadway', BROADWAY_DISPLAY=':47', LAM_NONUNIQUE='1',
           LAM_UI_SANDBOX='1', GTK_A11Y='none')
for name in ('APPIMAGE', 'APPDIR', 'ARGV0', 'GITHUB_TOKEN', 'GH_TOKEN'):
    ENV.pop(name, None)
CONFIG = ROOT / 'config/linux-app-manager'
CONFIG.mkdir(parents=True)
with socket.socket() as sock:
    sock.bind(('127.0.0.1', 0))
    PORT = sock.getsockname()[1]
KEY = 'isolated-smoke-test-key-0123456789'
(CONFIG / 'api-key').write_text(KEY)
(CONFIG / 'api-key').chmod(0o600)
(CONFIG / 'settings.json').write_text(json.dumps({'api_enabled': True, 'api_port': PORT}))
log = (ROOT / 'gui.log').open('w')
broadway = subprocess.Popen(['gtk4-broadwayd', '--address=127.0.0.1', '--port=18047', ':47'], stdout=log, stderr=log)
app = None

def request(method, path, body=None):
    req = urllib.request.Request(f'http://127.0.0.1:{PORT}/api{path}',
        data=json.dumps(body).encode() if body is not None else None,
        headers={'X-API-Key': KEY, 'Content-Type': 'application/json'}, method=method)
    with urllib.request.urlopen(req, timeout=30) as response:
        return json.load(response)

try:
    time.sleep(.3)
    assert broadway.poll() is None, 'Broadway failed to start'
    build = subprocess.run(['cargo', 'test', '--offline', '--no-run', '--message-format=json'], cwd=REPO,
                           capture_output=True, text=True, check=True)
    artifacts = [json.loads(line) for line in build.stdout.splitlines() if line.startswith('{')]
    testbin = next(item['executable'] for item in artifacts
                   if item.get('reason') == 'compiler-artifact' and item.get('profile', {}).get('test') and item.get('executable'))
    result = subprocess.run([str(testbin), '--exact', 'ui_tests::edits_preserve_identity_origins_and_terminal_flag', '--ignored', '--nocapture'],
                            env=ENV, capture_output=True, text=True, timeout=30)
    assert result.returncode == 0, result.stdout + result.stderr
    print('PASS GTK source edits across all origins, stable IDs, terminal flags, sorting/search, light/dark')

    releases = ROOT / 'releases'
    releases.mkdir()
    shutil.copy('/bin/true', releases / 'demo-2')
    localbin = ROOT / '.local/bin'
    localbin.mkdir(parents=True, exist_ok=True)
    versions = CONFIG / 'versions'
    versions.mkdir(exist_ok=True)
    def source(appid, path):
        return dict(id=appid, name=appid, kind='bin', cli=True,
                    origin={'type':'local', 'path':str(path)}, auto_update=False)
    sources = [source('demo', releases), source('absent', releases), source('broken', ROOT / 'missing')]
    for appid in ('demo', 'broken'):
        shutil.copy('/bin/true', localbin / appid)
        (versions / appid).write_text('1')
    (CONFIG / 'sources.json').write_text(json.dumps(sources))
    ENV['PATH'] = str(localbin) + ':' + os.environ['PATH']
    app = subprocess.Popen([str(BINARY)], env=ENV, stdout=log, stderr=log, start_new_session=True)
    for _ in range(100):
        try:
            status = request('GET', '/status')
            break
        except (OSError, urllib.error.URLError):
            time.sleep(.1)
    else:
        raise AssertionError('API did not start')
    assert status['version'] == '0.1.21'
    # Keep a catalog pass in flight long enough to check overlapping batches.
    slow_query = localbin / 'dpkg-query'
    slow_query.write_text('#!/bin/sh\nsleep .15\nexec /usr/bin/dpkg-query "$@"\n')
    slow_query.chmod(0o755)
    batch = {}
    thread = threading.Thread(target=lambda: batch.update(request('POST', '/update-all', {})))
    thread.start()
    for _ in range(100):
        if request('GET', '/status')['updating_all']:
            break
        time.sleep(.01)
    else:
        raise AssertionError('Batch did not become active')
    try:
        request('POST', '/update-all', {})
        raise AssertionError('Overlapping batch was accepted')
    except urllib.error.HTTPError as error:
        assert error.code == 409
    thread.join(timeout=30)
    assert not thread.is_alive()
    result = batch
    assert result['updated'] == ['demo'], result
    assert len(result['failed']) == 1 and result['failed'][0]['name'] == 'broken', result
    assert not (localbin / 'absent').exists()
    assert (versions / 'demo').read_text() == '2'
    assert request('GET', '/status')['in_flight'] == []
    print('PASS Update-all updates installed app, skips absent app, reports failures, rejects overlap; status stays responsive')
    edited = request('PATCH', '/apps/demo', {'name':'Renamed', 'cli':True})['source']
    assert edited['id'] == 'demo' and edited['origin']['type'] == 'local'
    request('POST', '/settings', {'theme':'dark'})
    assert request('GET', '/settings')['theme'] == 'dark'
    assert json.loads((CONFIG / 'settings.json').read_text())['theme'] == 'dark'
    print('PASS API edits and persisted appearance')
    os.killpg(app.pid, signal.SIGTERM)
    app.wait(timeout=10)
    app = None
    notifier = localbin / 'notify-send'
    notifier.write_text('#!/bin/sh\nprintf "%s\\n" "$*" > "$HOME/notification"\n')
    notifier.chmod(0o755)
    sources[2]['auto_update'] = True
    (CONFIG / 'sources.json').write_text(json.dumps(sources))
    env = dict(ENV, PATH=str(localbin) + ':' + os.environ['PATH'])
    result = subprocess.run([str(BINARY), '--auto-update'], env=env, capture_output=True, text=True, timeout=30)
    assert result.returncode != 0, result.stdout
    assert 'broken' in (ROOT / 'notification').read_text()
    print('PASS failed headless update returns failure and sends a desktop notification')
    print('All isolated smoke checks passed.')
finally:
    if app is not None:
        os.killpg(app.pid, signal.SIGTERM)
        app.wait(timeout=10)
    broadway.terminate()
    broadway.wait(timeout=10)
    log.close()
    print(f'Artifacts: {ROOT}')
