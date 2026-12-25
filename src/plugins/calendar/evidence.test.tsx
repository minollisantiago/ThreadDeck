// @vitest-environment jsdom
import { afterEach, expect, it } from 'vitest'
import { cleanup, render, screen } from '@testing-library/react'
import { calendarDataSchema } from '../../../shared/calendar'
import { reportData, request } from '../../../server/plugins/fixtures.test-support'
import { commitStats, DiffStats, SessionChanges } from './diff-stats'
import { TokenBreakdown } from './summary-sections'
import { CalendarSummary } from './summary'

afterEach(cleanup)
it('keeps optional WeekTrace usage, branches and diff statistics while accepting older snapshots', () => {
  const source = reportData()
  expect(calendarDataSchema.safeParse(source).success).toBe(true)
  const data = calendarDataSchema.parse({ ...source, usage: { total: 1000, recorded: 2, missing: 1, delegated: 1, input: 700, output: 100, reasoning: 20, cache: { read: 150, write: 50 } }, branches: [{ project: 'ThreadDeck', name: 'main', commits: 2 }], dailyUsage: [{ total: 1000, recorded: 2, missing: 1 }], repositoryActivity: [{ directory: '/fixture/threaddeck', days: [{ available: true, commits: 2, files: 3, added: 120, deleted: 30, binary: 1, missingStats: 1 }] }] })
  expect(data.usage?.cache?.read).toBe(150)
  expect(data.usage?.delegated).toBe(1)
  expect(data.repositoryActivity?.[0].days[0].added).toBe(120)
  expect(data.branches?.[0].name).toBe('main')
})
it('totals only recorded confirmed commit stats, counts unique files and marks partial coverage', () => {
  const commits = [{ hash: 'a', subject: 'A', files: ['a.ts', 'b.ts'], stats: { added: 100, deleted: 20, binary: 1 } }, { hash: 'b', subject: 'B', files: ['a.ts'] }]
  const stats = commitStats(commits)
  expect(stats).toEqual({ added: 100, deleted: 20, binary: 1, missingStats: 1, available: true })
  render(<SessionChanges session={{ ...reportData().sessions[0], commits }} />)
  expect(screen.getByLabelText('100 lines added').textContent).toBe('+100')
  expect(screen.getByLabelText('20 lines deleted').textContent).toBe('-20')
  expect(screen.getByText('Partial')).toBeTruthy()
  expect(screen.getByText('1 binary')).toBeTruthy()
  expect(document.body.textContent).toContain('2 files changed')
})
it('does not turn unavailable line statistics into zero changes', () => {
  render(<DiffStats stats={{}} />)
  expect(screen.getByText('Line statistics unavailable')).toBeTruthy()
  expect(screen.queryByLabelText('0 lines added')).toBeNull()
})
it('does not invent missing token breakdown fields in old snapshots', () => {
  render(<TokenBreakdown usage={{ total: 100, recorded: 1, missing: 2 }} />)
  expect(document.body.textContent).toContain('2 calls without usage')
  expect(document.body.textContent).toContain('Reasoning¹Unavailable')
})
it('shows missing token days and unavailable delegated/branch evidence explicitly', () => {
  render(<CalendarSummary report={{ id: 'test', request, generatedAt: Date.now(), data: reportData() }} project="" selectProject={() => {}} />)
  expect(screen.getByLabelText('Tokens by day')).toBeTruthy()
  expect(screen.getByText('Subagent data unavailable.')).toBeTruthy()
  expect(screen.getByText('Historical branch evidence unavailable.')).toBeTruthy()
  expect(document.querySelectorAll('.calendar-token-bars .calendar-bar')).toHaveLength(7)
  expect(document.querySelector('.calendar-token-bars')?.textContent).toContain('—')
})
