"""Run with the binary path and, on Windows, a fresh cargo new demo."""
from playwright.sync_api import sync_playwright
import sys, pathlib, subprocess, os
from contextlib import contextmanager

@contextmanager
def running():
    env=os.environ.copy()
    for key in ('CARGO_HOME','RUSTUP_HOME'):
        env.pop(key,None)
    app=subprocess.Popen([sys.argv[1],"--no-browser"],stdout=subprocess.PIPE,text=True,env=env)
    try:
        yield app.stdout.readline().strip()
    finally:
        app.terminate()
        app.wait()

with sync_playwright() as pw, running() as url:
    windows=sys.platform=='win32'
    browser=pw.chromium.launch(**({'channel':'msedge'} if windows else
                                  {'executable_path':os.environ.get('CHROME')}))
    page=browser.new_page(viewport={"width":1200,"height":900})
    page.set_default_timeout(8000)
    page.on('response',lambda res: print(res.text()[:500]) if res.request.method=='POST' else None)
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
        unit=root/'target/debug/incremental'
        graph,=unit.glob('*/*/dep-graph.bin')
        protected=[root/'src/main.rs',root/'ocr.bin',root/'installer.exe',root/'unrelated.dat']
        for p in protected[1:]:
            p.write_bytes(b'keep')
        initial=[p.read_bytes() for p in protected]
        def choose():
            scan(root)
            page.locator('input[type=radio]').check()
        def blocked():
            scan(root)
            page.get_by_text('No eligible',exact=False).wait_for()
            assert page.locator('#preview').is_disabled()
        for path in [graph,root/'target/debug/.cargo-lock']:
            with path.open('rb'):
                blocked()
        shared=unit/'other'
        shared.mkdir()
        blocked()
        shared.rename(root/'other')
        config=root/'.cargo'
        config.mkdir()
        (config/'config.toml').write_text('[build]\ntarget-dir = "../other"')
        blocked()
        config.rename(root/'settings')
        junction=root.parent/'junction'
        subprocess.run(['cmd','/c','mklink','/J',str(junction),str(root)],check=True)
        scan(junction)
        page.get_by_text('Blocked or changed',exact=False).wait_for()
        choose()
        page.click('#preview')
        page.locator('dialog[open]').wait_for()
        page.screenshot(path="preview.png")
        page.click('#cancel')
        page.locator('form button:enabled').wait_for()
        choose()
        with graph.open('ab') as f:
            f.write(b'changed')
        page.click('#preview')
        page.get_by_text('Blocked or changed',exact=False).wait_for()
        assert graph.exists() and [p.read_bytes() for p in protected]==initial
    browser.close()
