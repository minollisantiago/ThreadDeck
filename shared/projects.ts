import { z } from 'zod'
import { projectSchema } from './model.ts'

export const projectBrowseSchema = z.object({
  directory: z.string(), parent: z.string().nullable(),
  entries: z.array(z.object({ name: z.string(), directory: z.string(), repository: z.boolean(), registered: projectSchema.nullable() })),
  registered: projectSchema.nullable(),
  locations: z.array(z.string()), guilds: z.array(z.string()),
})
export type ProjectBrowse = z.infer<typeof projectBrowseSchema>
export const projectFolderName = z.string().trim().min(1).max(255)
  .refine(name => !name.startsWith('.') && name !== 'node_modules' && !/[\\/:\p{Cc}]/u.test(name),
    'Use a visible folder name without slashes, colons or control characters.')

export const registerProjectSchema = z.strictObject({
  directory: z.string().min(1).max(4096),
  newFolder: projectFolderName.optional(),
  guild: z.string().regex(/^\d{17,20}$/).optional(),
})
