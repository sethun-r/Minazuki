// Shared between WebView2 and WebKit. Move the existing library controls
// into Appearance so there is only one set of inputs for a given wallpaper.
window.appearanceEditor=function(panel,brightness,write){
 'use strict';
 const $=id=>document.getElementById(id);
 const node=(tag,cls,text)=>{
  const el=document.createElement(tag);
  if(cls)el.className=cls;
  if(text!==undefined)el.textContent=text;
  return el;
 };
 const art=$('art'),home=panel.parentNode,anchor=panel.nextSibling;
 const heading=node('div','artIntro');
 const title=node('strong'),kind=node('span','artKind');
 title.id='liveName';title.setAttribute('aria-live','polite');
 heading.append(title,kind);
 const hint=node('p','artHint','Changes save automatically for this wallpaper.');
 const container=node('div','importArt');
 const adjustments=node('section','adjustments');
 const options=node('section','projectOptions');
 art.prepend(heading,hint);
 art.append(container);
 brightness.closest('.slider').after(adjustments);
 const updates=[];
 let lastId,owner='',schema='';
 function control(parent,spec,id,change){
  const range=spec.type==='slider',toggle=spec.type==='switch';
  const row=node('div',range?'slider':toggle?'switchrow':'pair');
  const text=/^mouse interaction$/i.test(spec.label)?'Mouse effects inside wallpaper':spec.label;
  const label=node('label','',text);
  const input=node(spec.type==='choice'?'select':'input');
  const out=node('output');
  label.htmlFor=input.id=id;
  row.append(label,input);
  parent.append(row);
  if(range){
   input.type='range';
   input.min=spec.min;input.max=spec.max;input.step=spec.step;
   out.setAttribute('for',id);row.append(out);
  }else if(toggle){
   input.type='checkbox';input.setAttribute('role','switch');
  }else if(spec.type==='choice'){
   for(const [n,[text]] of spec.items.entries())input.add(new Option(text,String(n)));
  }else input.type='color';
  function show(value){
   if(range){
    input.value=value;
    out.textContent=input.value+(spec.unit||'');
    input.setAttribute('aria-valuetext',out.textContent);
    input.style.setProperty('--p',100*(input.valueAsNumber-spec.min)/(spec.max-spec.min)+'%');
   }else if(toggle)input.checked=value;
   else if(spec.items)input.selectedIndex=spec.items.findIndex(item=>item[1]===value);
   else input.value=value;
  }
  input.oninput=()=>{
   const v=range?input.valueAsNumber:toggle?input.checked:
           spec.items?spec.items[input.selectedIndex][1]:input.value;
   show(v);change(v);
  };
  if(range)input.ondblclick=()=>{show(spec.initial);change(spec.initial);};
  return (value,force)=>{if(force||!input.matches(':active'))show(value??spec.initial);};
 }
 const display=[
  ['contrast','Contrast',0,200,100,'%'],
  ['saturation','Saturation',0,200,100,'%'],
  ['hue','Hue',-180,180,0,'°'],
  ['blur','Blur',0,20,0,' px'],
  ['zoom','Zoom',100,200,100,'%']
 ];
 const visual=display.map(([key,label,min,max,initial,unit])=>{
  const update=control(adjustments,{type:'slider',label,min,max,initial,unit,step:1},
     key,value=>write(key,value));
  return (paper,force)=>update(paper[key],force);
 });
 function project(p,controls){
  const signature=p.id+'|'+JSON.stringify(controls);
  if(signature!==schema){
   schema=signature;options.replaceChildren();updates.length=0;
   if(controls.length)options.append(node('h2','','Wallpaper controls'));
   for(const spec of controls){
    const set=control(options,spec,'property-'+spec.key,value=>{
     if(p.id===owner)write('property:'+spec.key,JSON.stringify(value));
    });
    updates.push(paper=>set(paper.properties?.[spec.key],false));
   }
  }
  options.hidden=!controls.length;
  for(const update of updates)update(p);
 }
 function render(open,p,controls){
  const imported=open&&!!p;
  if(imported && panel.parentNode!==container)container.append(panel,options);
  if(!imported && panel.parentNode!==home)home.insertBefore(panel,anchor);
  container.hidden=adjustments.hidden=!imported;
  $('sliders').hidden=$('accents').closest('.accents').hidden=!!imported;
  owner=imported?p.id:'';
  if(!open)return;
  const changed=lastId!==owner;
  if(changed){
   document.querySelector('.right').scrollTop=0;
   lastId=owner;
  }
  title.textContent=title.title=p?.name||'Minazuki';
  kind.textContent=({web:'Web',image:'Image',video:'Video'})[p?.kind]||'Built-in';
  $('reset').title='Reset appearance for '+title.textContent;
  if(!p)return;
  for(const update of visual)update(p,changed);
  project(p,controls||[]);
 }
 return {render};
};
