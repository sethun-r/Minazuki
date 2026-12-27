"""Run with a Rust fixtures export of the user's Cosmo v1.02 ZIP. No online services."""
import time, mimetypes, json, os, pathlib, shutil, sys, urllib.parse
from playwright.sync_api import sync_playwright

root = pathlib.Path(__file__).resolve().parents[1]
folder = pathlib.Path(sys.argv[1]).resolve()
paper, = json.loads((folder/'catalog.json').read_text(encoding='utf-8-sig'))
assert paper['Cosmo'] and paper['music'] and not paper['onlineLyrics']
paper_id = paper['id']
web_index=json.loads((folder/paper_id/'assets.json').read_text())
origin = paper_id+'.paper.example'
assets = {origin:folder/paper_id, 'minazuki.example':root}
csp = "default-src 'self' data: blob:; script-src 'self' 'unsafe-inline'; style-src 'self' 'unsafe-inline'; connect-src 'self' blob: data:; object-src 'none'; frame-src 'none'; base-uri 'none'; form-action 'none'; worker-src 'none'; frame-ancestors https://minazuki.example"
queries, external, errors = [], [], []

def serve(route):
    uri = urllib.parse.urlsplit(route.request.url)
    base = assets.get(uri.hostname)
    if not base:
        external.append(route.request.url)
        route.abort()
        return
    if uri.hostname==origin and uri.path=='/__minazuki/lyrics':
        queries.append(uri.query)
        route.fulfill(json=[dict(trackName='Test Song',duration=194,
                            syncedLyrics='[00:01.00]Start\n[00:11.00]Second line\n[00:32.00]End')])
        return
    rel=urllib.parse.unquote(uri.path).lstrip('/')
    path=(base/(web_index.get(rel,'missing')+'.asset' if uri.hostname==origin else rel)).resolve()
    if not path.is_file() or base not in path.parents:
        route.fulfill(status=404,body='')
        return
    headers = {'content-security-policy':csp} if uri.hostname==origin and rel.endswith('.html') else {}
    route.fulfill(path=str(path),headers=headers,content_type=mimetypes.guess_type(rel)[0])

def scene(page, p, paused=False):
    page.evaluate("x=>emit(x)",dict(type='scene',paper=p,settings={},paused=paused,neutral=True,red=False))

def send(page, data, key=paper_id):
    page.evaluate("x=>emit(x)",dict(type='music',id=key,data=data))

def wait(view, expression, arg=None):
    end=time.monotonic()+8
    while time.monotonic()<end:
        if view.evaluate(expression,arg):return
        view.wait_for_timeout(60)
    raise AssertionError((expression,errors,external))

def frame(page):
    page.locator('iframe').last.wait_for()
    wait(page,"document.querySelector('iframe:last-child')?.parentElement.style.opacity==='1' && document.querySelectorAll('iframe').length===1")
    # During a crossfade, Chromium may still report the outgoing frame by URL.
    f=page.locator('iframe').element_handle().content_frame()
    assert f and f.url.startswith(paper['Url']+'?minazuki=cosmo')
    f.wait_for_selector('#cp-gear')
    assert page.locator('iframe').last.get_attribute('sandbox')=='allow-scripts allow-same-origin'
    assert "microphone 'none'" in page.locator('iframe').last.get_attribute('allow')
    assert f.evaluate("typeof window.dh?.onAudio==='function' && !document.querySelector('.cp-note')")
    return f

with sync_playwright() as pw:
    browser=pw.chromium.launch(executable_path=os.environ.get('CHROMIUM') or shutil.which('chromium'),
                               args=['--enable-unsafe-swiftshader','--use-angle=swiftshader','--site-per-process'])
    context=browser.new_context(viewport={'width':1240,'height':780})
    context.route('**/*',serve)
    context.add_init_script(path=str(root/'wallpaper/js/web-pause.js'))
    context.add_init_script("""if(window===top){window.chrome=window.chrome||{};window.events=[];
      window.chrome.webview={postMessage:x=>events.push(x),addEventListener:(_,f)=>window.emit=x=>f({data:x})};}""")
    def view(name):
        page=context.new_page()
        page.set_default_timeout(8500)
        page.on('pageerror',lambda e:errors.append(str(e)))
        # Chromium reports the explicit deny list on a sandboxed iframe.
        page.on('console',lambda e:errors.append(e.text) if e.type=='error' and
                not e.text.startswith('Potential permissions policy violation:') else None)
        page.goto('https://minazuki.example/'+name+'/index.html')
        return page
    desk=view('wallpaper')
    scene(desk,paper)
    f=frame(desk)
    f.wait_for_selector('#player.is-idle')
    cover=desk.evaluate("""()=>{let c=document.createElement('canvas'),g=c.getContext('2d');
      g.fillStyle='orange';g.fillRect(0,0,300,150);g.fillStyle='teal';g.fillRect(25,25,250,90);
      return c.toDataURL('image/jpeg');}""")
    track=dict(title='Test Song',artist='Test Artist',albumTitle='Test Album',thumbnail=cover,status='playing')
    timeline=dict(duration=194,position=12,status='paused')
    send(desk,dict(track=track),'f'*32)
    desk.wait_for_timeout(250)
    assert f.locator('#player.is-idle').count()==1
    send(desk,dict(track=track))
    f.wait_for_selector('#player.has-art.is-playing')
    send(desk,dict(timeline=timeline))
    f.wait_for_selector('#player.is-paused')
    wait(f,"""()=>document.querySelector('#title').textContent==='Test Song'&&
        document.querySelector('#tCur').textContent==='0:12'&&document.querySelector('#tDur').textContent==='3:14'""")
    assert f.locator('#artist').text_content()=='Test Artist' and f.locator('#album').text_content()=='Test Album'
    f.evaluate("""()=>{const old=Analyzer.onAudio;Analyzer.onAudio=(a,t)=>{window.received=Array.from(a);old(a,t);};}""")
    send(desk,dict(audio=[0]*10+[55000]+[0]*89+[45777]+[0]*27))
    wait(f,"window.received?.length===128&&received[10]>.5&&received[100]>.5&&received[11]===0")
    desk.wait_for_timeout(1100)
    assert not queries and not external
    assert 'Demo Artist' not in f.locator('body').inner_text()
    print('Actual Cosmo package, idle state, target isolation, cover, status, position, 128 bands and offline default passed.',flush=True)
    f.click('#cp-gear')
    panel=f.locator('#cp-panel.open')
    panel.wait_for()
    panel.hover()
    desk.mouse.wheel(0,520)
    wait(f,"document.querySelector('#cp-panel').scrollTop>0")
    f.click('#cp-gear')
    scene(desk,paper,True)
    send(desk,dict(track=None))
    desk.wait_for_timeout(160)
    assert f.locator('#player.has-track').count()==1
    scene(desk,paper)
    send(desk,dict(track=None))
    f.wait_for_selector('#player.is-idle')
    print('Gear, panel scrolling, pause, resume and clearing playback passed.',flush=True)

    ui=view('ui')
    options=dict(sliders={},neutral=True,source='auto',performance='mono',pauseFull=True,papers=[paper],
                 silentPaper=paper_id,turboPaper=paper_id,performancePaper=paper_id)
    state=dict(type='status',options=options,activeId=paper_id,red=False,mode='Silent',source='Power plan',style=paper['name'],
               startup=True,saveState='Saved',status='Running',notice='',importNumber=0)
    state['liveControls']=json.loads((folder/'controls.json').read_text())[paper_id]
    ui.evaluate("x=>emit(x)",state)
    preview=frame(ui)
    assert ui.locator('#music').is_checked() and not ui.locator('#onlineLyrics').is_checked()
    assert ui.evaluate("events.some(e=>e.type==='musicPreview'&&e.key.length===32)")
    send(ui,dict(track=track,timeline=timeline))
    preview.wait_for_selector('#player.has-art.is-paused')
    preview.click('#cp-gear')
    preview.locator('#cp-panel input[type=range]').first.focus()
    old=preview.evaluate("localStorage.getItem('cosmoplayer.settings.v1')")
    old_controls=f.evaluate("Array.from(document.querySelectorAll('#cp-panel input[type=range]'),n=>n.value)")
    ui.keyboard.press('ArrowLeft')
    if old==preview.evaluate("localStorage.getItem('cosmoplayer.settings.v1')"):ui.keyboard.press('ArrowRight')
    new=preview.evaluate("localStorage.getItem('cosmoplayer.settings.v1')")
    assert old!=new
    wait(f,"v=>localStorage.getItem('cosmoplayer.settings.v1')===v",arg=new)
    wait(f,"values=>Array.from(document.querySelectorAll('#cp-panel input[type=range]'),n=>n.value).some((v,i)=>v!==values[i])",arg=old_controls)
    preview.click('#cp-gear')
    ui.click('[data-tab=art]')
    assert ui.is_visible('#property-playerscale') and ui.is_hidden('#sliders')
    ui.focus('#property-playerscale')
    ui.keyboard.press('ArrowRight')
    assert ui.evaluate("events.at(-1)")==dict(type='paper',key='property:playerscale',message=paper_id,value='101')
    wait(preview, "JSON.parse(localStorage.getItem('cosmoplayer.settings.v1')).playerscale===101")
    wait(f, "JSON.parse(localStorage.getItem('cosmoplayer.settings.v1')).playerscale===101")
    assert frame(ui)==preview
    print('Cosmo player scale updated from Appearance without a reload.',flush=True)
    if os.environ.get('SHOTS'):ui.screenshot(path=os.path.join(os.environ['SHOTS'],'live-cosmo.png'))
    ui.click('#onlineLyrics')
    wait(ui,"document.querySelector('iframe[src$=\"lyrics=1\"]')")
    preview=frame(ui)
    send(ui,dict(track=track,timeline=timeline))
    preview.wait_for_selector('#lyrics.on')
    # Cosmo marks the panel visible before a 200 ms lyric swap. Check the
    # current line, since the same text may also appear as the next lyric.
    wait(preview, "document.querySelector('#lyCur')?.textContent==='Second line'")
    assert queries==[''] and not external
    if os.environ.get('SHOTS'):ui.screenshot(path=os.path.join(os.environ['SHOTS'],'cosmo-preview.png'))
    ui.click('#music')
    wait(ui,"document.querySelector('iframe[src*=\"music=0\"]')")
    preview=frame(ui)
    send(ui,dict(track=track))
    ui.wait_for_timeout(500)
    assert preview.locator('#player.is-idle').count()==1 and ui.locator('#onlineLyrics').is_disabled()
    assert ui.evaluate("events.filter(e=>e.type==='musicPreview').at(-1).key===''")
    ui.click('[data-tab=papers]')
    ui.click('[data-id=""]')
    assert not ui.locator('#musicControls').is_visible()
    scene(desk,None)
    # The preview is foreground. Chromium may defer the desktop's fade timer.
    assert desk.evaluate("Array.from(document.querySelectorAll('iframe')).every(f=>f.style.pointerEvents==='none')")
    wait(desk,"document.querySelectorAll('iframe').length===0")
    assert not errors,errors
    assert not external,external
    print('Settings preview, shared settings, opt-in timed lyrics, disabling media and built-in isolation passed.',flush=True)
    browser.close()
