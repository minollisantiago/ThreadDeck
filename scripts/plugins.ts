import { pluginIdSchema } from '../shared/plugins.ts'
import { pluginRequest } from './plugin-client.ts'

const [command = 'list', id] = process.argv.slice(2)
try {
  if (command !== 'list' && command !== 'enable' && command !== 'disable') throw new Error('Usage: npm run plugins -- list | enable calendar | disable calendar')
  const result = await pluginRequest('', command === 'list' ? undefined : { id: pluginIdSchema.parse(id), enabled: command === 'enable' })
  console.log(JSON.stringify(result, null, 2))
} catch (error) { console.error(error instanceof Error ? error.message : 'Plugin operation failed'); process.exitCode = 1 }
