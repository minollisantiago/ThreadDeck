import { z } from 'zod'

export const calendarDate = z.string().regex(/^\d{4}-\d{2}-\d{2}$/).refine(value => {
  const date = new Date(`${value}T00:00:00Z`)
  return Number.isFinite(date.getTime()) && date.toISOString().slice(0, 10) === value
}, 'Use a valid calendar date')
export function shiftDate(date: string, days: number) {
  const value = new Date(`${date}T12:00:00Z`)
  value.setUTCDate(value.getUTCDate() + days)
  return value.toISOString().slice(0, 10)
}
export function dateInZone(timezone: string, now = Date.now()) {
  const parts = new Intl.DateTimeFormat('en-US', { timeZone: timezone, year: 'numeric', month: '2-digit', day: '2-digit' }).formatToParts(now)
  return `${parts.find(p => p.type === 'year')!.value}-${parts.find(p => p.type === 'month')!.value}-${parts.find(p => p.type === 'day')!.value}`
}
export function currentWeek(timezone: string, now = Date.now()) {
  const today = dateInZone(timezone, now)
  const from = shiftDate(today, -new Date(`${today}T12:00:00Z`).getUTCDay())
  return { from, to: shiftDate(from, 6) }
}
export const calendarRequestSchema = z.object({
  from: calendarDate, to: calendarDate,
  timezone: z.string().min(1).max(100).refine(value => { try { new Intl.DateTimeFormat('en', { timeZone: value }); return true } catch { return false } }, 'Use an IANA timezone'),
  projects: z.array(z.string().min(1).max(4096)).max(100).default([]),
}).strict().refine(value => {
  const days = (Date.parse(`${value.to}T00:00:00Z`) - Date.parse(`${value.from}T00:00:00Z`)) / 86_400_000
  return days >= 0 && days <= 6
}, 'Choose 1–7 inclusive calendar days')
export type CalendarRequest = z.infer<typeof calendarRequestSchema>
const count = z.number().finite().nonnegative()
const usage = z.object({ total: z.number(), recorded: z.number(), missing: z.number(), input: count.optional(), output: count.optional(), reasoning: count.optional(), cache: z.object({ read: count, write: count }).optional(), delegated: count.optional(), subagentRuns: count.optional() }).passthrough()
const diff = { added: count, deleted: count, binary: count }
const commit = z.object({ hash: z.string(), subject: z.string(), files: z.array(z.string()), stats: z.object(diff).optional() }).passthrough()
export const calendarDataSchema = z.object({
  week: calendarDate, timezone: z.string(), hours: z.number(), daily: z.array(z.number()), dates: z.array(z.number()).min(1).max(7),
  projects: z.array(z.object({ name: z.string(), directory: z.string(), color: z.string(), hours: z.number(), sessions: z.number(), usage: usage.optional() }).passthrough()),
  sessions: z.array(z.object({
    id: z.string(), title: z.string(), directory: z.string(), projectDirectory: z.string().optional(), project: z.string(),
    guild: z.string(), thread: z.string().nullable(), models: z.array(z.string()), prompt: z.string(),
    outcome: z.string(), status: z.string(), color: z.string(), estimatedHours: z.number(),
    commits: z.array(commit), possible: z.array(commit), usage: usage.optional(),
  }).passthrough()),
  blocks: z.array(z.object({ session: z.string(), day: z.number().int().min(0).max(6), start: z.number(), end: z.number(), minute: z.number(), duration: z.number(), lane: z.number(), lanes: z.number(), usage: usage.optional() }).passthrough()),
  notes: z.array(z.string()), method: z.string(), usage: usage.optional(),
  repositoryActivity: z.array(z.object({ directory: z.string(), days: z.array(z.object({ available: z.boolean(), commits: count, files: count.optional(), added: count.optional(), deleted: count.optional(), binary: count.optional(), missingStats: count.optional() }).passthrough()) })).optional(),
  dailyUsage: z.array(usage).optional(),
  branches: z.array(z.object({ project: z.string(), name: z.string(), commits: count })).optional(),
  unattributedBranchCommits: count.optional(), possibleCommits: count.optional(),
  inventory: z.array(z.object({ project: z.string(), sessions: count, excludedSubagents: count.optional() }).passthrough()).optional(),
  summary: z.object({ lines: z.array(z.string()), followups: z.array(z.object({ id: z.string(), text: z.string() })) }),
}).passthrough()
export const calendarReportSchema = z.object({
  id: z.uuid(), generatedAt: z.number(), request: calendarRequestSchema, data: calendarDataSchema,
})
export type CalendarReport = z.infer<typeof calendarReportSchema>
export type CalendarSession = CalendarReport['data']['sessions'][number]
export const calendarStatusSchema = z.object({ report: calendarReportSchema.nullable(), refreshing: z.boolean(), error: z.string().nullable() })
export type CalendarStatus = z.infer<typeof calendarStatusSchema>
