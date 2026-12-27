(() => {
'use strict';
const $=id=>document.getElementById(id);
const host=window.chrome && window.chrome.webview;
const groups=[
 ['Motion',[
  ['speed','Animation speed',10,200,'%'],['transition','Transition speed',25,200,'%'],
  ['motion','Idle motion',0,200,'%'],['fps','Frame limit',15,120,' fps']]],
 ['ASCII',[
  ['density','Character density',50,160,'%'],['size','Character size',4,14,' px']]],
 ['Effects',[
  ['particles','Particles',0,200,'%'],['blood','Blood intensity',0,200,'%'],
  ['glow','Glow',0,200,'%'],['fog','Fog',0,200,'%'],['light','Brightness',20,200,'%']]]
];
let state,view='auto',timer=0,chosen='',selection=false,tabName='papers',listSignature=null,importNumber=null;
const sliders={};
function post(type,key='',value=''){
 if(host)host.postMessage({type,key,value:String(value)});
}
for(const [name,items] of groups){
 const group=document.createElement('section');
 group.className='controlGroup';
 group.innerHTML='<h2>'+name+'</h2>';
 $('sliders').append(group);
 for(const [k,label,min,max,suffix] of items){
  const row=document.createElement('div');row.className='slider';
  row.innerHTML='<label for="'+k+'">'+label+'</label><input id="'+k+'" type="range" min="'+min+'" max="'+max+'" step="1"><output for="'+k+'"></output>';
  group.append(row);
  const slider=$(k);
  const update=n=>{
   slider.value=n;row.lastChild.textContent=n+suffix;
   slider.setAttribute('aria-valuetext',n+suffix);
   slider.style.setProperty('--p',100*(n-min)/(max-min)+'%');
  };
  sliders[k]=n=>{if(!slider.matches(':active'))update(n);};
  slider.oninput=()=>{
   const n=slider.valueAsNumber;
   update(n);
   if(state){state.options.sliders[k]=n;preview();}
   post('slider',k,n);
  };
  slider.ondblclick=()=>{slider.value=({fps:60,size:6})[k]||100;slider.oninput();};
 }
}
const appearance=window.appearanceEditor($('mediaControls'),$('mediaLight'),paperSetting);
function list(){return state.options.papers||[];}
function byId(id){return list().find(p=>p.id===id)||null;}
function preview(){
 if(!state||!window.minazuki)return;
 const o=state.options;
 let paper=byId(view==='auto'?state.activeId:view==='red'?o.turboPaper:o.silentPaper);
 if(tabName==='art')paper=byId(state.activeId);
 else if(selection)paper=byId(chosen);
 document.querySelector('.segment').hidden=tabName==='art'&&!!paper&&!paper.colors;
 $('previewName').textContent=selection||tabName==='art'?(paper?paper.name:'Minazuki'):'Preview';
 if(paper?.locked)$('previewName').textContent='Web content blocked';
 $('previewName').title=$('previewName').textContent;
 window.minazuki.configure({type:'scene',paper,settings:o.sliders,neutral:o.neutral,
   red:view==='auto'?state.red:view==='red',paused:false});
}
function segment(){
 document.querySelectorAll('[data-view]').forEach(btn=>btn.setAttribute('aria-pressed',String(btn.dataset.view===view)));
}
function showEntry(id){
 chosen=id;selection=true;view='auto';
 segment();library();preview();
}
function setRange(el,n,unit){
 if(el.matches(':active'))return;
 el.value=n;
 el.style.setProperty('--p',(n-el.min)*100/(el.max-el.min)+'%');
 $(el.id+'Value').textContent=n+unit;
}
function library(){
 const o=state.options;
 if(tabName==='papers'&&importNumber!==null&&importNumber!==state.importNumber&&byId(state.recent)){
  selection=true;chosen=state.recent;view='auto';segment();
 }
 importNumber=state.importNumber;
 if(!selection||tabName==='art')chosen=state.activeId||'';
 if(chosen&&!byId(chosen))chosen='';
 const p=byId(chosen);
 $('customRule').hidden=!list().some(x=>x.id===o.silentPaper||x.id===o.performancePaper||x.id===o.turboPaper);
 const catalog=[{id:'',name:'Minazuki',kind:'built-in'},...list()];
 const stamp=JSON.stringify(catalog.map(item=>[item.id,item.name,item.kind,item.locked]));
 if(stamp!==listSignature){
  listSignature=stamp;
  const items=$('collection');items.replaceChildren();
  for(const item of catalog){
   const card=document.createElement('button');card.className='entry';
   card.dataset.id=item.id;card.title=item.name;
   const icon=document.createElement('span');icon.className='typeIcon';
   const glyph=item.kind==='video'?'<path d="M8 5l10 7-10 7Z" fill="currentColor" stroke="none"/>':item.kind==='image'?'<rect x="3" y="4" width="18" height="16" rx="3"/><path d="M3 17l5-6 4 4 3-3 6 5"/><circle cx="15" cy="9" r="1"/>':'<path d="M7 7l-5 5 5 5m10-10 5 5-5 5M14 4L10 20"/>';
   icon.innerHTML=item.id?'<svg viewBox="0 0 24 24" width="22" height="22" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linejoin="round">'+glyph+'</svg>':'<img src="mark.svg" width="32" height="32" alt="">';
   const caption=document.createElement('span');caption.className='caption';
   const title=document.createElement('b');title.textContent=item.name;
   const kind=document.createElement('small');
   kind.textContent=item.locked?'Web · blocked':item.Cosmo?'Music visualizer':({video:'Video',image:'Image',web:'Web', 'built-in':'Built-in'})[item.kind];
   caption.append(title,kind);card.append(icon,caption);
   card.onclick=()=>showEntry(item.id);items.append(card);
  }
  for(const key of ['silent','performance','turbo']){
   const el=$(key+'Paper');el.replaceChildren();
   for(const item of catalog){const choice=new Option(item.name,item.id);choice.disabled=!!item.locked;el.add(choice);}
  }
  if(selection)$('collection').scrollTop=0;
 }
 for(const key of ['silent','performance','turbo'])$(key+'Paper').value=o[key+'Paper']||'';
 for(const card of $('collection').children)card.setAttribute('aria-pressed',String(card.dataset.id===chosen));
 $('add').disabled=!!state.importing;
 $('add').querySelector('span').textContent=state.importing?'Importing…':'Add wallpaper';
 $('selectedName').textContent=p?p.name:'Minazuki';
 $('selectedName').title=$('selectedName').textContent;
 $('originalHint').hidden=!!p;$('mediaControls').hidden=!p;$('remove').hidden=!p;
 appearance.render(tabName==='art',p,state.liveControls);
 const all=['silent','performance','turbo'].every(m=>(o[m+'Paper']||'')===chosen);
 $('useAll').textContent=all?'Applied to all modes':'Use for all modes';
 $('blockedHint').hidden=!p?.locked;
 $('useAll').disabled=all||!!p?.locked;
 if(p?.locked){$('mediaControls').hidden=true;$('useAll').textContent='Blocked';}
 if(p){
  $('musicControls').hidden=!p.Cosmo;
  $('music').checked=p.music!==false;
  $('onlineLyrics').checked=!!p.onlineLyrics;
  $('onlineLyrics').disabled=p.music===false;
  $('mouseInteraction').checked=p.mouseInteraction!==false;
  $('mouseHint').textContent=p.kind==='web'
    ? 'Try moving, clicking or dragging in the preview or on an empty area of your desktop.'
    : 'Images and videos have no built-in mouse actions.';
  $('rateRow').hidden=p.kind!=='video';
  $('fitRow').hidden=p.kind==='web';
  $('fit').value=p.fit;$('colors').checked=p.colors;
  setRange($('rate'),p.rate,'%');setRange($('mediaLight'),p.brightness,'%');
 }
}
function paperSetting(key,value){
 const p=byId(chosen);
 if(!p)return;
 if(key.startsWith('property:'))(p.properties??={})[key.slice(9)]=JSON.parse(value);
 else if(key!=='resetAppearance')p[key]=value;
 if(host)host.postMessage({type:'paper',key,value:String(value),message:p.id});
 preview();
}
$('add').onclick=()=>post('import');
$('remove').onclick=()=>post('remove','',chosen);
$('useAll').onclick=()=>{
 selection=false;view='auto';segment();
 state.activeId=chosen;post('assign','all',chosen);
 preview();
};
for(const key of ['silent','performance','turbo']){
 const el=$(key+'Paper');
 el.onchange=()=>{
  chosen=el.value;view=key==='silent'?'mono':key==='turbo'?'red':'auto';selection=true;segment();
  post('assign',key,chosen);
 };
}
for(const [id,key] of [['rate','rate'],['mediaLight','brightness']]){
 const element=$(id);
 element.oninput=()=>{
  $(id+'Value').textContent=element.value+'%';
  element.style.setProperty('--p',(element.value-element.min)*100/(element.max-element.min)+'%');
  paperSetting(key,element.valueAsNumber);
 };
}
$('fit').onchange=()=>paperSetting('fit',$('fit').value);
$('colors').onchange=()=>paperSetting('colors',$('colors').checked);
$('mouseInteraction').onchange=()=>paperSetting('mouseInteraction',$('mouseInteraction').checked);
$('music').onchange=()=>{
 $('onlineLyrics').disabled=!$('music').checked;
 paperSetting('music',$('music').checked);
};
$('onlineLyrics').onchange=()=>paperSetting('onlineLyrics',$('onlineLyrics').checked);
let profileId='';
function profile(data){
 const profiles=data.profiles||[{id:'asus',label:'ASUS · ROG / TUF',tool:'Armoury Crate or Fn + F5',modes:['Silent','Performance','Turbo'],firmware:'ASUS firmware'}];
 const config=profiles.find(p=>p.id===data.options.brand)||profiles[0];
 const [low,mid,high]=config.modes;
 if(profileId!==config.id){
  profileId=config.id;
  $('brand').replaceChildren(...profiles.map(p=>new Option(p.label,p.id)));
  $('brand').value=config.id;
  const sources=[['Automatic','auto'],['Power plan','plan'],['Windows power mode','windows']];
  if(config.firmware)sources.push([config.firmware,'firmware']);
  for(const [index,key] of ['low','middle','high'].entries())sources.push(['Manual · '+config.modes[index],key]);
  $('sourceSelect').replaceChildren(...sources.map(([name,id])=>new Option(name,id)));
  $('firmwareLabel').textContent=config.firmware||'';
  $('firmwareLabel').hidden=$('firmware').hidden=!config.firmware;
  $('brandHint').textContent='Switch modes in '+config.tool+'. '+(config.firmware?
    'Automatic checks firmware and Windows power settings.':
    'Automatic uses the power plan and power mode reported by Windows.');
  $('learnHint').textContent='Switch to '+low+', wait for the readings to change, then choose Learn. Repeat for '+high+'. If both look identical, select a manual mode above.';
  for(const [i,key] of ['silent','performance','turbo'].entries()){
   document.querySelectorAll('[data-slot="'+key+'"]').forEach(el=>el.textContent=config.modes[i]);
   $(key+'Paper').setAttribute('aria-label',config.modes[i]+' wallpaper');
  }
  $('normal').textContent=low;
  document.querySelector('[data-view="red"]').textContent=high;
  $('colorLabel').textContent='Grayscale in '+low+', red in '+high;
  $('accentLabel').textContent='Original color accents in '+low;
 }
 return {Silent:low,Performance:mid,Turbo:high,Unknown:'Unknown mode'};
}
function render(data){
 if(data?.type==='music'){window.minazuki.music(data);return;}
 if(!data||data.type!=='status')return;
 if(tabName==='art'&&state?.activeId!==data.activeId){view='auto';segment();}
 state=data;
 const o=state.options;
 Object.entries(o.sliders).forEach(([k,n])=>{if(sliders[k])sliders[k](n);});
 $('save').textContent=data.saveState;
 $('state').textContent=data.status;
 $('state').classList.toggle('live',data.status==='Running');
 $('pause').lastElementChild.textContent=data.paused?'Resume':'Pause';
 $('pause').querySelector('path').setAttribute('d',data.paused?'M3 1l11 7-11 7z':'M3 2h3v12H3zm7 0h3v12h-3z');
 const modes=profile(data);
 $('mode').textContent=modes[data.mode]||'Unknown mode';
 $('look').textContent=data.style;$('look').title=data.style;
 $('look').classList.toggle('red',data.red);
 const label=data.mode==='Unknown'?'Check the readings in Power sync.':data.source+(data.source==='Power plan'&&data.plan?' · '+data.plan:'');
 $('source').textContent=label;
 $('source').title=label;
 library();
 $('silentRule').textContent=o.neutral?'Monochrome':'Original';
 $('startup').checked=data.startup;
 $('pauseFull').checked=o.pauseFull;
 $('accents').checked=!o.neutral;
 $('preferWorker').checked=o.preferWorker;
 $('webRenderer').checked=!!o.webRenderer;
 $('renderer').textContent=(data.renderer||'')+' Close settings to free preview memory. Use WebView2 if the built-in desktop appears blank.';
 $('performance').value=o.performance;
 $('sourceSelect').value=o.source;
 for(const k of ['plan','overlay','firmware'])$(k).textContent=data[k]||'Unavailable';
 $('plan').title=(data.plan||'')+' '+data.planId;
 $('layout').textContent=data.layout+' on your primary display. Try the alternate layer if your desktop stays blank.';
 for(const mode of ['Silent','Turbo']){
  const b=$('learn'+mode);
  b.textContent=(o[mode.toLowerCase()+'Key']?'✓  Relearn ':'Learn ')+modes[mode];
  b.disabled=!data.canLearn;
 }
 $('clear').disabled=!o.silentKey&&!o.turboKey;
 $('notice').hidden=!data.notice;
 if($('notice').firstChild.textContent!==data.notice){
   $('notice').firstChild.textContent=data.notice;
   clearTimeout(timer);
   if(data.notice&&/match(es)? (saved|cleared)|wallpapers added|Added to your|Removed from/.test(data.notice))timer=setTimeout(()=>post('dismiss'),3600);
 }
 preview();
}
function tab(id){
 tabName=id;
 if(state){selection=false;view='auto';segment();library();preview();}
 for(const btn of document.querySelectorAll('[data-tab]')){
  const active=btn.dataset.tab===id;
  btn.setAttribute('aria-pressed',String(active));
  $(btn.dataset.tab).hidden=!active;
 }
 $('reset').hidden=id!=='art';
 document.querySelector('.right').scrollTop=0;
 if(matchMedia('(max-width:809px)').matches)document.querySelector('nav').scrollIntoView({block:'start'});
}
document.querySelectorAll('[data-tab]').forEach(b=>b.onclick=()=>tab(b.dataset.tab));
document.querySelectorAll('[data-view]').forEach(b=>b.onclick=()=>{
 view=b.dataset.view;
 if(view==='auto'){selection=false;library();}
 segment();preview();
});
$('check').onclick=()=>tab('sync');
$('reset').onclick=()=>{
 if(tabName!=='art')return;
 if(byId(state.activeId))paperSetting('resetAppearance','');
 else post('reset');
};
for(const key of ['pause','clear','restart','dismiss'])$(key).onclick=()=>post(key);
for(const key of ['startup','pauseFull','preferWorker','webRenderer'])$(key).onchange=()=>post('toggle',key,$(key).checked);
$('accents').onchange=()=>post('toggle','neutral',!$('accents').checked);
$('brand').onchange=()=>post('select','brand',$('brand').value);
$('sourceSelect').onchange=()=>post('select','source',$('sourceSelect').value);
$('performance').onchange=()=>post('select','performance',$('performance').value);
$('learnSilent').onclick=()=>post('learn','silent');
$('learnTurbo').onclick=()=>post('learn','turbo');
if(host){
 host.addEventListener('message',e=>render(e.data));
 post('ready');
}else{
 $('state').textContent='Open the Windows app';
 for(const el of document.querySelectorAll('input,select,button'))el.disabled=true;
}
})();
