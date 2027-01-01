import { z } from 'zod'

const id = z.string().min(1).max(200)
const days = z.number().int().min(1).max(36500)
export const policySchema = z.object({ enabled: z.boolean(), days, deleteDays: days, projectId: id.nullable() })
  .refine(p => p.deleteDays > p.days && (!p.projectId || p.enabled))
export type Policy = z.infer<typeof policySchema>
export const defaultPolicy: Policy = { enabled: true, days: 30, deleteDays: 60, projectId: null }
export const retentionCommand = z.discriminatedUnion('action', [
  z.object({ action: z.literal('sync'), profile: z.uuid(), window: z.uuid(), protected: z.array(id), selected: id.nullable(), detached: z.boolean().optional(),
    migration: z.object({ enabled: z.boolean(), days, restored: z.record(id, z.number().int().positive()), hidden: z.array(id) }).optional() }),
  z.object({ action: z.literal('policy'), policy: policySchema, confirmation: z.string(), revision: z.number().int() }),
  z.object({ action: z.enum(['hide','keep','restore','release']), ids: z.array(id).min(1) }),
  z.object({ action: z.enum(['preview','export']), id, projectId: id }),
  z.object({ action: z.literal('previewThread'), id, projectId: id, threadId: id, window: z.uuid() }),
  z.object({ action: z.literal('delete'), token: z.uuid(), confirmation: z.literal('DELETE') }),
  z.object({ action: z.literal('recover'), backup: z.uuid() }),
  z.object({ action: z.literal('backups') }),
])
export type RetentionCommand = z.infer<typeof retentionCommand>
export type RetentionView = { policy: Policy; revision: number; hidden: string[]; kept: string[]; protected: string[]; due: string[]; notice: string }
export type RemovalPreview = { token: string; title: string; count: number }
export type Backup = { id: string; title: string; created: number; status: string; filename: string }
