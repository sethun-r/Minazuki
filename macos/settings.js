(() => {
'use strict';
const $=key=>document.getElementById(key), host=window.chrome?.webview;
const post=(type,values={})=>host?.postMessage({type,...values});
const builtin={id:'',name:'Minazuki',kind:'built-in'};
let prefs, liveControls, paused=false, selected='', tab='papers', stamp='', sampleRed=false;
const byId=id=>prefs.papers.find(p=>p.id===id);
const current=()=>byId(selected);
function preview(){
 const paper=current();
 const red=prefs.active?sampleRed:prefs.red;
 $('try').hidden=$('switch').hidden=!!paper;
 $('try').disabled=$('switch').disabled=paused;
 $('switch').textContent=red?'Switch to monochrome':'Switch to red';
 $('previewName').textContent=paper?.locked?'Web content blocked':paper?.name||'Minazuki';
 window.minazuki.configure({type:'scene',paper,settings:prefs.sliders,neutral:prefs.neutral,red,paused});
}
function flip(){
 if(paused)return;
 if(!prefs.active)post('switch');
 else{sampleRed=!sampleRed;preview();}
}
$('try').onclick=$('switch').onclick=flip;
function option(key,value){
 const p=current();
 if(!p)return;
 if(key.startsWith('property:'))(p.properties??={})[key.slice(9)]=JSON.parse(value);
 else if(key!=='resetAppearance')p[key]=value;
 post('paper',{key,value,id:p.id});
 preview();
}
const ranges={};
function slider(container,key,label,lo,hi,unit,defaultValue,media=false){
 const row=document.createElement('div'); row.className='slider';
 row.innerHTML='<label for="'+key+'">'+label+'</label><input type="range" id="'+key+'"><output></output>';
 container.append(row);
 const input=$(key);
 input.min=lo;input.max=hi;
 function display(n){
  row.lastChild.textContent=n+unit;
  input.setAttribute('aria-valuetext',n+unit);
  input.style.setProperty('--p',100*(n-lo)/(hi-lo)+'%');
 }
 ranges[key]=n=>{if(!input.matches(':active')){input.value=n;display(n);}};
 input.oninput=()=>{
  const value=input.valueAsNumber; display(value);
  if(media){option(key,value);return;}
  prefs.sliders[key]=value; preview();
  post('slider',{key,value});
 };
 input.ondblclick=()=>{input.value=defaultValue;input.oninput();};
}
for(const [name,items] of [
 ['Motion',[['speed','Animation speed',10,200],['transition','Transition speed',25,200],
            ['motion','Idle motion',0,200],['fps','Frame limit',15,120,' fps',60]]],
 ['ASCII',[['density','Character density',50,160],['size','Character size',4,14,' px',6]]],
 ['Effects',[['particles','Particles',0,200],['blood','Blood intensity',0,200],
             ['glow','Glow',0,200],['fog','Fog',0,200],['light','Brightness',20,200]]]
]){
 const group=document.createElement('section'); group.className='controlGroup';
 group.innerHTML='<h2>'+name+'</h2>'; $('sliders').append(group);
 for(const [key,label,lo,hi,unit='%',initial=100] of items)slider(group,key,label,lo,hi,unit,initial);
}
slider($('media'),'brightness','Brightness',10,180,'%',100,true);
slider($('media'),'rate','Playback speed',25,300,'%',100,true);
const appearance=window.appearanceEditor($('custom'),$('brightness'),option);
function library(){
 if(tab==='art')selected=prefs.active;
 const items=[builtin,...prefs.papers];
 const next=JSON.stringify(items.map(x=>[x.id,x.name,x.kind,x.locked]));
 if(next!==stamp){
  stamp=next;
  $('collection').replaceChildren(...items.map(p=>{
   const button=document.createElement('button');
   button.className='entry'; button.dataset.id=p.id;button.title=p.name;
   const icon=document.createElement('span');icon.className='typeIcon';
   icon.innerHTML=({'built-in':'<img src="../ui/mark.svg" width="32" height="32" alt="">',
    web:'&lt;/&gt;',video:'▶',image:'▧'})[p.kind];
   const caption=document.createElement('span'); caption.className='caption';
   const title=document.createElement('b');title.textContent=p.name;
   const label=document.createElement('small');
   label.textContent=p.locked?'Web · blocked':({'built-in':'Built-in',web:'Web',video:'Video',image:'Image'})[p.kind];
   caption.append(title,label);button.append(icon,caption);
   button.onclick=()=>{selected=p.id; library();preview();};
   return button;
  }));
 }
 for(const b of $('collection').children)b.setAttribute('aria-pressed',String(b.dataset.id===selected));
 const paper=current();
 $('selectedName').textContent=paper?.name||'Minazuki';
 $('apply').textContent=selected===prefs.active?'Current wallpaper':'Set wallpaper';
 $('blockedHint').hidden=!paper?.locked;
 if(paper?.locked)$('apply').textContent='Blocked';
 $('apply').disabled=selected===prefs.active||!!paper?.locked;
 $('custom').hidden=$('remove').hidden=!paper;
 $('originalHint').hidden=!!paper;
 if(paper?.locked)$('custom').hidden=true;
 appearance.render(tab==='art',paper,liveControls);
 if(!paper)return;
 $('fitRow').hidden=paper.kind==='web';
 $('mouseRow').hidden=paper.kind!=='web';
 $('mouseInteraction').checked=paper.mouseInteraction;
 $('fit').value=paper.fit;
 $('rate').parentNode.hidden=paper.kind!=='video';
 ranges.rate(paper.rate);
 ranges.brightness(paper.brightness);
}
function render(data){
 if(data?.type!=='status')return;
 if(!prefs || prefs.active!==data.prefs.active) {
  selected=data.prefs.active;sampleRed=data.prefs.red;
 }
 prefs=data.prefs; paused=data.paused;liveControls=data.liveControls;
 if(!current())selected='';
 const active=byId(prefs.active);
 $('state').textContent=paused?'Paused':data.running?'Running':'Starting';
 $('state').classList.toggle('live',data.running&&!paused);
 $('pause').textContent=paused?'Resume':'Pause';
 $('look').textContent=active?.name||(prefs.red?'Red':prefs.neutral?'Monochrome':'Original');
 $('look').classList.toggle('red',!active&&prefs.red);
 $('clicks').checked=prefs.clicks;
 $('clicks').disabled=!!active;
 $('hint').textContent=active?'Desktop color switching is available with the built-in Minazuki wallpaper.':
   prefs.clicks?'Click an empty spot on your desktop to switch between monochrome and red. Click again to reverse the animation.':
   'Use the preview or menu bar to switch the color.';
 $('accents').checked=!prefs.neutral;
 $('login').checked=data.login;
 $('add').disabled=data.importing;
 $('add').textContent=data.importing?'Adding…':'＋ Add wallpaper';
 $('notice').hidden=!data.notice;$('note').textContent=data.notice;
 for(const [key,value] of Object.entries(prefs.sliders))ranges[key]?.(value);
 library();preview();
}
for(const b of document.querySelectorAll('[data-tab]'))b.onclick=()=>{
 tab=b.dataset.tab;
 for(const t of document.querySelectorAll('[data-tab]')){
  t.setAttribute('aria-pressed',String(t===b));
  $(t.dataset.tab).hidden=t!==b;
 }
 $('reset').hidden=tab!=='art';
 if(prefs){library();preview();}
 document.querySelector('.right').scrollTop=0;
};
$('reset').onclick=()=>{
 if(tab!=='art')return;
 if(current())option('resetAppearance','');
 else post('reset');
};
for(const key of ['pause','dismiss'])$(key).onclick=()=>post(key);
$('add').onclick=()=>post('pick');
$('apply').onclick=()=>post('apply',{id:selected});
$('remove').onclick=()=>post('remove',{id:selected});
$('clicks').onchange=()=>post('toggle',{key:'clicks',value:$('clicks').checked});
$('accents').onchange=()=>post('toggle',{key:'neutral',value:!$('accents').checked});
$('login').onchange=()=>post('login',{value:$('login').checked});
$('mouseInteraction').onchange=()=>option('mouseInteraction',$('mouseInteraction').checked);
$('fit').onchange=()=>option('fit',$('fit').value);
host?.addEventListener('message',e=>render(e.data));
post('ready');
})();
