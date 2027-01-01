import { mkdtemp, mkdir, symlink, rm } from 'node:fs/promises'
import path from 'node:path'
import { tmpdir } from 'node:os'
import { expect, it, vi } from 'vitest'
import { projectService } from '../projects.ts'
import { voiceProjects } from './voice-projects.ts'

it('limits voice to direct project folders and refreshes only after verified registration', async ({ onTestFinished }) => {
  const root = await mkdtemp(path.join(tmpdir(), 'voice-projects-'))
  onTestFinished(() => rm(root, { recursive: true, force: true }))
  const guildId = '12345678901234567'
  const registrations = [{ directory: '/other', guildId, channelId: '12345678901234568' }]
  const list = async () => registrations
  const add = vi.fn(async (directory: string) => { registrations.push({ directory, guildId, channelId: '12345678901234569' }) })
  const refresh = vi.fn(async () => {})
  const register = voiceProjects(projectService(list, add), refresh, root, list)
  const signal = new AbortController().signal
  await mkdir(path.join(root, 'plain'))
  await symlink(tmpdir(), path.join(root, 'alias'))
  for (const name of ['../out', 'alias', 'plain', '.hidden', 'node_modules', '/tmp']) {
    await expect(register('create_project', name, signal)).rejects.toThrow()
  }
  for (const name of ['../out', 'alias', '.hidden', 'node_modules', 'missing']) {
    await expect(register('link_project', name, signal)).rejects.toThrow()
  }
  expect(add).not.toHaveBeenCalled()
  expect(await register('link_project', 'plain', signal)).toMatchObject({ name: 'plain' })
  expect(await register('create_project', 'Story Board', signal)).toMatchObject({ name: 'Story Board' })
  await expect(register('create_project', 'story-board', signal)).rejects.toThrow()
  registrations.push({ directory: '/another', guildId: '23456789012345678', channelId: '12345678901234570' })
  await expect(register('create_project', 'Orchard', signal)).rejects.toThrow('Discord server')
  expect(add).toHaveBeenCalledTimes(2)
  expect(refresh).toHaveBeenCalledTimes(2)
})
