import { useEffect, useId, useRef, useState, type KeyboardEvent } from 'react'
import { defaultModelSchema, modelCatalogSchema, type ModelCatalog, type ModelChoice } from '../../shared/chat'
import { chatRequest, jsonRequest } from './api'
import './slash.css'

type PickerProps = { command: string; arguments: string; close: () => void } & (
  | { threadId: string; initial?: never; apply: (text: string) => void }
  | { threadId?: never; initial: { projectId: string; current: ModelChoice | null }; apply: (model: ModelChoice | null, saveDefault: boolean) => void }
)
const automatic = 'automatic'
export function ModelPicker({ threadId, initial, command, arguments: args, close, apply }: PickerProps) {
  const dialog = useRef<HTMLDialogElement>(null)
  const search = useRef<HTMLInputElement>(null), list = useRef<HTMLDivElement>(null), onClose = useRef(close)
  const [saveDefault, setSaveDefault] = useState(false), [saving, setSaving] = useState(false), [saveError, setSaveError] = useState('')
  onClose.current = () => { if (!saving) close() }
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
    void chatRequest(initial ? `projects/${initial.projectId}/models` : `threads/${threadId}/models`, modelCatalogSchema, { signal: abort.signal }).then(value => {
      if (abort.signal.aborted) return
      setCatalog(value)
      const [name, requestedVariant] = args.trim().split(/\s+/)
      const choice = initial ? initial.current : value.current
      const current = choice ? `${choice.providerID}/${choice.id}` : ''
      const model = value.models.find(model => `${model.providerID}/${model.id}` === (variantsOnly ? current : name || current))
      const key = model ? `${model.providerID}/${model.id}` : initial && !current && !name && !variantsOnly ? automatic : ''
      setSelected(key)
      const wanted = variantsOnly ? name || choice?.variant : requestedVariant || (name ? undefined : choice?.variant)
      const effort = wanted && model?.variants.includes(wanted) ? wanted : 'default'
      setVariant(effort)
      if (initial && model) setIndex(variantsOnly ? model.variants.filter(v => v !== 'default').indexOf(effort) + 1 : value.models.indexOf(model) + 1)
    }).catch(error => { if (!abort.signal.aborted) setError(error.message) })
    return () => abort.abort()
  }, [threadId, initial?.projectId, initial?.current, command, args, retry])
  const model = catalog?.models.find(model => `${model.providerID}/${model.id}` === selected)
  const needle = query.trim().toLowerCase()
  const options = variantsOnly
    ? (model ? ['default', ...model.variants.filter(value => value !== 'default')].map(value => ({ value, title: value === 'default' ? 'Default variant' : value, detail: '' })).filter(option => option.title.toLowerCase().includes(needle)) : [])
    : (catalog?.models || []).filter(model => `${model.name} ${model.providerID}/${model.id}`.toLowerCase().includes(needle)).map(model => ({ value: `${model.providerID}/${model.id}`, title: model.name, detail: `${model.providerID}/${model.id}` }))
  if (initial && !variantsOnly && automatic.includes(needle)) options.unshift({ value: automatic, title: 'Automatic', detail: 'Let Kimaki choose' })
  const active = Math.min(index, Math.max(0, options.length - 1))
  async function confirmSelection(key: string, effort: string) {
    if (!initial) return apply(`${key}${effort !== 'default' ? ` ${effort}` : ''}`)
    if (saving) return
    const item = catalog?.models.find(model => `${model.providerID}/${model.id}` === key)
    if (!item && key !== automatic) return
    const choice = item ? { providerID: item.providerID, id: item.id, ...(effort !== 'default' && { variant: effort }) } : null
    if (saveDefault) {
      setSaving(true); setSaveError('')
      try { await chatRequest(`projects/${initial.projectId}/default-model`, defaultModelSchema, jsonRequest({ defaultModel: choice })) }
      catch (error) { setSaving(false); setSaveError(error instanceof Error ? error.message : 'Could not save the default model'); return }
    }
    apply(choice, saveDefault)
  }
  const choose = (value: string) => {
    setIndex(options.findIndex(option => option.value === value))
    if (variantsOnly) setVariant(value)
    else if (selected !== value) { setSelected(value); setVariant('default') }
    search.current?.focus({ preventScroll: true })
  }
  useEffect(() => { list.current?.querySelector('[data-active="true"]')?.scrollIntoView?.({ block: 'nearest' }) }, [active, query])
  function keyDown(event: KeyboardEvent<HTMLDialogElement>) {
    if (event.nativeEvent.isComposing) return
    if (event.key === 'Escape') { event.preventDefault(); event.stopPropagation(); onClose.current(); return }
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
      void confirmSelection(nextModel, nextVariant)
    }
  }
  return <dialog open className="chat-command-list slash-picker model-picker" ref={dialog} onKeyDown={keyDown} onCancel={event => { event.preventDefault(); onClose.current() }} aria-label={variantsOnly ? 'Switch model variant' : initial ? 'Choose starting model' : 'Switch session model'}>
    <header><strong>{variantsOnly ? 'Variants & thinking effort' : initial ? 'Starting model' : 'Session models'}</strong><span>↑ ↓ · Enter apply · Esc close</span></header>
    <input ref={search} type="search" aria-label={variantsOnly ? 'Find a variant or thinking effort' : 'Find a model'} placeholder={variantsOnly ? 'Search variants and thinking effort…' : 'Search models and providers…'} aria-controls={catalog && !error ? id : undefined} aria-activedescendant={catalog && !error && options.length ? `${id}-${active}` : undefined} aria-autocomplete="list" value={query} onChange={event => { setQuery(event.target.value); setIndex(0) }} />
    <p className="model-selection-summary">{model ? `${selected}${variant !== 'default' ? ` ${variant}` : ''}` : selected === automatic ? 'Automatic' : 'Choose a model'}{initial && catalog && ` · App default: ${catalog.current ? [catalog.current.id, catalog.current.variant].filter(Boolean).join(' ') : 'Automatic'}`}</p>
    <div className="model-picker-scroll" ref={list}>
    {error ? <p role="alert">{error} <button onClick={() => setRetry(value => value + 1)}>Retry</button></p> : !catalog ? <p role="status">Loading available models…</p> : <div className="model-picker-options" role="listbox" id={id} aria-label={variantsOnly ? 'Model variants and thinking effort' : 'Available models'}>
      {options.map((option, position) => <button key={option.value} id={`${id}-${position}`} type="button" role="option" tabIndex={-1} aria-selected={(variantsOnly ? variant : selected) === option.value} data-active={position === active} onMouseDown={event => event.preventDefault()} onMouseMove={() => setIndex(position)} onClick={() => choose(option.value)}><strong>{option.title}</strong><span className="model-selection-check" aria-hidden="true">{(variantsOnly ? variant : selected) === option.value ? '✓' : ''}</span>{option.detail && <small>{option.detail}</small>}</button>)}
      {!options.length && <p role="status">{variantsOnly && !model ? 'The current session model is unavailable. Use the model menu first.' : variantsOnly ? 'No matching variants.' : 'No matching enabled models.'}</p>}
    </div>}
    </div>
    {saveError && <p role="alert">{saveError}</p>}
    <footer>{initial ? <label><input type="checkbox" disabled={saving} checked={saveDefault} onChange={event => setSaveDefault(event.target.checked)} />Default for all new threads</label> : <span>Session only · next step · no prompt sent</span>}
      <button disabled={saving} onClick={close}>Cancel</button><button className="model-picker-apply" disabled={saving || !model && selected !== automatic || !catalog || Boolean(error)} onClick={() => void confirmSelection(selected, variant)}>{saving ? 'Saving…' : initial ? saveDefault ? 'Save default' : 'Use once' : 'Apply to session'}</button></footer>
  </dialog>
}
