// Minazuki. The desktop only accepts state from the local host.
(() => {
'use strict';
const canvas=document.querySelector('canvas');
const preview=canvas.hasAttribute('data-preview');
const host=window.chrome && window.chrome.webview;
function notify(type, message) {
 if(!preview && host)host.postMessage({type,message});
 if(preview && type==='error'){
  const label=document.querySelector('#previewError');
  if (label) {label.hidden=false;label.textContent=message;}
 }
}
// Imports use the same player page. Defer WebGL, shaders and the portrait
// until the built-in scene is actually visible.
let engine;
window.minazuki={
 configure(msg) {
  try {
   if(!engine){
    try{engine=createRenderer();}
    catch(error){
     if(!window.minazukiCanvas)throw error;
     // An incomplete WebGL context still owns its canvas. A 2D context
     // needs a fresh element, including when shader allocation fails.
     const replacement=canvas.cloneNode(false);
     canvas.replaceWith(replacement);
     engine=window.minazukiCanvas(replacement,preview,notify);
    }
   }
   engine.configure(msg);
  } catch(e){notify('error',e.message);}
 },
 suspend(msg){engine?.configure(msg);}
};
if(!preview&&!host)window.minazuki.configure({type:'scene'});
function createRenderer() {
const gl=canvas.getContext('webgl2',{alpha:false,antialias:false,depth:false,powerPreference:'low-power'});
if(!gl)throw Error('WebGL 2 is unavailable. Check your graphics driver and WebView2.');
const opts={density:100,size:6,speed:100,particles:100,blood:100,glow:100,fog:100,light:100,transition:100,fps:60,motion:100,neutral:true};
let state=0,phase=0,t=0,last=0,paused=false,dirty=true;
let targetRed=false,configured=false,loaded=false,scheduled=false,paintOnce=true,first=true;
let nextFrame=0;
function change(s){state=s;phase=0}
// The two original radius curves have different durations. Map the same
// wavefront to the reverse curve if Fn+F5 changes mid-animation.
function setMode(red, instant) {
 if(instant){targetRed=red; change(red?2:0);return;}
 if(red===targetRed)return;
 targetRed=red;
 if(state===1 || state===3){
  const opening=state===1;
  const u=Math.max(0,Math.min(1, opening?(phase-.35)/1.52:(phase-.05)/2.2));
  if(u===0){change(red?2:0);return;}
  change(red?1:3);
  phase=red?.35+(1-u)*1.52:.05+(1-u)*2.2;
 }else change(red?1:3);
}
function configure(msg){
 if(!msg || msg.type!=='scene')return;
 const values=msg.settings || {};
 let edited=false;
 for(const k of Object.keys(opts)){
  if(typeof values[k]!==typeof opts[k] || values[k]===opts[k])continue;
  opts[k]=values[k];edited=true;
  if(k==='size'||k==='density')dirty=true;
 }
 if(typeof msg.neutral==='boolean'&&msg.neutral!==opts.neutral){opts.neutral=msg.neutral;edited=true;}
 const nextPaused=!!msg.paused, newMode=!!msg.red;
 if(newMode!==targetRed || !configured || msg.instant){
  setMode(newMode,!configured || !!msg.instant || nextPaused || paused);
  paintOnce=true;
 }
 if(paused!==nextPaused||edited){last=0;nextFrame=0;}
 paused=nextPaused;configured=true;paintOnce=paintOnce||edited;
 schedule();
}


function invalidate(){dirty=true;paintOnce=true;last=nextFrame=0;schedule();}
function program(src){
 const pr=gl.createProgram();
 for(const [type,str] of [[gl.VERTEX_SHADER,vertex],[gl.FRAGMENT_SHADER,src]]){
 const s=gl.createShader(type);gl.shaderSource(s,str);gl.compileShader(s);
 if(!gl.getShaderParameter(s,gl.COMPILE_STATUS))throw Error(gl.getShaderInfoLog(s));
 gl.attachShader(pr,s);gl.deleteShader(s)}
 gl.linkProgram(pr);if(!gl.getProgramParameter(pr,gl.LINK_STATUS))throw Error(gl.getProgramInfoLog(pr));
 gl.useProgram(pr);
 const u={};
 for(let i=0;i<gl.getProgramParameter(pr,gl.ACTIVE_UNIFORMS);i++){
 const name=gl.getActiveUniform(pr,i).name;u[name]=gl.getUniformLocation(pr,name);
 const unit=['noiseMap','actor','water','letters','scene'].indexOf(name);
 if(unit>=0)gl.uniform1i(u[name],unit)}
 return {pr,u}
}
const advect=program(fluid),paint=program(compose),print=program(printASCII);
function bind(unit,tex){gl.activeTexture(gl.TEXTURE0+unit);gl.bindTexture(gl.TEXTURE_2D,tex)}
function texture(unit,w,h,data,mono=false,repeat=false){
 const tex=gl.createTexture();bind(unit,tex);
 for(const k of [gl.TEXTURE_WRAP_S,gl.TEXTURE_WRAP_T])gl.texParameteri(gl.TEXTURE_2D,k,repeat?gl.REPEAT:gl.CLAMP_TO_EDGE);
 for(const k of [gl.TEXTURE_MIN_FILTER,gl.TEXTURE_MAG_FILTER])gl.texParameteri(gl.TEXTURE_2D,k,gl.LINEAR);
 gl.texImage2D(gl.TEXTURE_2D,0,mono?gl.R8:gl.RGBA8,w,h,0,mono?gl.RED:gl.RGBA,gl.UNSIGNED_BYTE,data);
 return tex
}
function target(unit,w,h,data){
 const tex=texture(unit,w,h,data),fb=gl.createFramebuffer();
 gl.bindFramebuffer(gl.FRAMEBUFFER,fb);gl.framebufferTexture2D(gl.FRAMEBUFFER,gl.COLOR_ATTACHMENT0,gl.TEXTURE_2D,tex,0);
 return {tex,fb,w,h}
}
let seed=1719;
texture(0,256,256,Uint8Array.from({length:65536},()=>((seed=Math.imul(1664525,seed)+1013904223)>>>24)),true,true);
texture(3,288,10,atlas(),true);
const init=Uint8Array.from({length:320*180*4},(_,i)=>[0,128,128,255][i%4]);
let front=target(2,320,180,init),back=target(2,320,180,init),cells;
function resize(){
 const ratio=preview ? Math.min(4,devicePixelRatio*2) : Math.min(3,devicePixelRatio);
 canvas.width=Math.max(1,Math.round(canvas.clientWidth*ratio));canvas.height=Math.max(1,Math.round(canvas.clientHeight*ratio));
 const size=Math.max(4,opts.size)*Math.max(1,canvas.height/1440)/Math.sqrt(opts.density/100);
 if(cells){gl.deleteTexture(cells.tex);gl.deleteFramebuffer(cells.fb)}
 cells=target(4,Math.max(1,Math.round(canvas.width/Math.max(3,Math.round(size*.69)))),Math.max(1,Math.round(canvas.height/Math.round(size))),null);
 dirty=false
}
function pass(p,out,dt){
 gl.useProgram(p.pr);gl.bindFramebuffer(gl.FRAMEBUFFER,out?out.fb:null);
 gl.viewport(0,0,out?out.w:canvas.width,out?out.h:canvas.height);
 const u=p.u;
 if(u.grid)gl.uniform2f(u.grid,cells.w,cells.h);
 if(u.state)gl.uniform1i(u.state,state);
 if(u.neutral)gl.uniform1i(u.neutral,opts.neutral?1:0);
 if(u.t)gl.uniform1f(u.t,t);
 if(u.dt)gl.uniform1f(u.dt,dt);
 if(u.phase)gl.uniform1f(u.phase,phase);
 if(u.aspect)gl.uniform1f(u.aspect,canvas.width/canvas.height);
 for(const k of ['particles','blood','glow','fog','light','motion','density'])if(u[k])gl.uniform1f(u[k],opts[k]/100);
 gl.drawArrays(gl.TRIANGLES,0,3)
}
function render(delta){
 if(dirty)resize();
 if(state%2){
 phase+=delta*opts.transition/100;
 if(phase>=(state===1?3.5:2.5)-1e-7)change(state===1?2:0)}
 const dt=delta*opts.speed/100*(state===1&&phase<.35?.14:1);
 t+=dt;
 if(state!==0){
 bind(2,front.tex);pass(advect,back,Math.min(.08,dt));
 const old=front;front=back;back=old;bind(2,front.tex)}
 pass(paint,cells,dt);pass(print,null,dt)
}

function schedule(){
 if(!loaded||scheduled||document.hidden||(!configured&&host)||(paused&&!paintOnce))return;
 scheduled=true;requestAnimationFrame(loop);
}
function loop(now){
 scheduled=false;
 if(!loaded||document.hidden||(paused&&!paintOnce)){last=nextFrame=0;return;}
 const interval=1000/(preview?Math.min(opts.fps,30):opts.fps);
 if(!paintOnce && now<nextFrame-.55){schedule();return;}
 if(!last || now>nextFrame+interval || paintOnce)nextFrame=now;
 nextFrame+=interval;
 render(last&&!paused?Math.min((now-last)/1000,.25):0);
 last=paused?0:now;paintOnce=false;
 if(first){first=false;notify('painted','WebGL 2');}
 schedule();
}
new ResizeObserver(invalidate).observe(canvas);
window.addEventListener('resize',invalidate);
document.addEventListener('visibilitychange',()=>{last=nextFrame=0;schedule();});
canvas.addEventListener('webglcontextlost',e=>{e.preventDefault();loaded=false;});
canvas.addEventListener('webglcontextrestored',()=>location.reload());
const img=new Image();
img.onload=()=>{
 const tex=texture(1,1,1,null);
 gl.texImage2D(gl.TEXTURE_2D,0,gl.RGBA,gl.RGBA,gl.UNSIGNED_BYTE,img);
 gl.generateMipmap(gl.TEXTURE_2D);gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_MIN_FILTER,gl.LINEAR_MIPMAP_LINEAR);
 loaded=true;schedule();
};
img.onerror=()=>notify('error','The portrait could not be loaded.');
img.src='data:image/svg+xml;charset=utf-8,'+encodeURIComponent(figure(preview?800:1600));

return {configure};
}
})();
