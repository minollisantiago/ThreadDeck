import { useEffect, useLayoutEffect, useRef, useState } from 'react'
import { CircleAlert, FileText, Mic, Undo2, X } from 'lucide-react'
import { inlineAudioType } from '../../shared/audio'
import { TooltipHint } from '../components/ui/tooltip'
import { attachmentSize } from './attachment-row'
import type { Draft } from './drafts'
import './attachment-pills.css'

type Files = Draft['files']
type Item = Files[number]

// Keep source bytes out of localStorage and submission payloads. Undo and
// navigation reuse the draft's file objects; dropping them releases the blobs.
const images = new WeakMap<Item, File>()
export function rememberImage(item: Item, source: File) {
  if (source.type.startsWith('image/') || /\.(png|jpe?g|webp|gif|bmp|avif)$/i.test(item.name)) images.set(item, source)
}

function FileLabel({ file, detailed, open }: { file: Item; detailed: boolean; open: () => void }) {
  const [src, setSrc] = useState<string>()
  const image = images.get(file)
  useEffect(() => {
    if (!image) return
    const url = URL.createObjectURL(image)
    setSrc(url)
    return () => URL.revokeObjectURL(url)
  }, [image])
  const info = file.available === false ? 'Reattach after reload' : attachmentSize(file.size)
  const body = <>
    {file.available === false ? <CircleAlert size={17} aria-label="Reattach this file after reload" />
      : src ? <img src={src} alt="" onError={() => setSrc(undefined)} />
      : inlineAudioType(file.name) ? <Mic size={16} /> : <FileText size={16} />}
    <span>{file.name}{detailed && <small>{info}</small>}</span>
  </>
  return <TooltipHint label={<>{src && <img className="chat-pill-preview" src={src} alt="" />}{file.name}<br />{info}</>}>
    {detailed ? <span className="chat-pill-label" tabIndex={0}>{body}</span>
      : <button className="chat-pill-label" aria-haspopup="dialog" onClick={open}>{body}</button>}
  </TooltipHint>
}

// At normal composer width: four 156px pills, +6, Remove all. Narrow
// panes reserve the trailing controls before allocating whole pill slots.
function capacity(width: number, count: number) {
  if (count < 2) return count
  const space = width - 96
  if (count <= 4 && count * 164 <= space + 8) return count
  return Math.max(1, Math.min(4, Math.floor((space + 8 - 56) / 164)))
}

export function AttachmentPills({ files, change, disabled, audioEnabled }: {
  files: Files; change: (files: Files) => void; disabled: boolean; audioEnabled: boolean
}) {
  const [undo, setUndo] = useState<{ removed: Files; empty: Files }>()
  const [width, setWidth] = useState(0)
  const row = useRef<HTMLDivElement>(null)
  const manager = useRef<HTMLDialogElement>(null)
  const attached = files.length > 0
  useLayoutEffect(() => {
    const node = row.current
    if (!node) return
    const measure = () => setWidth(node.clientWidth)
    measure()
    const observer = new ResizeObserver(measure)
    observer.observe(node)
    return () => observer.disconnect()
  }, [attached])
  useEffect(() => {
    if (!undo) return
    if (files !== undo.empty) { setUndo(undefined); return }
    const timeout = window.setTimeout(() => setUndo(undefined), 10000)
    return () => window.clearTimeout(timeout)
  }, [files, undo])
  if (!attached) {
    if (!undo || files !== undo.empty) return null
    return <div className="chat-pill-bar"><span role="status">Removed {undo.removed.length} attachments</span>
      <button disabled={disabled} onClick={() => { change(undo.removed); setUndo(undefined) }}><Undo2 size={14} />Undo</button>
    </div>
  }
  const visible = capacity(width, files.length)
  function item(file: Item, detailed: boolean) {
    const audio = audioEnabled && inlineAudioType(file.name)
    return <span className="chat-file-pill" key={file.id} data-missing={file.available === false}>
      <FileLabel file={file} detailed={detailed} open={() => manager.current?.showModal()} />
      {audio && <label className="chat-audio-prompt-toggle" title="Audio prompt">
        <input type="checkbox" aria-label="Audio prompt" disabled={disabled} checked={!!file.audioPrompt} onChange={event => change(files.map(other => {
          const audioPrompt = other.id === file.id && event.target.checked
          return audioPrompt === !!other.audioPrompt ? other : { ...other, audioPrompt }
        }))} />{detailed && 'Audio prompt'}
      </label>}
      <button className="chat-pill-remove" aria-label={`Remove ${file.name}`} disabled={disabled} onClick={() => {
        if (files.length === 1) manager.current?.close()
        change(files.filter(other => other.id !== file.id))
      }}><X size={14} /></button>
    </span>
  }
  return <div className="chat-pill-bar">
    <div className="chat-pill-strip" ref={row}>
      {files.slice(0, visible).map(file => item(file, false))}
      {visible < files.length && <button className="chat-pill-more" aria-haspopup="dialog" aria-label={`Manage attachments, ${files.length - visible} more`} onClick={() => manager.current?.showModal()}>+{files.length - visible}</button>}
      {files.length > 1 && <button className="chat-pill-clear" disabled={disabled} onClick={() => {
        const empty: Files = []
        setUndo({ removed: files, empty }); change(empty)
      }}><X size={13} />Remove all</button>}
    </div>
    <dialog ref={manager} className="chat-file-manager" aria-label="Manage attachments" onClick={event => { if (event.target === manager.current) manager.current.close() }}>
      <div>
        <header>Attachments · {files.length}<button aria-label="Close attachments" onClick={() => manager.current?.close()}><X size={16} /></button></header>
        <div className="chat-file-list">{files.map(file => item(file, true))}</div>
      </div>
    </dialog>
  </div>
}
