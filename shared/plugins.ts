import { z } from 'zod'

// Trusted first-party contributions only. This is not a third-party code sandbox.
export const pluginDefinitions = [{
  id: 'calendar', name: 'Calendar', version: '1', hostVersion: 1,
  description: 'Explore recorded agent activity with the WeekTrace engine. No agent or model call is required.',
  capabilities: ['activity:read', 'git:read', 'conversation:open'],
  view: { section: 'plugin:calendar', label: 'Calendar', reportParameter: 'calendar-report' },
}] as const
// Voice contributes a persistent sidebar control, not a navigable report.
export const pluginIdSchema = z.enum(['calendar', 'voice'])
export type PluginId = z.infer<typeof pluginIdSchema>
export const pluginStateSchema = z.object({
  id: pluginIdSchema, enabled: z.boolean(), available: z.boolean(), reason: z.string().nullable(),
  timezone: z.string(),
})
export const pluginsResponseSchema = z.object({ plugins: z.array(pluginStateSchema) })
export type PluginState = z.infer<typeof pluginStateSchema>
export const pluginMutationSchema = z.object({ id: pluginIdSchema, enabled: z.boolean() }).strict()
