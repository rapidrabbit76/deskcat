(() => {
  const pet = document.querySelector('#pet');
  const gaze = document.querySelector('#gaze');
  const stage = document.querySelector('.opening');
  const cat = document.querySelector('.cat');
  const chapter = document.querySelector('#reactions');
  const scenes = Array.from(chapter.querySelectorAll('figure'));
  const wide = matchMedia('(min-width: 900px) and (min-height: 620px)');
  const players = new Map();
  const ease = 'cubic-bezier(.2,.8,.2,1)';

  function move(el, frames, duration=550) {
    if (still.matches) return;
    el.getAnimations().forEach(animation=>animation.cancel());
    el.animate(frames,{duration,easing:ease});
  }
  function play(img,name) {
    clearTimeout(players.get(img));
    const path=`assets/${name}`;
    img.src=still.matches ? `${path}-still.webp` : `${path}.webp`;
    players.set(img,setTimeout(()=>{
      img.src=img===gaze?'assets/idle-still.webp':`${path}-still.webp`;
      players.delete(img);
    },name==='shock'?1250:2400));
  }
  let touch=0;
  if(!still.matches) play(gaze,'smile');
  pet.onclick=()=>{
    play(gaze,['heart','smile','equalizer','shock'][touch++%4]);
    move(pet.firstElementChild,[{scale:'1'},{scale:'1.025 .965',offset:.25},{scale:'.99 1.02',offset:.65},{scale:'1'}],480);
  };
  function follow(e){
    if(still.matches || e.pointerType==='touch')return;
    const rect=stage.getBoundingClientRect();
    const x=(e.clientX-rect.left)/rect.width-.5;
    const y=(e.clientY-rect.top)/rect.height-.5;
    gaze.style.translate=`${x*15}% ${y*12}%`;
    pet.style.setProperty('--turn',`${x*10}deg`);
  }
  stage.onpointermove=follow;
  stage.onpointerleave=()=>{gaze.style.translate='';pet.style.removeProperty('--turn');};
  function scrollPose(){
    const cinematic=wide.matches && !still.matches;
    chapter.classList.toggle('cinematic',cinematic);
    if(!cinematic)scenes.forEach(scene=>scene.classList.remove('current'));
    if(still.matches){stage.style.removeProperty('--travel');return;}
    const rect=stage.getBoundingClientRect();
    const travel=Math.min(1,Math.max(0,-rect.top/rect.height));
    stage.style.setProperty('--travel',travel);
    if(cinematic){
      const area=chapter.getBoundingClientRect();
      const index=Math.min(2,Math.max(0,Math.floor((innerHeight*.35-area.top)/(area.height-innerHeight)*2.2)));
      if(!scenes[index].classList.contains('current')){
        scenes.forEach((scene,i)=>scene.classList.toggle('current',index===i));
        if(area.top<innerHeight && area.bottom>0)scenes[index].querySelector('button').click();
      }
    }
  }
  let scheduled=false;
  addEventListener('scroll',()=>{
    if(scheduled || still.matches)return;
    scheduled=true;
    requestAnimationFrame(()=>{scrollPose();scheduled=false;});
  },{passive:true});
  wide.addEventListener('change',scrollPose);
  still.addEventListener('change',()=>{
    scrollPose();stage.onpointerleave();
    if(still.matches){
      document.getAnimations().forEach(a=>a.cancel());
      for(const [img,timer] of players){
        clearTimeout(timer);
        img.src=`assets/${img===gaze?'idle':img.parentElement.dataset.play}-still.webp`;
      }
      players.clear();
    }
  });
  const clips=document.querySelectorAll('[data-play]');
  for(const button of clips){
    button.onclick=()=>play(button.firstElementChild,button.dataset.play);
  }
  scrollPose();
  if ('IntersectionObserver' in window){
    const observer=new IntersectionObserver(entries=>{
      for (const entry of entries){
        if(!entry.isIntersecting)continue;
        const el=entry.target;
        observer.unobserve(el);
        if(still.matches)continue;
        if(el.matches('figure')) {
          if(!wide.matches || el.classList.contains('current'))el.querySelector('button').click();
          if(wide.matches)continue;
        }
        move(el,[{opacity:.15,transform:'translateY(36px) scale(.97)'},{opacity:1,transform:'none'}],780);
      }
    },{threshold:.18});
    document.querySelectorAll('figure,.playground,.intro,.showcase>div,.instructions,.faq h2').forEach(el=>observer.observe(el));
  }
  for(const el of document.querySelectorAll('details')){
    el.ontoggle=()=>{if(el.open)move(el.querySelector('p'),[{opacity:0,transform:'translateY(-6px)'},{opacity:1,transform:'none'}],250);};
  }
  document.querySelectorAll('#palettes,#materials,.choices').forEach(group=>group.addEventListener('click',event=>{
    if(event.target.closest('button'))move(cat,[{transform:'scale(.97) rotate(-2deg)'},{transform:'scale(1.025) rotate(1deg)'},{transform:'none'}]);
  }));
})();
