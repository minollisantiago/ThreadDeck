import ready from '../assets/hush/ready.png'
import asleep from '../assets/hush/asleep.png'
import reading from '../assets/hush/reading.png'
import thinking from '../assets/hush/thinking.png'
import './hush-avatar.css'

const expressions = { ready, asleep, reading, thinking }
export type HushExpression = keyof typeof expressions | 'sleeping'

export function ChatHush({ expression }: { expression: HushExpression }) {
  if (expression === 'sleeping') {
    return <span className="chat-hush-avatar" data-expression="sleeping" data-working="false" aria-hidden="true">
      <span className="chat-hush-sleep-face" />
    </span>
  }
  return <img src={expressions[expression]} alt="" draggable={false} className="chat-hush-avatar"
    data-expression={expression} data-working={expression === 'reading' || expression === 'thinking'} />
}

// The proposal illustrations animate the individual parts of this one-ink puppet.
export function HushAvatar() {
  return <svg viewBox="0 0 80 80" aria-hidden="true" focusable="false" className="chat-hush-avatar">
    <g className="chat-hush-body">
    <path fill="currentColor" fillRule="evenodd" d="M8 68C18 62 17 43 22 31Q20 21 23 15Q25 13 33 19Q40 15 47 19Q55 13 57 15Q60 21 58 31C63 43 62 62 72 68Q40 77 8 68Z
      M24 21C31 19 36 22 39 29C34 24 29 22 24 21Z
      M56 21C49 19 44 22 41 29C46 24 51 22 56 21Z
      M37 32a7 7 0 1 0-14 0a7 7 0 1 0 14 0Z
      M57 32a7 7 0 1 0-14 0a7 7 0 1 0 14 0Z
      M35 43Q40 41 45 43L41 50Q40 52 39 50Z" />
    <g className="chat-hush-pupils" fill="currentColor"><circle cx="31" cy="33" r="3" /><circle cx="49" cy="33" r="3" /></g>
    </g>
  </svg>
}
