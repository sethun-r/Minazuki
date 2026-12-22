// WebView2 runs this at document creation. Only local imported frames participate.
(() => {
 if(window===top||!/^([a-f0-9]{32})\.paper\.example$/.test(location.hostname))return;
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
  if(event.source!==parent ||event.origin!=='https://minazuki.example'||typeof event.data?.minazukiPause!=='boolean')return;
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
