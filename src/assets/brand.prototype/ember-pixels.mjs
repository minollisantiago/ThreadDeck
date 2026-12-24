// Evenstar / Ember · integer-grid artwork. Each scene uses the shipped sprite's canvas.
const swatches = {
  ink:'180f2b', plum:'281434', dusk:'37183d', wing:'57274b', mauve:'834060',
  berry:'b94162', rose:'ed5072', coral:'ff745e', pink:'ff9ecb', blush:'ffb090',
  orange:'ff994e', gold:'ffc879', cream:'fff8d2', paper:'fff5dd', violet:'a785bb',
}
const colors = Object.fromEntries(Object.entries(swatches).map(([k,v])=>[k,Buffer.from(v+'ff','hex')]))
const {sin, cos, round, abs, PI} = Math

export function frame(scene, n, count, width, height) {
  const rgba = Buffer.alloc(width*height*4)
  const theta = n/count * PI*2
  const wave = (cycles=1, phase=0, size=1) => round(sin(theta*cycles+phase)*size)
  function dot(x,y,c) {
    if(x<0 || x>=width || y<0 || y>=height) throw Error(`${scene} frame ${n}: ${x},${y}`)
    colors[c].copy(rgba, (y*width+x)*4)
  }
  function rect(x,y,w,h,c) {
    for(let j=y;j<y+h;j++) for(let i=x;i<x+w;i++) dot(i,j,c)
  }
  function line(x,y,x2,y2,c,weight=1) {
    const steps=Math.max(abs(x2-x),abs(y2-y),1)
    for(let i=0;i<=steps;i++)rect(round(x+(x2-x)*i/steps),round(y+(y2-y)*i/steps),weight,weight,c)
  }
  function box(x,y,w,h,r,c) {
    for(let i=0;i<h;i++) {
      const cut=Math.max(0,r-Math.min(i,h-i-1))
      rect(x+cut,y+i,w-2*cut,1,c)
    }
  }
  function oval(x,y,rx,ry,c) {
    for(let i=-ry;i<=ry;i++) {
      const a=Math.floor(Math.sqrt(1-(i/(ry+.25))**2)*(rx+.35))
      rect(x-a,y+i,2*a+1,1,c)
    }
  }
  function star(x,y,r,c='cream') {
    line(x-r,y,x+r,y,c);line(x,y-r,x,y+r,c)
    if(r>=3)rect(x-1,y-1,3,3,c)
  }
  function tiny(working) {
    const x=working?10:20,y=6+wave(2),closed=n===count-4
    // A different sprite at badge scale, with a four-pixel eye and a single-pixel catchlight.
    box(x-9,y+4,19,14,3,'rose');box(x-8,y+2,17,16,2,'wing')
    box(x-7,y+2,15,13,2,'plum')
    for(const d of [-1,1]) {
      line(x+d*7,y,x+d*3,y+3,'plum');line(x+d*7,y+1,x+d*2,y+3,'pink');line(x+d*6,y+2,x+d*2,y+4,'rose')
      const a=x+d*4
      if(closed)rect(a-2,y+8,5,1,'gold')
      else {
        box(a-3,y+5,7,6,2,'gold');box(a-2,y+5,5,4,1,'cream')
        rect(a-1,y+6,3,3,'ink');dot(a,y+6,'paper')
      }
      rect(x+d*3,y+14,1,1,'mauve');rect(x+d*2,y+15,1,1,'mauve')
    }
    rect(x-1,y+11,3,1,'coral');dot(x,y+12,'gold')
    if(working) {
      box(1,y-1,19,5,2,'berry');box(3,y-4,15,7,3,'orange');rect(7,y-5,7,6,'gold')
      rect(1,y+1,19,2,'coral');rect(3,y,15,1,'gold');star(10,y-2,1)
      box(22,3,26,18,2,'berry');box(22,3,25,17,1,'coral');rect(23,3,23,1,'gold');rect(24,5,21,13,'ink')
      rect(32,21,6,2,'rose');rect(28,23,14,1,'blush')
      for(let i=0;i<4;i++) {
        const length=Math.min(13,Math.max(0,(n-i*7)*2+3))
        const left=i===1||i===2?29:26
        rect(left,7+i*3,length,1,['pink','gold','coral','cream'][i]);if(length<13){rect(left+length,6+i*3,1,2,'cream');break}
      }
      rect(0,24,48,2,'wing');rect(1,23,21,1,'violet')
      for(let i=0;i<10;i++)dot(2+i*2,23,'dusk')
      for(const s of [-1,1])box(x+5*s-3,20+s*wave(4),7,3,1,'berry')
    } else {
      for(let i=0;i<4;i++){const h=4+wave(3,i*1.37,3);rect(i*2,13-h,1,2*h+1,i%2?'gold':'rose')}
      line(12,y+6,12,y+1,'pink');line(12,y+1,16,y-3,'pink');rect(16,y-3,9,1,'pink');line(25,y-2,28,y+1,'pink');line(28,y+1,28,y+6,'pink')
      for(const d of [-1,1]){box(x+9*d-1,y+5,3,7,1,'rose');rect(x+9*d,y+6,1,4,'blush')}
      star(x,y,1);rect(x-7,24,15,1,'mauve')
      box(32,4,16,16,2,'gold');box(32,4,16,15,2,'paper');line(34,19,34,22,'gold');line(35,20,37,18,'gold')
      for(let i=0;i<3;i++)rect(35,8+3*i,Math.max(0,Math.min([9,10,6][i],n-i*6+2)),1,'wing')
    }
  }
  // The feet stay anchored. Only the head layer, brows and pupils change pose.
  function owl(x,base,{look=0,eyesY=0,nap=false,phones=false,bob=0}={}) {
    const y=base-29+bob+(nap?3:0), blink=nap || [33,34,94,95].includes(n)
    oval(x,base,16,2,'ink')
    for(const d of [-1,1]) {
      box(x+d*6-2,base-1,5,3,1,'orange');rect(x+d*6-1,base,3,1,'gold')
    }
    oval(x,base-9,17,8,'rose');oval(x,base-9,16,8,'wing')
    for(const d of [-1,1]) {
      line(x+d*12,base-13,x+d*17,base-4,'berry',2)
      line(x+d*13,base-11,x+d*16,base-5,'coral')
      line(x+d*10,base-8,x+d*14,base-4,'mauve')
      line(x+d*5,base-5,x+d*3,base-4,'berry')
    }
    // Flared ear tips and the tapered, dark mask of the Evenstar mark.
    const rows=[15,14,14,13,13,13,14,14,15,15,15,15,15,15,15,15,15,14,14,13,12,11,10,8,6,4,2]
    rows.forEach((r,i)=>{
      const notch=[14,12,10,5,3,2,1][i]||0
      if(i>25 && nap)return
      if(i>=3 && i<9)rect(x-8,y+i,17,1,'wing')
      for(const d of [-1,1]) {
        line(x+d*notch,y+i,x+d*r,y+i,i<10?'dusk':i<19?'plum':'ink')
        dot(x+d*r,y+i,i<5?'pink':i<16?'berry':'mauve')
      }
    })
    for(const d of [-1,1]) {
      line(x+d*12,y+3,x+d*7,y+4,'pink');line(x+d*7,y+4,x+d*2,y+8,'pink');line(x+d*9,y+5,x+d*4,y+7,'rose')
      const a=x+d*7
      if(blink){rect(a-4,y+14,9,2,'gold');rect(a-5,y+12,2,2,'gold');rect(a+4,y+12,2,2,'gold')}
      else {
        oval(a,y+13,5,5,'gold');oval(a,y+12,5,4,'cream')
        const pupil=a+(look===0?-d:Math.sign(look))
        box(pupil-3,y+10+eyesY,6,6,2,'plum');rect(pupil,y+11+eyesY,2,2,'paper')
      }
    }
    rect(x-3,y+19,7,1,'coral');rect(x-2,y+20,5,1,'coral');rect(x-1,y+21,3,1,'orange');dot(x,y+22,'orange')
    if(phones){
      line(x-17,y+8,x-17,y+3,'pink');line(x-17,y+3,x-12,y-2,'pink');line(x-12,y-2,x+12,y-2,'pink');line(x+12,y-2,x+17,y+3,'pink');line(x+17,y+3,x+17,y+9,'pink')
      for(const d of [-1,1]){box(x+16*d-2,y+9,5,11,1,'ink');box(x+16*d-2,y+9,5,10,2,'berry');rect(x+17*d,y+11,1,5,'gold')}
    }
    star(x,y-(phones?6:4),n%30<5?3:2,'gold');dot(x,y-(phones?6:4),'cream')
  }
  function desk() {
    oval(79,87,68,5,'ink');rect(6,85,148,1,'mauve');rect(23,85,84,1,'rose')
    for(const [i,x] of [11,34,49,104,118,148,19,140].entries()) {
      const y=[39,19,28,10,33,22,11,46][i]
      star(x,y,(n+i*11)%60<8?1:0,i%3?'berry':'gold')
    }
  }
  function plant(x){
    for(const [dx,y] of [[-9,51],[8,47],[-11,61],[11,57],[9,67]]) {
      const tip=x+dx+wave(1,y)
      line(x,74,tip,y,'mauve');line(tip,y,x+round(dx/2),y+7,'berry',3);line(tip,y,x+round(dx/2),y+6,'coral');line(tip,y+1,tip,y+4,'rose')
    }
    box(x-7,73,15,12,2,'berry');rect(x-5,74,8,10,'coral');rect(x-4,75,2,7,'blush');rect(x-8,72,17,3,'rose');rect(x-8,72,14,1,'gold')
  }
  function books(x){
    for(let j=0;j<3;j++) {
      const l=x+(j===1?3:0),y=78-7*j
      box(l,y,44,7,1,j===1?'berry':'rose');rect(l+4,y+1,38,4,'blush');rect(l+6,y+1,34,1,'cream');rect(l+26,y+3,13,1,'coral')
      rect(l+2,y,1,6,'gold');rect(l+10,y+1,3,7,'wing')
    }
  }
  function computer(x,type='terminal') {
    // Keyboard and a three-quarter CRT, looking slightly to the left.
    box(x+9,74,41,9,2,'wing');rect(x+9,77,40,2,'berry')
    box(x,39,61,38,4,'berry');box(x,39,55,38,4,'rose');box(x,39,53,36,3,'coral')
    rect(x+3,39,46,1,'cream');rect(x+1,42,2,29,'blush');rect(x+52,43,1,27,'pink')
    for(let j=0;j<6;j++)rect(x+55,55+3*j,5,1,'wing')
    for(let j=0;j<9;j++)dot(x+55+j%5,43+j,'rose')
    box(x+5,43,43,26,3,'wing');box(x+6,44,41,24,3,'ink');box(x+7,45,39,22,3,'plum')
    line(x+9,50,x+13,46,'wing');line(x+9,53,x+12,50,'wing')
    rect(x+7,71,3,2,n%30<24?'cream':'berry');rect(x+10,71,2,2,'rose');rect(x+35,71,12,2,'berry');rect(x+35,71,11,1,'wing')
    box(x-2,80,54,7,2,'berry');box(x-1,80,52,5,1,'blush')
    for(let j=0;j<2;j++)for(let i=0;i<15;i++)rect(x+2+i*3-j,81+j*2,i===6&&j===1?9:2,1,'wing')
    rect(x+2,85,45,1,'cream')
    if(type==='music') {
      for(let i=0;i<9;i++){const a=2+round(abs(sin(theta*8+i*.7))*5);rect(x+13+i*3,56-a,2,2*a+1,i%2?'pink':'rose');rect(x+13+i*3,56-a,2,2,'gold')}
    } else if(type==='signal') {
      for(let a=0;a<3;a++)for(const d of [-1,1]){
        const r=11-3*a,h=49+4*a,c=(n+6*a)%45<28?'rose':'mauve'
        line(x+26,h,x+26+d*(r-4),h+1,c,2);line(x+26+d*(r-4),h+1,x+26+d*r,h+4,c,2)
      }
      rect(x+25,62,3,2,'rose');line(x+18,47,x+35,64,'cream',2)
    } else {
      line(x+17,51,x+22,56,'gold',2);line(x+22,56,x+17,61,'gold',2)
      if(n%15<10)rect(x+27,60,9,2,'pink')
    }
  }
  function question(x,y) {
    y+=wave(2);rect(x-3,y,6,1,'gold');rect(x-4,y+1,2,3,'gold');rect(x+3,y+1,2,4,'gold');line(x+3,y+5,x,y+8,'gold',2);rect(x,y+11,2,2,'cream')
  }
  function note(x,y) {oval(x,y,2,1,'gold');rect(x+1,y-7,1,8,'gold');line(x+2,y-7,x+5,y-5,'pink')}
  function big() {
    desk()
    if(scene==='lost-thread') {
      books(23);plant(138)
      for(let i=0;i<2;i++) {
        const x=18+i*11,y=23+i*10+wave(2,i)
        box(x,y,40,23,3,i?'coral':'berry');box(x+3,y+3,34,17,1,'dusk')
        for(let j=0;j<7;j++)rect(x+6,y+23+j,8-j,1,i?'coral':'berry')
        for(let j=0;j<3;j++)box(x+10+j*8,y+9,4,4,1,(j===Math.floor(n/10)%3)?'gold':'rose')
      }
      owl(100,84,{look:-2,eyesY:-1,bob:wave(2)});question(113,32)
      const x=61+wave(1,0,10),y=49+wave(2,0,5)
      line(x+9,y+9,84,77,'wing',4);line(x+9,y+9,84,76,'gold',2)
      oval(x,y,15,15,'plum');oval(x,y,14,14,'coral');oval(x,y,13,13,'gold');oval(x,y,12,12,'dusk')
      line(x-10,y-2,x-4,y-8,'pink');rect(x-6,y,13,2,'cream');rect(x-6,y+4,8,2,'rose')
      return
    }
    if(scene==='lofi') {
      books(11);computer(65,'music');owl(34,63,{phones:true,bob:wave(8),nap:n>59&&n<94})
      note(16+wave(2),21+wave(4));note(50+wave(3),13+wave(2))
      line(52,50,57,71,'violet');line(57,71,65,74,'violet');return
    }
    const fishing=scene==='fishing',signal=scene==='lost-signal',sleep=scene==='sleep'
    const x=fishing||signal?65:79
    plant(x-49);computer(x-26,signal?'signal':'terminal')
    const mothX=79+round(55*cos(theta)),mothY=25+wave(3,0,12)
    owl(x,38,{nap:sleep && (n<77||n>101),look:sleep?0:scene==='watch'?Math.sign(mothX-x)*2:2,eyesY:fishing?1:0,bob:wave(2)})
    if(sleep||scene==='watch') {
      line(114,77,133,77,'mauve');line(133,77,138,81,'mauve');box(122,80,12,6,2,'berry');box(122,80,10,4,2,'blush');rect(127,80,1,2,'wing')
    }
    if(sleep) {
      if(n<77||n>101)for(let i=0;i<2;i++) {
        const a=42+i*9,b=14+i*9+wave(2,i,2),w=6-i*2
        rect(a,b,w+1,1,'gold');line(a,b+w,a+w,b,'gold');rect(a,b+w,w+1,1,'gold')
      }
    } else if(signal){
      question(90,12)
      const y=53+wave(2,0,4)
      line(99,71,109,71,'berry',2);line(109,71,114,79,'berry',2);line(114,79,127,79,'berry',2);line(127,79,131,74,'berry',2);line(131,74,131,y,'berry',2)
      box(125,y,14,11,2,'rose');rect(127,y+1,10,6,'blush');rect(128,y-5,2,6,'gold');rect(134,y-5,2,6,'gold')
      if(n%30<20)for(const d of [-1,0,1])line(131+d*7,y-8,131+d*12,y-14,'gold')
    } else if(fishing) {
      const tug=Math.max(0,cos(theta*2))**6, hook=round(81-21*tug),top=round(27-13*tug)
      for(let i=0;i<3;i++){
        const r=9+i*6+wave(3,i,2)
        oval(129,84,r,2+i,i===1?'mauve':'wing');oval(129,84,r-2,1+i,'ink')
      }
      line(76,35,105,top,'gold',2);line(105,top,120,top-2,'coral',2);line(120,top-2,129,top,'gold')
      line(129,top,129,hook,'pink');box(126,hook-2,7,5,1,'rose');rect(126,hook,7,1,'cream')
      if(tug>.24){oval(129,hook+7,5,3,'orange');line(132,hook+7,137,hook+4,'coral',2);line(132,hook+7,137,hook+9,'coral',2);dot(127,hook+6,'ink');rect(126,hook+8,5,1,'gold')}
    } else {
      const flap=wave(12,0,2)
      for(const d of [-1,1]){oval(mothX+d*3,mothY+flap,2,2,'blush');rect(mothX+d*2,mothY,1,3,'pink')}
      rect(mothX,mothY-1,1,5,'cream');star(mothX+6,mothY-4,1,'gold')
    }
  }
  if(width===48)tiny(scene==='hush-working');else big()
  return rgba
}
