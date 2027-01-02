import Markdown, { type Components } from 'react-markdown'
import remarkGfm from 'remark-gfm'
import { memo, useEffect, useState, type ReactNode } from 'react'
import { CheckCheck, Copy } from 'lucide-react'
import { Button } from '../components/ui/button'
import { CopyWarning } from './copy-warning'
import './markdown.css'
import { SessionReference } from './session-link'

function CodeBlock({ children }: { children?: ReactNode }) {
  const [status, setStatus] = useState<'idle' | 'copying' | 'copied' | 'error'>('idle')
  useEffect(() => {
    if (status !== 'copied') return
    const timer = setTimeout(() => setStatus('idle'), 1800)
    return () => clearTimeout(timer)
  }, [status])
  return <div className="chat-code-block"><div className="chat-code"><Button variant="ghost" size="icon" aria-label={status === 'copied' ? 'Code copied' : 'Copy code'} disabled={status === 'copying'} onClick={async event => {
    const text = event.currentTarget.parentElement?.querySelector('pre')?.textContent || ''
    setStatus('copying')
    try { await navigator.clipboard.writeText(text); setStatus('copied') } catch { setStatus('error') }
  }}><span className="chat-code-copy-icons" data-copied={status === 'copied'} aria-hidden="true"><Copy className="chat-code-copy-idle" /><CheckCheck className="chat-code-copy-success" /></span></Button><pre>{children}</pre></div>
    {status === 'error' && <CopyWarning>Couldn’t copy code. Try again.</CopyWarning>}
  </div>
}

const remarkPlugins = [remarkGfm]
const components: Components = {
    td: ({ node: _node, children, ...props }) => <td {...props} className={typeof children === 'string' && /^\d{2}:\d{2}\.\d{3}$/.test(children) ? 'chat-timestamp' : props.className}>{children}</td>,
    img: ({ alt }) => <span className="chat-muted">{alt || 'External image'} · view the original message in Discord</span>,
    a: ({ href, children }) => {
      let safe = false
      try { const url = new URL(href || ''); safe = url.protocol === 'https:' && !url.username && !url.password } catch { /* no navigation for relative/unsafe links */ }
      return safe ? <SessionReference href={href!}>{children}</SessionReference> : <span>{children}</span>
    },
    pre: CodeBlock,
}
export const ChatMarkdown = memo(function ChatMarkdown({ text }: { text: string }) {
  return <div className="chat-markdown"><Markdown remarkPlugins={remarkPlugins} components={components}>{text}</Markdown></div>
})
