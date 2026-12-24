import { createContext, useContext, useId } from 'react'

export const Identity = createContext(null)
const range = n => Array.from({length:n}, (_,i) => i)
const star = 'M0-10Q1-1 9 0Q1 1 0 10Q-1 1-9 0Q-1-1 0-10Z'
const crescent = 'M0-10A10 10 0 1 0 10 3Q-4 4 0-10Z'
export function Landscape() {
  const { moon,evenstar } = useContext(Identity)
  return <svg className="landscape" viewBox="0 0 1200 340" preserveAspectRatio="xMidYMid slice" aria-hidden="true">
    <defs>
      <radialGradient id="dusk" cx="78%" cy="102%" r="87%" gradientTransform="translate(0 -1.53) scale(1 2.5)">
        <stop stopColor="var(--spark)"/><stop offset=".24" stopColor="var(--hot)"/><stop offset=".52" stopColor="var(--shadow)"/><stop offset="1" stopColor="var(--ink)"/>
      </radialGradient>
      <path id="pine" d="M0 0L-5-1-2-3-14-5-8-10-12-9-6-17-10-15-5-22-8-21-3-29-6-28 0-44 6-28 3-29 8-21 5-22 10-15 6-17 12-9 8-10 14-5 2-3 5-1Z"/>
    </defs>
    <rect width="1200" height="340" fill="url(#dusk)"/>
    {range(85).map(i => <circle key={i} cx={(i*283)%1196} cy={i*i*29%260} r={i%3*.42+.42} fill="var(--paper)" opacity={.16+(i%7)*.08}/>) }
    {[ [520,66,1],[641,160,.5],[1130,65,1.1],[1007,120,.6],[743,85,.7],[442,202,.5],[1065,191,.55] ].map(([x,y,s],i) => <g key={x} transform={`translate(${x} ${y}) scale(${s})`}><path className="twinkle" style={{animationDelay:`-${i*.6}s`}} fill="var(--paper)" d={star}/></g>)}
    <g fill="none" stroke="var(--paper)" strokeOpacity=".26">
      <circle cx="877" cy="165" r="146"/><circle cx="877" cy="165" r="178" strokeDasharray="1 6"/>
      <ellipse cx="877" cy="165" rx="272" ry="62" transform="rotate(-17 877 165)"/>
    </g>
    <path fill="var(--shadow)" opacity=".6" d="M0 299L394 255 502 269 720 179 762 214 809 190 924 241 1116 154 1200 199V340H0Z"/>
    {moon && <path fill="var(--spark)" opacity=".62" d="M635 214L720 179 759 211 716 192 722 204 700 195ZM1021 198L1116 154 1186 192 1125 170 1132 179 1104 168Z"/>}
    <path fill="var(--shadow)" d="M0 274L208 282 334 253 496 294 675 237 738 257 797 233 911 291 1031 224 1078 232 1200 189V340H0Z"/>
    {evenstar?<Coast/>:<g fill="var(--ink)">
      <path d="M0 239Q180 293 357 277T670 310Q785 330 920 303T1200 231V340H0Z"/>
      {range(95).map(i => { const x=i*13; return <use key={i} href="#pine" transform={`translate(${x} ${x<600?265+x*.102:333-(x-630)**2*.00032}) scale(${.2+(i*7%11)*.07})`}/> })}
      <g transform="translate(1068 251)">{moon ? <><path d="M-36 27V-2A36 36 0 0 1 36-2V27ZM-40-2H40V5H-40Z"/><path stroke="var(--ink)" strokeWidth="10" d="M-6-27L-44-57"/><path stroke="var(--spark)" strokeWidth="3" d="M-40-62L-49-52M-23 9H-15M-9 9H-1M5 9H13"/></> : <><path d="M-26 35L-17-26H17L26 35H20L14-18H-14L-20 35ZM-27-24H27V-20H-27ZM-20-27V-49L0-61 20-49V-27ZM-28-47L0-65 28-47Z"/><path stroke="var(--ink)" strokeWidth="3" d="M-19-17L19 22M19-17L-19 22M0-58V-83"/><path stroke="var(--spark)" strokeWidth="10" d="M-16-39H-8M-5-39H5M8-39H16"/><circle cy="-83" r="3" fill="var(--spark)" className="twinkle"/></>}</g>
    </g>}
  </svg>
}

function Coast() {
  return <g fill="var(--ink)">
    <path d="M0 268H1200V340H0Z"/>
    <path fill="var(--hot)" opacity=".2" d="M0 269H1200V334L925 304 520 323 0 278Z"/>
    {range(24).map(i=><rect key={i} x={505+(i*319)%609} y={272+(i*i*5)%43} width={15+i*37%132} height={i%2+1} fill="var(--spark)" opacity={.06+(i%5)*.055}/>)}
    <path d="M0 239L125 268 282 254 400 282 539 285 676 330H0ZM948 299L1025 273 1061 249 1111 244 1200 209V340H1132Z"/>
    <g transform="translate(1081 244)">
      <path fill="var(--paper)" opacity=".22" d="M-13-80L-187-127V-68L-13-71Z"/>
      <path d="M-25 12L-14-66H14L25 12ZM-22-71H22V-64H-22ZM-15-71V-88H15V-71ZM-20-86L0-104 20-86Z"/>
      <path stroke="var(--paper)" strokeWidth="12" d="M-11-78H11" className="twinkle"/>
      <path stroke="var(--spark)" strokeWidth="8" d="M-4-48H4M-4-28H4M-4-8H4"/>
    </g>
  </g>
}

// Reuse the exact downloadable mark, animating its named layers within the SVG image.
function Evenstar({size,pose}) {
  const {mark,paused,colors}=useContext(Identity)
  const styles={
    read:'.pupil {animation:read 2.4s infinite ease-in-out} @keyframes read {25%,65%{transform:translate(-3px,5px)}}',
    think:'.owl {transform-origin:64px 96px;animation:tilt 3.6s infinite ease-in-out} @keyframes tilt {30%{transform:rotate(-6deg)}75%{transform:rotate(5deg)}}',
    sleep:'.owl {animation:sleep 4s infinite ease-in-out} @keyframes sleep {50%{transform:translateY(5px)}}',
  }
  const motion=paused?'':`<style>
    .star {animation:glow 3s ease-in-out infinite} @keyframes glow {50%{opacity:.48}}
    .lid {transform-origin:42px 70px;animation:blink 5.6s infinite} @keyframes blink {44%,48%{transform:scaleY(1)}46%{transform:scaleY(.06)}}
    ${styles[pose]||''}
  </style>`
  const extra={
    read:`<path fill="${colors[5]}" d="M25 98L64 106 103 98V117L64 125 25 117Z"/><path fill="${colors[2]}" d="M25 102L64 110 103 102V121L64 128 25 121Z"/><path stroke="${colors[0]}" stroke-width="2" d="M64 110V128"/>`,
    think:`<g fill="${colors[5]}"><circle cx="86" cy="33" r="2"/><circle cx="93" cy="28" r="3"/><circle cx="101" cy="23" r="4"/></g>`,
    sleep:`<style>.lid{display:none}</style><path d="M25 73Q41 93 58 73M70 73Q87 93 103 73" fill="none" stroke="${colors[5]}" stroke-width="6" stroke-linecap="round"/>`,
  }
  const art=decodeURIComponent(mark.slice(mark.indexOf(',')+1)).replace('</svg>',`${motion}<g clip-path="url(#edge)">${extra[pose]||''}</g></svg>`)
  return <img width={size} height={size} alt={`Hush · ${pose}`} src={'data:image/svg+xml,'+encodeURIComponent(art)}/>
}

export function Hush({size=80, pose='idle'}) {
  const { moon,evenstar } = useContext(Identity)
  const id = useId()
  if(evenstar)return <Evenstar size={size} pose={pose}/>
  return <svg width={size} height={size} viewBox="0 0 100 100" aria-label={`Hush · ${pose}`} role="img" className={'hush '+pose}>
    <defs><linearGradient id={id} x2=".15" y2="1"><stop stopColor={moon?'var(--paper)':'var(--shadow)'}/><stop offset="1" stopColor={moon?'var(--accent)':'var(--ink)'}/></linearGradient></defs>
    <ellipse cx="50" cy="93" rx="40" ry="4" fill="var(--ink)" opacity=".24"/>
    <path stroke="var(--spark)" strokeWidth="5" strokeLinecap="round" d="M32 91h8m20 0h8"/>
    <g className="body">
      <path d="M9 80Q17 68 14 46Q9 30 12 17Q26 19 36 26Q50 22 64 26Q74 19 88 17Q91 30 86 46Q83 68 91 80Q50 101 9 80Z" fill={`url(#${id})`} stroke={moon?'var(--paper)':'var(--accent)'} strokeWidth="2"/>
      {[0,1].map(side=><g key={side} transform={side?'translate(100) scale(-1 1)':''}>
        <path fill={moon?'var(--hot)':'var(--accent)'} d="M15 26Q39 26 49 44Q34 31 15 26Z"/>
        <path opacity=".66" fill={moon?'var(--hot)':'var(--shadow)'} d="M18 59Q18 71 12 79L38 87Q24 74 18 59Z"/>
        <g className="blink"><circle cx="33" cy="49" r="15" fill={moon?'var(--ink)':'var(--paper)'}/>
          <g className="gaze"><circle cx="35" cy="48" r="8" fill={moon?'var(--spark)':'var(--ink)'}/><circle cx="37" cy="45" r="2.7" fill={moon?'var(--ink)':'white'}/></g></g>
        {pose==='sleep' && <path d="M22 48Q32 60 44 48" fill="none" stroke={moon?'var(--ink)':'var(--paper)'} strokeWidth="4" strokeLinecap="round"/>}
      </g>)}
      <path fill={moon?'var(--shadow)':'var(--hot)'} d="M42 65Q50 61 58 65L50 77Z"/>
      {pose==='read' && <g stroke="var(--ink)" strokeWidth="2" strokeLinejoin="round">
        <path fill="var(--paper)" d="M17 71L50 78L83 71V90L50 97L17 90Z"/>
        <path fill="var(--hot)" d="M17 75L50 82L83 75V91L50 98L17 91Z"/>
        <path d="M50 82V97"/>
      </g>}
      {pose==='think' && <g fill="var(--spark)">{[0,1,2].map(i=><circle key={i} className="twinkle" cx={77+i*9} cy={13-4*i} r={2+i*.5} style={{animationDelay:`-${i*.35}s`}}/>)}</g>}
    </g>
    <path className="twinkle" fill="var(--spark)" d={moon?crescent:star} transform="translate(50 11) scale(.76)"/>
  </svg>
}

// A 20 × 18 sprite with interchangeable props. All scene coordinates land on whole pixels.
export function Pixel({scene='work', width=110}) {
  const {moon,evenstar} = useContext(Identity)
  const face=moon?'var(--paper)':'var(--shadow)', eye=moon?'var(--ink)':'var(--paper)'
  const voice = scene==='voice', lost=scene==='signal', find=scene==='search', sleep=scene==='sleep'
  return <svg className={'pixel '+scene} width={width} viewBox="0 0 64 32" role="img" aria-label={'Pixel Hush · '+scene} shapeRendering="crispEdges">
    <path fill="var(--accent)" opacity=".27" d="M3 28H62V29H3ZM8 30H27V31H8ZM42 30H56V31H42Z"/>
    {evenstar?<path fill="var(--paper)" className="twinkle" transform={`translate(${sleep?32:22} 4)`} d="M-1-3H1V-1H3V1H1V3H-1V1H-3V-1H-1Z"/>:<path fill="var(--spark)" className="twinkle" d="M7 13H8V16H7ZM6 14H9V15H6ZM30 2H31V5H30ZM29 3H32V4H29ZM53 7H54V8H53ZM11 7H12V8H11Z"/>}
    <g transform={`translate(${sleep?22:12} 9)`}>
      <path fill="var(--spark)" d="M4 17H8V19H4ZM12 17H16V19H12Z"/>
      <g className="bob">
        <path fill={moon?'var(--accent)':'var(--hot)'} d="M2 0H5V1H7V2H13V1H15V0H18V11H19V14H20V18H0V14H1V11H2Z"/>
        <path fill={face} d="M3 1H4V2H6V3H14V2H16V1H17V12H18V15H19V17H1V15H2V12H3Z"/>
        {evenstar&&<><path fill="var(--ink)" d="M3 4H17V10H16V12H14V14H12V16H8V14H6V12H4V10H3Z"/><path fill="var(--accent)" d="M3 2H6V3H8V4H9V5H7V4H5V3H3ZM17 2H14V3H12V4H11V5H13V4H15V3H17Z"/></>}
        {sleep?<path fill={eye} d="M4 8H9V9H4ZM11 8H16V9H11Z"/>:<g className="blink"><path fill={eye} d="M4 5H8V6H9V10H4V9H3V6H4ZM12 5H16V6H17V9H16V10H11V6H12Z"/><path fill={moon?'var(--spark)':'var(--ink)'} d="M6 7H8V9H6ZM14 7H16V9H14Z"/></g>}
        <path fill={moon?'var(--shadow)':'var(--spark)'} d="M8 11H12V12H11V13H9V12H8Z"/>
        <path fill="var(--accent)" d="M6 14H8V15H6ZM12 14H14V15H12ZM9 15H11V16H9Z"/>
      </g>
    </g>
    {sleep ? <path className="bob" fill="var(--spark)" d="M43 8h5v2h-1v1h-2v1h3v1h-5v-2h1v-1h2v-1h-3zM50 2h5v2h-1v1h-2v1h3v1h-5V5h1V4h2V3h-3z"/> : voice ? <>
      <path fill="var(--accent)" d="M38 12H42V13H43V21H42V22H38V21H37V13H38ZM35 18H36V22H38V23H42V22H44V18H45V23H43V24H41V27H44V28H36V27H39V24H37V23H35Z"/>
      {range(5).map(i=><rect className="bar" key={i} style={{animationDelay:`-${i*.18}s`}} x={48+i*2} y={14+i%2*2} width="1" height={10-i%2*4} fill="var(--spark)"/>)}
    </> : find ? <g className="bob"><path fill="var(--hot)" d="M37 12H46V14H48V16H50V23H48V25H46V26H37V24H35V22H34V16H35V14H37ZM47 23H50V25H52V27H54V29H51V28H49V26H47Z"/><path fill="var(--ink)" d="M38 14H45V16H47V22H45V24H38V22H36V16H38Z"/><path fill="var(--paper)" d="M38 16H42V17H40V19H38Z"/></g> : <>
      <path fill="var(--accent)" d="M36 10H56V11H57V25H48V27H53V28H38V27H43V25H34V11H36ZM24 26H38V28H24Z"/>
      <path fill="var(--ink)" d="M36 12H55V23H36Z"/>
      {lost ? <path className="twinkle" fill="var(--spark)" d="M42 14H44V16H47V14H49V17H47V19H49V21H47V19H44V21H42V18H44V17H42Z"/> : <><path fill="var(--paper)" d="M39 15H41V16H42V17H43V19H42V20H41V21H39V19H41V17H39Z"/><path className="cursor" fill="var(--spark)" d="M45 19H51V21H45Z"/></>}
    </>}
  </svg>
}
