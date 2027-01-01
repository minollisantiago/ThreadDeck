import { lstat, mkdir, realpath } from 'node:fs/promises'
import { homedir } from 'node:os'
import path from 'node:path'
import type { projectService } from '../projects.ts'
import { source } from '../source.ts'

export class VoiceProjectError extends Error {}
export type RegisterVoiceProject = (operation: 'create_project' | 'link_project', name: string, signal: AbortSignal) => Promise<{ id: string; name: string }>
export const projectKey = (name = '') => name.toLowerCase().replace(/[^\p{L}\p{N}]/gu, '')

// Voice may choose one visible child name, never a server ID or an arbitrary path.
export function voiceProjects(store: ReturnType<typeof projectService>, refresh: () => Promise<unknown>,
  root = process.env.THREADDECK_VOICE_PROJECTS_DIR || path.join(homedir(), 'projects'), list = () => source.projects()): RegisterVoiceProject {
  return async (operation, name, signal) => {
    signal.throwIfAborted()
    if (!projectKey(name) || name !== name.trim() || name.startsWith('.') || name === 'node_modules' || /[\\/:\p{Cc}]/u.test(name)) {
      throw new VoiceProjectError('Use a visible folder name, not a path.')
    }
    if (!path.isAbsolute(root)) throw new VoiceProjectError('Configure an absolute projects directory first.')
    const projects = await list()
    const guilds = [...new Set(projects.flatMap(p => p.guildId ? [p.guildId] : []))]
    if (guilds.length !== 1) throw new VoiceProjectError('Choose a Discord server in the project picker to add this project manually.')
    if (projects.some(p => projectKey(path.basename(p.directory)) === projectKey(name))) {
      throw new VoiceProjectError('That project name is already registered. Ask whether to use the existing project.')
    }
    signal.throwIfAborted()
    if (operation === 'create_project') await mkdir(root, { recursive: true })
    const base = await realpath(root).catch(() => { throw new VoiceProjectError('Check the configured projects directory.') })
    const directory = path.join(base, name)
    const registered = await Promise.all(projects.map(p => realpath(p.directory).catch(() => path.resolve(p.directory))))
    if (registered.some(p => directory === p || directory.startsWith(path.join(p, path.sep)))) {
      throw new VoiceProjectError('This folder is already inside a registered project.')
    }
    signal.throwIfAborted()
    if (operation === 'create_project') {
      await mkdir(directory).catch(error => {
        if (error.code === 'EEXIST') throw new VoiceProjectError('That name is taken. Choose another name or explicitly link the existing folder.')
        throw new VoiceProjectError('Could not create the folder. Check the name and write permissions.')
      })
    }
    if (!await lstat(directory).then(s => s.isDirectory()).catch(() => false) || await realpath(directory) !== directory) {
      throw new VoiceProjectError('Use the exact name of an existing folder in the projects directory. Symbolic links are not supported.')
    }
    signal.throwIfAborted()
    const project = await store.register({ directory, guild: guilds[0] })
    await refresh()
    if (project.directory !== directory) throw new Error('Could not verify registration')
    return { id: project.id, name: project.name }
  }
}
