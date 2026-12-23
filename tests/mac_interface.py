"""Exercise the Mac-only UI using Chromium and a local stub for the host."""
import os
from pathlib import Path
import shutil
from playwright.sync_api import sync_playwright

root = Path(__file__).resolve().parents[1]
with sync_playwright() as pw:
    browser = pw.chromium.launch(executable_path=os.environ.get("CHROMIUM") or shutil.which("chromium"),
                                 args=['--enable-unsafe-swiftshader', '--use-angle=swiftshader'])
    page = browser.new_page(viewport=dict(width=1010, height=702))
    errors = []
    page.on('pageerror', lambda err: errors.append(str(err)))
    page.add_init_script("""
        window.model={type:'status',running:true,login:false,paused:false,notice:'',importing:false,
        prefs:{red:false,neutral:true,clicks:true,active:'',papers:[],sliders:{
        density:100,size:6,speed:100,motion:100,fps:60,transition:100,particles:100,blood:100,
        glow:100,light:100,fog:100}}};
        window.received=[];
        window.chrome=window.chrome||{};
        window.chrome.webview={postMessage:m=>{
           received.push(m);
           if(m.type==='switch')model.prefs.red=!model.prefs.red;
           if(m.type==='pause')model.paused=!model.paused;
           if(m.type==='toggle')model.prefs[m.key]=m.value;
           if(m.type==='slider')model.prefs.sliders[m.key]=m.value;
           if(m.type==='apply')model.prefs.active=m.id;
           if(m.type==='paper')model.prefs.papers[0][m.key]=m.value;
           if(m.type==='ready'||m.type==='apply'||m.type==='paper'||m.type==='switch'||
              m.type==='toggle'||m.type==='pause')publish();
        },addEventListener:(_,fn)=>window.publish=()=>fn({data:structuredClone(model)})};
    """)
    page.goto((root/'macos/settings.html').as_uri())
    page.wait_for_selector('#look')
    assert page.locator('#sliders input').count() == 11
    assert page.locator('#sync,#brand,#performancePaper,#turboPaper,#silentPaper').count() == 0
    assert not any(t in page.inner_text('body') for t in ('Power sync', 'Windows', 'Laptop brand'))
    assert page.inner_text('#look') == 'Monochrome'
    page.click('#try')
    assert page.inner_text('#look') == 'Red'
    page.wait_for_timeout(1700)
    if os.environ.get('SHOTS'):
        page.screenshot(path=str(Path(os.environ['SHOTS'])/'mac.png'))
    page.click('#switch')
    assert page.inner_text('#look') == 'Monochrome'
    page.click('#clicks')
    assert not page.is_checked('#clicks')
    page.click('#pause')
    assert page.is_disabled('#switch')
    page.click('#pause')
    page.click('[data-tab=art]')
    page.focus('#transition')
    page.keyboard.press('ArrowRight')
    assert page.evaluate('received.at(-1)') == dict(type='slider',key='transition',value=101)
    page.click('#accents')
    assert page.evaluate('model.prefs.neutral') is False
    page.click('#reset')
    assert page.evaluate('received.at(-1).type') == 'reset'
    page.click('[data-tab=papers]')
    page.click('#add')
    assert page.evaluate('received.at(-1).type') == 'pick'
    page.evaluate("""()=>{
        const id='a'.repeat(32);
        model.prefs.papers=[{name:'Test',id,kind:'web',mouseInteraction:true,fit:'cover',
           brightness:100,rate:100,Url:'minazuki://'+id+'.paper.example/index.html'}];
        model.prefs.active=id;publish()
    }""")
    assert page.is_disabled('#clicks') and page.is_hidden('#switch')
    assert page.is_checked('#mouseInteraction')
    page.click('#mouseInteraction')
    assert page.evaluate('received.at(-1)')==dict(type='paper',key='mouseInteraction',value=False,id='a'*32)
    page.click('[data-id=""]')
    page.click('#apply')
    assert page.evaluate('received.at(-1)')==dict(type='apply',id='')
    assert not page.is_disabled('#clicks')
    for width,height in [(1010,702),(840,600),(620,460)]:
        page.set_viewport_size(dict(width=width,height=height))
        assert page.evaluate("document.documentElement.scrollWidth<=window.innerWidth")
    assert not errors,errors
    print('Mac UI, appearance and click settings, pause, import selection and layout passed.')
    browser.close()
