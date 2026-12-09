import { shiftDate, type CalendarRequest } from '../../shared/calendar.ts'

export const request: CalendarRequest = { from: '2026-12-06', to: '2026-12-12', timezone: 'UTC', projects: [] }
export function reportData(input = request) {
  const days = (Date.parse(input.to) - Date.parse(input.from)) / 86_400_000 + 1
  const start = Date.parse(`${input.from}T09:00:00Z`)
  return {
    week: input.from, timezone: input.timezone, hours: 1, daily: Array.from({ length: days }, (_, i) => i ? 0 : 1),
    dates: Array.from({ length: days }, (_, i) => Date.parse(`${shiftDate(input.from, i)}T12:00:00Z`)),
    projects: [{ name: 'ThreadDeck', directory: '/fixture/threaddeck', color: '#88C1F2', hours: 1, sessions: 1 }],
    sessions: [{ id: 'ses_calendar', title: 'Calendar integration', directory: '/fixture/threaddeck', projectDirectory: '/fixture/threaddeck', project: 'ThreadDeck', guild: '1526236793048141935', thread: '1580231103979978864', models: ['test-model'], prompt: 'Build a calendar.', outcome: 'Calendar report prepared.', status: 'No linked commits', color: '#88C1F2', estimatedHours: 1, commits: [], possible: [] }],
    blocks: [{ session: 'ses_calendar', day: 0, start, end: start + 3_600_000, minute: 540, duration: 60, lane: 0, lanes: 1 }],
    notes: ['Only retained local activity is covered.'], method: 'Synthetic fixture', summary: { lines: ['One recorded session.', 'Most activity: ThreadDeck.', 'No follow-ups inferred.'], followups: [] },
  }
}
