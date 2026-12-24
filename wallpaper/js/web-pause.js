// WebView2 runs this at document creation. Only local imported frames participate.
(() => {
 if(window===top||!/^([a-f0-9]{32})\.paper\.example$/.test(location.hostname))return;
 // Cosmo detects its host while app.js is loading. Provide its callbacks
 // before that happens, even if media is disabled, so it stays out of demo mode.
 const params=new URLSearchParams(location.search);
 if(params.get('minazuki')==='cosmo'){
  const listeners={},key='cosmoplayer.settings.v1';
  let title='';
  window.dh={
   onTrack:fn=>listeners.track=fn,
   onTimeline:fn=>listeners.timeline=fn,
   onAudio:fn=>listeners.audio=fn
  };
  window.addEventListener('message',event=>{
   if(event.source!==parent||event.origin!=='https://minazuki.example'||params.get('music')!=='1'||paused)return;
   const data=event.data?.minazukiMusic;
   if(!data)return;
   if(Object.hasOwn(data,'track')){
    title=data.track?.title||'';
    listeners.track?.(data.track);
   }
   if(data.timeline)listeners.timeline?.(data.timeline);
   if(data.audio?.length===128)listeners.audio?.(data.audio.map(n=>n/65535));
  });
  // The only remote query Cosmo needs is performed by the host. Never pass
  // arbitrary parameters from the page or relax the frame's network policy.
  const localFetch=window.fetch.bind(window);
  window.fetch=(input,options)=>{
   if(typeof input==='string'&&input.startsWith('https://lrclib.net/api/search?')){
    if(paused||!title||params.get('lyrics')!=='1')return Promise.resolve(new Response('[]'));
    const simple=new URL(input).searchParams.get('track_name')!==title;
    return localFetch('/__minazuki/lyrics'+(simple?'?simple':''),{cache:'no-store'});
   }
   return localFetch(input,options);
  };
  // The preview and desktop use the same per-import storage. Update the other
  // panel without reloading, preserving the user's own settings on upgrades.
  try{
   if(localStorage.getItem(key)===null)localStorage.setItem(key,JSON.stringify({mouseinteract:true}));
  }catch(e){}
  window.addEventListener('storage',event=>{
   if(event.key!==key||!event.newValue||event.newValue!==localStorage.getItem(key))return;
   try{
    const values=JSON.parse(event.newValue),props={};
    for(const [k,value] of Object.entries(values))props[k]={value};
    window.wallpaperPropertyListener?.applyUserProperties?.(props);
   }catch(e){}
  });
 }
 // WebKit reports an opaque origin for some custom schemes. Accept only
 // the containing window for the boolean pause signal.
 const localParent=event=>event.source===parent && (location.protocol==='minazuki:'
   ? (event.origin==='null'||event.origin==='minazuki://app') : event.origin==='https://minazuki.example');
 // Property updates go only from the trusted player to this import.
 // The app never interprets a project label, condition or value as code.
 window.addEventListener('message',event=>{
  if(!localParent(event)||!event.data?.minazukiProperties)return;
  const entries=Object.entries(event.data.minazukiProperties);
  const engine=window.wallpaperPropertyListener;
  const lively=window.livelyPropertyListener;
  try{
   if(typeof lively==='function'&&(event.data.lively||!engine?.applyUserProperties)){
    for(const [key,value] of entries)lively(key,value);
   }else if(typeof engine?.applyUserProperties==='function'){
    const payload=Object.fromEntries(entries.map(([key,value])=>{
     if(typeof value==='string'&&/^#[a-f0-9]{6}$/i.test(value))
      value=[1,3,5].map(i=>parseInt(value.slice(i,i+2),16)/255).join(' ');
     return [key,{value}];
    }));
    engine.applyUserProperties(payload);
   }
  }catch(e){console.warn('The wallpaper rejected an appearance setting.',e.message);}
 });
 const request=window.requestAnimationFrame.bind(window);
 const queue=new Map();
 let paused=false;
 window.requestAnimationFrame=callback=>{
  const id=request(time=>{if(paused)queue.set(id,callback);else callback(time);});
  return id;
 };
 const cancel=window.cancelAnimationFrame.bind(window);
 window.cancelAnimationFrame=id=>{queue.delete(id);cancel(id);};
 const active=new Set();
 window.addEventListener('message',event=>{
  if(!localParent(event)||typeof event.data?.minazukiPause!=='boolean')return;
  if(paused===event.data.minazukiPause)return;
  paused=event.data.minazukiPause;
  try{window.wallpaperPropertyListener?.setPaused?.(paused);}catch(e){}
  if(paused){
   for(const node of document.querySelectorAll('video,audio'))if(!node.paused){node.pause();active.add(node);}
   for(const anim of document.getAnimations())if(anim.playState==='running'){anim.pause();active.add(anim);}
  }else{
   for(const node of active)try{node.play()?.catch(()=>{});}catch(e){}
   active.clear();
   const callbacks=Array.from(queue.values());queue.clear();
   for(const cb of callbacks)window.requestAnimationFrame(cb);
  }
 });
})();
