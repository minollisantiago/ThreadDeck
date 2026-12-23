import { expect, it, vi } from 'vitest'
import { createAgentActions } from '../integrations/kimaki/actions'

const id = '0123456789abcdef', customId = `action_button:${id}:1`
function setup() {
  let prompts = [{ id, sessionId: 'session', buttons: [{ label: 'First' }, { label: 'Second' }] }]
  const message = { author: { id: 'bot' }, components: [{ type: 17, components: [{ type: 1, components: [{ type: 2, custom_id: customId }] }] }] }
  const adapter = { message: vi.fn(async () => message), botId: () => 'bot', session: () => 'session', prompts: () => prompts,
    dismiss: vi.fn(() => { prompts = [] }), send: vi.fn(async () => {}) }
  return { adapter, message, click: createAgentActions(adapter), input: { messageId: '100000000000000002', customId } }
}
it('resolves the label from live Kimaki state and dismisses the same prompt used by Discord', async () => {
  const { adapter, click, input } = setup()
  expect(await click('thread', input)).toEqual({ submitted: true })
  expect(adapter.dismiss).toHaveBeenCalledWith('thread', id, 'Second')
  expect(adapter.send).toHaveBeenCalledWith('thread', 'User clicked: Second')
  await expect(click('thread', input)).rejects.toMatchObject({ code: 'expired' })
  expect(adapter.send).toHaveBeenCalledTimes(1)
})
it('claims a prompt once across concurrent desktop clicks', async () => {
  const { adapter, click, input } = setup()
  const outcomes = await Promise.allSettled([click('thread', input), click('thread', input)])
  expect(outcomes.map(result => result.status).sort()).toEqual(['fulfilled', 'rejected'])
  expect(adapter.send).toHaveBeenCalledTimes(1)
})
it('rejects forged messages, unavailable buttons, and prompts belonging to another session', async () => {
  for (const change of ['author', 'disabled', 'session', 'missing'] as const) {
    const { adapter, message, click, input } = setup()
    if (change === 'author') message.author.id = 'someone-else'
    if (change === 'disabled') Object.assign(message.components[0].components[0].components[0], { disabled: true })
    if (change === 'session') adapter.session = () => 'other-session'
    if (change === 'missing') message.components = []
    await expect(click('thread', input)).rejects.toMatchObject({ code: 'expired' })
    expect(adapter.send).not.toHaveBeenCalled()
  }
})
it('does not resend when delivery is uncertain', async () => {
  const { adapter, click, input } = setup()
  adapter.send.mockRejectedValueOnce(new Error('disconnected'))
  await expect(click('thread', input)).rejects.toMatchObject({ code: 'unknown' })
  await expect(click('thread', input)).rejects.toMatchObject({ code: 'expired' })
  expect(adapter.send).toHaveBeenCalledTimes(1)
})
