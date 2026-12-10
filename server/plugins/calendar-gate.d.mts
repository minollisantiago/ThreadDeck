export type CalendarGateStats = { requests: number; maxConcurrent: number; gapMs: number }
export function createCalendarGate(options?: { gapMs?: number }): Promise<{
  port: number; token: string; stats: CalendarGateStats; close(): Promise<void>
}>
