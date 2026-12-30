"""Run with the binary path and, on Windows, a fresh cargo new demo."""
from playwright.sync_api import sync_playwright
import sys, pathlib, subprocess, os
import hashlib, tempfile, urllib.request, zipfile, re

def hosted_temp():
    if (not __debug__ or os.environ.get('GITHUB_ACTIONS') != 'true'
            or os.environ.get('RUNNER_ENVIRONMENT') != 'github-hosted'
            or os.environ.get('GITHUB_REPOSITORY') != 'ziadkarem00/CacheScope'):
        raise RuntimeError('Windows fixture requires GitHub-hosted CacheScope CI')
    temp = pathlib.Path(os.environ['RUNNER_TEMP'])
    if temp.drive not in ('C:', 'D:') or not temp.is_absolute() or '..' in temp.parts:
        raise RuntimeError('Unsupported runner path')
    for p in reversed([temp,*temp.parents]):
        assert not p.is_junction() and not p.is_symlink()
    return temp

def inventory(root):
    result = {}
    for p in root.rglob('*'):
        assert not p.is_symlink() and not p.is_junction()
        result[p.relative_to(root)] = None if p.is_dir() else hashlib.sha256(p.read_bytes()).hexdigest()
    return result

if sys.platform == 'win32':
    temp = hosted_temp()
    assert pathlib.Path(sys.argv[2]) == temp / 'demo'
    assert pathlib.Path(sys.argv[1]) == pathlib.Path('portable/cachescope.exe')

from contextlib import contextmanager

@contextmanager
def running(exe):
    env=os.environ.copy()
    for key in ('CARGO_HOME','RUSTUP_HOME'):
        env.pop(key,None)
    app=subprocess.Popen([str(exe),"--no-browser"],stdout=subprocess.PIPE,text=True,env=env)
    try:
        yield app.stdout.readline().strip()
    finally:
        app.terminate()
        app.wait()

with sync_playwright() as pw, running(sys.argv[1]) as url:
    windows=sys.platform=='win32'
    browser=pw.chromium.launch(**({'channel':'msedge'} if windows else
                                  {'executable_path':os.environ.get('CHROME')}))
    page=browser.new_page(viewport={"width":1200,"height":900})
    page.set_default_timeout(8000)
    page.on('requestfailed',lambda req: print('Failed request', req.failure))
    page.on('pageerror',lambda exc: print('Page error',exc))
    page.goto(url)
    page.screenshot(path="welcome.png")
    def scan(path):
        page.fill('#root',str(path))
        page.click("form button")
        page.locator("form button:enabled").wait_for()
        print("Scan result",page.locator("output").inner_text())
    for path in [r'E:\dev\demo',r'\\host\share',r'C:\dev\..\demo']:
        scan(path)
        page.get_by_text('Blocked or changed',exact=False).wait_for()
    if windows:
        root=pathlib.Path(sys.argv[2])
        assert root.name=='demo'
        empty = root/'empty'
        empty.mkdir()
        scan(empty)
        page.get_by_text("This folder is empty.").wait_for()
        for name,kib in [('assets',1250),('fixtures',640),('docs',325)]:
            folder=root/name
            folder.mkdir()
            (folder/'sample.bin').write_bytes(bytes(kib*1024))
        unit=root/'target/debug/incremental'
        graph,=unit.glob('*/*/dep-graph.bin')
        protected=[root/'src/main.rs',root/'ocr.bin',root/'installer.exe',root/'unrelated.dat']
        for p in protected[1:]:
            p.write_bytes(b'keep')
        initial=[p.read_bytes() for p in protected]
        def choose():
            scan(root)
            radio=page.locator('input[type=radio]')
            radio.focus()
            page.keyboard.press('Space')
            assert radio.is_checked()
            assert page.locator('#preview').is_enabled()
        def blocked(reason=''):
            scan(root)
            page.get_by_text('No eligible',exact=False).wait_for()
            assert page.locator('#preview').is_disabled()
            assert page.locator('.why').count()==2
            assert reason in page.locator('#reasons').inner_text()
        for path in [graph,root/'target/debug/.cargo-lock']:
            with path.open('rb'):
                blocked('locked' if path==graph else 'build lock')
        shared=unit/'other'
        shared.mkdir()
        blocked('shared')
        shared.rename(root/'other')
        config=root/'.cargo'
        config.mkdir()
        (config/'config.toml').write_text('[build]\ntarget-dir = "../other"')
        blocked('configuration')
        config.rename(root/'settings')
        junction=root.parent/'junction'
        subprocess.run(['cmd','/c','mklink','/J',str(junction),str(root)],check=True)
        scan(junction)
        page.get_by_text('Blocked or changed',exact=False).wait_for()
        choose()
        assert page.locator('#rows .line').first.inner_text().startswith('target')
        assert page.locator('#choices').inner_text().find(str(graph.stat().st_size)+' bytes')>=0
        page.screenshot(path='scan.png',full_page=True)
        page.keyboard.press('Tab')
        assert page.locator('#preview:focus').count()==1
        page.keyboard.press('Enter')
        page.locator('dialog[open]').wait_for()
        assert page.locator('#cancel:focus').count()==1
        assert str(graph) in page.locator('#detail').inner_text()
        page.screenshot(path="preview.png")
        try:
            with graph.open('r+b'):
                raise AssertionError('Graph unexpectedly writable during preview')
        except PermissionError as error:
            assert error.winerror in (5, 32) or error.errno == 13
            print('Preview prevented concurrent modification')
        page.keyboard.press('Escape')
        page.get_by_text('Cancelled.',exact=False).wait_for()
        assert page.locator('#preview:focus').count()==1
        page.click('#preview')
        page.locator('dialog[open]').wait_for()
        page.click('#cancel')
        page.locator('form button:enabled').wait_for()
        assert graph.exists()
        print('Cancel preserved the selected graph')
        page.click('#preview')
        page.get_by_text('Preview expired.',exact=False).wait_for(timeout=35000)
        assert not page.locator('dialog').is_visible() and graph.exists()
        assert page.locator('#preview:focus').count()==1
        choose()
        with graph.open('ab') as f:
            f.write(b'changed')
        page.click('#preview')
        page.get_by_text('Blocked or changed',exact=False).wait_for()
        alias=root/'graph-link.bin'
        alias.hardlink_to(graph)
        blocked()
        assert graph.exists() and [p.read_bytes() for p in protected]==initial

        def confirm_one(exe, label):
            fixture = pathlib.Path(tempfile.mkdtemp(prefix='cs-', dir=temp))
            assert fixture.parent == temp and not fixture.is_junction()
            project = fixture / 'demo'
            subprocess.run(['cargo', '+1.90.0', 'new', '--vcs', 'none', str(project)], check=True)
            subprocess.run(['cargo', '+1.90.0', 'build'], cwd=project, check=True,
                           env={**os.environ,'CARGO_INCREMENTAL':'1'})
            graph, = (project/'target/debug/incremental').glob('*/*/dep-graph.bin')
            assert graph.read_bytes().startswith(b'RSIC') and graph.stat().st_nlink == 1
            for name in ('ocr/model.bin','target/release/demo.exe','installer/setup.exe',
                         'unrelated/data.txt','src/keep.txt','other/dep-graph.bin'):
                p = project/name
                p.parent.mkdir(parents=True,exist_ok=True)
                with p.open('xb') as f:
                    f.write(os.urandom(64))
            before = inventory(project)
            expected = graph.stat().st_size
            with running(exe) as endpoint:
                assert endpoint.startswith('http://127.0.0.1:')
                page.goto(endpoint)
                scan(project)
                radio = page.locator('input[type=radio]')
                assert radio.count() == 1
                radio.check()
                page.click('#preview')
                page.locator('dialog[open]').wait_for()
                detail = page.locator('#detail').inner_text()
                assert detail.split(' · Estimated ',1)[0] == str(graph), detail
                with page.expect_response(lambda r:r.request.method=='POST' and r.url==endpoint) as response:
                    page.click('#confirm')
                page.get_by_text('Removed one file',exact=False).wait_for()
                ok, estimate, observed = response.value.text().split('\t')
                assert ok=='OK' and int(estimate)==expected
                assert re.fullmatch(r'-?\d+', observed)
                report = page.locator('output').inner_text()
                assert 'Estimated ' in report and 'change in bytes '+observed+'.' in report
                assert not graph.exists()
                del before[graph.relative_to(project)]
                assert inventory(project)==before
                print(f'PASS {label}: removed only {graph.relative_to(project)}; '
                      f'estimated_file_bytes={expected} observed_volume_delta_bytes={observed} '
                      f'preserved_entries={len(before)}')
                print('Source, OCR, release, installer and unrelated sentinels intact')

        confirm_one(sys.argv[1], 'fresh ZIP')
        archive = pathlib.Path(tempfile.mkdtemp(prefix='cs-release-',dir=temp))/'published.zip'
        release = 'https://github.com/ziadkarem00/CacheScope/releases/download/v0.1.0/CacheScope-win64.zip'
        with urllib.request.urlopen(release,timeout=30) as response:
            data = response.read(1000000)
        assert hashlib.sha256(data).hexdigest()=='1f1ed9971c8be4687c0952e6e28bc05f1889bffaf0d4ade97ce99b552db57875'
        archive.write_bytes(data)
        with zipfile.ZipFile(archive) as z:
            exe = z.extract('cachescope.exe',archive.parent)
        confirm_one(exe, 'published v0.1.0')
    browser.close()
