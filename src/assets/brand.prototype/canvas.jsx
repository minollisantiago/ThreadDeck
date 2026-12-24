import { useRef, useLayoutEffect } from 'react'
import { Minus, Plus, Scan, RotateCcw, GripVertical } from 'lucide-react'

const storageKey='threaddeck:brand-canvas:v1'
const limit=(n,min=-50000,max=50000)=>Math.min(max,Math.max(min,Number.isFinite(n)?n:0))
const point=({x,y})=>({x:limit(x),y:limit(y)})

export function Canvas({active,samples,copy}) {
  const view=useRef(), board=useRef(), tools=useRef(), command=useRef(), previous=useRef(0)
  useLayoutEffect(()=>{
    const root=view.current, plane=board.current
    if(!active){root.scrollTop=previous.current;return ()=>{previous.current=root.scrollTop}}
    root.scrollTop=0
    const items=[...plane.children], offsets={}, pointers=new Map()
    let x=0,y=0,z=1,frame,delay,space=false,drag=null,blockClick=false
    let saved
    try {
      const data=localStorage.getItem(storageKey)
      if(data && data.length<8000) saved=JSON.parse(data)
    } catch {}
    const save=()=>{
      try {localStorage.setItem(storageKey,JSON.stringify({v:1,x,y,z,offsets}))} catch {}
    }
    for(const node of items) {
      const id=node.dataset.id
      offsets[id]=point(saved?.v===1 && saved.offsets?.[id] || {})
    }
    const paint=()=>{
      frame=0
      plane.style.transform=`translate(${x}px,${y}px) scale(${z})`
      tools.current.value=Math.round(z*100)+'%'
      for(const node of items){
        const shift=offsets[node.dataset.id]
        node.style.translate=`${shift.x}px ${shift.y}px`
      }
    }
    function draw(){
      x=limit(x);y=limit(y)
      if(!frame)frame=requestAnimationFrame(paint)
      clearTimeout(delay);delay=setTimeout(save,350)
    }
    function fit(reset=false){
      const rects=items.map(n=>{
        const shift=offsets[n.dataset.id]
        const l=n.offsetLeft+shift.x,t=n.offsetTop+shift.y
        return {l,t,r:l+n.offsetWidth,b:t+n.offsetHeight}
      })
      const left=Math.min(...rects.map(r=>r.l)),top=Math.min(...rects.map(r=>r.t))
      const w=Math.max(...rects.map(r=>r.r))-left,h=Math.max(...rects.map(r=>r.b))-top
      z=reset?1:limit(Math.min((root.clientWidth-40)/w,(root.clientHeight-100)/h),.04,2)
      x=(root.clientWidth-w*z)/2-left*z;y=(reset?20:(root.clientHeight-h*z-60)/2)-top*z;draw()
    }
    if(saved?.v===1 && [saved.x,saved.y,saved.z].every(Number.isFinite)){
      x=limit(saved.x);y=limit(saved.y);z=limit(saved.z,.04,4);paint()
    } else fit()
    function zoom(factor,cx=root.clientWidth/2,cy=root.clientHeight/2){
      const target=limit(z*factor,.04,4)
      x=cx-(cx-x)*target/z;y=cy-(cy-y)*target/z;z=target;draw()
    }
    command.current=key=>key==='fit'?fit():key==='reset'?fit(true):zoom(key==='+'?1.25:.8)
    const events=new AbortController()
    function listen(target,name,fn,opts={}){ target.addEventListener(name,fn,{...opts,signal:events.signal}) }
    listen(root,'wheel',e=>{
      const message=e.target.closest('.message p')
      if(message && !e.ctrlKey && !e.metaKey && (e.deltaY<0 ? message.scrollTop>0 : message.scrollTop+message.clientHeight<message.scrollHeight))return
      e.preventDefault()
      if(e.ctrlKey||e.metaKey) zoom(Math.exp(-e.deltaY*.004),e.clientX,e.clientY-root.offsetTop)
      else { x-=e.deltaX;y-=e.deltaY;draw() }
    },{passive:false})
    const pinch=()=>{
      const [a,b]=pointers.values()
      return {cx:(a.x+b.x)/2,cy:(a.y+b.y)/2-root.offsetTop,d:Math.max(1,Math.hypot(a.x-b.x,a.y-b.y))}
    }
    function move(id,dx,dy){
      const p=offsets[id];offsets[id]=point({x:p.x+dx,y:p.y+dy});draw()
    }
    listen(root,'pointerdown',e=>{
      if(e.button>1)return
      blockClick=false
      const explicit=e.button===1||space,grip=e.target.closest('.grip')
      if(!explicit && !grip && e.target.closest('.label, .sample button, a, input, .message p, .note'))return
      e.preventDefault();root.setPointerCapture(e.pointerId)
      pointers.set(e.pointerId,{x:e.clientX,y:e.clientY})
      drag=explicit||pointers.size>1?null:grip?.closest('section').dataset.id
      if(drag)grip.focus({preventScroll:true});else root.focus({preventScroll:true})
    },{capture:true})
    listen(root,'pointermove',e=>{
      const old=pointers.get(e.pointerId); if(!old)return
      const before=pointers.size===2?pinch():null
      const dx=e.clientX-old.x,dy=e.clientY-old.y
      old.x=e.clientX;old.y=e.clientY;blockClick=true
      if(before){const after=pinch();x+=after.cx-before.cx;y+=after.cy-before.cy;zoom(after.d/before.d,after.cx,after.cy)}
      else if(drag)move(drag,dx/z,dy/z)
      else {x+=dx;y+=dy;draw()}
    })
    for(const name of ['pointerup','pointercancel','lostpointercapture'])listen(root,name,e=>pointers.delete(e.pointerId))
    listen(root,'click',e=>{if(e.detail && blockClick){e.preventDefault();e.stopPropagation()}},{capture:true})
    const clear=()=>{space=false;for(const id of pointers.keys())if(root.hasPointerCapture(id))root.releasePointerCapture(id);pointers.clear()}
    listen(window,'blur',clear);listen(document,'visibilitychange',clear)
    listen(window,'keyup',e=>{if(e.code==='Space')space=false})
    listen(window,'keydown',e=>{
      if(e.target!==root && e.target!==document.body && !e.target.closest('.grip'))return
      const id=e.target.closest('.grip')?.closest('section').dataset.id
      if(e.code==='Space' && !id){space=true;e.preventDefault();return}
      if(!id && ['+','=','-','0','f'].includes(e.key)){
        e.preventDefault();command.current(({f:'fit',0:'reset','=':'+'})[e.key]||e.key);return
      }
      const delta=({ArrowLeft:[-1,0],ArrowRight:[1,0],ArrowDown:[0,1],ArrowUp:[0,-1]})[e.key]
      if(!delta)return
      e.preventDefault()
      if(id)move(id,delta[0]*10,delta[1]*10)
      else {x-=delta[0]*75;y-=delta[1]*75;draw()}
    })
    listen(root,'focusin',e=>{
      if(e.target===root)return
      const r=e.target.getBoundingClientRect()
      if(r.left<0||r.right>innerWidth)x+=innerWidth/2-r.left-r.width/2
      if(r.top<root.offsetTop||r.bottom>innerHeight-70)y+=(root.clientHeight-70)/2+root.offsetTop-r.top-r.height/2
      draw()
    })
    return ()=>{
      events.abort();clear();clearTimeout(delay);cancelAnimationFrame(frame);save()
      plane.style.transform='';for(const item of items)item.style.translate=''
    }
  },[active])
  return <><div ref={view} className={'viewport '+(active?'canvas':'sheet')} tabIndex={active?0:-1} aria-label="Brand sheet">
    <main ref={board}>{samples.map(([id,name,Preview],i)=><section key={id} data-id={id}>
      <div className="label">{active&&<button className="grip" title={`Move ${name} by dragging or using arrow keys`}><GripVertical/></button>}
        <button title="Copy section name" onClick={()=>copy(name)}><span>{String(i).padStart(2,'0')}</span>{name}</button>
      </div><div className="sample"><Preview/></div>
    </section>)}</main>
  </div>{active&&<div className="camera">{[['-',Minus,'Zoom out'],['+',Plus,'Zoom in'],['fit',Scan,'Fit all'],['reset',RotateCcw,'Reset camera']].map(([key,Icon,label])=><div key={key}><button title={label} onClick={()=>command.current(key)}><Icon/></button>{key==='-'&&<output ref={tools}/>}</div>)}</div>}</>
}
