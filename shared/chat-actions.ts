import { z } from 'zod'
import { threadIdSchema } from './chat.ts'

export const agentButtonId = /^action_button:([a-f0-9]{16}):(\d+)$/
export const actionSchema = z.object({ messageId: threadIdSchema, customId: z.string().regex(agentButtonId) }).strict()
export type ChatAction = z.infer<typeof actionSchema>
