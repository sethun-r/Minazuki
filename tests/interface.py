"""Exercise the settings page with the same messages as the Windows host."""
import os,shutil,pathlib
from playwright.sync_api import sync_playwright
root=pathlib.Path(__file__).resolve().parents[1]
with sync_playwright() as pw:
    browser=pw.chromium.launch(executable_path=os.environ.get("CHROMIUM") or shutil.which("chromium"),args=['--enable-unsafe-swiftshader','--use-angle=swiftshader'])
    page=browser.new_page(viewport={'width':1020,'height':708})
    errors=[]
    page.on('pageerror',lambda e:errors.append(str(e)))
    page.on('console',lambda e:errors.append(e.text) if e.type=='error' else None)
    page.add_init_script('''window.chrome=window.chrome||{};
    window.model={type:'status',options:{sliders:{speed:100,transition:100,motion:100,density:100,size:6,blood:100,fog:100,glow:100,light:100,particles:100,fps:60},neutral:true,pauseFull:true,preferWorker:false,source:'auto',performance:'mono',silentKey:'',turboKey:''},mode:'Silent',red:false,style:'Monochrome',paused:false,full:false,startup:true,source:'Power plan',status:'Running',notice:'',saveState:'Saved',plan:'Silent',firmware:'Silent',overlay:'Best power efficiency',layout:'Raised desktop',canLearn:true};
    model.options.brand='asus';
    model.profiles=[
      {id:'asus',label:'ASUS · ROG / TUF',tool:'Armoury Crate or Fn + F5',modes:['Silent','Performance','Turbo'],firmware:'ASUS firmware'},
      {id:'lenovo',label:'Lenovo · Legion / LOQ',tool:'Lenovo Vantage or Fn + Q',modes:['Quiet','Balance','Performance'],firmware:'Lenovo firmware'},
      {id:'msi',label:'MSI',tool:'MSI Center',modes:['Silent','Balanced','Extreme Performance'],firmware:null}
    ];
    window.received=[];
    window.chrome.webview={postMessage:m=>{received.push(m);if(m.type==='ready')setTimeout(()=>publish(),0);},addEventListener:(k,fn)=>window.publish=()=>fn({data:structuredClone(model)})};''')
    page.goto((root/'ui/index.html').as_uri())
    page.wait_for_function("document.querySelector('#mode').textContent==='Silent'",timeout=6000)
    page.wait_for_timeout(400)
    assert page.locator('#sliders input[type=range]').count()==11
    def snapshot(name):
        if os.environ.get("SHOTS"):page.screenshot(path=os.path.join(os.environ['SHOTS'],name+'.png'))
        print(name,page.evaluate('''()=>Array.from(document.querySelectorAll("body,.left,.right")).map(x=>[x.clientHeight,x.scrollHeight,x.clientWidth,x.scrollWidth])'''))
        assert page.evaluate('document.documentElement.scrollWidth<=window.innerWidth')
    snapshot('papers')
    page.click('[data-tab="art"]')
    snapshot('appearance')
    page.click('[data-view="red"]')
    assert page.evaluate('received.length')==1
    page.locator('#speed').focus()
    page.keyboard.press('ArrowRight')
    assert page.evaluate('received.at(-1)')==dict(type='slider',key='speed',value='101')
    page.click('#accents')
    assert page.evaluate('received.at(-1)')==dict(type='toggle',key='neutral',value='false')
    page.click('#check')
    page.evaluate("Object.assign(model,{red:true,style:'Red',mode:'Turbo',plan:'Turbo',firmware:'Turbo',overlay:'Best performance'});publish()")
    page.wait_for_timeout(600)
    snapshot('power')
    page.click('#learnTurbo')
    assert page.evaluate('received.at(-1).key')=='turbo'
    page.select_option('#sourceSelect','plan')
    assert page.evaluate('received.at(-1).value')=='plan'
    page.select_option('#brand','lenovo')
    assert page.evaluate('received.at(-1)')==dict(type='select',key='brand',value='lenovo')
    page.evaluate("model.options.brand='lenovo';Object.assign(model,{plan:'Balanced',firmware:'Performance',source:'Lenovo firmware'});publish()")
    assert page.inner_text('#mode')=='Performance'
    assert page.inner_text('#normal')=='Quiet'
    assert page.inner_text('#sourceSelect option[value=firmware]')=='Lenovo firmware'
    assert page.inner_text('#learnTurbo')=='Learn Performance'
    assert page.get_attribute('#performancePaper','aria-label')=='Balance wallpaper'
    snapshot('lenovo')
    page.select_option('#brand','msi')
    page.evaluate("model.options.brand='msi';model.source='Windows power mode';publish()")
    assert page.locator('#sourceSelect option[value=firmware]').count()==0
    assert page.is_hidden('#firmware')
    assert page.inner_text('#mode')=='Extreme Performance'
    page.select_option('#sourceSelect','high')
    assert page.evaluate('received.at(-1)')==dict(type='select',key='source',value='high')
    page.click('#sync summary')
    page.click('#webRenderer')
    assert page.evaluate('received.at(-1)')==dict(type='toggle',key='webRenderer',value='true')
    page.click('#startup')
    assert page.evaluate('received.at(-1).key')=='startup'
    page.click('#pause')
    assert page.evaluate('received.at(-1).type')=='pause'
    page.click('[data-tab="art"]')
    page.click('#reset')
    assert page.evaluate('received.at(-1).type')=='reset'
    page.wait_for_timeout(2500)
    snapshot('turbo')
    page.set_viewport_size(dict(width=820,height=588))
    snapshot('compact')
    page.set_viewport_size(dict(width=650,height=500))
    snapshot('narrow')
    assert not errors,errors
    browser.close()
