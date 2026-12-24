// Lightweight renderer for Macs where WebKit has no usable WebGL 2 device.
// Reuse the original portrait, glyphs and appearance settings.
window.minazukiCanvas=function(canvas,preview,notify){
 'use strict';
 const ctx=canvas.getContext('2d',{alpha:false});
 if(!ctx)throw Error('WebKit could not start the wallpaper renderer.');
 const opts={density:100,size:6,speed:100,particles:100,blood:100,glow:100,
             fog:100,light:100,transition:100,fps:60,motion:100};
 let portrait,frame,pixels,masks,cols,rows,cw,ch;
 let goal=0,wave=0,t=0,last=0,paused=false,neutral=true;
 let first=true,configured=false,dirty=true,requested=false,drawOnce=true;
 const sin=Math.sin,abs=Math.abs,sqrt=Math.sqrt,exp=Math.exp;
 const clamp=x=>Math.min(1,Math.max(0,x));
 const side=800;
 function resize(){
  const scale=Math.min(preview?2:devicePixelRatio,1600/Math.max(1,canvas.clientWidth),
                       1080/Math.max(1,canvas.clientHeight));
  ch=Math.max(4,Math.round(opts.size/Math.sqrt(opts.density/100)));
  cw=Math.max(3,Math.round(ch*.69));
  cols=Math.max(1,Math.round(canvas.clientWidth*scale/cw));
  rows=Math.max(1,Math.round(canvas.clientHeight*scale/ch));
  canvas.width=cols*cw;canvas.height=rows*ch;
  frame=ctx.createImageData(canvas.width,canvas.height);
  pixels=new Uint32Array(frame.data.buffer);
  // Precompute just the lit pixels in each letter, with the current stride.
  const font=atlas();
  masks=Array.from({length:36},(_,i)=>{
   const offsets=[];
   for(let y=0;y<ch;y++)for(let x=0;x<cw;x++){
    const dx=1+Math.floor(5*(x+.5)/cw),dy=1+Math.floor(8*(y+.5)/ch);
    if(font[dy*288+i*8+dx])offsets.push(y*canvas.width+x);
   }
   return offsets;
  });
  dirty=false;
 }
 function draw(dt){
  if(dirty)resize();
  const step=dt*opts.transition/100;
  wave=clamp(wave+(goal?step/1.87:-step/2.25));
  t+=dt*opts.speed/100;
  const aspect=canvas.width/canvas.height;
  const radius=(Math.sqrt(1+aspect*aspect)*.65+.08)*wave*wave*(3-2*wave)-.08;
  const pulse=.94+.06*sin(t*1.67);
  pixels.fill(0xff000000);
  for(let row=0;row<rows;row++){
   const y=(row+.5)/rows-.5;
   const aY=y/.59+.5+opts.motion*.000037*sin(t*1.69)*clamp(.75-y/.59);
   const sway=opts.motion*.00009*sin(t*1.28+9*aY)*clamp(aY-.24);
   const mist=opts.fog*.0026*exp(-abs(y-.174)*10);
   const bladeY=Math.max(0,y+.223)/.345;
   for(let col=0;col<cols;col++){
    const x=((col+.5)/cols-.5)*aspect,ax=abs(x);
    const seed=(Math.imul(3917*row+col,2654435761)>>>16)/65536;
    const dist=sqrt(x*x+y*y),dif=dist*(1+.09*sin(x*23+y*17+t))-radius;
    const mix=clamp(.5-dif*14),edge=wave>0&&wave<1?exp(-abs(dif)*42):0;
    const halo=exp(-4.6*dist);
    const streak=.5+.5*sin(x*76+sin(x*32+y*6+t*1.2)+sin(y*12+t));
    let light=(.85+.15*sin(x*12+t*.41))*mist+halo*.32;
    if(ax>.205){
     light+=clamp((ax-.205)*10)*clamp((.28-y)*4)*streak*streak*
          (.22+.78*seed)*(.33+mix*.88)*(.58+.42*sin(45*ax+t*.5));
    }
    if(y>.174){
     const reflection=.5+.5*sin(260*y-t*2.8+sin(31*x+24*y+t)*4);
     light+=reflection*reflection*(.14+.4*seed)*clamp(10*(y-.174))*(1-ax*.45);
    }
    light*=.7+.3*seed;
    if(seed>1-.00024*opts.particles)light+=Math.pow(.5+.5*sin(t*2+seed*5320),8);
    light+=edge*opts.glow*.01;
    let warmth=mix;
    const aX=x/.59+.5+sway;
    if(aX>0&&aX<1&&aY>0&&aY<1){
     const pos=4*(Math.floor(aY*side)*side+Math.floor(aX*side));
     const alpha=portrait[pos+3]/255;
     light+=(portrait[pos]/205-light)*alpha;
     warmth*=1-.57*alpha;
    }
    const u=ax/.246;
    const sd=abs(sqrt(u*u+bladeY*bladeY)-1)*.27+Math.max(0,-.223-y);
    if(sd<.11){
     const energy=opts.blood*.01*(.52+.75*mix)*(.8+.2*sin(t*4-u*21));
     light+=energy*(opts.glow*.007*exp(-sd*64)+clamp(1-sd*150));
     if(!neutral)warmth=Math.max(warmth,clamp(1-sd*69)*clamp(energy*4));
    }
    light=clamp(light*opts.light*.0146*pulse);
    if(light<.026)continue;
    const glyph=seed>.86&&light>.10?19+Math.floor(17*((seed*43)%1)):
         Math.min(17,Math.floor(Math.pow(light,.72)*opts.density*.12+seed*3));
    const mask=masks[glyph];
    const r=Math.floor(light*255),g=Math.floor(r*(1-.975*warmth)),b=Math.floor(r*(1-.846*warmth));
    const color=0xff000000|(b<<16)|(g<<8)|r,base=row*ch*canvas.width+col*cw;
    for(let k=0;k<mask.length;k++)pixels[base+mask[k]]=color;
   }
  }
  ctx.putImageData(frame,0,0);
  if(first){first=false;notify('painted','Canvas 2D');}
 }
 function schedule(){
  if(!configured||!portrait||document.hidden||requested||(paused&&!drawOnce))return;
  requested=true;requestAnimationFrame(loop);
 }
 function loop(now){
  requested=false;
  if(document.hidden||(paused&&!drawOnce))return;
  if(drawOnce||!last||now-last>=1000/Math.min(opts.fps,preview?20:30)-.5){
   draw(last&&!paused?(now-last)/1000:0);
   last=paused?0:now;drawOnce=false;
  }
  schedule();
 }
 function configure(msg){
  if(msg?.type!=='scene')return;
  const s=msg.settings||{};
  for(const k of Object.keys(opts))if(Number.isFinite(s[k])&&s[k]!==opts[k]){
   if(k==='size'||k==='density')dirty=true;
   opts[k]=s[k];drawOnce=true;
  }
  if(typeof msg.neutral==='boolean'&&msg.neutral!==neutral){neutral=msg.neutral;drawOnce=true;}
  const target=msg.red?1:0;
  if(!configured||msg.instant||target!==goal){
   goal=target;
   if(!configured||msg.instant||paused||msg.paused)wave=goal;
   drawOnce=true;
  }
  if(paused!==!!msg.paused)last=0;
  paused=!!msg.paused;configured=true;schedule();
 }
 new ResizeObserver(()=>{dirty=drawOnce=true;schedule();}).observe(canvas);
 document.addEventListener('visibilitychange',()=>{last=0;schedule();});
 const img=new Image();
 img.onload=()=>{
  const plate=document.createElement('canvas');
  plate.width=plate.height=side;
  const reader=plate.getContext('2d');
  reader.drawImage(img,0,0);
  portrait=reader.getImageData(0,0,side,side).data;
  plate.width=plate.height=0;
  schedule();
 };
 img.onerror=()=>notify('error','The portrait could not be loaded.');
 img.src='data:image/svg+xml;charset=utf-8,'+encodeURIComponent(figure(side));
 return {configure};
};
