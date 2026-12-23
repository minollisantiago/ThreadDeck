// Open index.html directly. Deterministic speech-shaped test signal; no devices or network.
const root = document.querySelector('main')
const paths = {
  bin:'M3 6H21M9 6V3H15V6M5 6L6 21H18L19 6M10 10V17M14 10V17',
  pause:'M8 5V19M16 5V19',send:'M12 20V4M5 11L12 4L19 11',
  clip:'M21 12L12 21A6 6 0 0 1 3 12L13 2A4 4 0 0 1 19 8L9 18A2 2 0 0 1 6 15L15 6',
  expand:'M4 9V4H9M4 4L10 10M20 15V20H15M20 20L14 14M20 9V4H15M20 4L14 10M4 15V20H9M4 20L10 14',
  mic:'M9 5A3 3 0 0 1 15 5V12A3 3 0 0 1 9 12ZM5 11A7 7 0 0 0 19 11M12 18V22',
}
const icon = name => `<svg aria-hidden="true" class="${name}" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="${name==='pause'?4:1.7}" stroke-linecap="round" stroke-linejoin="round"><path d="${paths[name]}"/></svg>`
const labels = {waves:['Rose capsules','Aurora ribbon','Pixel equalizer','Silk threads','Oscilloscope'],hush:['Monitor · upper left','Typewriter · toolbar','Voice to text · footer','Notebook · upper right','Caption desk · empty prompt']}
const {sin,cos,PI,abs,pow}=Math
function draw(canvas,id,t) {
  const w=canvas.clientWidth, d=Math.min(devicePixelRatio,2), c=canvas.getContext('2d')
  if(canvas.width!==Math.round(w*d)||canvas.height!==44*d){canvas.width=Math.round(w*d);canvas.height=44*d}
  c.setTransform(d,0,0,d,0,22*d);c.clearRect(0,-22,w,44)
  const phase=PI*t/2
  const envelope=x=>{
    const a=6.283185*x+phase
    return (.18+.82*pow(abs(sin(3*a+.6*sin(2*a))),1.5))*(.68+.32*cos(7*a))
  }
  const gradient=c.createLinearGradient(0,0,w,0)
  const colors=[['#fa638f','#ffd0bb','#ff779f'],['#777bff','#f48fea','#88f1fa'],['#ffbe8c','#ff7898','#ad90ff'],['#83e2de','#c9b3ff','#ff87ad'],['#ff7d9d','#ffd0ae','#ff7899']][id]
  colors.forEach((value,i)=>gradient.addColorStop(i/2,value))
  c.fillStyle=c.strokeStyle=gradient
  if(id===0 || id===2){
    const dx=id===0?6:8
    for(let i=dx/2;i<w;i+=dx){
      const x=i/w, level=envelope(x)*(.76+.24*cos(i*7.1-phase*6))
      if(id===0){const h=2+20*level;c.beginPath();c.roundRect(i-1.85,-h,3.7,2*h,2);c.fill()}
      else {
        const count=Math.round(level*10)+1
        for(let j=0;j<count;j++){c.globalAlpha=.65+.35*j/count;c.fillRect(i-2.7,18-4*j,5.4,2.8)}
        c.globalAlpha=1;c.fillRect(i-2.7,17-4*count,5.4,1.3)
      }
    }
  } else {
    const n=id===1?16:id===3?7:4
    for(let j=0;j<n;j++){
      const s=j/(n-1);c.beginPath()
      for(let i=0;i<=w;i++){
        const x=i/w, a=x*PI*2, e=pow(Math.max(0,sin(x*PI)),.48)
        const y=id===1?e*(14*sin(a*2-phase*2+s*2.3)+7*cos(a*4+phase+s*3.3)):
          id===3?e*(12*sin(a*4+phase*3+s*4)+9*sin(a*2-phase+s*1.5)):
          envelope(x)*19*(sin(a*18+phase*8+s*1.2)+.24*sin(a*48-phase*9))
        c.lineTo(i,y)
      }
      c.globalAlpha=id===1?(j===0||j===15?.96:.22):id===3?.42+.55*s:(j===0?1:.17)
      c.lineWidth=id===4?1.8:1.16;c.shadowColor=id===4?'#ff537e':'#aa76ff';c.shadowBlur=id===3?0:5;c.stroke()
    }
    c.shadowBlur=0
  }
  c.globalAlpha=1
}
function card(id) {
  if(mode==='waves')return `<div class="record">${icon('bin')}<canvas></canvas><span class="time">0:12</span>${icon('pause')}${icon('send')}</div>`
  return `<div class="box"><div class="prompt">Ask anything, / for commands and skills, or attach files…</div>
    <div class="tools">${icon('clip')}<span class="model">gpt-6.3-astra ⌄　 high ⌄</span><div class="space"></div>${icon('expand')}${icon('mic')}${icon('send')}</div>
    <div class="status v${id}" role="status"><img src="hush-${id}.apng" alt=""><div><em>Kimaki</em> transcribing…</div></div>
    </div><div class="foot"><kbd>Ctrl P · P</kbd> expand editor <span>▸ Upload storage</span></div>`
}
let mode, frame, paused=matchMedia('(prefers-reduced-motion: reduce)').matches, elapsed=0, started=performance.now()
function paint(time){root.querySelectorAll('canvas').forEach((canvas,i)=>draw(canvas,i,time))}
function tick(now){paint(elapsed+(now-started)/1000);frame=requestAnimationFrame(tick)}
function show(next){
  cancelAnimationFrame(frame);mode=next;root.className=mode
  root.innerHTML=`<h1>${mode==='waves'?'Recording':'Transcribing'} · Motion studies</h1>`+labels[mode].map((label,i)=>`<article class="h${i+1}"><h2><b>${mode==='waves'?'W':'H'}${i+1}</b>${label}</h2>${card(i+1)}</article>`).join('')
  document.querySelectorAll('[data-mode]').forEach(b=>b.setAttribute('aria-pressed',b.dataset.mode===mode))
  const toggle=document.querySelector('#toggle');toggle.textContent=paused?'Resume':'Pause'
  if(paused)root.querySelectorAll('img').forEach(img=>{img.onload=()=>{const c=document.createElement('canvas');c.width=48;c.height=26;c.getContext('2d').drawImage(img,0,0);img.replaceWith(c)}})
  if(mode==='waves'){paint(elapsed);if(!paused)frame=requestAnimationFrame(tick)}
}
document.querySelectorAll('[data-mode]').forEach(b=>b.onclick=()=>{history.replaceState(null,'','?variant='+b.dataset.mode);show(b.dataset.mode)})
document.querySelector('#toggle').onclick=()=>{if(!paused)elapsed+=(performance.now()-started)/1000;started=performance.now();paused=!paused;show(mode)}
show(new URLSearchParams(location.search).get('variant')==='hush'?'hush':'waves')
addEventListener('resize',()=>{if(paused && mode==='waves')paint(elapsed)})
