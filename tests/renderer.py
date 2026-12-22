"""Run via python with Playwright installed. CHROMIUM may specify a browser binary."""
import os,pathlib,shutil
from playwright.sync_api import sync_playwright
root=pathlib.Path(__file__).resolve().parents[1]
with sync_playwright() as pw:
    browser=pw.chromium.launch(executable_path=os.environ.get("CHROMIUM") or shutil.which("chromium"),args=['--enable-unsafe-swiftshader','--use-angle=swiftshader'])
    page=browser.new_page(viewport={'width':960,'height':540})
    errors=[]
    page.on('pageerror',lambda e:errors.append(str(e)))
    page.on('console',lambda m:errors.append(m.text) if m.type=='error' else None)
    page.add_init_script('''window.time=100; window.queue=[]; window.requestAnimationFrame=f=>queue.push(f);
        window.msgs=[];window.chrome=window.chrome||{};window.chrome.webview={postMessage:x=>msgs.push(x),addEventListener:(_,f)=>window.send=x=>f({data:{type:'scene',settings:{},...x}})};
        let old=HTMLCanvasElement.prototype.getContext;
        HTMLCanvasElement.prototype.getContext=function(kind,options){return old.call(this,kind,{...options,preserveDrawingBuffer:true})};
        window.step=(count,delta=200)=>{for(let i=0;i<count;i++){time+=delta;const batch=queue;queue=[];batch.forEach(f=>f(time))}};
        window.sample=()=>{const c=document.querySelector('canvas'),gl=c.getContext('webgl2');
          const bytes=new Uint8Array(c.width*c.height*4);gl.readPixels(0,0,c.width,c.height,gl.RGBA,gl.UNSIGNED_BYTE,bytes);
          let red=0,rgb=0,lit=0;
          for(let k=0;k<bytes.length;k+=4){
            if(bytes[k]>bytes[k+1]*2+10)red++;
            if(bytes[k]!=bytes[k+1]||bytes[k]!=bytes[k+2])rgb++;
            if(bytes[k]>8)lit++;
          }
          return {red,rgb,lit,error:gl.getError(),width:c.width,height:c.height}};
    ''')
    page.goto((root/'wallpaper/index.html').as_uri())
    print('Load',page.evaluate('msgs'),errors,flush=True)
    page.evaluate('send({red:false})')
    page.wait_for_function('queue.length>0', polling=30,timeout=6000)
    def frame(js):
        val=page.evaluate('()=>{'+js+';return sample()}')
        print(js,val,flush=True)
        assert val['error']==0 and val['lit']>1000 and not errors,errors
        return val
    assert frame('step(2)')['rgb']==0
    page.mouse.click(420,270)
    assert frame('step(4)')['rgb']==0
    assert frame('send({red:true});step(20)')['red']>10000
    assert frame('send({red:false});step(15)')['rgb']==0
    assert frame('send({red:true});step(6);send({red:false});step(15)')['rgb']==0
    assert frame('send({red:true,settings:{speed:35,size:8,density:130,transition:200}});step(11)')['red']>5000
    assert frame('send({red:false,paused:true});step(3)')['rgb']==0
    assert page.evaluate('queue.length===0')
    assert frame('send({red:false,neutral:false,paused:false});step(3)')['rgb']>1000
    page.set_viewport_size({'width':2560,'height':1600})
    page.wait_for_timeout(120)
    x=frame('send({red:false,neutral:true});step(2)')
    assert (x['width'],x['height'],x['rgb'])==(2560,1600,0)
    assert frame('send({red:true,instant:true});step(1)')['red']>80000
    assert not errors,errors
    browser.close()
