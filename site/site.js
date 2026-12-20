const root = document.documentElement;
const theme = document.querySelector('#theme');
const dark = matchMedia('(prefers-color-scheme: dark)');
const still = matchMedia('(prefers-reduced-motion: reduce)');
try {
  const saved = localStorage.getItem('deskcat-theme');
  if (saved === 'light' || saved === 'dark') root.dataset.theme = saved;
} catch {}
theme.hidden = false;
theme.onclick = () => {
  const current = root.dataset.theme || (dark.matches ? 'dark' : 'light');
  root.dataset.theme = current === 'dark' ? 'light' : 'dark';
  try {localStorage.setItem('deskcat-theme', root.dataset.theme);} catch {}
};

function selector(group, select) {
  group.hidden = false;
  const buttons = Array.from(group.querySelectorAll('button'));
  for (const [i, button] of buttons.entries()) {
    button.onclick = () => {
      for (const item of buttons) item.setAttribute('aria-pressed', String(item === button));
      select(button);
    };
    button.onkeydown = event => {
      const n = buttons.length;
      const to = {ArrowLeft:(i+n-1)%n, ArrowRight:(i+1)%n, Home:0, End:n-1};
      if (!Object.hasOwn(to,event.key)) return;
      event.preventDefault();
      const next = buttons[to[event.key]];
      next.focus();
      next.click();
    };
  }
}

const face = document.querySelector('#face');
const choices = document.querySelector('.choices');
let timer;
function showFace(button) {
  clearTimeout(timer);
  const path = `assets/light-${button.dataset.face}`;
  face.alt = button.textContent;
  const freeze = () => {face.src = `${path}-still.webp`;};
  if (still.matches) return freeze();
  face.src = `${path}.webp`;
  timer = setTimeout(freeze, 3900);
}
selector(choices, showFace);
const refresh = () => showFace(choices.querySelector('[aria-pressed=true]'));
still.addEventListener('change',refresh);
refresh();

const caption = document.querySelector('#caption');
const views=document.querySelector('#views');
function showView(button){
  const name = button.dataset.view;
  const screen = document.querySelector('#screen');
  const lang=root.lang;
  screen.src = `assets/${lang==='ko'?'':lang+'-'}${name}.webp`;
  screen.alt = `DeskCat: ${button.textContent}`;
  caption.dataset.t=name==='general'?'settingsText':name;
  caption.textContent = t(caption.dataset.t);
  if (!still.matches) screen.animate([{opacity:.4,transform:'translateY(14px) scale(.98)'},{opacity:1,transform:'none'}],{duration:380,easing:'ease-out'});
}
selector(views,showView);
function refreshView(){showView(views.querySelector('[aria-pressed=true]'));}
refreshView();
document.addEventListener('deskcat-language',()=>{
  refreshView();
  face.alt=choices.querySelector('[aria-pressed=true]').textContent;
});
