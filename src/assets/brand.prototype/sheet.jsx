import { createRoot } from 'react-dom/client'
import { useState, useContext, useEffect, useRef } from 'react'
import { ArrowUp, Check, Download, LayoutDashboard, Link2, Mic, Moon, Pause, Play, RotateCcw, Sun, Square, Volume2, Inbox, Terminal, FileText } from 'lucide-react'
import { HushAvatar } from '../../chat/hush-avatar'
import { Identity, Hush, Landscape, Pixel } from './art'
import { Canvas } from './canvas'

const directions = [
  { id:'04', title:'Night Shift', line:'A lookout for every open thread.',
    note:'Use the four-point star for new activity. Reserve the warm glow for the thread that needs attention.',
    palettes: [
      ['Ember', '180f2b 37183d ff5d76 ff9ecb ffc879 fff8d2'],
      ['Citrus', '1b1728 55213f f56633 ffaf58 ffe077 fff6ce'],
      ['Orchid', '200f30 512052 d84396 fda3f9 ffbd99 fff0f6'],
      ['Grove', '0a2224 124b48 2db292 96efd0 ffce71 fcffde'],
    ],
    pigments: '180f2b 37183d ff5d76 ff9ecb ffc879 fff8d2 ff9a54 251533 ff849f ff7957 fff6d7',
    mapping:[0,1,2,3,4,5,4,0,3,2,5],
  },
  { id:'11', title:'Moonwatch', line:'A quiet companion for late sessions.',
    note:'The crescent stays above Hush. Cool highlights move with the eyes, so even a small avatar can show where work is happening.',
    palettes: [
      ['Polar', '111338 342c98 7958eb 9385ff 8fe6ff fffef5'],
      ['Lagoon', '071c34 104a75 008ea9 5edae2 a2ffd7 e1fff9'],
      ['Dawn', '231633 703369 d564a0 f3a7da ffdf94 fff6ed'],
      ['Eclipse', '111820 30445e 4e708d 94b5ce cff4ff f9fdff'],
    ],
    pigments: '111338 342c98 9363fa fffef5 caeaff 9385ff b1cfff 5944db 6766ad fffacf bdfeff 1c1957 8fe6ff 141443 463392',
    mapping:[0,1,2,5,4,3,4,2,1,5,4,0,4,0,1],
  },
  { id:'21', title:'Evenstar', line:'One light for the thread you’re following.',
    note:'A single star sits between the ear tips. Keep the face and wings close in tone so the eyes stay clear at taskbar size.',
    palettes: [
      ['Ember', '180f2b 37183d ff5d76 ff9ecb ffc879 fff8d2'],
      ['Apricot', '25152a 532039 ff794f ffaf87 ffd880 fff5dc'],
      ['Lilac', '1b1431 38244e 985fd9 d3adff ffcc96 fff7e9'],
      ['Seaglass', '0a1c29 16374a 19a499 8ce5d0 ffd98e fffbe3'],
    ],
    pigments:'180f2b 37183d ff5d76 ff9ecb ffc879 fff8d2 ff9a54 281434 672f4d 341a37 ff849f 251533 fff5dd ff91ac fff6d7 ff7957',
    mapping:[0,1,2,3,4,5,4,0,1,1,3,0,5,3,5,2],
  },
]
const roles = ['Ink','Shadow','Signal','Accent','Spark','Paper']
const url = svg => `data:image/svg+xml,${encodeURIComponent(svg)}`
const initial = new URLSearchParams(location.search)
const study = Math.max(0,directions.findIndex(d=>d.id===(initial.get('study') || '21')))
const preset = directions[study].palettes.findIndex(([name])=>name.toLowerCase()===initial.get('palette'))
function makeMark(index, choice) {
  if (!choice) return url(ORIGINALS[index])
  const {palettes,pigments,mapping}=directions[index]
  const tones = palettes[choice][1].split(' ')
  const colors = pigments.split(' ')
  return url(ORIGINALS[index].replace(/#([a-f0-9]{6})/gi, (hex,color) => {
    const role=mapping[colors.indexOf(color.toLowerCase())]
    return role === undefined ? hex : '#'+tones[role]
  }))
}

function Cover() {
  const {id,title,line,mark}=useContext(Identity)
  return <div className="cover"><Landscape/><div className="headline"><small>ThreadDeck &nbsp; / &nbsp; Identity {id}</small><h1>{title}</h1><p>{line}</p></div>
    <img className="mainMark" src={mark} alt={`${title} app icon`}/></div>
}

function Palette() {
  const {palettes, choice, choose, colors, copy, title} = useContext(Identity)
  const tokens=Object.fromEntries(roles.map((name,i)=>[name.toLowerCase(),colors[i]]))
  return <div className="palette">
    <div className="variants">{palettes.map(([name,codes],i)=><button key={name} aria-pressed={i===choice} onClick={()=>choose(i)}>
      <span className="dots">{codes.split(' ').slice(2,5).map(c=><i key={c} style={{background:'#'+c}}/>)}</span>{name}</button>)}
      <a className="export" download={`${title}-${palettes[choice][0]}.json`} href={'data:application/json,'+encodeURIComponent(JSON.stringify(tokens,null,2))}><Download/>Tokens</a></div>
    <div className="chips">{colors.map((hex,i)=>{
      const [r,g,b]=hex.slice(1).match(/../g).map(v=>parseInt(v,16)/255).map(c=>c<=.04045?c/12.92:((c+.055)/1.055)**2.4)
      const color=.2126*r+.7152*g+.0722*b>.179?'#000':'#fff'
      return <button onClick={()=>copy(hex)} title={'Copy '+hex} key={i} style={{background:hex,color}}><span>{roles[i]}</span><b>{hex}</b></button>
    })}</div>
  </div>
}

function Marks() {
  const {mark,title,note,choice,palettes} = useContext(Identity)
  return <div className="marks">
    <div className="lockups">{['night','day'].map(t=><div key={t} className={t}><img width="49" alt="" src={mark}/><strong>ThreadDeck</strong></div>)}</div>
    <div className="sizes">{[16,24,32,48,64].map(n=><div key={n}><img src={mark} width={n} alt=""/><small>{n}px</small></div>)}
      <a className="export" href={mark} download={`${title}-${palettes[choice][0]}.svg`}><Download/> SVG</a></div>
    <p className="note">{note}</p>
  </div>
}

function Type() {
  return <div className="type"><div><small>Display &nbsp; / &nbsp; System sans · 700</small><strong>ThreadDeck</strong></div>
    <div><small>Interface &nbsp; / &nbsp; JetBrains Mono · 400</small><div className="mono">Ready when you are.<br/><span>0123456789 &nbsp; # / @ → {'{ }'}</span></div></div>
    <p className="note">Use a short sentence for the status. Follow it with a next step when something needs attention.</p></div>
}

function Characters() {
  return <div className="figures">{['Current','Ready','Reading','Thinking','Asleep'].map((name,i)=><figure key={name}>
    {i===0?<HushAvatar/>:<Hush size={84} pose={['','idle','read','think','sleep'][i]}/>}
    <figcaption>{name}</figcaption></figure>)}</div>
}
function Sprites() {
  return <div className="figures pixels">{['work','voice','search','signal','sleep'].map((scene,i)=><figure key={scene}><Pixel scene={scene} width={155}/><figcaption>{['Coding','Listening','Searching','Offline','Resting'][i]}</figcaption></figure>)}</div>
}

function Empty() {
  const {moon,evenstar}=useContext(Identity)
  return <div className="empty mono">{[
    ['New thread',evenstar?'Where should we start?':moon?'What shall we explore?':'What are we building?', 'Type a prompt to start.'],
    ['Search','No matching threads','Try a shorter phrase.'],
    ['Connection','Signal lost','Your draft is saved on this device.'],
  ].map(([label,title,detail],i)=><div key={label}><small>{label}</small><div className="emptyArt">{i===0?<Hush size={107}/>:<Pixel width={205} scene={i===1?'search':'signal'}/>}</div><strong>{title}</strong><span>{detail}</span></div>)}</div>
}

function Activity() {
  const {mark,moon,evenstar}=useContext(Identity)
  return <div className="activity mono">
    <div><div className="orbit"><img src={mark} alt="" width="42"/><i/></div>Opening workspace…</div>
    <div><div className="scan"><i/><i/><i/></div>Loading threads…</div>
    <div><div className="typing">{evenstar?<i className="guideStar">✦</i>:[0,1,2].map(n=><i key={n}>{moon?'☾':'✦'}</i>)}</div>Waiting for a reply…</div>
  </div>
}

function Chat() {
  const {paused,moon} = useContext(Identity)
  const [draft,setDraft]=useState('Summarize the latest changes.')
  const [prompt,setPrompt]=useState('How’s the release looking?')
  const [phase,setPhase]=useState('ready')
  const [text,setText]=useState('The desktop build is ready. The new shortcut opens the last active thread.')
  const busy=['sending','working','streaming','voice'].includes(phase)
  const answer = 'Two changes: the session picker now remembers your project, and empty threads open faster.'
  useEffect(()=>{
    if (!busy) return
    const id=setTimeout(()=>{
      if (phase==='voice') { setDraft('Show me the open threads.'); setPhase('ready') }
      if (phase==='sending') setPhase('working')
      if (phase==='working') setPhase('streaming')
      if (phase==='streaming') {
        if (text===answer) setPhase('done')
        else setText(paused ? answer : answer.slice(0,text.length+3))
      }
    },paused?50:({sending:500, working:2200,streaming:60,voice:2300})[phase])
    return ()=>clearTimeout(id)
  },[phase,text,paused])
  function send(e) {
    e?.preventDefault()
    if(busy || !draft.trim()) return
    setPrompt(draft.trim()); setDraft(''); setText(''); setPhase('sending')
  }
  const voice=phase==='voice'
  return <div className="demo mono">
    <div className="windowTitle"><Terminal/> release-notes <small>Local simulation</small></div>
    <div className="messages">
      <div className={'message '+phase}><b className="you">Y</b><div><strong>You</strong><time>22:17</time><p>{prompt}</p></div></div>
      <div className="message"><Hush pose={busy?'think':'idle'} size={36}/><div><strong>Hush</strong><time>22:18</time>
        <p aria-live="polite">{text || (phase==='stopped'?'Stopped.':phase==='sending'?'Sending…':'Reading changes…')}{busy && !voice && <i className="caret"/>}</p>
      </div></div>
    </div>
    <form onSubmit={send} className={busy?'busy':''}>
      <div className="badge"><Pixel scene={voice?'voice':busy?'work':'sleep'} width={50}/>{voice?'Transcribing…':busy?'Agent is working…':phase==='done'?'Reply ready':'Ready'}</div>
      <input aria-label="Demo prompt" value={draft} placeholder="Ask about this project…" onChange={e=>setDraft(e.target.value)}/>
      <div className="compose"><span>{moon?'☾':'✦'} &nbsp; Build</span><button type="button" title="Simulate voice input" disabled={busy} onClick={()=>setPhase('voice')}><Mic/></button>
      {busy?<button key="stop" type="button" className="send" title="Stop demo" onClick={()=>setPhase('stopped')}><Square/></button>:<button key="submit" className="send" type="submit" title="Send demo prompt" disabled={!draft.trim()}><ArrowUp/></button>}</div>
    </form>
    <div className="demoFoot"><span>Sample reply · no live agent</span><button disabled={busy} onClick={()=>{ setPrompt('Summarize the latest changes.');setText('');setPhase('sending') }}><RotateCcw/>Replay</button></div>
  </div>
}

function Motions() {
  const [run,replay]=useState(0)
  return <div className="motions mono"><div className="windowTitle"><Volume2/> Prompt states <button onClick={()=>replay(run+1)}><RotateCcw/>Replay</button></div>
    <div key={run} className="motionRows">{['Drafting','Sending','Transcribing','Working','Complete'].map((name,i)=><div key={name}>
      <div><strong>{name}</strong><small>{['1 s · step','320 ms · rise','720 ms · pulse','2.4 s · glance','480 ms · settle'][i]}</small></div>
      <div className="motionArt">{[<span>Type a prompt<i className="caret"/></span>,<span className="launch"><ArrowUp/></span>,<Pixel width={86} scene="voice"/>,<Hush pose="read" size={54}/>,<span className="complete"><Check/>Done</span>][i]}</div>
    </div>)}</div></div>
}
function Desktop() {
  const {mark}=useContext(Identity)
  return <div className="desktop mono">
    <div className="notification"><img width="42" src={mark} alt=""/><div><strong>ThreadDeck</strong><time>now</time><p>Build complete. Open release-notes to review.</p></div></div>
    <div className="tray"><Inbox/><FileText/><span><img width="29" src={mark} alt="ThreadDeck in taskbar"/></span><Terminal/><time>22:18</time></div>
  </div>
}

const samples = [
  ['cover','Identity',Cover], ['palette','Color studies',Palette],
  ['marks','Logo & scale',Marks], ['type','Typography & voice',Type],
  ['characters','Hush expressions',Characters], ['sprites','Pixel art',Sprites],
  ['empty','Empty & recovery states',Empty], ['chat','Conversation & composer',Chat], ['motion','Prompt motion',Motions],
  ['activity','Loading states',Activity], ['desktop','Desktop presence',Desktop],
]

function App() {
  const [index,setIndex]=useState(study)
  const [choices,setChoices]=useState(directions.map((_,i)=>i===study?Math.max(0,preset):0))
  const [paused,toggle]=useState(matchMedia('(prefers-reduced-motion: reduce)').matches)
  const [light,flip]=useState(initial.get('mode')==='light')
  const [canvas,setCanvas]=useState(false)
  const [feedback,notify]=useState('')
  const timer=useRef()
  const direction=directions[index], choice=choices[index], moon=direction.id==='11', evenstar=direction.id==='21'
  const colors=direction.palettes[choice][1].split(' ').map(c=>'#'+c)
  const mark=makeMark(index,choice)
  const vars=Object.fromEntries(['ink','shadow','hot','accent','spark','paper'].map((key,i)=>['--'+key,colors[i]]))
  function choose(i) {setChoices(choices.map((c,n)=>n===index?i:c))}
  useEffect(()=>{
    const palette=direction.palettes[choice][0].toLowerCase()
    history.replaceState(null,'',`?study=${direction.id}&palette=${palette}${light?'&mode=light':''}`)
    document.title=`${direction.title} · ThreadDeck identity ${direction.id}`
  },[index,choice,light])
  async function copy(value) {
    try {await navigator.clipboard.writeText(value);notify('Copied');clearTimeout(timer.current);timer.current=setTimeout(()=>notify(''),1500)}
    catch {window.prompt('Copy this value',value)}
  }
  return <Identity.Provider value={{...direction,moon,evenstar,mark,colors,choice,choose,paused,copy}}>
    <div className={`studio ${light?'light':''} ${paused?'paused':''}`} style={vars}>
      <header>
        <div className="brand"><img width="31" src={mark} alt=""/>ThreadDeck<span>Brand studio</span></div>
        <nav>{directions.map(({id,title},i)=><button key={id} aria-pressed={index===i} onClick={()=>setIndex(i)}><span>{id}</span>{title}</button>)}</nav>
        <div className="tools">
          <button title={paused?'Play motion':'Pause motion'} onClick={()=>toggle(!paused)}>{paused?<Play/>:<Pause/>}</button>
          <button title={light?'Dark mode':'Light mode'} onClick={()=>flip(!light)}>{light?<Moon/>:<Sun/>}</button>
          <button title={canvas?'Return to sheet':'Open canvas'} aria-pressed={canvas} onClick={()=>setCanvas(!canvas)}><LayoutDashboard/></button>
          <button className="share" title="Copy link to this palette" onClick={()=>copy(location.href)}><Link2/><span>Share</span></button>
        </div>
      </header>
      <Canvas active={canvas} samples={samples} copy={copy}/>
      <div role="status" className="feedback">{feedback}</div>
    </div>
  </Identity.Provider>
}
createRoot(document.getElementById('root')).render(<App/>)
