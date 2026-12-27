"""Pass an exported test catalog directory. Fixtures in order: MP4, WebM, GIF, WebP, HTML ZIP."""
import json,os,pathlib,sys,urllib.parse as url,mimetypes,shutil,re
from playwright.sync_api import sync_playwright
root=pathlib.Path(__file__).resolve().parents[1]
folder=pathlib.Path(sys.argv[1]).resolve()
catalog=json.loads((folder/'catalog.json').read_text(encoding='utf-8-sig'))
assert len(catalog)==5
for p,title in zip(catalog,['H.264 sample','WebM sample','GIF sample','WebP sample','ASCII project']):p['name']=title
mp4,video,gif,webp,web=catalog
assets={p['id']+'.paper.example':folder/p['id'] for p in catalog}
assets['minazuki.example']=root
web_base=folder/web['id']
web_index=json.loads((web_base/'assets.json').read_text())
def check(tab,expr,arg=None,timeout=7000):
    import time
    until=time.monotonic()+timeout/1000
    while time.monotonic()<until:
        if tab.evaluate(expr,arg):return
        tab.wait_for_timeout(60)
    raise AssertionError(expr+" timed out")
def intercept(route):
    uri=url.urlsplit(route.request.url)
    base=assets.get(uri.hostname);rel=url.unquote(uri.path).lstrip('/')
    original=rel
    if base==web_base:rel=web_index.get(rel,'missing')+'.asset'
    if not base or not (base/rel).is_file() or base not in (base/rel).resolve().parents:
        route.fulfill(status=404,body='');return
    f=base/rel
    data=f.read_bytes()
    mime=mimetypes.guess_type(original)[0] or 'application/octet-stream'
    headers={'content-type':mime,'cache-control':'no-store','accept-ranges':'bytes','x-content-type-options':'nosniff'}
    if uri.hostname!='minazuki.example' and mime=='text/html':
        headers['content-security-policy']="default-src 'self' data: blob:; script-src 'self' 'unsafe-inline'; style-src 'self' 'unsafe-inline'; connect-src 'self' blob: data:; object-src 'none'; frame-src 'none'; base-uri 'none'; form-action 'none'; worker-src 'none'; frame-ancestors https://minazuki.example"
    rng=route.request.headers.get('range','')
    if rng:
        match=re.search(r'bytes=(\d+)-(\d*)',rng)
        start,end=int(match[1]),min(int(match[2] or len(data)),len(data)-1)
        headers['content-range']=f'bytes {start}-{end}/{len(data)}'
        data=data[start:end+1]
    route.fulfill(status=206 if rng else 200,headers=headers,body=data)
with sync_playwright() as pw:
    browser=pw.chromium.launch(executable_path=os.environ.get("CHROMIUM") or shutil.which("chromium"),args=['--enable-unsafe-swiftshader','--use-angle=swiftshader'])
    page=browser.new_page(viewport={'width':1020,'height':708})
    errors=[]
    page.on('pageerror',lambda e:errors.append(str(e)))
    page.on('console',lambda e:print(e.type,e.text[:180],flush=True) if e.type=='error' else None)
    page.route('**/*',intercept)
    page.add_init_script(path=str(root/'wallpaper/js/web-pause.js'))
    page.add_init_script('''if(window===top){window.chrome=window.chrome||{};window.events=[];window.chrome.webview={postMessage:x=>events.push(x),addEventListener:(_,f)=>window.emit=x=>f({data:x})};}''')
    page.goto('https://minazuki.example/wallpaper/index.html')
    def send(p,paused=False,red=False):
        page.evaluate("data=>emit(data)",dict(type='scene',red=red,neutral=True,settings={},paused=paused,paper=p))
    def loaded(p):
        check(page,"id=>events.some(e=>e.type==='mediaReady'&&e.key===id)",arg=p['id'],timeout=6500)
    page.evaluate("""()=>{const get=HTMLCanvasElement.prototype.getContext;
        window.builtInContexts=0;
        HTMLCanvasElement.prototype.getContext=function(k,...args){
            if(k==='webgl2')builtInContexts++;
            return get.call(this,k,...args);
        };
    }""")
    send(gif);loaded(gif);page.wait_for_timeout(550)
    assert page.evaluate("builtInContexts===0 && document.querySelector('canvas').style.visibility==='hidden'")
    page.evaluate("window.events.length=0")
    send(None)
    check(page,"events.some(e=>e.type==='painted')")
    assert page.evaluate("builtInContexts===1")
    print("An imported wallpaper starts with no built-in WebGL allocations.",flush=True)
    h264=page.evaluate('''document.createElement('video').canPlayType('video/mp4; codecs="avc1.42E01E"')''')
    print('H.264 available:',repr(h264),flush=True)
    if h264:
        send(mp4);loaded(mp4);check(page,"document.querySelector('video').currentTime>0.08")
    send(video);loaded(video);page.wait_for_timeout(550)
    assert page.evaluate('''()=>{let v=document.querySelector('video');return v.loop&&v.muted&&!v.paused&&v.currentTime>0.02}''')
    page.evaluate("window.v=document.querySelector('video');window.loops=0;v.addEventListener('timeupdate',()=>{if(v.currentTime<0.3)loops++;})")
    video.update(rate=175,brightness=80,fit='contain',colors=True)
    send(video,red=True)
    assert page.evaluate("v===document.querySelector('video')&&v.playbackRate===1.75&&v.style.objectFit==='contain'&&v.parentElement.style.filter.includes('sepia')")
    check(page,"loops>0",timeout=4500)
    send(video,paused=True)
    assert page.evaluate("v.paused")
    send(video);check(page,"!v.paused")
    print('Video loop, pause, resume, live speed, tint and fit passed.',flush=True)
    for p in (gif,webp):
        send(p);loaded(p);page.wait_for_timeout(450)
        assert page.evaluate("document.querySelector('.mediaLayer img').naturalWidth>0")
        send(p,paused=True)
        assert page.evaluate("!!document.querySelector('.mediaLayer canvas')")
        send(p)
    send(web);loaded(web);page.wait_for_timeout(750)
    frame=page.frames[-1]
    assert frame.url==web['Url'] and frame.locator('canvas').count()==1
    check(frame,'typeof t!=="undefined" && t>0')
    assert frame.evaluate("state===0")
    send(dict(web,mouseInteraction=False))
    page.mouse.click(400,250)
    assert frame.evaluate("state===0")
    send(web)
    page.wait_for_timeout(160)
    page.mouse.click(400,250)
    check(frame,'state===1 || state===2')
    print('Original ASCII ZIP received clicks only with mouse interaction on.',flush=True)
    send(web,paused=True);page.wait_for_timeout(200)
    pos=frame.evaluate('t')
    page.wait_for_timeout(250);assert frame.evaluate('t')==pos
    send(web)
    # Wait for an actual resumed frame, including on software WebGL.
    check(frame,"old=>t>old",arg=pos)
    send(dict(web,properties={'speed':148,'particles':35}))
    check(frame,'opts.speed===148 && opts.particles===35')
    assert frame==page.frames[-1]
    print('Web project settings applied to the existing desktop frame.')
    print('Animated images and original HTML ZIP rendered. Web pause and resume passed.',flush=True)
    send(gif);send(video);send(None,red=True);page.wait_for_timeout(650)
    assert page.locator('.mediaLayer').count()==0 and page.locator('canvas').is_visible()
    invalid=dict(video,Url=video['Url'].replace('wallpaper.webm','bad.webm'))
    send(invalid);check(page,"events.some(e=>e.type==='mediaError')",timeout=5000)
    assert page.locator('canvas').is_visible()
    print('Rapid switching and missing file fallback passed.')
    page.goto('https://minazuki.example/ui/index.html')
    spec=dict(type='status',options=dict(sliders=dict(speed=100,transition=100,motion=100,fps=60,size=6,density=100,glow=100,light=100,fog=100,particles=100,blood=100),neutral=True,source='auto',performance='mono',pauseFull=True,papers=[video,web],silentPaper='',turboPaper=video['id'],performancePaper=''),activeId='',red=False,mode='Silent',source='Power plan',style='Monochrome',startup=True,saveState='Saved',status='Running',notice='',importNumber=0)
    page.evaluate('t=>emit(t)',spec)
    web['locked']=True
    page.evaluate('t=>emit(t)',spec)
    page.click('#collection button:nth-child(3)')
    assert page.is_visible('#blockedHint') and page.is_disabled('#useAll')
    assert page.locator('iframe').count()==0
    assert page.evaluate("['silent','performance','turbo'].every(mode=>document.getElementById(mode+'Paper').options[2].disabled)")
    print('Windows blocked legacy web preview and power-mode assignment.')
    web['locked']=False
    page.evaluate('t=>emit(t)',spec)
    page.click('#add');assert page.evaluate("events.at(-1).type==='import'")
    page.click('#collection button:nth-child(2)')
    check(page,"document.querySelector('video')?.currentTime>0.05")
    page.wait_for_timeout(650)
    if os.environ.get('SHOTS'):page.screenshot(path=os.path.join(os.environ['SHOTS'],'video.png'))
    page.select_option('#fit','fill');assert page.evaluate("events.at(-1).key==='fit'&&events.at(-1).value==='fill'")
    page.click('#colors');assert page.evaluate("events.at(-1).key==='colors'")
    page.click('#useAll')
    assert page.evaluate("events.at(-1).type==='assign'&&events.at(-1).key==='all'&&events.at(-1).value") == video['id']
    page.select_option('#turboPaper',web['id'])
    assert page.evaluate("events.at(-1).key==='turbo'&&events.at(-1).value")==web['id']
    page.click('#collection button:nth-child(3)');page.click('#remove')
    assert page.evaluate("events.at(-1).type==='remove'&&events.at(-1).value")==web['id']
    print('Library actions passed.')
    # Selecting a card for inspection must never divert Appearance away
    # from the active power mode, even if a new import is being previewed.
    spec.update(activeId=video['id'],style=video['name'])
    page.evaluate('x=>emit(x)',spec)
    page.click('[data-tab=art]')
    assert page.inner_text('#liveName')==video['name']
    assert page.is_hidden('#sliders') and page.is_visible('#art #rate')
    check(page,"document.querySelectorAll('.mediaLayer').length===1 && document.querySelector('video')?.parentNode.style.opacity==='1' && document.querySelector('video').currentTime>0.02")
    page.evaluate("window.previewVideo=document.querySelector('video')")
    page.focus('#contrast');page.keyboard.press('ArrowRight')
    assert page.evaluate("events.at(-1)")==dict(type='paper',key='contrast',value='101',message=video['id'])
    assert page.evaluate("previewVideo===document.querySelector('video')&&previewVideo.parentNode.style.filter.includes('contrast(1.01)')")
    page.click('#reset')
    assert page.evaluate("events.at(-1).key==='resetAppearance'&&events.at(-1).message") == video['id']
    controls=json.loads((folder/'controls.json').read_text())
    spec.update(activeId=web['id'],style=web['name'],mode='Turbo',liveControls=controls[web['id']])
    page.evaluate('x=>emit(x)',spec)
    assert page.is_hidden('#rate') and page.is_hidden('#fit') and page.is_visible('#mouseInteraction')
    assert page.inner_text('#liveName')==web['name']
    assert page.is_visible('#property-speed')
    page.focus('#property-speed')
    page.keyboard.press('ArrowRight')
    assert page.evaluate("events.at(-1)")==dict(type='paper',key='property:speed',value='101',message=web['id'])
    check(page,'document.querySelectorAll("iframe").length===1 && document.querySelector("iframe").style.pointerEvents==="auto"')
    check(page.frames[-1],"typeof opts!=='undefined'&&opts.speed===101")
    if os.environ.get('SHOTS'):page.screenshot(path=os.path.join(os.environ['SHOTS'],'live-web.png'))
    spec['options']['papers'].append(gif)
    spec.update(activeId=gif['id'],liveControls=[])
    page.evaluate('x=>emit(x)',spec)
    assert page.is_hidden('#rate') and page.is_visible('#fit') and page.is_hidden('#property-speed')
    assert page.input_value('#contrast')=='100'
    spec.update(activeId='')
    page.evaluate('x=>emit(x)',spec)
    assert page.is_visible('#speed') and page.is_hidden('#contrast') and page.inner_text('#liveName')=='Minazuki'
    print('Live Windows Appearance tracked video, web, image and built-in switches.')
    assert not errors,errors
    browser.close()
