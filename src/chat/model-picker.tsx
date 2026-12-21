import { useEffect, useId, useRef, useState, type KeyboardEvent } from 'react'
import { modelCatalogSchema, type ModelCatalog } from '../../shared/chat'
import { chatRequest } from './api'
import './slash.css'

export function ModelPicker({ threadId, command, arguments: args, close, apply }: { threadId: string; command: string; arguments: string; close: () => void; apply: (text: string) => void }) {
  const dialog = useRef<HTMLDialogElement>(null)
  const search = useRef<HTMLInputElement>(null), list = useRef<HTMLDivElement>(null), onClose = useRef(close)
  onClose.current = close
  const id = useId()
  const variantsOnly = !['models', 'model'].includes(command)
  const [catalog, setCatalog] = useState<ModelCatalog | null>(null), [error, setError] = useState(''), [retry, setRetry] = useState(0)
  const [query, setQuery] = useState(''), [selected, setSelected] = useState(''), [variant, setVariant] = useState('default'), [index, setIndex] = useState(0)
  useEffect(() => {
    const previous = document.activeElement
    search.current?.focus({ preventScroll: true })
    let outsidePress = false
    const outside = (target: EventTarget | null) => target instanceof Node && !dialog.current?.contains(target)
    const press = (event: PointerEvent) => { outsidePress = outside(event.target); if (outsidePress) event.preventDefault() }
    const click = (event: MouseEvent) => {
      if (outsidePress && outside(event.target)) { event.preventDefault(); event.stopPropagation(); onClose.current() }
      outsidePress = false
    }
    const focus = (event: FocusEvent) => { if (outside(event.target)) search.current?.focus({ preventScroll: true }) }
    document.addEventListener('pointerdown', press, true); document.addEventListener('click', click, true); document.addEventListener('focusin', focus)
    return () => {
      document.removeEventListener('pointerdown', press, true); document.removeEventListener('click', click, true); document.removeEventListener('focusin', focus)
      if (previous instanceof HTMLElement && previous.isConnected) previous.focus({ preventScroll: true })
    }
  }, [])
  useEffect(() => {
    const abort = new AbortController(); setCatalog(null); setError('')
    void chatRequest(`threads/${threadId}/models`, modelCatalogSchema, { signal: abort.signal }).then(value => {
      if (abort.signal.aborted) return
      setCatalog(value)
      const [name, requestedVariant] = args.trim().split(/\s+/)
      const current = value.current ? `${value.current.providerID}/${value.current.id}` : ''
      const model = value.models.find(model => `${model.providerID}/${model.id}` === (variantsOnly ? current : name || current))
      setSelected(model ? `${model.providerID}/${model.id}` : '')
      const wanted = variantsOnly ? name || value.current?.variant : requestedVariant || (name ? undefined : value.current?.variant)
      setVariant(wanted && model?.variants.includes(wanted) ? wanted : 'default')
    }).catch(error => { if (!abort.signal.aborted) setError(error.message) })
    return () => abort.abort()
  }, [threadId, command, args, retry])
  const model = catalog?.models.find(model => `${model.providerID}/${model.id}` === selected)
  const needle = query.trim().toLowerCase()
  const options = variantsOnly
    ? (model ? ['default', ...model.variants.filter(value => value !== 'default')].map(value => ({ value, title: value === 'default' ? 'Default variant' : value, detail: '' })).filter(option => option.title.toLowerCase().includes(needle)) : [])
    : (catalog?.models || []).filter(model => `${model.name} ${model.providerID}/${model.id}`.toLowerCase().includes(needle)).map(model => ({ value: `${model.providerID}/${model.id}`, title: model.name, detail: `${model.providerID}/${model.id}` }))
  const active = Math.min(index, Math.max(0, options.length - 1))
  const choose = (value: string) => {
    if (variantsOnly) setVariant(value)
    else if (selected !== value) { setSelected(value); setVariant('default') }
    search.current?.focus({ preventScroll: true })
  }
  useEffect(() => { list.current?.querySelector('[data-active="true"]')?.scrollIntoView?.({ block: 'nearest' }) }, [active, query])
  function keyDown(event: KeyboardEvent<HTMLDialogElement>) {
    if (event.nativeEvent.isComposing) return
    if (event.key === 'Escape') { event.preventDefault(); event.stopPropagation(); close(); return }
    if ((event.ctrlKey || event.metaKey) && event.key === 'Enter') { event.preventDefault(); event.stopPropagation(); return }
    if (event.key === 'Tab') {
      const targets = [...(dialog.current?.querySelectorAll<HTMLElement>('input,button:not(:disabled)') || [])].filter(element => element.tabIndex >= 0)
      const first = targets[0], last = targets.at(-1)
      if (event.shiftKey && document.activeElement === first) { event.preventDefault(); last?.focus() }
      else if (!event.shiftKey && document.activeElement === last) { event.preventDefault(); first?.focus() }
      return
    }
    if (event.target !== search.current || event.altKey || event.ctrlKey || event.metaKey || !catalog || error || !options.length) return
    if (event.key === 'ArrowDown' || event.key === 'ArrowUp') { event.preventDefault(); setIndex((active + (event.key === 'ArrowDown' ? 1 : -1) + options.length) % options.length) }
    else if (event.key === 'Enter' && !event.shiftKey) {
      event.preventDefault(); event.stopPropagation()
      const value = options[active].value
      const nextModel = variantsOnly ? selected : value
      const nextVariant = variantsOnly ? value : selected === value ? variant : 'default'
      apply(`${nextModel}${nextVariant !== 'default' ? ` ${nextVariant}` : ''}`)
    }
  }
  return <dialog open className="chat-command-list slash-picker model-picker" ref={dialog} onKeyDown={keyDown} onCancel={event => { event.preventDefault(); close() }} aria-label={variantsOnly ? 'Switch model variant' : 'Switch session model'}>
    <header><strong>{variantsOnly ? 'Variants & thinking effort' : 'Session models'}</strong><span>↑ ↓ · Enter apply · Esc close</span></header>
    <input ref={search} type="search" aria-label={variantsOnly ? 'Find a variant or thinking effort' : 'Find a model'} placeholder={variantsOnly ? 'Search variants and thinking effort…' : 'Search models and providers…'} aria-controls={catalog && !error ? id : undefined} aria-activedescendant={catalog && !error && options.length ? `${id}-${active}` : undefined} aria-autocomplete="list" value={query} onChange={event => { setQuery(event.target.value); setIndex(0) }} />
    <p className="model-selection-summary">{model ? `${selected}${variant !== 'default' ? ` ${variant}` : ''}` : 'Choose a model'}</p>
    <div className="model-picker-scroll" ref={list}>
    {error ? <p role="alert">{error} <button onClick={() => setRetry(value => value + 1)}>Retry</button></p> : !catalog ? <p role="status">Loading available models…</p> : <div className="model-picker-options" role="listbox" id={id} aria-label={variantsOnly ? 'Model variants and thinking effort' : 'Available models'}>
      {options.map((option, position) => <button key={option.value} id={`${id}-${position}`} type="button" role="option" tabIndex={-1} aria-selected={(variantsOnly ? variant : selected) === option.value} data-active={position === active} onMouseDown={event => event.preventDefault()} onMouseMove={() => setIndex(position)} onClick={() => choose(option.value)}><strong>{option.title}</strong><span className="model-selection-check" aria-hidden="true">{(variantsOnly ? variant : selected) === option.value ? '✓' : ''}</span>{option.detail && <small>{option.detail}</small>}</button>)}
      {!options.length && <p role="status">{variantsOnly && !model ? 'The current session model is unavailable. Use the model menu first.' : variantsOnly ? 'No matching variants.' : 'No matching enabled models.'}</p>}
    </div>}
    </div>
    <footer><span>Session only · next step · no prompt sent</span><button onClick={close}>Cancel</button><button className="model-picker-apply" disabled={!model || !catalog || Boolean(error)} onClick={() => apply(`${selected}${variant !== 'default' ? ` ${variant}` : ''}`)}>Apply to session</button></footer>
  </dialog>
}
