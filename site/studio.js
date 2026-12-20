(() => {
  const $ = id => document.getElementById(id);
  const presets = [
    ['milk', '#f7f4ec','#292930','#38e4ff'],
    ['cheese', '#ffb543','#713618','#fff4af'],
    ['dawn', '#292a34','#98eb91','#8effbb'],
    ['peach', '#ffbfc4','#913555','#ff739a'],
    ['soda', '#9ed4ed','#254570','#81dfff'],
    ['sage', '#b7c8a0','#405745','#ffdf75']
  ];
  const finishes = {basic:'Bambu PLA Basic', matte:'Bambu PLA Matte', petg:'Bambu PETG HF'};
  const fields = ['bodyColor','trimColor','eyeColor'].map($);
  const colors = () => fields.map(field=>field.value);
  let material = 'basic';
  const palette = $('palettes');
  const coat = $('coat');
  const ctx = coat.getContext('2d');
  const cache = new Map();
  function pixels(name) {
    if (!cache.has(name)) {
      const img = new Image();
      img.src = `assets/${name}`;
      cache.set(name,img.decode().then(()=>{
        const c = document.createElement('canvas');
        c.width=c.height=1024;
        const brush = c.getContext('2d');
        brush.drawImage(img,0,0);
        return brush.getImageData(0,0,1024,1024).data;
      }).catch(error=>{cache.delete(name);throw error;}));
    }
    return cache.get(name);
  }
  const rgb = hex => hex.slice(1).match(/../g).map(v=>parseInt(v,16));
  let revision = 0;
  async function draw() {
    const token=++revision;
    const [body,trim,eyes]=colors().map(rgb);
    $('tint').setAttribute('values',eyes.map(v=>`0 ${v/255} 0 0 0`).join(' ')+' 0 0 0 1 0');
    const [light,mask]=await Promise.all([pixels(`${material}.webp`),pixels('parts.png')]);
    if(token!==revision)return;
    const image=ctx.createImageData(1024,1024);
    const target=image.data;
    for(let i=0;i<target.length;i+=4){
      if(!light[i+3]) continue;
      const paint=mask[i]<55 ? body : trim;
      const l=light[i]/213;
      const shine=Math.max(0, l-0.93)*(material==='petg'?115:material==='basic'?57:16);
      for(let c=0;c<3;c++)target[i+c]=mask[i]>165?light[i+c]:paint[c]*l+shine;
      target[i+3]=light[i+3];
    }
    ctx.putImageData(image,0,0);
    coat.hidden=false;
    $('base').style.visibility='hidden';
  }
  function update() {
    const values=colors();
    for(const [index,field] of fields.entries()) field.nextElementSibling.querySelector('small').textContent=values[index].toUpperCase();
    for(const [index,button] of Array.from(palette.children).entries()) {
      button.setAttribute('aria-pressed',String(presets[index].slice(1).every((v,j)=>v===values[j])));
    }
    $('finish').textContent=finishes[material];
    $('result').textContent='';
    try {localStorage.setItem('deskcat-kit',JSON.stringify({values,material}));} catch {}
    draw().catch(()=>{$('result').textContent=t('previewError');});
  }
  function paint(values){fields.forEach((field,i)=>{field.value=values[i];});update();}
  for(const [label,...values] of presets){
    const button=document.createElement('button');
    button.dataset.label=label;
    button.title=t(label);
    button.setAttribute('aria-label',t(label));
    button.style.setProperty('--coat',values[0]);
    button.style.setProperty('--trim',values[1]);
    button.innerHTML='<span></span>';
    palette.append(button);
  }
  selector(palette,b=>paint(presets[Array.from(palette.children).indexOf(b)].slice(1)));
  selector($('materials'),b=>{material=b.dataset.material;update();});
  fields.forEach(field=>field.oninput=update);
  $('reset').onclick=()=>{ $('materials').firstElementChild.click();palette.firstElementChild.click(); };
  try {
    const saved=JSON.parse(localStorage.getItem('deskcat-kit'));
    if(saved && Object.hasOwn(finishes,saved.material) && saved.values.length===3 && saved.values.every(c=>/^#[a-f0-9]{6}$/i.test(c))){
      fields.forEach((field,i)=>{field.value=saved.values[i];});
      document.querySelector(`[data-material="${saved.material}"]`).click();
    }
  } catch {}
  $('editor').hidden=false;
  document.addEventListener('deskcat-language',()=>{
    for(const button of palette.children)button.title=t(button.dataset.label);
    $('result').textContent='';
    if($('download').disabled)$('download').querySelector('span').textContent=t('busy');
  });
  update();

  async function asset(name) {
    const res=await fetch(`assets/${name}`);
    if(!res.ok)throw Error(name);
    return res;
  }
  $('download').onclick=async()=>{
    const button=$('download');
    button.disabled=true;
    button.querySelector('span').textContent=t('busy');
    try {
      const type=material;
      const [body,trim,eye]=colors().map(v=>v.toUpperCase());
      const [kit,profile]=await Promise.all([asset('kit.zip').then(r=>r.arrayBuffer()),asset(`${type}.json`).then(r=>r.json())]);
      const entries=fflate.unzipSync(new Uint8Array(kit));
      profile.filament_colour=[body,trim];
      profile.default_filament_colour=[body,trim];
      profile.project_notes=`DeskCat LCD: ${eye}`;
      entries['Metadata/project_settings.config']=fflate.strToU8(JSON.stringify(profile));
      const model='3D/3dmodel.model';
      entries[model]=fflate.strToU8(fflate.strFromU8(entries[model]).replace('<resources>',`<metadata name="Description">DeskCat LCD ${eye}</metadata><resources>`));
      const bytes=await new Promise((resolve,reject)=>fflate.zip(entries,{level:5},(err,data)=>err?reject(err):resolve(data)));
      const link=document.createElement('a');
      link.href=URL.createObjectURL(new Blob([bytes],{type:'model/3mf'}));
      link.download=`DeskCat-${type}-${body.slice(1)}-${trim.slice(1)}-LCD-${eye.slice(1)}.3mf`;
      link.click();
      setTimeout(()=>URL.revokeObjectURL(link.href),30000);
      $('result').textContent=`${t('ready')} ${eye}`;
    }catch(error){
      $('result').textContent=t('downloadError');
    }finally{
      button.disabled=false;button.querySelector('span').textContent=t('download');
    }
  };
})();
