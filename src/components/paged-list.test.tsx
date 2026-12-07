// @vitest-environment jsdom
import { afterEach, expect, it } from 'vitest'
import { cleanup, fireEvent, render, screen } from '@testing-library/react'
import { PagedList } from './paged-list'

afterEach(cleanup)
const items = Array.from({ length: 100_000 }, (_, index) => ({ id: String(index) }))
const itemKey = (item: { id: string }) => item.id
const row = (item: { id: string }) => <span data-testid="row">{item.id}</span>

it('mounts only the first page of a 100k-item inventory and explicitly loads more', () => {
  render(<PagedList items={items} itemKey={itemKey} label="threads">{row}</PagedList>)
  expect(screen.getAllByTestId('row')).toHaveLength(50)
  expect(screen.getByRole('status').textContent).toBe('Showing 50 of 100000 threads')
  fireEvent.click(screen.getByRole('button', { name: 'Show 50 more threads' }))
  expect(screen.getAllByTestId('row')).toHaveLength(100)
})

it('includes a selected item outside the current page without loading its predecessors', () => {
  const { rerender } = render(<PagedList items={items} itemKey={itemKey} selectedKey="99999" label="threads">{row}</PagedList>)
  expect(screen.getAllByTestId('row')).toHaveLength(51)
  expect(screen.getByText('99999')).toBeTruthy()
  rerender(<PagedList items={items} itemKey={itemKey} selectedKey="0" label="threads">{row}</PagedList>)
  expect(screen.getAllByTestId('row')).toHaveLength(50)
})

it('keeps the loaded page on data refresh and resets when the search scope changes', () => {
  const { rerender } = render(<PagedList key="all" items={items.slice(0, 101)} itemKey={itemKey} label="threads">{row}</PagedList>)
  fireEvent.click(screen.getByRole('button', { name: 'Show 50 more threads' }))
  rerender(<PagedList key="all" items={items.slice(0, 101)} itemKey={itemKey} label="threads">{row}</PagedList>)
  expect(screen.getAllByTestId('row')).toHaveLength(100)
  fireEvent.click(screen.getByRole('button', { name: 'Show 1 more threads' }))
  expect(screen.getAllByTestId('row')).toHaveLength(101)
  expect(screen.queryByRole('button')).toBeNull()
  rerender(<PagedList key="search" items={items.slice(0, 101)} itemKey={itemKey} label="threads">{row}</PagedList>)
  expect(screen.getAllByTestId('row')).toHaveLength(50)
})
