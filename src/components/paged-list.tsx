import { Fragment, useId, useState, type ReactNode } from 'react'
import { Button } from './ui/button'

export const threadPageSize = 50

// Pagination only controls mounting. Callers retain the full inventory for search,
// counts, unread actions and selection. Key this component by the search scope.
export function PagedList<T>({ items, itemKey, selectedKey, label, children }: {
  items: readonly T[]; itemKey: (item: T) => string; selectedKey?: string | null
  label: string; children: (item: T) => ReactNode
}) {
  const [limit, setLimit] = useState(threadPageSize)
  const id = useId()
  const page = items.slice(0, limit)
  // Deep links must remain visible without mounting every preceding row/project.
  const selected = selectedKey && items.find(item => itemKey(item) === selectedKey)
  if (selected && !page.some(item => itemKey(item) === selectedKey)) page.push(selected)
  const remaining = items.length - page.length
  return <>
    <div id={id} className="paged-list-items">{page.map(item => <Fragment key={itemKey(item)}>{children(item)}</Fragment>)}</div>
    {remaining > 0 && <div className="paged-list-footer">
      <span role="status">Showing {page.length} of {items.length} {label}</span>
      <Button variant="ghost" aria-controls={id} onClick={() => setLimit(value => value + threadPageSize)}>Show {Math.min(threadPageSize, remaining)} more {label}</Button>
    </div>}
  </>
}
