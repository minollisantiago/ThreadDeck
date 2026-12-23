import { agentButtonId, type ChatAction } from '../../shared/chat-actions.ts'
import { ChatError } from '../../shared/chat.ts'

type Prompt = { id: string; sessionId: string; buttons?: { label: string }[] }
type ActionAdapter = {
  message(threadId: string, messageId: string): Promise<{ author: { id: string }; components?: unknown[] }>
  botId(): string
  session(threadId: string): string | undefined
  prompts(threadId: string): Prompt[]
  dismiss(threadId: string, id: string, label: string): void
  send(threadId: string, text: string): Promise<void>
}
function hasButton(value: unknown, customId: string): boolean {
  if (!value || typeof value !== 'object') return false
  const item = value as Record<string, unknown>
  return item.type === 2 && item.custom_id === customId && item.disabled !== true
    || Array.isArray(item.components) && item.components.some(child => hasButton(child, customId))
    || Boolean(item.accessory && hasButton(item.accessory, customId))
}
export function createAgentActions(adapter: ActionAdapter) {
  return async (threadId: string, input: ChatAction) => {
    const match = agentButtonId.exec(input.customId)
    if (!match) throw new ChatError('invalid', 'Unsupported action')
    const message = await adapter.message(threadId, input.messageId)
    if (message.author.id !== adapter.botId() || !message.components?.some(item => hasButton(item, input.customId))) throw new ChatError('expired', 'This choice is no longer available')
    // Recheck after fetching, then claim synchronously against the shared reducer
    // state, preventing concurrent desktop requests from submitting twice.
    const prompt = adapter.prompts(threadId).find(prompt => prompt.id === match[1] && prompt.sessionId === adapter.session(threadId))
    const button = prompt?.buttons?.[Number(match[2])]
    if (!prompt || !button) throw new ChatError('expired', 'This request has expired')
    adapter.dismiss(threadId, prompt.id, button.label)
    try { await adapter.send(threadId, `User clicked: ${button.label}`) }
    catch { throw new ChatError('unknown', 'Choice delivery could not be confirmed. Check the conversation before sending another answer.') }
    return { submitted: true }
  }
}
