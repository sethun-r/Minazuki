"""Run with the JSON output of the Rust fixtures example. No network or Windows desktop needed."""
import json, os, pathlib, shutil, sys, urllib.parse
from playwright.sync_api import expect, sync_playwright
root = pathlib.Path(__file__).resolve().parents[1]
packets = json.loads(pathlib.Path(sys.argv[1]).read_text(encoding='utf-8-sig'))
paper_id = 'a' * 32
paper = dict(id=paper_id, name='Mouse test', kind='web', brightness=100, rate=100,
             Url=f'https://{paper_id}.paper.example/wallpaper.html')
other_id = 'b' * 32
other = dict(paper, id=other_id, name='No mouse', mouseInteraction=False,
             Url=f'https://{other_id}.paper.example/wallpaper.html')
host = 'https://minazuki.example'
mock = """if(window===top){
    window.chrome=window.chrome||{}; window.events=[];
    window.chrome.webview={postMessage:x=>events.push(x),addEventListener:(_,f)=>window.emit=x=>f({data:x})};
} else {
    window.log=[];
    for(const type of ['pointermove','pointerdown','pointerup','mousedown','mousemove','mouseup','click'])
      document.addEventListener(type,e=>log.push([type,e.clientX,e.clientY,e.buttons,e.isTrusted]),true);
}"""

def intercept(route):
    uri = urllib.parse.urlsplit(route.request.url)
    if route.request.url in [paper['Url'], other['Url']]:
        route.fulfill(path=str(root/'examples/Mouse-Test.web'),content_type='text/html',
                      headers={'content-security-policy':"default-src 'self'; script-src 'self' 'unsafe-inline'; style-src 'self' 'unsafe-inline'; frame-ancestors https://minazuki.example"})
        return
    path=(root / uri.path.lstrip('/')).resolve()
    if uri.hostname=='minazuki.example' and path.is_file() and root in path.parents:
        route.fulfill(path=str(path))
    else:
        route.fulfill(status=404,body='')

with sync_playwright() as pw:
    browser=pw.chromium.launch(executable_path=os.environ.get("CHROMIUM") or shutil.which("chromium"),
                               args=['--enable-unsafe-swiftshader','--use-angle=swiftshader','--site-per-process'])
    page=browser.new_page(viewport={'width':1020,'height':750},device_scale_factor=1.5)
    cdp=page.context.new_cdp_session(page)
    errors=[]
    page.on('pageerror',lambda err:errors.append(str(err)))
    page.route('**/*',intercept)
    page.add_init_script(path=str(root/'wallpaper/js/web-pause.js'))
    page.add_init_script(mock)

    def scene(p=None, paused=False):
        page.evaluate("x=>emit(x)",dict(type='scene',settings={},neutral=True,paper=p,red=False,paused=paused))

    def send():
        for packet in packets:
            cdp.send('Input.dispatchMouseEvent',packet)

    def sync_input():
        # A cross-process iframe's compositor hit region can lag its DOM.
        # Wait for two submitted frames after changing pointer-events.
        page.evaluate("()=>new Promise(done=>requestAnimationFrame(()=>requestAnimationFrame(()=>done())))")

    def ready(item):
        page.wait_for_function("id=>events.some(e=>e.type==='mediaReady' && e.key===id)",arg=item['id'],timeout=5000)
        page.wait_for_timeout(450)
        return page.frame(url=item['Url'])

    page.goto(host+'/wallpaper/index.html')
    scene()
    assert page.evaluate("getComputedStyle(document.querySelector('canvas')).pointerEvents==='none'")
    scene(paper)
    frame=ready(paper)
    assert frame and frame.locator('main').is_visible()
    assert page.evaluate("document.elementFromPoint(80,100).tagName==='IFRAME'")
    send()
    frame.wait_for_function("log.some(x=>x[0]==='click')",timeout=4000)
    log=frame.evaluate('log')
    print('Desktop events',log,flush=True)
    assert all(row[-1] for row in log)
    for event in ('mousedown','pointerdown','mouseup','pointerup','click'):
        assert any(row[0]==event and row[1:3]==[80,100] for row in log), event
    for event in ('pointermove','mousemove'):
        assert any(row[:4]==[event,240,180,1] for row in log),event
    assert frame.evaluate('!document.querySelector("main").classList.contains("held")')
    for p,paused in [(dict(paper,mouseInteraction=False),False),(paper,True)]:
        scene(p,paused)
        assert page.evaluate("document.elementFromPoint(80,100)?.tagName!=='IFRAME'")
        sync_input()
        frame.evaluate('log.length=0')
        send()
        sync_input()
        assert frame.evaluate('log')==[],frame.evaluate('log')
    scene(paper)
    sync_input()
    send()
    frame.wait_for_function("log.some(r=>r[0]==='click')",timeout=4000)
    assert frame==page.frame(url=paper['Url'])
    scene(other)
    assert page.evaluate("document.querySelector('iframe').style.pointerEvents==='none'")
    disabled=ready(other)
    send()
    assert disabled.evaluate('log.length')==0
    scene()
    assert page.evaluate("Array.from(document.querySelectorAll('iframe')).every(f=>f.style.pointerEvents==='none')")
    expect(page.locator('iframe')).to_have_count(0,timeout=5000)
    print('Default, live disable, pause, re-enable, switch, and built-in isolation passed.',flush=True)

    page.goto(host+'/ui/index.html')
    settings=dict(sliders=dict(speed=100,transition=100,motion=100,fps=60,size=6,density=100,glow=100,light=100,fog=100,particles=100,blood=100),
                  neutral=True,source='auto',performance='mono',pauseFull=True,papers=[paper,other],silentPaper='',turboPaper=other_id,performancePaper='')
    state=dict(type='status',options=settings,activeId='',red=False,mode='Silent',source='Power plan',style='Monochrome',
               startup=True,saveState='Saved',status='Running',notice='',importNumber=0)
    page.evaluate('x=>emit(x)',state)
    assert not page.locator('#mouseInteraction').is_visible()
    page.click('[data-id="'+paper_id+'"]')
    page.wait_for_timeout(480)
    preview=page.frame(url=paper['Url'])
    assert page.locator('#mouseInteraction').is_checked()
    if os.environ.get('SHOTS'):
        page.screenshot(path=os.path.join(os.environ['SHOTS'],'interaction.png'))
    def preview_gesture():
        box=page.locator('iframe').last.bounding_box()
        x,y=box['x']+70,box['y']+55
        page.mouse.move(x,y)
        page.mouse.down()
        page.mouse.move(x+70,y+45,steps=3)
        page.mouse.up()
        page.mouse.click(x,y)
    preview_gesture()
    assert preview.evaluate("log.some(r=>r[0]==='pointermove'&&r[3]===1)&&log.some(r=>r[0]==='click')")
    page.click('#mouseInteraction')
    assert page.evaluate("events.at(-1)")==dict(type='paper',key='mouseInteraction',message=paper_id,value='false')
    sync_input()
    preview.evaluate('log.length=0')
    preview_gesture()
    sync_input()
    assert preview.evaluate("log")==[],preview.evaluate("log")
    page.click('#mouseInteraction')
    assert page.evaluate("events.at(-1).value==='true'")
    sync_input()
    preview_gesture()
    assert preview.evaluate("log.some(r=>r[0]==='mousedown')")
    page.click('[data-id="'+other_id+'"]')
    assert not page.locator('#mouseInteraction').is_checked()
    page.click('[data-id=""]')
    assert not page.locator('#mouseInteraction').is_visible()
    assert not errors,errors
    print('Live settings preview, per-item switch and host command passed.',flush=True)
    browser.close()
