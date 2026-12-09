import { mkdir, readFile, rename, writeFile } from 'node:fs/promises'
import path from 'node:path'
import { randomUUID } from 'node:crypto'
import { pluginDefinitions, type PluginId, type PluginState } from '../../shared/plugins.ts'

export interface PluginRuntime {
  execute(operation: string, input: unknown): Promise<unknown>
  dispose(): Promise<void>
}
export interface PluginAdapter {
  inspect(): Promise<Pick<PluginState, 'available' | 'reason' | 'timezone'>>
  load(): Promise<PluginRuntime>
}
export class PluginError extends Error {
  constructor(message: string, readonly status = 503) { super(message) }
}
export async function atomicJson(file: string, value: unknown) {
  await mkdir(path.dirname(file), { recursive: true, mode: 0o700 })
  const temporary = `${file}.${randomUUID()}.tmp`
  await writeFile(temporary, JSON.stringify(value), { mode: 0o600 })
  await rename(temporary, file)
}

// One serial lifecycle per host. No runtime is imported or activated by list().
export class PluginHost {
  private enabled = new Set<PluginId>()
  private runtimes = new Map<PluginId, Promise<PluginRuntime>>()
  private serial: Promise<unknown> = Promise.resolve()
  private ready: Promise<void>
  constructor(private file: string, private adapters: Record<PluginId, PluginAdapter>) {
    this.ready = this.restore()
    void this.ready.catch(() => {}) // Preserve a readable error without an unhandled startup rejection.
  }
  private async restore() {
    try {
      const state = JSON.parse(await readFile(this.file, 'utf8'))
      if (!Array.isArray(state.enabled) || state.enabled.some((id: unknown) => typeof id !== 'string')) throw new Error('Invalid plugin preferences')
      this.enabled = new Set(state.enabled.filter((id: string): id is PluginId => pluginDefinitions.some(p => p.id === id)))
    } catch (error) { if ((error as NodeJS.ErrnoException).code !== 'ENOENT') throw error }
  }
  async list() {
    await this.ready; await this.serial
    return { plugins: await Promise.all(pluginDefinitions.map(async p => ({ id: p.id, enabled: this.enabled.has(p.id), ...await this.adapters[p.id].inspect() }))) }
  }
  async setEnabled(id: PluginId, enabled: boolean) {
    const change = this.serial.then(async () => {
      await this.ready
      const next = new Set(this.enabled)
      if (enabled) next.add(id); else next.delete(id)
      await atomicJson(this.file, { version: 1, enabled: [...next] })
      this.enabled = next
      if (!enabled) {
        const runtime = this.runtimes.get(id); this.runtimes.delete(id)
        if (runtime) await (await runtime).dispose()
      }
    })
    this.serial = change.catch(() => {})
    await change
    return this.list()
  }
  async execute(id: PluginId, operation: string, input: unknown) {
    await this.ready; await this.serial
    if (!this.enabled.has(id)) throw new PluginError('Enable this plugin in Plugins first.', 409)
    const availability = await this.adapters[id].inspect()
    if (!availability.available) throw new PluginError(availability.reason || 'Plugin unavailable')
    if (!this.enabled.has(id)) throw new PluginError('Plugin disabled during activation.', 409)
    let runtime = this.runtimes.get(id)
    if (!runtime) {
      runtime = this.adapters[id].load()
      this.runtimes.set(id, runtime)
      void runtime.catch(() => { if (this.runtimes.get(id) === runtime) this.runtimes.delete(id) })
    }
    const loaded = await runtime
    if (!this.enabled.has(id) || this.runtimes.get(id) !== runtime) throw new PluginError('Plugin disabled during activation.', 409)
    return loaded.execute(operation, input)
  }
  async dispose() {
    await this.serial
    await Promise.allSettled([...this.runtimes.values()].map(async runtime => (await runtime).dispose()))
    this.runtimes.clear()
  }
}
