import { useEffect, useLayoutEffect, useRef, useState } from 'react'
import { CircleAlert, FileText, Mic, RotateCcw, Trash2, X } from 'lucide-react'
import { inlineAudioType } from '../../shared/audio'
import { TooltipHint } from '../components/ui/tooltip'
import { attachmentSize } from './attachment-row'
import { localMedia, setAudioPrompt } from './local-media'
import type { Draft } from './drafts'
import './attachment-pills.css'

type Files = Draft['files']
type Item = Files[number]

function useImage(file: Item) {
  const [src, setSrc] = useState<string>()
  const image = localMedia(file)?.image
  useEffect(() => {
    if (!image) return
    const url = URL.createObjectURL(image)
    setSrc(url)
    return () => URL.revokeObjectURL(url)
  }, [image])
  return { src, onError: () => setSrc(undefined) }
}

function FileLabel({ file, detailed, open, outgoing }: { file: Item; detailed: boolean; open: () => void; outgoing?: boolean }) {
  const { src, onError } = useImage(file)
  const missing = !outgoing && file.available === false
  const info = missing ? 'Reattach after reload' : attachmentSize(file.size)
  const body = <>
    {missing ? <CircleAlert size={17} aria-label="Reattach this file after reload" />
      : src ? <img src={src} alt="" onError={onError} />
      : inlineAudioType(file.name) ? <Mic size={16} /> : <FileText size={16} />}
    <span>{file.name}{detailed && <small>{info}</small>}</span>
  </>
  return <TooltipHint disableHoverableContent={outgoing} label={<>{src && <img className="chat-pill-preview" src={src} alt="" />}{file.name}{!outgoing && <><br />{info}</>}</>}>
    {detailed ? <span className="chat-pill-label" tabIndex={0}>{body}</span>
      : <button className="chat-pill-label" aria-haspopup="dialog" onClick={open}>{body}</button>}
  </TooltipHint>
}

// At normal composer width: four 156px pills, +6, Remove all. Narrow
// panes reserve the trailing controls before allocating whole pill slots.
function capacity(width: number, count: number, editable: boolean) {
  if (count < 2) return count
  const action = 48 + 8 // overflow and trash have the same width and gap
  const space = width - (editable ? action : 0)
  if (count <= 4 && count * 164 <= space + 8) return count
  return Math.max(1, Math.min(4, Math.floor((space + 8 - action) / 164)))
}

function useStrip(attached: boolean) {
  const [width, setWidth] = useState(0)
  const row = useRef<HTMLDivElement>(null)
  useLayoutEffect(() => {
    const node = row.current
    if (!node) return
    const measure = () => setWidth(node.clientWidth)
    measure()
    if (typeof ResizeObserver === 'undefined') return
    const observer = new ResizeObserver(measure)
    observer.observe(node)
    return () => observer.disconnect()
  }, [attached])
  return { row, width }
}

function GalleryImage({ file, large = false }: { file: Item; large?: boolean }) {
  const { src, onError } = useImage(file)
  return src ? <img src={src} alt={file.name} onError={onError} /> : <span>{large ? 'Local preview unavailable' : file.name}</span>
}

export function OutgoingImages({ files }: { files: Files }) {
  const { row, width } = useStrip(true)
  const visible = capacity(width, files.length, false)
  const dialog = useRef<HTMLDialogElement>(null)
  const [index, select] = useState<number | null>(null)
  function open(i: number) { select(i); dialog.current?.showModal() }
  return <div className="chat-pill-bar chat-outgoing-images">
    <div className="chat-pill-strip" ref={row}>
      {files.slice(0, visible).map((file, i) => <span className="chat-file-pill" key={file.id}>
        <FileLabel file={file} detailed={false} outgoing open={() => open(i)} />
      </span>)}
      {visible < files.length && <button className="chat-pill-more" aria-haspopup="dialog" aria-label={`View all ${files.length} images`} onClick={() => open(visible)}>+{files.length - visible}</button>}
    </div>
    <dialog ref={dialog} className="chat-file-manager chat-outgoing-gallery" aria-label="Outgoing images" onClose={() => select(null)} onClick={event => { if (event.target === dialog.current) dialog.current.close() }}>
      {index !== null && <div>
        <header>Images · {index + 1} / {files.length}<button aria-label="Close preview" onClick={() => dialog.current?.close()}><X size={16} /></button></header>
        <figure><GalleryImage key={files[index].id} file={files[index]} large /><figcaption>{files[index].name}</figcaption></figure>
        <div className="chat-gallery-thumbs">{files.map((file, i) => <button key={file.id} aria-pressed={index === i} onClick={() => select(i)}><GalleryImage file={file} /></button>)}</div>
      </div>}
    </dialog>
  </div>
}

export function AttachmentPills({ files, change, disabled, audioEnabled }: {
  files: Files; change: (files: Files) => void; disabled: boolean; audioEnabled: boolean
}) {
  const [undo, setUndo] = useState<{ removed: Files; empty: Files }>()
  const attached = files.length > 0
  const { row, width } = useStrip(attached)
  const manager = useRef<HTMLDialogElement>(null)
  useEffect(() => {
    if (!undo) return
    if (files !== undo.empty) { setUndo(undefined); return }
    const timeout = window.setTimeout(() => setUndo(undefined), 10000)
    return () => window.clearTimeout(timeout)
  }, [files, undo])
  if (!attached) {
    if (!undo || files !== undo.empty) return null
    return <div className="chat-pill-bar">
      <button className="chat-pill-undo" disabled={disabled} onClick={() => { change(undo.removed); setUndo(undefined) }}><RotateCcw size={15} aria-hidden />Undo</button>
    </div>
  }
  const visible = capacity(width, files.length, true)
  function item(file: Item, detailed: boolean) {
    const audio = audioEnabled && inlineAudioType(file.name)
    return <span className="chat-file-pill" key={file.id} data-missing={file.available === false}>
      <FileLabel file={file} detailed={detailed} open={() => manager.current?.showModal()} />
      {audio && <label className="chat-audio-prompt-toggle" title="Audio prompt">
        <input type="checkbox" aria-label="Audio prompt" disabled={disabled} checked={!!file.audioPrompt} onChange={event => change(files.map(other => {
          const audioPrompt = other.id === file.id && event.target.checked
          return setAudioPrompt(other, audioPrompt)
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
      {files.length > 1 && <TooltipHint label={`Remove all ${files.length} attachments`}>
        <button className="chat-pill-clear" aria-label="Remove all attachments" disabled={disabled} onClick={() => {
          const empty: Files = []
          setUndo({ removed: files, empty }); change(empty)
        }}><Trash2 size={16} aria-hidden /></button>
      </TooltipHint>}
    </div>
    <dialog ref={manager} className="chat-file-manager" aria-label="Manage attachments" onClick={event => { if (event.target === manager.current) manager.current.close() }}>
      <div>
        <header>Attachments · {files.length}<button aria-label="Close attachments" onClick={() => manager.current?.close()}><X size={16} /></button></header>
        <div className="chat-file-list">{files.map(file => item(file, true))}</div>
      </div>
    </dialog>
  </div>
}
