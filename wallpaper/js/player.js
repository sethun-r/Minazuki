// Shared by the desktop surface and the settings preview. Only the desktop
// listens directly for host scene messages.
(() => {
'use strict';
const canvas=document.querySelector('canvas'), stage=canvas.parentElement;
const preview=canvas.hasAttribute('data-preview'), host=window.chrome&&window.chrome.webview;
const original=window.minazuki;
const mac=location.protocol==='minazuki:';
const prefix=mac?'minazuki://':'https://';
const report=(type,key='',message='')=>{if(!preview&&host)host.postMessage({type,key,message});};
let latest=null,live=null,pending=null,broken='',hideTimer=0;
let previewTarget='';
function mediaURL(p){
 if(!p?.Cosmo)return p?.Url;
 return p.Url+'?minazuki=cosmo&music='+(p.music===false?'0':'1')+'&lyrics='+(p.onlineLyrics?'1':'0');
}
function isTarget(){
 const p=latest?.paper;
 return p?.Cosmo && p.music!==false && !latest.paused && live?.ready && !pending &&
        p.id===live.id && live.url===mediaURL(p);
}
function subscribe(){
 if(!preview||!host)return;
 const key=isTarget()?live.id:'';
 if(key===previewTarget)return;
 previewTarget=key;host.postMessage({type:'musicPreview',key});
}
function music(msg){
 if(!isTarget()||msg.id!==live.id)return;
 live.node.contentWindow?.postMessage({minazukiMusic:msg.data},live.origin);
}
function previewError(text){
 if(!preview)return;
 const el=document.querySelector('#previewError');
 el.hidden=!text;el.textContent=text;el.style.zIndex='3';
}
function builtin(pause,instant=false){
 if(!original)return;
 const msg={...latest,paused:pause||latest.paused,instant:instant||latest.instant};
 if(pause)original.suspend(msg);
 else original.configure(msg);
}
function discard(layer){
 if(!layer)return;
 clearTimeout(layer.timeout);
 const el=layer.node;
 el.onload=el.onloadeddata=el.onerror=null;
 if(layer.kind==='video'){
  el.pause();el.removeAttribute('src');el.load();
 }
 layer.frame.remove();
}
// Keep the built-in canvas, loading media and fading layers click-through.
// Both host documents default to pointer-events:none on the artwork.
function setInput(layer,on){
 if(!layer)return;
 layer.frame.inert=!on;
 layer.node.style.pointerEvents=on?'auto':'none';
}
function retire(layer,delay){
 if(!layer)return;
 setInput(layer,false);
 if(layer.kind==='video')layer.node.pause();
 layer.frame.style.opacity='0';
 setTimeout(()=>discard(layer),delay+40);
}
function revealNative(){
 clearTimeout(hideTimer);
 stage.querySelector('canvas').style.visibility='visible';
 builtin(false,!!live);
 const old=live;live=null;subscribe();
 if(old)retire(old,360);
 else if(!original)report('error','','WebGL 2 is unavailable. Try a video wallpaper.');
}
function fail(layer){
 if(layer!==pending && layer!==live)return;
 broken=layer.id;
 if(layer===pending){pending=null;discard(layer);}
 revealNative();
 report('mediaError',layer.id);
 previewError('Playback failed. Try H.264 MP4 or WebM.');
}
function play(layer){
 if(layer.playing)return;
 layer.playing=true;
 layer.node.play().catch(e=>{
  layer.playing=false;
  if((layer===pending||layer===live)&&!latest.paused && e.name!=='AbortError')fail(layer);
 });
}
function update(layer){
 const p=latest.paper, el=layer.node;
 if(!p||p.id!==layer.id)return;
 const paused=!!latest.paused;
 setInput(layer,layer===live && layer.ready && !paused && p.mouseInteraction!==false);
 const filters=[];
 if(p.colors)filters.push(latest.red?'grayscale(1) sepia(1) saturate(8) hue-rotate(310deg)':'grayscale(1)');
 if(p.brightness!=null&&p.brightness!==100)filters.push('brightness('+(p.brightness/100)+')');
 if(p.contrast!=null&&p.contrast!==100)filters.push('contrast('+(p.contrast/100)+')');
 if(p.saturation!=null&&p.saturation!==100)filters.push('saturate('+(p.saturation/100)+')');
 if(p.hue)filters.push('hue-rotate('+p.hue+'deg)');
 if(p.blur)filters.push('blur('+p.blur+'px)');
 layer.frame.style.filter=filters.join(' ')||'none';
 el.style.transform=p.zoom>100?'scale('+(p.zoom/100)+')':'none';
 if(layer.kind==='web'){
  if(layer.ready && el.contentWindow){
   const target=mac?'*':new URL(p.Url).origin;
   el.contentWindow.postMessage({minazukiPause:paused},target);
   // Send just the changed fields. A brightness edit must not override
   // choices made in the wallpaper's own controls or reload the iframe.
   const diff=Object.fromEntries(Object.entries(p.properties||{}).filter(
      ([key,value])=>layer.applied?.[key]!==value));
   if(Object.keys(diff).length){
    el.contentWindow.postMessage({minazukiProperties:diff,lively:!!p.lively},target);
    layer.applied={...p.properties};
   }
  }
  return;
 }
 el.style.objectFit=p.fit;
 if(layer.kind==='video'){
  el.playbackRate=p.rate/100;
  if(paused){el.pause();layer.playing=false;}else play(layer);
 }else if(layer.ready){
  if(paused&&!layer.still){
   let still=document.createElement('canvas');
   const k=Math.min(1,3840/el.naturalWidth,2160/el.naturalHeight);
   still.width=Math.max(1,Math.round(el.naturalWidth*k));still.height=Math.max(1,Math.round(el.naturalHeight*k));
   still.getContext('2d').drawImage(el,0,0,still.width,still.height);
   still.style.cssText=el.style.cssText;
   layer.still=still;el.replaceWith(still);
  }else if(!paused&&layer.still){
   layer.still.replaceWith(el);layer.still=null;
  }
  if(layer.still)layer.still.style.objectFit=p.fit;
 }
}
function ready(layer){
 if(layer!==pending)return;
 clearTimeout(layer.timeout);
 layer.ready=true;pending=null;
 const old=live;live=layer;update(layer);
 layer.frame.style.opacity='1';
 retire(old,360);
 clearTimeout(hideTimer);
 hideTimer=setTimeout(()=>{if(live===layer){stage.querySelector('canvas').style.visibility='hidden';builtin(true);}},400);
 subscribe();report('painted');
 if(preview)return;
 // A document can finish loading before the compositor has installed its
 // input region. Wait for the first visible frame before forwarding input.
 let announced=false;
 function announce(){
  if(announced||live!==layer||pending)return;
  announced=true;report('mediaReady',layer.id);
 }
 requestAnimationFrame(()=>requestAnimationFrame(announce));
 setTimeout(announce,500);
}
function configure(msg){
 if(msg?.type==='music'){music(msg);return;}
 if(!msg||msg.type!=='scene')return;
 if(msg.paper?.locked)msg={...msg,paper:null};
 const p=msg.paper, id=p?p.id:'', url=mediaURL(p);
 if(!latest||(latest.paper?latest.paper.id:'')!==id){
  broken='';previewError('');
 }
 latest=msg;
 if(live && (live.id!==id||live.url!==url))setInput(live,false);
 if(pending && (pending.id!==id||pending.url!==url)){discard(pending);pending=null;}
 subscribe();
 if(!p || broken===id){revealNative();return;}
 if(live && live.id===id&&live.url===url){update(live);return;}
 if(pending){update(pending);return;}
 if(!/^[a-f0-9]{32}$/.test(id)||typeof p.Url!=='string'||!p.Url.startsWith(prefix+id+'.paper.example/')){revealNative();return;}
 const frame=document.createElement('div');
 frame.className='mediaLayer';
 frame.inert=true;
 frame.style.cssText='position:absolute;inset:0;overflow:hidden;pointer-events:none;background:black;opacity:0;transition:opacity .36s ease';
 const el=document.createElement(p.kind==='video'?'video':p.kind==='web'?'iframe':'img');
 el.style.cssText='width:100%;height:100%;display:block;pointer-events:none;border:0;object-fit:cover';
 const layer=pending={id,url,origin:new URL(url).origin,frame,node:el,kind:p.kind,ready:false,playing:false};
 layer.timeout=setTimeout(()=>fail(layer),30000);
 el.onerror=()=>fail(layer);
 if(p.kind==='video'){
  el.muted=true;el.defaultMuted=true;el.loop=true;el.playsInline=true;el.preload='auto';el.disablePictureInPicture=true;
  el.onloadeddata=()=>ready(layer);
 }else{
  if(p.kind==='web'){
   el.setAttribute('sandbox','allow-scripts allow-same-origin');
   el.setAttribute('referrerpolicy','no-referrer');
   el.setAttribute('allow',"camera 'none'; microphone 'none'; geolocation 'none'; clipboard-read 'none'; clipboard-write 'none'; fullscreen 'none'");
   el.tabIndex=-1;
  }
  el.onload=()=>ready(layer);
 }
 el.src=url;
 frame.append(el);stage.append(frame);update(layer);
}
window.minazuki={configure,music};
if(!preview&&host){
 host.addEventListener('message',e=>configure(e.data));
 report('ready');
}
})();
