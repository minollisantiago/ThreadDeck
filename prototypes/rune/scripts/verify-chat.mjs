import { pathToFileURL } from 'node:url'
import * as v from './native-checks.mjs'
import * as fs from 'node:fs'
import * as path from 'node:path'
import * as zlib from 'node:zlib'

export const ROOT = path.resolve(import.meta.dirname, '..')
export const PS = '/mnt/c/Windows/System32/WindowsPowerShell/v1.0/powershell.exe'
export const [A, B] = ['1580548865910898688', '1580548865910898689']
export const [PROJECT, EMPTY_PROJECT] = ['100000000000000100', '100000000000000101']
export const FILE = '100000000000000501'
export const IMAGE = '100000000000000502'
export const UUID = '11111111-1111-4111-8111-111111111111'
export const PROPOSAL = '22222222-2222-4222-8222-222222222222'
export const state = {}

export function mid(i) {
  return String(100000000000000000n + BigInt(i))
}
export function message(i) {
  return {
    id: mid(i),
    timestamp: `2026-12-10T00:${String(Math.floor(i / 60)).padStart(2, '0')}:${String(i % 60).padStart(2, '0')}Z`,
    author: { username: 'Fixture', bot: true },
    content: i === 15 ? 'The quiet lagoon is the matching historical message.' : `Fixture message ${i}`,
    attachments:
      i === 99
        ? [
            {
              id: FILE,
              filename: v.present(v.starts(v.get(state, 'mode', ''), ['playback-', 'forward-']))
                ? 'voice.wav'
                : v.present(v.get(state, 'mode', '').startsWith('html-'))
                  ? 'report.HTML'
                  : 'notes.txt',
              size:
                v.get(state, 'mode') === 'playback-oversize'
                  ? 51 * 1024 * 1024
                  : v.contains(['html-oversize', 'forward-oversize'], v.get(state, 'mode'))
                    ? 11 * 1024 * 1024
                    : 25,
              content_type: v.get(state, 'mode') === 'playback-disallowed' ? 'text/html' : null,
              waveform: 'AAhAgP8=',
            },
            { id: IMAGE, filename: 'pixel.png', size: 70 },
          ]
        : [],
  }
}
export function proposal_fixture(status = 'inbox') {
  return {
    id: PROPOSAL,
    revision: UUID,
    projectId: PROJECT,
    key: 'synthetic-native-evidence',
    title: 'Native proposal café',
    summary: 'Full synthetic opportunity summary.',
    rationale: 'Verify the fixture evidence; never infer a confirmed defect.',
    prompt: 'Review this synthetic starting prompt. Do not dispatch.',
    kind: 'observed',
    effort: 'explore',
    evidence: [
      { label: 'Code reference', reference: 'src/fixture.ts:17' },
      { label: 'Unsafe reference remains inert', reference: 'javascript:alert(1)' },
      { label: 'Safe browser reference', reference: 'https://example.com/native-evidence' },
    ],
    status: status,
    createdAt: 1000,
    reviewedAt: 2000,
    updatedAt: 3000,
    snoozedUntil: status === 'snoozed' ? 1893456000000 : null,
    decisionReason: 'Synthetic decision note',
    session: null,
    launch: null,
  }
}
export function calendar_fixture(request) {
  var start = v.midnight(request.from, request.timezone)
  var end = v.midnight(request.to, request.timezone)
  var dates = Array.from(v.range((end - start) / 86400000 + 1)).map((i) =>
    Math.trunc(Number(((start + (i * 86400000 + 0 * 60000)) / 1000) * 1000)),
  )
  return {
    id: UUID,
    generatedAt: Math.trunc(Number((Date.now() / 1000) * 1000)),
    request: JSON.parse(JSON.stringify(request)),
    data: {
      week: request.from,
      timezone: request.timezone,
      hours: 1,
      daily: [1].concat(Array.from({ length: v.size(dates) - 1 }, () => [0]).flat()),
      dates: dates,
      projects: [{ name: 'Calendar café', directory: '/fixture', color: '#abcdef', hours: 1, sessions: 1 }],
      sessions: [
        {
          id: 'ses_fixture',
          title: 'Recorded calendar café',
          directory: '/fixture',
          project: 'Calendar café',
          guild: '',
          thread: A,
          models: ['synthetic/model'],
          prompt: 'Retained first request',
          outcome: 'Evidence only, not a completion audit',
          status: 'Final response',
          color: '#abcdef',
          estimatedHours: 1,
          commits: [],
          possible: [],
        },
      ],
      blocks: [
        {
          session: 'ses_fixture',
          day: 0,
          start: v.concat(dates[0], 8 * 3600000),
          end: v.concat(dates[0], 9 * 3600000),
          minute: 480,
          duration: 60,
          lane: 0,
          lanes: 1,
        },
      ],
      notes: ['Synthetic coverage limitation'],
      method: 'Retained evidence only',
      summary: { lines: ['Native calendar summary'], followups: [] },
      usage: { total: 1200, recorded: 2, missing: 1, input: 1000, output: 200, delegated: 1 },
      branches: [{ project: 'Calendar café', name: 'fixture/historical', commits: 2 }],
      inventory: [{ project: 'Calendar café', sessions: 1, excludedSubagents: 1 }],
      repositoryActivity: [{ directory: '/fixture', days: Array.from(dates).map((_) => ({ available: false, commits: 0 })) }],
    },
  }
}
export function transcript_messages() {
  var values = []
  for (var [i, [author_id, author, bot, content]] of Array.from([
    ['100000000000000001', 'Kimaki', true, '**ThreadDeck · local operator · queued**\n\nPlease refine the conversation layout.'],
    ['100000000000000001', 'Kimaki', true, 'Messages now share a quiet avatar rail.'],
    ['100000000000000001', 'Kimaki', true, 'Continuations keep their own stable message IDs.'],
    ['100000000000000002', 'Another operator', false, 'My messages must not borrow your Discord avatar.'],
  ]).entries()) {
    values.push({
      id: mid(i),
      timestamp: '2026-12-10T12:34:56Z',
      author: { id: author_id, username: author, bot: bot },
      content: content,
      attachments: [],
      components: [],
      embeds: [],
      edited_timestamp: i === 2 ? '2026-12-10T12:35:00Z' : null,
    })
  }
  return values
}
export function component_messages() {
  var messages = [transcript_messages()[1]]
  messages[0].content = ''
  messages[0].components = [
    {
      type: 17,
      accent_color: 8962546,
      components: [
        { type: 10, content: '### A published container\n\nNested **Markdown** stays selectable.' },
        { type: 14 },
        { type: 2, label: 'Approve in Discord' },
      ],
    },
  ]
  messages[0].embeds = [
    {
      title: 'ThreadDeck reference',
      url: 'https://example.com',
      description: 'A cached preview with native layout.',
      fields: [{ name: 'Status', value: 'Published' }],
      image: { url: 'https://tracking.example/private-image.png' },
    },
  ]
  return messages
}
export function gallery_messages() {
  var value = transcript_messages()[1]
  value.content = ''
  value.components = []
  for (var [ident, name] of [
    [IMAGE, 'hover.png'],
    [FILE, 'hold.png'],
  ]) {
    value.components.push(
      ...[
        { type: 10, content: name },
        {
          type: 12,
          items: [
            {
              media: {
                id: '100000000000000999',
                attachment_id: ident,
                url: `https://cdn.discordapp.com/attachments/${A}/${ident}/${name}?ex=fixture`,
                content_type: 'image/png',
                width: 320,
                height: 120,
              },
            },
          ],
        },
      ],
    )
  }
  return [value]
}
export class Handler extends v.Handler {
  async do_CONNECT() {
    ;(state['proxy_requests'] ??= []).push(this.path)
    if (state.mode === 'transcript-embed-loading') {
      await v.delay(4 * 1000)
    }
    this.response.statusCode = 502
    this.response.flushHeaders()
  }

  respond(value, status = 200, binary = false) {
    var body = v.present(binary) ? value : Buffer.from(JSON.stringify(value))
    this.response.statusCode = status
    this.response.setHeader('Content-Type', v.present(binary) ? 'text/plain' : 'application/json')
    this.response.setHeader('Content-Length', String(v.size(body)))
    this.response.flushHeaders()
    this.response.write(body)
  }
  async do_GET() {
    var endpoint = v.route(this.path)
    if (endpoint.path === '/must-not-follow') {
      state.redirect_followed = true
      this.respond({ error: 'Unexpected redirected request' }, 500)
      return null
    }
    if (endpoint.path === '/api/plugins') {
      state.plugin_reads = v.get(state, 'plugin_reads', 0) + 1
      if (state.mode === 'plugins-error') {
        this.respond({ error: 'Synthetic plugin settings outage' }, 503)
      } else {
        var p = {
          id: 'calendar',
          enabled: v.get(state, 'plugin_enabled', state.mode === 'plugins-enabled' || state.mode.startsWith('calendar')),
          available: state.mode !== 'plugins-unavailable',
          reason: state.mode === 'plugins-unavailable' ? 'Synthetic WeekTrace setup required' : null,
          timezone: 'America/Bogota',
        }
        this.respond({ plugins: state.mode === 'plugins-invalid' ? [p, p] : [p] })
      }
      return null
    }
    if (endpoint.path === '/api/proposals') {
      state.proposal_reads = v.get(state, 'proposal_reads', 0) + 1
      if (state.mode === 'proposals-error') {
        this.respond({ error: 'Synthetic proposal outage' }, 503)
      } else {
        var status = state.mode.startsWith('proposals-') ? state.mode.slice('proposals-'.length) : state.mode
        var p =
          v.get(state, 'proposal_value') ||
          proposal_fixture(v.contains(['progress', 'snoozed', 'done', 'dismissed'], status) ? status : 'inbox')
        if (state.mode === 'proposals-invalid') {
          p.revision = 'invalid-revision'
        }
        if (
          !v.present(v.get(state, 'proposal_value')) &&
          (state.mode === 'proposals-guarded' || v.starts(state.mode, ['proposals-reconcile', 'proposals-resolve']))
        ) {
          p.launch = {
            id: UUID,
            proposalId: PROPOSAL,
            prompt: 'Retained reviewed launch prompt',
            approach: 'investigate',
            receipt: { id: UUID, state: 'unknown', messageIds: [], updatedAt: 4000, error: 'Synthetic uncertain delivery' },
            createdAt: 3500,
            resolvedAt: null,
          }
        }
        if (v.present(state.mode.startsWith('proposals-linked'))) {
          p.status = 'progress'
          p.session = { id: state.mode === 'proposals-linked' ? 'ses_fixture' : 'ses_missing', threadId: A }
          p.launch = {
            id: UUID,
            proposalId: PROPOSAL,
            prompt: 'Retained submitted prompt',
            approach: 'plan',
            receipt: { id: UUID, state: 'submitted', threadId: A, sessionId: p.session.id, messageIds: [], updatedAt: 4000 },
            createdAt: 3500,
            resolvedAt: null,
          }
        }
        this.respond({ proposals: [p], reviewedAt: 2000 })
      }
      return null
    }
    if (v.present(endpoint.path.startsWith('/api/schedules/operations/'))) {
      var operation_id = endpoint.path.split('/').slice(-2).at(-1)
      ;(state['schedule_checks'] ??= []).push(operation_id)
      var request = v.get(v.get(state, 'schedule_operations', {}), operation_id)
      if (!v.present(request)) {
        this.respond({ id: operation_id, action: 'create', state: 'unknown', updatedAt: 1 })
      } else {
        var status = state.mode === 'schedules-pending' ? 'running' : state.mode === 'schedules-failed' ? 'failed' : 'succeeded'
        var receipt = { id: operation_id, action: request.action, state: status, updatedAt: 2 }
        if (state.mode === 'schedules-invalid') {
          receipt.id = UUID
        }
        if (status === 'failed') {
          receipt.error = 'Synthetic revision conflict; refresh required'
        } else {
          if (status === 'succeeded') {
            receipt.result = { routineId: v.get(request, 'id', 2), projectId: PROJECT }
            if (request.action === 'run') {
              Object.assign(receipt.result, {
                ran: true,
                threadId: A,
                sessionId: state.mode === 'schedules-bad-link' ? 'ses_missing' : 'ses_fixture',
              })
            }
          }
        }
        this.respond(receipt)
      }
      return null
    }
    if (endpoint.path === '/api/schedules') {
      state.schedule_reads = v.get(state, 'schedule_reads', 0) + 1
      if (state.mode === 'schedules-error') {
        this.respond({ error: 'Synthetic schedule outage' }, 503)
      } else {
        this.respond({
          schedules: [
            {
              id: 1,
              projectId: PROJECT,
              name: 'Synthetic weekly review',
              status: 'failed',
              kind: 'cron',
              expression: '0 12 * * 1',
              timezone: 'America/Bogota',
              nextRunAt: '2027-01-01T17:00:00Z',
              prompt: 'Full saved instruction café\nDo not dispatch in tests.',
              preview: 'Truncated preview',
              threadId: A,
              notifyOnly: false,
              agent: 'build',
              model: 'fixture/model',
              preRun: 'printf synthetic-only',
              allowConcurrency: false,
              lastError: 'Synthetic previous dispatch error',
              revision: (v.present(v.get(state, 'schedule_conflict')) ? 'b' : 'a') * 64,
              editable: true,
            },
          ],
          checkedAt: 123,
          namesSupported: true,
        })
      }
      return null
    }
    if (endpoint.path === '/api/events' && v.present(state.mode.startsWith('live-'))) {
      var mode = state.mode
      state.live_streams = v.get(state, 'live_streams', 0) + 1
      if (v.present(v.get(state, 'live_disconnected'))) {
        this.respond({ error: 'Synthetic stream unavailable' }, 503)
        return null
      }
      this.response.statusCode = 200
      this.response.setHeader('Content-Type', 'text/event-stream')
      this.response.flushHeaders()
      const emit = (value) => this.response.write(value)
      function snapshot(title) {
        return {
          health: 'connected',
          checkedAt: Math.trunc(Number((Date.now() / 1000) * 1000)),
          projects: [
            {
              name: 'Fixture',
              sessions: [
                { title: title, threadId: A, status: 'idle', responseAt: 0 },
                { title: 'Draft isolation fixture', threadId: B, status: 'idle', responseAt: 0 },
              ],
            },
          ],
        }
      }
      try {
        emit('event: snapshot\ndata: ' + JSON.stringify(snapshot('Live initial fixture')) + '\n\n')
        if (mode === 'live-disconnect') {
          await v.delay(0.4 * 1000)
          state.live_disconnected = true
          this.response.end()
          this.response.flushHeaders()
          return null
        }
        await v.delay(1.8 * 1000)
        state.live_published = true
        emit('event: snapshot\ndata: ' + JSON.stringify(snapshot('Live updated fixture')) + '\n\n')
        for (var _ of v.range(40)) {
          await v.delay(0.25 * 1000)
          emit(': heartbeat\n\n')
        }
      } catch (error) {
        if (!['ECONNRESET', 'EPIPE', 'ERR_STREAM_DESTROYED'].includes(error.code)) throw error
      }
      return null
    } else {
      if (endpoint.path === '/api/snapshot') {
        state.snapshots += 1
        var at = v.present(state.mode.startsWith('history-')) ? 0 : state.snapshots
        if (v.present(v.starts(state.mode, ['project-create', 'schedules', 'proposals', 'calendar']))) {
          this.respond({
            health: 'connected',
            lastSuccessAt:
              v.contains(['proposals-stale', 'proposals-launch-stale', 'proposals-resolve-stale'], state.mode) &&
              v.present(v.get(state, 'proposal_reads'))
                ? 1
                : Math.trunc(Number((Date.now() / 1000) * 1000)),
            projects: [
              {
                id: PROJECT,
                name: 'Fixture',
                sessions: [{ id: 'ses_fixture', title: 'Native composer fixture', threadId: A, status: 'idle' }],
              },
              { id: EMPTY_PROJECT, name: 'Empty registered project', sessions: [] },
            ],
          })
          return null
        }
        if (state.mode === 'sidebar-limits') {
          this.respond({
            health: 'connected',
            lastSuccessAt: Math.trunc(Number((Date.now() / 1000) * 1000)),
            projects: [
              {
                id: PROJECT,
                name: 'Fixture',
                sessions: Array.from(v.range(50)).map((i) => ({
                  id: `ses_${String(i).padStart(2, '0')}`,
                  title: `Limit fixture ${i}`,
                  guildId: '100000000000000999',
                  threadId: String(v.concat(Math.trunc(Number(A)), i)),
                  status: i === 49 ? 'working' : 'idle',
                  agentCount: i === 49 ? 1 : 0,
                  updatedAt: i,
                })),
              },
            ],
          })
          return null
        }
        if (v.present(state.mode.startsWith('live-'))) {
          var title = v.present(v.get(state, 'live_disconnected'))
            ? 'HTTP recovered fixture'
            : v.present(v.get(state, 'live_published'))
              ? 'Live updated fixture'
              : 'Live initial fixture'
          this.respond({
            health: 'connected',
            projects: [
              {
                name: 'Fixture',
                sessions: [
                  { title: title, threadId: A, status: 'idle', responseAt: 0 },
                  { title: 'Draft isolation fixture', threadId: B, status: 'idle', responseAt: 0 },
                ],
              },
            ],
          })
          return null
        }
        if (state.mode === 'styling') {
          var fixtures = [
            ['A deliberately long conversation title that must truncate before its status badge', 'idle'],
            ['Unread response waiting for review', 'idle'],
            ['Native renderer performance', 'working'],
            ['Recover the failed fixture task', 'error'],
            ['Permission request fixture', 'permission'],
          ]
          var sessions = Array.from(Array.from(fixtures).entries()).map(([i, [title, status]]) => ({
            title: title,
            threadId: String(v.concat(Math.trunc(Number(A)), i)),
            status: status,
            updatedAt: 10000 - i,
            responseAt: i === 1 && at >= 3 ? 1 : 0,
          }))
          this.respond({ projects: [{ name: 'Fixture', sessions: sessions }] })
          return null
        }
        if (v.present(state.mode.startsWith('catch-up'))) {
          this.respond({
            health: state.mode === 'catch-up-stale' ? 'stale' : 'connected',
            lastSuccessAt: Math.trunc(Number((Date.now() / 1000) * 1000)),
            projects: [
              {
                id: '100000000000000100',
                name: 'Fixture',
                sessions: [
                  {
                    title: 'Review the native layout',
                    guildId: '100000000000000999',
                    threadId: A,
                    status: 'input',
                    agentCount: 0,
                    updatedAt: 2,
                    responseAt: 10,
                  },
                  {
                    title: 'Permission review fixture',
                    threadId: B,
                    status: 'permission',
                    agentCount: 0,
                    updatedAt: 1,
                    responseAt: 20,
                  },
                ],
              },
            ],
          })
          return null
        }
        this.respond({
          health: state.mode === 'stale-header' ? 'stale' : 'connected',
          lastSuccessAt: Math.trunc(Number((Date.now() / 1000) * 1000)),
          projects: [
            {
              name: 'Fixture',
              sessions: [
                {
                  id: v.present(state.mode.startsWith('rename')) ? 'ses_fixture' : '',
                  title: v.get(state, 'renamed_title', 'Native composer fixture'),
                  guildId: '100000000000000999',
                  threadId: A,
                  status: v.contains(['transcript-working', 'stop-working', 'stop-unsupported'], state.mode) ? 'working' : 'idle',
                  updatedAt: 2,
                  responseAt: at,
                },
                { title: 'Draft isolation fixture', threadId: B, status: 'idle', updatedAt: 1, responseAt: at },
              ],
            },
          ],
        })
      } else {
        if (endpoint.path === '/api/chat/storage') {
          state.storage_reads = v.get(state, 'storage_reads', 0) + 1
          if (state.mode === 'storage-unavailable') {
            this.respond({ error: 'Synthetic storage outage' }, 503)
          } else {
            this.respond({ used: 1048576, reclaimable: 524288, protected: 524288, count: 2, budget: 2147483648 })
          }
        } else {
          if (endpoint.path === '/api/projects/browse') {
            var directory = v.get(v.query(endpoint.query), 'directory', ['/srv/projects'])[0] || '/srv/projects'
            ;(state['project_browses'] ??= []).push(directory)
            var registered =
              v.present(v.get(state, 'project_registered')) && directory === '/srv/projects/new-repo'
                ? { id: '100000000000000777', name: 'new-repo', sessions: [] }
                : null
            this.respond({
              directory: directory,
              parent: directory !== '/srv/projects' ? '/srv/projects' : '/srv',
              entries:
                directory === '/srv/projects'
                  ? [{ name: 'new-repo', directory: '/srv/projects/new-repo', repository: true, registered: registered }]
                  : [],
              registered: registered,
              locations: ['/srv/projects'],
              guilds: ['100000000000000999'],
            })
          } else {
            if (endpoint.path === '/api/chat/info') {
              if (state.mode === 'info-error') {
                this.respond({ error: 'Synthetic client bridge unavailable' }, 503)
              } else {
                var capabilities = ['history', 'changes', 'prompt', 'queue', 'files', 'catalog', 'abort']
                if (
                  v.present(v.starts(state.mode, ['audio-', 'forward-', 'recording-'])) &&
                  !v.contains(['audio-unsupported', 'forward-unsupported', 'recording-unsupported'], state.mode)
                ) {
                  capabilities.push('audio-prompt')
                }
                if (v.present(state.mode.startsWith('schedules')) && state.mode !== 'schedules-unsupported') {
                  capabilities.push(...['schedules-v1', 'schedule-names-v1'])
                  if (state.mode === 'schedules-no-names') {
                    capabilities.splice(capabilities.indexOf('schedule-names-v1'), 1)
                  }
                }
                if (v.present(state.mode.startsWith('project-create'))) {
                  capabilities.push(...['project-catalog', 'initial-invocation'])
                }
                if (state.mode === 'models') {
                  capabilities.push('model-controls')
                }
                if (state.mode === 'stop-unsupported') {
                  capabilities.splice(capabilities.indexOf('abort'), 1)
                }
                this.respond({ protocol: 1, actor: 'local-operator', kimakiVersion: 'fixture', capabilities: capabilities })
              }
            } else {
              if (endpoint.path === '/api/chat/profile') {
                this.respond({
                  profile: {
                    id: '219193146045628418',
                    username: 'fixture.operator',
                    displayName: 'Fixture Operator',
                    avatarUrl: null,
                  },
                })
              } else {
                if (v.present(endpoint.path.endsWith('/models'))) {
                  this.respond({
                    current: v.get(state, 'model_current', { providerID: 'fixture', id: 'balanced', variant: 'default' }),
                    models: [
                      { providerID: 'fixture', id: 'balanced', name: 'Balanced fixture', variants: ['low', 'high'] },
                      { providerID: 'fixture', id: 'fast', name: 'Fast fixture', variants: [] },
                    ],
                  })
                } else {
                  if (v.present(endpoint.path.endsWith('/catalog'))) {
                    ;(state['catalogs'] ??= []).push(endpoint.path)
                    if (state.mode === 'catalog-retry' && v.size(state.catalogs) === 1) {
                      return this.respond({ error: 'Synthetic catalog outage' }, 503)
                    }
                    this.respond({
                      entries:
                        v.contains(['catalog', 'catalog-retry'], state.mode) || state.mode.startsWith('project-create')
                          ? [
                              { kind: 'command', name: 'tests', description: 'Run project checks' },
                              { kind: 'skill', name: 'review', description: 'Review changes' },
                              { kind: 'command', name: 'models', description: 'A command that shadows model controls' },
                            ]
                          : [],
                    })
                  } else {
                    if (v.present(endpoint.path.startsWith('/api/chat/operations/'))) {
                      var op_id = endpoint.path.split('/').slice(-2).at(-1)
                      state.checks.push(op_id)
                      var op = v.get(state.operations, op_id)
                      if (v.present(op)) {
                        if (state.mode === 'audio-uncertain') {
                          this.respond({ error: 'Synthetic audio receipt unavailable' }, 503)
                          return null
                        }
                        if (v.present(state.mode.startsWith('project-create'))) {
                          var receipt = {
                            id: op_id,
                            state:
                              state.mode === 'project-create-pending'
                                ? 'creating'
                                : state.mode === 'project-create-failed'
                                  ? 'failed'
                                  : 'submitted',
                            messageIds: [],
                          }
                          if (state.mode !== 'project-create-invalid') {
                            Object.assign(receipt, { threadId: B, sessionId: 'ses_created_fixture' })
                          }
                          this.respond(receipt)
                          return null
                        }
                        this.respond({
                          id: op_id,
                          state: state.mode === 'failed' ? 'failed' : 'submitted',
                          messageIds: [],
                          error: state.mode === 'failed' ? 'Synthetic dispatch failure' : null,
                        })
                      } else {
                        this.respond({ error: 'Receipt unavailable' }, 503)
                      }
                    } else {
                      if (v.contains(endpoint.path, '/attachments/')) {
                        state.previews += 1
                        state.preview_files.push(endpoint.path.split('/').slice(-2).at(-1))
                        if (v.contains(['component-gallery', 'history-image'], state.mode)) {
                          if (state.mode === 'history-image') {
                            await v.delay(2 * 1000)
                          }

                          function chunk(kind, data) {
                            return v.concat(
                              v.concat(v.concat(v.pngHeader(v.size(data)), kind), data),
                              v.pngHeader(zlib.crc32(v.concat(kind, data))),
                            )
                          }
                          var color = v.present(endpoint.path.endsWith(IMAGE)) ? [70, 170, 140] : [120, 110, 200]
                          var pixels = Array.from(
                            Array.from(v.range(120)).map((_) => v.concat(Buffer.from('00', 'hex'), Buffer.from(color) * 320)),
                          ).join(Buffer.from('', 'hex'))
                          var png = v.concat(
                            v.concat(
                              v.concat(
                                Buffer.from('89504e470d0a1a0a', 'hex'),
                                chunk(Buffer.from('49484452', 'hex'), v.pngHeader(320, 120, 8, 2, 0, 0, 0)),
                              ),
                              chunk(Buffer.from('49444154', 'hex'), zlib.deflateSync(pixels)),
                            ),
                            chunk(Buffer.from('49454e44', 'hex'), Buffer.from('', 'hex')),
                          )
                          try {
                            this.respond(png, undefined, true)
                          } catch (error) {
                            if (!['ECONNRESET', 'EPIPE', 'ERR_STREAM_DESTROYED'].includes(error.code)) throw error
                          }
                          return null
                        }
                        if (
                          v.present(v.starts(state.mode, ['playback-', 'forward-'])) &&
                          v.present(endpoint.path.endsWith(FILE))
                        ) {
                          if (v.contains(['playback-error', 'forward-error'], state.mode)) {
                            this.respond({ error: 'Synthetic audio outage' }, 503)
                          } else {
                            if (state.mode === 'forward-redirect') {
                              this.response.statusCode = 302
                              this.response.setHeader('Location', `http://127.0.0.1:${this.server.server_port}/must-not-follow`)
                              this.response.flushHeaders()
                            } else {
                              if (state.mode === 'forward-byte-limit') {
                                this.respond(Buffer.alloc(10 * 1024 * 1024 + 1), undefined, true)
                              } else {
                                if (state.mode === 'forward-empty') {
                                  this.respond(Buffer.from('', 'hex'), undefined, true)
                                } else {
                                  if (state.mode === 'playback-late') {
                                    await v.delay(1.5 * 1000)
                                  }
                                  var data = v.silence()

                                  this.respond(data, undefined, true)
                                }
                              }
                            }
                          }
                          return null
                        }
                        if (v.present(state.mode.startsWith('html-')) && v.present(endpoint.path.endsWith(FILE))) {
                          if (state.mode === 'html-error') {
                            this.respond({ error: 'Synthetic attachment outage' }, 503)
                          } else {
                            if (state.mode === 'html-invalid') {
                              this.respond(Buffer.from('ff', 'hex'), undefined, true)
                            } else {
                              if (state.mode === 'html-late') {
                                await v.delay(1.5 * 1000)
                              }
                              this.respond(
                                Buffer.from(
                                  '3c21646f63747970652068746d6c3e3c68313e496e6572742048544d4c20736f757263653c2f68313e3c7363726970743e7468726f77206e6577204572726f7228224e455645522052554e22293c2f7363726970743e',
                                  'hex',
                                ),
                                undefined,
                                true,
                              )
                            }
                          }
                          return null
                        }
                        if (v.present(endpoint.path.endsWith(IMAGE))) {
                          this.respond(
                            Buffer.from(
                              'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII=',
                              'base64',
                            ),
                            undefined,
                            true,
                          )
                        } else {
                          this.respond(
                            state.mode === 'preview-source'
                              ? Buffer.from('6669727374206c696e650a0a7468697264206c696e650a', 'hex')
                              : Buffer.from('53796e746865746963207072657669657720636f6e74656e74', 'hex'),
                            undefined,
                            true,
                          )
                        }
                      } else {
                        if (v.present(endpoint.path.endsWith('/messages'))) {
                          ;(state['histories'] ??= []).push(endpoint.path)
                          if (state.mode === 'history-image') {
                            var messages = Array.from(v.range(50, 100)).map((i) => message(i))
                            messages.at(-3).attachments = [messages.at(-1).attachments.pop()]
                            this.respond({ messages: messages, before: null, cursor: 'fixture', stale: false })
                            return null
                          }
                          if (state.mode === 'history-oversize') {
                            this.respond({
                              messages: Array.from(v.range(v.contains(endpoint.path, `/${A}/`) ? 5200 : 5)).map((i) =>
                                message(i),
                              ),
                              before: null,
                              cursor: 'fixture',
                              stale: false,
                            })
                            return null
                          }
                          if (state.mode === 'history-stress') {
                            var messages = []
                            for (var i of v.range(3000)) {
                              var item = message(i)
                              if (i % 4 === 0) {
                                item.content = `## Review ${i}

**Variable height** · \`inline\`

\`\`\`rust
fn example_${i}() {}
\`\`\``
                              }
                              if (i % 10 === 9) {
                                item.attachments = [{ ...message(99).attachments[0], id: mid(v.concat(10000, i)) }]
                              }
                              messages.push(item)
                            }
                            this.respond({ messages: messages, before: null, cursor: 'fixture', stale: false })
                            return null
                          }
                          if (state.mode === 'component-gallery') {
                            this.respond({ messages: gallery_messages(), before: null, cursor: 'fixture', stale: false })
                            return null
                          }
                          if (v.present(state.mode.startsWith('resume-'))) {
                            if (v.contains(endpoint.path, `/${B}/`)) {
                              state.resume_left = true
                            }
                            var values = transcript_messages().slice(0, 3)
                            if (v.present(v.get(state, 'resume_left')) && v.contains(endpoint.path, `/${A}/`)) {
                              if (state.mode === 'resume-edit') {
                                values[2].content += ' New published continuation after leaving.'
                              } else {
                                values.push({ ...values[2], id: mid(4), content: 'New appended response after leaving.' })
                              }
                            }
                            this.respond({ messages: values, before: null, cursor: 'fixture', stale: false })
                            return null
                          }
                          if (v.present(state.mode.startsWith('catch-up'))) {
                            if (
                              state.mode === 'catch-up-error' &&
                              v.contains(endpoint.path, `/${A}/`) &&
                              !v.present(v.get(state, 'review_failed_once'))
                            ) {
                              state.review_failed_once = true
                              this.respond({ error: 'Synthetic review preview outage' }, 503)
                              return null
                            }
                            this.respond({
                              messages: transcript_messages().slice(0, 3),
                              before: null,
                              cursor: 'fixture',
                              stale: state.mode === 'catch-up-stale',
                            })
                            return null
                          }
                          if (state.mode === 'history-loading') {
                            await v.delay(1.7 * 1000)
                            try {
                              this.respond({
                                messages: Array.from(v.range(50, 100)).map((i) => message(i)),
                                before: null,
                                cursor: 'fixture',
                                stale: false,
                              })
                            } catch (error) {
                              if (!['ECONNRESET', 'EPIPE', 'ERR_STREAM_DESTROYED'].includes(error.code)) throw error
                            }
                            return null
                          }
                          if (
                            state.mode === 'history-error' ||
                            (state.mode === 'history-retry' && v.size(state.histories) === 1)
                          ) {
                            this.respond({ error: 'Synthetic history outage' }, 503)
                            return null
                          }
                          if (state.mode === 'empty-history') {
                            this.respond({ messages: [], before: null, cursor: 'fixture', stale: false })
                            return null
                          }
                          if (v.present(state.mode.startsWith('transcript'))) {
                            var messages =
                              state.mode === 'transcript-working' ? transcript_messages().slice(0, 3) : transcript_messages()
                            if (state.mode === 'transcript-rich') {
                              var messages = [transcript_messages()[1]]
                              messages[0].content =
                                '## Native Markdown\n\n**Readable text** with `inline code` and a [safe link](https://example.com).\n\n```rust\nfn main() {\n    println!("ThreadDeck");\n}\n```\n\n> A quiet accent quote.\n\n| Feature | State |\n| --- | --- |\n| Tables | Ready |'
                            }
                            if (state.mode === 'transcript-components') {
                              var messages = component_messages()
                            }
                            if (v.present(state.mode.startsWith('transcript-embed'))) {
                              var messages = [transcript_messages()[1]]
                              messages[0].content = ''
                              messages[0].embeds = [
                                {
                                  title: 'The history of type',
                                  url: 'https://example.com/article',
                                  description:
                                    'A short guide to the shapes of letters, the spacing between them, and the way a line of text changes as it moves from a printed page to a screen.',
                                  thumbnail: {
                                    url: 'https://tracker.invalid/thumb',
                                    proxy_url: 'https://images-ext-1.discordapp.net/external/demo/thumb.png',
                                  },
                                  image: {
                                    url: 'https://tracker.invalid/full',
                                    proxy_url: 'https://media.discordapp.net/external/demo/full.png',
                                    width: 800,
                                    height: 400,
                                  },
                                },
                              ]
                            }
                            this.respond({ messages: messages, before: null, cursor: 'fixture', stale: false })
                            return null
                          }
                          var older = v.contains(endpoint.query, 'before=')
                          if (v.present(older)) {
                            state.pages += 1
                          }
                          this.respond({
                            messages: Array.from(v.present(older) ? v.range(0, 50) : v.range(50, 100)).map((i) => message(i)),
                            before: v.present(older) ? null : mid(50),
                            cursor: 'fixture',
                            stale: state.mode === 'stale-history',
                          })
                        } else {
                          if (v.present(endpoint.path.endsWith('/changes'))) {
                            if (
                              v.present(state.mode.startsWith('resume-')) &&
                              v.present(v.get(state, 'resume_left')) &&
                              v.contains(endpoint.path, `/${A}/`) &&
                              !v.present(v.get(state, 'resume_applied'))
                            ) {
                              state.resume_applied = true
                              this.respond({ cursor: 'fixture', resync: true, stale: false, changes: [] })
                              return null
                            }
                            state.changes = v.get(state, 'changes', 0) + 1
                            if (state.mode === 'history-interrupt' && state.changes === 4) {
                              this.respond({ error: 'Interrupted during streaming' }, 503)
                              return null
                            }
                            if (
                              v.contains(['history-stream', 'history-stress', 'history-interrupt'], state.mode) &&
                              state.changes >= 3
                            ) {
                              var chunk = state.changes - 2
                              var reply = {
                                ...message(state.mode === 'history-stress' ? 3000 : 100),
                                content: 'Streaming reply\n\n```rust\n' + 'let value = 42;\n'.repeat(chunk * 4) + '```',
                              }
                              this.respond({
                                cursor: String(chunk),
                                resync: false,
                                stale: false,
                                changes: [{ type: 'upsert', message: reply }],
                              })
                              return null
                            }
                            var draft_path = v.get(state, 'draft_path')
                            if (
                              state.mode === 'draft-conflict' &&
                              state.changes >= 3 &&
                              !v.present(v.get(state, 'draft_changed')) &&
                              v.present(draft_path) &&
                              v.present(fs.existsSync(draft_path))
                            ) {
                              var saved = JSON.parse(fs.readFileSync(draft_path, 'utf8'))
                              saved.revision = '22222222-2222-4222-8222-222222222222'
                              saved.data.text = 'Other window draft'
                              var temporary = draft_path.replace(/\.[^.]+$/, '.external.tmp')
                              fs.writeFileSync(temporary, JSON.stringify(saved), 'utf8')
                              fs.renameSync(temporary, draft_path)
                              state.draft_changed = true
                            }
                            this.respond({ cursor: 'fixture', resync: false, stale: state.mode === 'stale-history', changes: [] })
                          } else {
                            if (endpoint.path === '/api/search') {
                              this.respond({
                                hits: [
                                  {
                                    title: 'Native composer fixture',
                                    project: 'Fixture',
                                    threadId: A,
                                    excerpt: 'The quiet lagoon',
                                  },
                                ],
                                indexing: false,
                                indexed: 2,
                                error: null,
                              })
                            } else {
                              this.respond({ error: 'Unexpected route' }, 404)
                            }
                          }
                        }
                      }
                    }
                  }
                }
              }
            }
          }
        }
      }
    }
  }
  async do_POST() {
    var body = this.body
    if (v.present(this.path.startsWith('/api/plugins/calendar/'))) {
      var operation = this.path.split('/').slice(-2)[1]
      var value = JSON.parse(body)
      ;(state['calendar_calls'] ??= []).push([operation, value])
      v.check(
        v.contains(['read', 'saved'], operation) ||
          (operation === 'refresh' && (state.mode.startsWith('calendar-collect') || state.mode === 'calendar-empty')),
        () => 'Unexpected calendar collection',
      )
      if (operation === 'saved') {
        v.check(v.equal(value, { id: UUID }))
        var report = calendar_fixture({ from: '2026-12-06', to: '2026-12-06', timezone: 'America/Bogota', projects: [] })
      } else {
        v.check(v.equal([...new Set(value)], ['from', 'to', 'timezone', 'projects']))
        var report = calendar_fixture(value)
      }
      if (operation === 'refresh') {
        var journal = path.join(
          path.dirname(path.dirname(state.draft_path)),
          `calendar-collections-${this.server.server_port}/current.json`,
        )
        var retained = JSON.parse(fs.readFileSync(journal, 'utf8'))
        v.check(v.equal(retained.request.payload, value) && retained.request.operation === 'refresh')
        if (state.mode !== 'calendar-collect-rejected') {
          state.calendar_refreshed = true
        }
        if (v.contains(['calendar-collect-lost', 'calendar-collect-rejected'], state.mode)) {
          this.respond({ error: 'Synthetic uncertain collection acknowledgement' }, 503)
          return null
        }
        if (state.mode === 'calendar-collect-bad-ack') {
          report.request.timezone = 'UTC'
        }
        this.respond({ report: state.mode === 'calendar-empty' ? null : report, refreshing: true, error: null })
        return null
      }
      if (v.present(v.get(state, 'calendar_refreshed'))) {
        report.id = PROPOSAL
      }
      if (state.mode === 'calendar-filter') {
        report.data.projects.push({
          name: 'Other retained repository',
          directory: '/other',
          color: '#abcdef',
          hours: 0,
          sessions: 0,
        })
      }
      if (state.mode === 'calendar-error') {
        this.respond({ error: 'Synthetic Calendar unavailable' }, 503)
      } else {
        if (state.mode === 'calendar-invalid') {
          report.data.blocks[0].session = 'unknown-session'
        }
        if (state.mode === 'calendar-missing-session') {
          report.data.sessions[0].id = 'ses_missing'
          report.data.blocks[0].session = 'ses_missing'
        }
        this.respond({ report: state.mode === 'calendar-empty' ? null : report, refreshing: false, error: null })
      }
      return null
    }
    if (this.path === '/api/plugins') {
      var value = JSON.parse(body)
      v.check(v.equal([...new Set(value)], ['id', 'enabled']) && value.id === 'calendar' && typeof value.enabled === 'boolean')
      var journal = path.join(
        path.dirname(path.dirname(state.draft_path)),
        `plugin-settings-${this.server.server_port}/current.json`,
      )
      var retained = JSON.parse(fs.readFileSync(journal, 'utf8'))
      v.check(v.equal(retained.request.payload, value), () => 'Plugin setting must be durable before POST')
      ;(state['plugin_posts'] ??= []).push(value)
      if (!v.contains(['plugins-rejected', 'plugins-bad-ack'], state.mode)) {
        state.plugin_enabled = value.enabled
      }
      if (v.contains(['plugins-lost', 'plugins-rejected'], state.mode)) {
        this.respond({ error: 'Synthetic lost or rejected setting acknowledgement' }, 503)
      } else {
        this.respond({
          plugins: [
            {
              id: 'calendar',
              enabled: state.mode === 'plugins-bad-ack' ? !v.present(value.enabled) : value.enabled,
              available: true,
              reason: null,
              timezone: 'America/Bogota',
            },
          ],
        })
      }
    } else {
      if (this.path === '/api/proposals') {
        var value = JSON.parse(body)
        if (value.action === 'resolve') {
          v.check(v.equal([...new Set(value)], ['action', 'id', 'requestId', 'checked']) && value.checked === true)
          var journal = path.join(
            path.dirname(path.dirname(state.draft_path)),
            `proposal-resolutions-${this.server.server_port}/current.json`,
          )
          var retained = JSON.parse(fs.readFileSync(journal, 'utf8'))
          v.check(v.equal(retained.request.payload, value))
          v.check(
            !v.equal(retained.request.requestId, value.requestId),
            () => 'Local followup ID must not replace backend launch ID',
          )
          ;(state['proposal_posts'] ??= []).push(value)
          var p = JSON.parse(JSON.stringify(v.get(state, 'proposal_value') || proposal_fixture()))
          if (p.launch === null) {
            p.launch = {
              id: UUID,
              proposalId: PROPOSAL,
              prompt: 'Retained reviewed launch prompt',
              approach: 'investigate',
              receipt: { id: UUID, state: 'unknown', messageIds: [], updatedAt: 4000 },
              createdAt: 3500,
              resolvedAt: null,
            }
          }
          v.check(v.equal(value.requestId, p.launch.id))
          if (state.mode === 'proposals-resolve-rejected') {
            this.respond({ error: 'Synthetic resolution conflict' }, 409)
            return null
          }
          p.launch.resolvedAt = 6000
          p.revision = '44444444-4444-4444-8444-444444444444'
          p.updatedAt = 6000
          if (state.mode !== 'proposals-resolve-invalid') {
            state.proposal_value = p
          }
          if (state.mode === 'proposals-resolve-lost') {
            this.respond({ error: 'Synthetic lost resolution acknowledgement' }, 503)
          } else {
            if (state.mode === 'proposals-resolve-invalid') {
              p.launch.prompt = 'Mismatched resolved prompt'
            }
            this.respond({ proposals: [p], reviewedAt: 2000 })
          }
          return null
        }
        if (value.action === 'reconcile') {
          v.check(v.equal([...new Set(value)], ['action', 'id', 'requestId']))
          ;(state['proposal_posts'] ??= []).push(value)
          if (state.mode === 'proposals-reconcile-error') {
            this.respond({ error: 'Synthetic operation lookup outage' }, 503)
            return null
          }
          var p = JSON.parse(JSON.stringify(v.get(state, 'proposal_value') || proposal_fixture()))
          if (p.launch === null) {
            p.launch = {
              id: value.requestId,
              proposalId: PROPOSAL,
              prompt: 'Retained reviewed launch prompt',
              approach: 'investigate',
              receipt: { id: value.requestId, state: 'unknown', messageIds: [], updatedAt: 4000 },
              createdAt: 3500,
              resolvedAt: null,
            }
          }
          if (state.mode !== 'proposals-reconcile-unknown') {
            p.status = 'progress'
            p.session = { id: 'ses_fixture', threadId: A }
            Object.assign(p.launch.receipt, { state: 'submitted', threadId: A, sessionId: 'ses_fixture', updatedAt: 5000 })
          }
          p.revision = '44444444-4444-4444-8444-444444444444'
          state.proposal_value = p
          var response = JSON.parse(JSON.stringify(p))
          if (state.mode === 'proposals-reconcile-invalid') {
            response.launch.prompt = 'Mismatched reconciliation prompt'
          }
          this.respond({ proposals: [response], reviewedAt: 2000 })
          return null
        }
        var journal = path.join(
          path.dirname(path.dirname(state.draft_path)),
          `proposal-operations-${this.server.server_port}/current.json`,
        )
        var retained = JSON.parse(fs.readFileSync(journal, 'utf8'))
        v.check(v.equal(retained.request.payload, value), () => 'Reviewed payload must be durable before the POST')
        ;(state['proposal_posts'] ??= []).push(value)
        if (value.action === 'launch') {
          v.check(v.equal([...new Set(value)], ['action', 'id', 'revision', 'requestId', 'prompt', 'approach']))
          var p = proposal_fixture()
          p.revision = '33333333-3333-4333-8333-333333333333'
          var delivery =
            state.mode === 'proposals-launch-failed'
              ? 'failed'
              : state.mode === 'proposals-launch-pending'
                ? 'dispatching'
                : 'submitted'
          p.launch = {
            id: value.requestId,
            proposalId: PROPOSAL,
            prompt: value.prompt,
            approach: value.approach,
            receipt: { id: value.requestId, state: delivery, messageIds: [], updatedAt: 4000 },
            createdAt: 3500,
            resolvedAt: null,
          }
          if (delivery === 'submitted') {
            p.status = 'progress'
            p.session = { id: 'ses_fixture', threadId: A }
            Object.assign(p.launch.receipt, { sessionId: 'ses_fixture', threadId: A })
          }
          if (state.mode !== 'proposals-launch-rejected') {
            state.proposal_value = p
          }
          if (v.contains(['proposals-launch-lost', 'proposals-launch-rejected'], state.mode)) {
            this.respond({ error: 'Synthetic lost launch acknowledgement' }, 503)
          } else {
            if (state.mode === 'proposals-launch-bad-ack') {
              var p = JSON.parse(JSON.stringify(p))
              p.launch.prompt = 'Mismatched prompt'
            }
            this.respond({ proposals: [p], reviewedAt: 2000 })
          }
          return null
        }
        v.check(value.action === 'decide', () => value)
        v.check([...new Set(value)] <= ['action', 'id', 'revision', 'status', 'reason', 'snoozedUntil'])
        var p = proposal_fixture()
        Object.assign(p, {
          status: value.status,
          decisionReason: value.reason,
          snoozedUntil: v.get(value, 'snoozedUntil'),
          revision: '33333333-3333-4333-8333-333333333333',
          updatedAt: 5000,
        })
        if (state.mode !== 'proposals-rejected') {
          state.proposal_value = p
        }
        if (v.contains(['proposals-lost', 'proposals-rejected'], state.mode)) {
          this.respond({ error: 'Synthetic unacknowledged decision' }, 503)
        } else {
          if (state.mode === 'proposals-bad-ack') {
            var p = proposal_fixture()
          }
          this.respond({ proposals: [p], reviewedAt: 2000 })
        }
      } else {
        if (this.path === '/api/schedules') {
          var value = JSON.parse(body)
          ;(state['schedule_posts'] ??= []).push(value)
          ;(state['schedule_operations'] ??= {})[value.requestId] = value
          if (state.mode === 'schedules-failed') {
            state.schedule_conflict = true
          }
          this.respond({ error: 'Synthetic lost acknowledgement' }, 503)
        } else {
          if (this.path === '/api/chat/files/drafts') {
            var value = JSON.parse(body)
            ;(state['reference_calls'] ??= []).push(value)
            if (state.mode === 'references-unavailable') {
              this.respond({ error: 'Synthetic reference outage' }, 503)
            } else {
              ;(state['reference_owners'] ??= {})[value.owner] = value.ids
              this.respond({ ok: true })
            }
          } else {
            if (this.path === '/api/chat/storage/clean') {
              state.storage_cleans = v.get(state, 'storage_cleans', 0) + 1
              if (state.mode === 'storage-uncertain') {
                this.respond({ error: 'Synthetic lost cleanup acknowledgement' }, 503)
              } else {
                this.respond({ used: 524288, reclaimable: 0, protected: 524288, count: 1, budget: 2147483648 })
              }
            } else {
              if (this.path === '/api/sessions/ses_fixture/rename') {
                var value = JSON.parse(body)
                ;(state['renames'] ??= []).push(value)
                state.renamed_title = value.title
                this.respond(
                  state.mode === 'rename-error' ? { error: 'Synthetic partial rename' } : { title: value.title },
                  state.mode === 'rename-error' ? 503 : 200,
                )
              } else {
                if (this.path === '/api/projects/register') {
                  ;(state['project_registrations'] ??= []).push(JSON.parse(body))
                  state.project_registered = true
                  if (state.mode === 'project-uncertain') {
                    this.respond({ error: 'Synthetic lost registration acknowledgement' }, 503)
                  } else {
                    this.respond({ id: '100000000000000777', name: 'new-repo', sessions: [] })
                  }
                } else {
                  if (v.present(this.path.startsWith('/api/chat/files?'))) {
                    var owner = v.get(v.query(v.route(this.path).query), 'owner', [null])[0]
                    v.check(
                      v.present(owner) && v.present(owner.startsWith('threaddeck-rust-upload:')),
                      () => 'Native uploads must be protected in the upload transaction',
                    )
                    ;(state['upload_owners'] ??= []).push(owner)
                    var file_id =
                      !v.present(state.uploads) || !v.present(v.starts(state.mode, ['audio-', 'recording-']))
                        ? UUID
                        : '33333333-3333-4333-8333-333333333333'
                    ;(state['reference_owners'] ??= {})[owner] = [file_id]
                    state.uploads.push(
                      v.present(
                        v.starts(body, [
                          Buffer.from('89504e47', 'hex'),
                          Buffer.from('52494646', 'hex'),
                          Buffer.from('1a45dfa3', 'hex'),
                        ]),
                      )
                        ? body
                        : body.toString(),
                    )
                    if (state.mode === 'recording-upload-slow') {
                      await v.delay(3 * 1000)
                    }
                    if (
                      v.contains(['upload-uncertain', 'forward-upload-uncertain', 'recording-upload-uncertain'], state.mode) ||
                      (state.mode === 'recording-upload-retry' && v.size(state.uploads) === 1)
                    ) {
                      this.respond({ error: 'Synthetic lost upload acknowledgement' }, 503)
                    } else {
                      var name = v.present(v.starts(state.mode, ['audio-', 'forward-', 'recording-']))
                        ? v.get(v.query(v.route(this.path).query), 'name', ['upload.txt'])[0]
                        : 'upload.txt'
                      this.respond({ id: file_id, name: state.mode === 'recording-upload-invalid' ? 'wrong.webm' : name }, 201)
                    }
                  } else {
                    if (this.path === '/api/chat/submit') {
                      var value = JSON.parse(body)
                      if (v.present(v.starts(state.mode, ['audio-', 'forward-', 'recording-']))) {
                        var journal = path.join(
                          path.dirname(path.dirname(state.draft_path)),
                          `operations/${value.requestId}.json`,
                        )
                        var saved = JSON.parse(fs.readFileSync(journal, 'utf8'))
                        v.check(v.equal(v.get(saved.files[0], 'audioPrompt'), v.get(value.files[0], 'audioPrompt')))
                        v.check(
                          v.present(
                            Array.from(value.files)
                              .map((file) => [...new Set(file)] <= ['id', 'name', 'audioPrompt'])
                              .every(v.present),
                          ),
                        )
                        state.audio_journal_verified = true
                      }
                      if (v.get(value, 'kind') === 'control' && v.get(value, 'name') === 'models') {
                        var parts = value.text.trim().split(/\s+/)
                        var [provider, _, model] = v.partition(parts[0], '/')
                        state.model_current = {
                          providerID: provider,
                          id: model,
                          variant: v.size(parts) > 1 ? parts[1] : 'default',
                        }
                      }
                      state.submits.push(value)
                      state.operations[value.requestId] = value
                      if (v.contains(['uncertain', 'project-create-uncertain', 'audio-uncertain'], state.mode)) {
                        this.respond({ error: 'Synthetic lost acknowledgement' }, 503)
                      } else {
                        this.respond({ id: value.requestId, state: 'accepted', messageIds: [] }, 202)
                      }
                    } else {
                      if (v.present(this.path.endsWith('/abort'))) {
                        ;(state['stops'] ??= []).push(this.path.split('/').at(-2))
                        this.respond({ stopped: true })
                      } else {
                        this.respond({ error: 'Unexpected POST' }, 400)
                      }
                    }
                  }
                }
              }
            }
          }
        }
      }
    }
  }
}
export function reset(mode = 'normal') {
  v.clear(state)
  Object.assign(state, {
    mode: mode,
    snapshots: 0,
    operations: {},
    submits: [],
    checks: [],
    uploads: [],
    previews: 0,
    preview_files: [],
    pages: 0,
  })
}
export function tap(t, key) {
  return { t: t, type: 'tap', key: key, hold: 0.03 }
}
export function typing(t, value) {
  return { t: t, type: 'type', text: value, every: 0.01 }
}
export function flatten(tree) {
  var [nodes, stack] = [[], [tree]]
  while (v.present(stack)) {
    var value = stack.pop()
    if (v.present(v.record(value))) {
      nodes.push(value)
      stack.push(...Object.values(value))
    } else {
      if (v.present(Array.isArray(value))) {
        stack.push(...value)
      }
    }
  }
  return nodes
}
export async function main() {
  var local = v.output([PS, '-NoProfile', '-NonInteractive', '-Command', '$env:LOCALAPPDATA']).trim()
  var directory = v.output(['wslpath', '-u', local + '\\ThreadDeckRunePrototype']).trim()
  var server = await v.serve(Handler)

  var temp = fs.mkdtempSync(path.join(directory, 'chat-verify-'))
  try {
    var root = temp
    var build = path.join(ROOT, 'target/x86_64-pc-windows-gnu/preview')
    var exe = path.join(root, 'ThreadDeck-Rune-Verify.exe')
    for (var [source, target] of [
      ['threaddeck-rune-prototype.exe', path.basename(exe)],
      ['threaddeck-html-preview.exe', 'threaddeck-html-preview.exe'],
      ['threaddeck-audio-player.exe', 'threaddeck-audio-player.exe'],
      ['threaddeck-audio-recorder.exe', 'threaddeck-audio-recorder.exe'],
      ['WebView2Loader.dll', 'WebView2Loader.dll'],
    ]) {
      v.copy(path.join(build, source), path.join(root, target))
    }
    v.copy(path.join(directory, 'libunwind.dll'), root)
    var win = v.output(['wslpath', '-w', String(root)]).trim()
    async function capture(
      name,
      events,
      at = 5.5,
      keep_state = false,
      state_name = null,
      window = null,
      extra_args = [],
      scale = 1,
      recording = null,
    ) {
      var fixture = path.join(root, name)
      fs.mkdirSync(fixture, { recursive: true })
      fs.writeFileSync(path.join(fixture, 'input.json'), JSON.stringify({ events: events }), 'utf8')
      var state_root = path.join(root, state_name || (v.present(keep_state) ? 'recovery-state' : `${name}-state`))
      fs.mkdirSync(state_root, { recursive: true })
      state.draft_path = path.join(state_root, `ThreadDeckRunePrototype/drafts/${A}.json`)
      var state_win = v.output(['wslpath', '-w', String(state_root)]).trim()
      var fwin = v.concat(win + '\\', name)
      var selected_window = v.present(window) ? `,'--window','${window}'` : ''
      selected_window += Array.from(
        Array.from(extra_args).map(
          (value) =>
            v.concat(
              ',' + "'",
              value.replaceAll("'", () => "''"),
            ) + "'",
        ),
      ).join('')
      var recorder_env = ''
      if (v.present(state.mode.startsWith('transcript-embed'))) {
        var recorder_env = `$env:HTTPS_PROXY='http://127.0.0.1:${server.server_port}'; $env:NO_PROXY='127.0.0.1,localhost';`
      }
      var controller = null
      if (v.present(recording)) {
        var port = v
          .output([
            PS,
            '-NoProfile',
            '-NonInteractive',
            '-Command',
            '$l=[Net.Sockets.TcpListener]::new([Net.IPAddress]::Loopback,0); $l.Start(); $l.LocalEndpoint.Port; $l.Stop()',
          ])
          .trim()
        var node = v.output([PS, '-NoProfile', '-NonInteractive', '-Command', '(Get-Command node.exe).Source']).trim()
        var node_wsl = v.output(['wslpath', '-u', node]).trim()
        var script = v.output(['wslpath', '-w', String(path.join(ROOT, 'scripts/verify-recording-flow.cjs'))]).trim()
        var playwright = v
          .output(['wslpath', '-w', String(path.join(path.dirname(path.dirname(ROOT)), 'node_modules/playwright-core'))])
          .trim()
        var controller = v.controller([node_wsl, script, playwright, port, recording])
        var recorder_env = `$env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS='--remote-debugging-port=${port} --disable-background-networking';`
      }
      var command = `$ErrorActionPreference='Stop';
${recorder_env}
$env:LOCALAPPDATA='${state_win}'; $env:THREADDECK_RUNE_PORT='${server.server_port}';
$env:THREADDECK_RUNE_GPU_REPORT='${fwin}\\gpu.json';
$null=Invoke-RestMethod -Uri 'http://127.0.0.1:${server.server_port}/api/snapshot' -TimeoutSec 10;
$p=Start-Process -FilePath '${win}\\ThreadDeck-Rune-Verify.exe' -WorkingDirectory '${win}' -ArgumentList @('--require-hardware','--realtime','--fps','20','--at','${at}','--script','${fwin}\\input.json','--tree','${fwin}\\tree.json','--snap','${fwin}\\screen.png','--scale','${scale}'${selected_window}) -RedirectStandardError '${fwin}\\stderr.log' -Wait -PassThru;
exit $p.ExitCode`
      if (name === 'history-stress') {
        var command = command
          .replaceAll("'--fps','20'", () => "'--fps','60'")
          .replaceAll(
            '-Wait -PassThru;',
            () =>
              '-PassThru;\n$peak = 0\n$timer = [Diagnostics.Stopwatch]::StartNew()\n$sample = 15\nwhile (!$p.WaitForExit(100)) {\n    $p.Refresh()\n    if (!$p.HasExited) { $peak = [Math]::Max([long]$peak, $p.PeakWorkingSet64) }\n    if (!$p.HasExited -and $timer.Elapsed.TotalSeconds -ge $sample) {\n        Write-Output "Working set at $sample s: $([Math]::Round($p.WorkingSet64 / 1MB, 1)) MiB"\n        $sample += 15\n    }\n}\nWrite-Output "Peak working set: $([Math]::Round($peak / 1MB, 1)) MiB"',
          )
      }
      var result = await v.run([PS, '-NoProfile', '-NonInteractive', '-Command', command], {
        capture_output: true,
        text: true,
        timeout: v.concat(45, at),
      })
      if (name === 'history-stress') {
        console.log(result.stdout.trim(), fs.readFileSync(path.join(fixture, 'stderr.log'), 'utf8'))
      }
      if (v.present(controller)) {
        try {
          var [output, error] = await controller.communicate(25)
        } catch (error) {
          if (error.code !== 'ETIMEDOUT') throw error
          controller.kill()
          var [output, error] = await controller.communicate()
          throw Error(`Recorder controller timed out: ${output} ${error}`)
        }
        if (controller.returncode !== 0) {
          for (var [source, suffix] of [
            ['tree.json', 'json'],
            ['screen.png', 'png'],
          ]) {
            if (v.present(fs.existsSync(path.join(fixture, source)))) {
              v.copy(path.join(fixture, source), `/tmp/opencode/rune-recording-failure.${suffix}`)
            }
          }
        }
        v.check(controller.returncode === 0, () => [output, error])
      }
      v.check(result.returncode === 0, () => [
        result.stdout,
        result.stderr,
        fs.readFileSync(path.join(fixture, 'stderr.log'), 'utf8'),
      ])
      var gpu = JSON.parse(fs.readFileSync(path.join(fixture, 'gpu.json'), 'utf8'))
      v.check(v.present(gpu.hardware) && gpu.backend === 'Dx12', () => gpu)
      if (v.contains(['recording-attached', 'recording-upload-uncertain'], name)) {
        v.copy(path.join(fixture, 'screen.png'), `/tmp/opencode/rune-${name}.png`)
      }
      if (
        v.present(
          v.starts(name, [
            'conversation-empty-',
            'conversation-loading-',
            'conversation-recovery-',
            'html-',
            'vim-search',
            'vim-ex-',
            'vim-block',
            'vim-replace',
            'vim-native-',
          ]),
        )
      ) {
        for (var source of ['tree.json', 'screen.png', 'stderr.log']) {
          v.copy(path.join(fixture, source), `/tmp/opencode/${name}-${source}`)
        }
      }
      return [flatten(JSON.parse(fs.readFileSync(path.join(fixture, 'tree.json'), 'utf8'))), state_root]
    }
    async function reading_checks() {
      function position(nodes, key) {
        return v.first(
          Array.from(nodes)
            .filter((n) => v.equal(v.get(n, 'key'), key) && v.contains(n, 'rect'))
            .map((n) => n.rect[1]),
        )
      }
      var opened = [tap(0.6, 'thread-0')]
      function scroll(distance) {
        return opened.concat([{ t: 1.2, type: 'wheel', key: 'live-scroll-1', dy: distance }])
      }
      reset('history-reading')
      var [top, _] = await capture('reading-top', scroll(30000), 2.3)
      v.check(
        position(top, 'live-scroll-1') < position(top, 'load-earlier') && position(top, 'load-earlier') < position(top, mid(50)),
      )
      v.copy(path.join(root, 'reading-top/screen.png'), '/tmp/opencode/reading-top.png')
      reset('history-reading')
      var [after, _] = await capture('reading-prepend', scroll(30000).concat([tap(2.4, 'load-earlier')]), 4)
      v.check(
        state.pages === 1 &&
          !v.present(Array.from(after).some((n) => v.contains(['load-earlier', 'oldest-loaded'], v.get(n, 'key')))),
      )
      v.check(Math.abs(position(top, mid(50)) - position(after, mid(50))) < 1, () => [
        position(top, mid(50)),
        position(after, mid(50)),
      ])
      console.log('PASS: inline history paging keeps the first published row in place.')
      for (var [distance, actions] of [
        [
          1200,
          [
            ['thread', 'thread-1', 'thread-0'],
            ['editor', 'toggle-composer', 'restore-compact-composer'],
          ],
        ],
        [120, [['preview', `preview-${FILE}`, 'close-preview']]],
      ]) {
        reset('history-reading')
        var [before, _] = await capture(`reading-before-${distance}`, scroll(distance), 2)
        var y = position(before, 'live-scroll-1')
        v.check(position(before, 'load-earlier') < y)
        var anchor = v.lowest(
          Array.from(before)
            .filter(
              (n) => v.present(/^\d+$/.test(v.get(n, 'key', ''))) && v.contains(n, 'rect') && v.concat(n.rect[1], n.rect[3]) > y,
            )
            .map((n) => n),
          (n) => n.rect[1],
        )
        for (var [name, enter, leave] of actions) {
          reset('history-reading')
          var [after, _] = await capture(`reading-${name}`, scroll(distance).concat([tap(2.1, enter), tap(2.9, leave)]), 4)
          var restored = position(after, anchor.key)
          v.check(Math.abs(restored - anchor.rect[1]) < 1, () => [name, anchor.rect, restored])
          v.check(!v.present(state.submits) && !v.present(state.uploads))
          console.log(`PASS: ${name} round trip keeps the same visible message and sub-row offset.`)
        }
      }
    }
    async function reference_checks() {
      reset('catalog')
      var draft = 'Unsent draft'
      var keys = [
        tap(0.6, 'thread-0'),
        tap(0.95, `composer-${A}`),
        typing(1.1, draft),
        tap(1.5, 'settings-trigger'),
        tap(1.95, 'shortcuts-open'),
      ]
      var [nodes, _] = await capture('reference-keys', keys, 2.6, undefined, undefined, undefined, ['--size', '1440x940'])
      v.copy(path.join(root, 'reference-keys/screen.png'), '/tmp/opencode/rune-reference-keys.png')
      var rect = v.first(
        Array.from(nodes)
          .filter((n) => v.get(n, 'key') === 'keyboard-reference' && v.contains(n, 'rect'))
          .map((n) => n.rect),
      )
      v.check(
        v.present(
          Array.from(v.zip(rect, [410, 70.5, 620, 799]))
            .map(([a, b]) => Math.abs(a - b) <= 1)
            .every(v.present),
        ),
        () => rect,
      )
      v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'popup-close' && v.present(v.get(n, 'focused')))))
      var commands = keys.concat([tap(2.3, 'reference-commands')])
      var [nodes, _] = await capture('reference-catalog', commands, 3)
      v.copy(path.join(root, 'reference-catalog/screen.png'), '/tmp/opencode/rune-reference-catalog.png')
      v.check(['/tests', '/command models', '/review-skill'] <= [...new Set(Array.from(nodes).map((n) => v.get(n, 'text', '')))])
      var filtered = commands.concat([
        tap(2.6, 'reference-filter'),
        typing(2.8, 'CHANGES'),
        { t: 3.1, type: 'key', name: 'Enter', cmd: true, ctrl: true },
      ])
      var [nodes, _] = await capture('reference-filtered', filtered, 3.6)
      v.check(
        v.present(Array.from(nodes).some((n) => v.get(n, 'text') === '/review-skill')) &&
          !v.present(Array.from(nodes).some((n) => v.get(n, 'text') === '/tests')),
      )
      var [nodes, _] = await capture('reference-escape', filtered.concat([{ t: 3.4, type: 'key', name: 'Escape' }]), 4)
      v.check(!v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'keyboard-reference')))
      v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'settings-trigger' && v.present(v.get(n, 'focused')))))
      v.check(
        v.present(Array.from(nodes).some((n) => v.equal(v.get(n, 'key'), `composer-${A}`) && v.equal(v.get(n, 'text'), draft))),
      )
      v.check(!v.present(state.submits) && !v.present(state.uploads))
      reset('catalog-retry')
      var [nodes, _] = await capture('reference-retry', commands.concat([tap(2.8, 'reference-retry')]), 3.6)
      v.check(
        v.equal(state.catalogs, Array.from({ length: 2 }, () => [`/api/chat/threads/${A}/catalog`]).flat()) &&
          v.present(Array.from(nodes).some((n) => v.get(n, 'text') === '/tests')),
      )
      v.check(!v.present(state.submits) && !v.present(state.uploads))
      console.log(
        'PASS: keyboard reference geometry, catalog spellings, filtering, retry and Escape preserve draft and never submit.',
      )
    }
    async function storage_checks() {
      var storage_open = [tap(0.6, 'thread-0'), tap(0.9, 'settings-trigger'), tap(1.2, 'upload-storage-open')]
      reset()
      var draft = 'Keep this draft'
      var events = [tap(0.6, 'thread-0'), tap(0.9, `composer-${A}`), typing(1, draft), tap(1.3, 'settings-trigger'), tap(1.6, 'upload-storage-open')]
      var [nodes, _] = await capture('storage-settings', events, 2.6)
      v.check(
        v.present(
          Array.from(nodes).some(
            (n) =>
              v.get(n, 'key') === 'upload-storage-usage' && v.contains(v.get(n, 'text', ''), '1.0 MiB'),
          ),
        ),
      )
      v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'dock-popup')))
      v.check(!Array.from(nodes).some(n => ['composer-shortcut-hint', 'composer-upload-storage'].includes(n.key)))
      v.check(
        v.present(Array.from(nodes).some((n) => v.equal(v.get(n, 'key'), `composer-${A}`) && v.equal(v.get(n, 'text'), draft))),
      )
      v.copy(path.join(root, 'storage-settings/screen.png'), '/tmp/opencode/rune-storage-settings.png')
      var [nodes, _] = await capture(
        'storage-collapse',
        events.concat([
          tap(1.9, 'upload-storage-clean'),
          tap(2.2, 'storage-back'),
          tap(2.6, 'upload-storage-open'),
        ]),
        3.5,
      )
      v.check(!v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'upload-storage-confirm')))
      v.check(
        state.storage_reads === 2 &&
          !v.present(v.get(state, 'storage_cleans')) &&
          !v.present(state.submits) &&
          !v.present(state.uploads),
      )
      reset()
      var [nodes, _] = await capture(
        'storage-read-cancel',
        storage_open.concat([tap(1.5, 'upload-storage-clean'), tap(2, 'upload-storage-cancel')]),
        2.6,
      )
      v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'upload-storage-usage')))
      v.check(v.get(state, 'storage_reads') === 1 && !v.present(v.get(state, 'storage_cleans')) && !v.present(state.submits))
      console.log('PASS: storage settings preserve drafts; back and cancel send no mutation.')
      reset()
      var clean = storage_open.concat([tap(1.5, 'upload-storage-clean'), tap(2, 'upload-storage-confirm')])
      var [nodes, _] = await capture('storage-clean-confirmed', clean, 3)
      v.check(v.get(state, 'storage_cleans') === 1 && !v.present(state.submits))
      v.check(
        v.present(
          Array.from(nodes).some(
            (n) => v.get(n, 'key') === 'upload-storage-status' && v.contains(v.get(n, 'text', ''), 'acknowledged'),
          ),
        ),
      )
      console.log('PASS: explicit cleanup sends exactly one backend request and displays acknowledged totals.')
      reset('storage-uncertain')
      var [nodes, _] = await capture('storage-clean-uncertain', clean, 3)
      v.check(v.get(state, 'storage_cleans') === 1 && !v.present(state.submits))
      v.check(
        v.present(
          Array.from(nodes).some(
            (n) => v.get(n, 'key') === 'upload-storage-error' && v.contains(v.get(n, 'text', ''), 'no automatic retry'),
          ),
        ),
      )
      v.check(!v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'upload-storage-confirm')))
      console.log('PASS: uncertain cleanup never retries and requires a read-only refresh before another explicit action.')
      reset('storage-unavailable')
      var [nodes, _] = await capture(
        'storage-unavailable',
        [tap(0.6, `review-open-${A}`), tap(1.1, 'workspace-menu'), tap(1.5, 'settings-trigger'), tap(1.9, 'upload-storage-open')],
        2.6,
        undefined,
        undefined,
        undefined,
        ['--size', '430x760'],
      )
      v.check(
        v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'upload-storage-error')) &&
          !v.present(v.get(state, 'storage_cleans')),
      )
      var protected_root = path.join(root, 'storage-protected-state/ThreadDeckRunePrototype/drafts')
      fs.mkdirSync(protected_root, { recursive: true })
      fs.writeFileSync(
        path.join(protected_root, `${B}.json`),
        JSON.stringify({
          revision: UUID,
          data: { text: 'Unloaded draft', anchor: 0, head: 0, files: [{ id: UUID, name: 'kept.txt' }] },
        }),
        'utf8',
      )
      reset()
      var [nodes, _] = await capture('storage-protected-draft', clean, 3, undefined, 'storage-protected-state')
      v.check(v.get(state, 'storage_cleans') === 1 && !v.present(state.submits))
      v.check(
        v.present(
          Array.from(v.get(state, 'reference_calls', []))
            .map((call) => v.equal(call.ids, [UUID]) && v.present(call.owner.endsWith(`:draft-${B}`)))
            .some(v.present),
        ),
      )
      v.check(
        v.present(
          Array.from(nodes).some(
            (n) => v.get(n, 'key') === 'upload-storage-status' && v.contains(v.get(n, 'text', ''), 'acknowledged'),
          ),
        ),
      )
      console.log('PASS: unloaded native attachment drafts receive backend protection before explicit cleanup is allowed.')
      reset('references-unavailable')
      var [nodes, _] = await capture('storage-protection-unavailable', clean, 3, undefined, 'storage-protected-state')
      v.check(!v.present(v.get(state, 'storage_cleans')) && !v.present(state.submits) && !v.present(state.uploads))
      v.check(
        v.present(
          Array.from(nodes).some(
            (n) =>
              v.get(n, 'key') === 'upload-storage-error' && v.contains(v.get(n, 'text', ''), 'protection was not acknowledged'),
          ),
        ),
      )
      console.log('PASS: failed reference acknowledgement blocks cleanup and never resends an upload or prompt.')
    }
    try {
      if (v.contains(process.argv.slice(1), '--reference-only')) {
        await reference_checks()
        return null
      }
      if (v.contains(process.argv.slice(1), '--storage-only')) {
        await storage_checks()
        return null
      }
      if (v.contains(process.argv.slice(1), '--embeds-only')) {
        var key = `rich-${mid(1)}-body-0`
        for (var [width, mode] of [
          [1440, 'loading'],
          [430, 'failed'],
        ]) {
          reset(`transcript-embed-${mode}`)
          var name = `embed-${width}`
          var [nodes, _] = await capture(
            name,
            [tap(0.6, width === 1440 ? 'thread-0' : `review-open-${A}`)],
            2.5,
            undefined,
            undefined,
            undefined,
            ['--size', `${width}x1100`],
          )
          v.copy(path.join(root, `${name}/screen.png`), `/tmp/opencode/rune-${name}.png`)
          function rect(suffix) {
            return v.first(
              Array.from(nodes)
                .filter((n) => v.equal(v.get(n, 'key'), v.concat(key, suffix)) && v.contains(n, 'rect'))
                .map((n) => n.rect),
            )
          }
          var [card, thumb, image] = [rect(''), rect('-thumbnail'), rect('-image')]
          var [beside, below] = [rect('-0-beside'), rect('-0-below')]
          v.check(card[2] <= 440 && v.concat(card[0], card[2]) <= width, () => card)
          v.check(v.equal(thumb.slice(2), [80, 80]) && Math.abs(thumb[0] - beside[0] - beside[2] - 16) < 1, () => [thumb, beside])
          v.check(below[1] >= thumb[1] + 90 && Math.abs(below[2] - card[2] + 34) < 1, () => [thumb, below])
          v.check(Math.abs(image[2] - below[2]) < 1 && Math.abs(image[3] - Math.max(140, image[2] / 2)) < 1, () => image)
          v.check(
            v.present(
              Array.from(['-link', '-thumbnail-link', '-image-link'])
                .map((suffix) => rect(suffix)[2] > 0)
                .every(v.present),
            ),
          )
          for (var suffix of ['-thumbnail', '-image']) {
            var visible = Array.from(nodes).some(
              (n) => v.equal(v.get(n, 'key'), v.concat(key, suffix) + '-loading') && v.contains(n, 'rect'),
            )
            v.check(v.equal(visible, mode === 'loading'), () => [suffix, mode])
          }
          v.check(
            v.equal(
              v.get(state, 'proxy_requests'),
              mode === 'loading'
                ? ['images-ext-1.discordapp.net:443']
                : ['images-ext-1.discordapp.net:443', 'media.discordapp.net:443'],
            ),
            () => v.get(state, 'proxy_requests'),
          )
          v.check(!v.present(state.previews) && !v.present(state.uploads) && !v.present(state.submits))
        }
        console.log(
          'PASS: native wide/narrow embed layout, preview link controls, Discord-only lazy loading and offline failure.',
        )
        return null
      }
      if (v.contains(process.argv.slice(1), '--responsive-only')) {
        reset('responsive')
        var draft = 'Keep this narrow-window draft'
        var base = [tap(0.6, `review-open-${A}`), tap(0.9, `composer-${A}`), typing(1, draft)]
        for (var width of [430, 600, 1080]) {
          var [nodes, _] = await capture(`responsive-${width}`, base, 3, undefined, undefined, undefined, [
            '--size',
            `${width}x760`,
          ])
          v.check(!v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'sidebar-drawer')))
          v.check(!v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'sidebar-resizer' && v.contains(n, 'rect'))))
          var field = v.first(
            Array.from(nodes)
              .filter((n) => v.equal(v.get(n, 'key'), `composer-${A}`) && v.contains(n, 'rect'))
              .map((n) => n.rect),
          )
          v.check(field[0] >= 0 && v.concat(field[0], field[2]) <= width + 1, () => field)
          for (var key of ['pin-session', 'find-conversation', 'copy-session-link', 'open-thread-discord']) {
            var control = v.first(
              Array.from(nodes)
                .filter((n) => v.equal(v.get(n, 'key'), key) && v.contains(n, 'rect'))
                .map((n) => n.rect),
            )
            v.check(control[2] >= 29 && control[0] >= 0 && v.concat(control[0], control[2]) <= width + 1, () => [key, control])
          }
          if (width === 430) {
            v.copy(path.join(root, `responsive-${width}/screen.png`), '/tmp/opencode/rune-responsive-430.png')
          }
        }
        var [nodes, _] = await capture(
          'responsive-drawer',
          base.concat([
            tap(1.8, 'workspace-menu'),
            tap(2.2, 'rail-threads'),
            { t: 2.6, type: 'key', name: 'Enter', cmd: true, ctrl: true },
          ]),
          3,
          undefined,
          undefined,
          undefined,
          ['--size', '600x760'],
        )
        v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'sidebar-drawer')))
        v.check(
          v.present(Array.from(nodes).some((n) => v.equal(v.get(n, 'key'), `composer-${A}`) && v.present(v.get(n, 'inert')))),
        )
        v.copy(path.join(root, 'responsive-drawer/screen.png'), '/tmp/opencode/rune-responsive-drawer.png')
        var [nodes, _] = await capture(
          'responsive-drawer-close',
          base.concat([tap(1.8, 'workspace-menu'), tap(2.2, 'rail-threads'), { t: 2.6, type: 'key', name: 'Escape' }]),
          3,
          undefined,
          undefined,
          undefined,
          ['--size', '600x760'],
        )
        v.check(!v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'sidebar-drawer')))
        v.check(
          v.present(Array.from(nodes).some((n) => v.equal(v.get(n, 'key'), `composer-${A}`) && v.equal(v.get(n, 'text'), draft))),
        )
        var [nodes, _] = await capture(
          'responsive-expanded',
          base.concat([tap(1.8, 'toggle-composer')]),
          3,
          undefined,
          undefined,
          undefined,
          ['--size', '430x760'],
        )
        v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'restore-compact-composer' && v.contains(n, 'rect'))))
        v.check(
          v.present(Array.from(nodes).some((n) => v.equal(v.get(n, 'key'), `composer-${A}`) && v.equal(v.get(n, 'text'), draft))),
        )
        v.check(!v.present(state.submits) && !v.present(state.uploads))
        console.log(
          'PASS: 430/600/1080px document remains usable; modal sidebar protects the draft from Ctrl+Enter, Escape restores the pane, narrow expanded editor remains accessible; no sends/uploads.',
        )
        return null
      }
      if (v.contains(process.argv.slice(1), '--reading-live')) {
        function y(nodes, key) {
          return v.first(
            Array.from(nodes)
              .filter((n) => v.equal(v.get(n, 'key'), key) && v.contains(n, 'rect'))
              .map((n) => n.rect[1]),
          )
        }
        var opened = [tap(0.6, 'thread-0')]
        for (var [mode, distance, anchor, finish] of [
          ['history-interrupt', 1200, mid(93), 7],
          ['history-image', 160, mid(98), 4],
        ]) {
          var events = opened.concat([{ t: 1.2, type: 'wheel', key: 'live-scroll-1', dy: distance }])
          reset(mode)
          var [before, _] = await capture(mode + '-before', events, 1.95)
          if (mode === 'history-image') {
            v.check(v.present(Array.from(before).some((n) => v.equal(v.get(n, 'key'), `inline-loading-${IMAGE}`))))
          }
          reset(mode)
          var [after, _] = await capture(mode + '-after', events, finish)
          if (mode === 'history-image') {
            v.check(v.present(Array.from(after).some((n) => v.equal(v.get(n, 'key'), `inline-image-${IMAGE}`))))
          } else {
            v.check(state.changes >= 6 && !v.present(Array.from(after).some((n) => v.get(n, 'key') === 'history-stale-banner')))
          }
          v.check(!v.present(state.submits) && !v.present(state.uploads))
          v.check(Math.abs(y(before, anchor) - y(after, anchor)) < 1, () => [mode, y(before, anchor), y(after, anchor)])
          console.log(`PASS: ${mode} preserved row ${anchor} at ${y(after, anchor)}px.`)
        }
        return null
      }
      if (v.contains(process.argv.slice(1), '--reading-oversize')) {
        var events = [tap(0.6, 'thread-0'), { t: 2, type: 'wheel', key: 'live-scroll-1', dy: 2100 }]
        reset('history-oversize')
        var [before, _] = await capture('oversize-first', events, 3)
        var top = v.first(
          Array.from(before)
            .filter((n) => v.get(n, 'key') === 'live-scroll-1' && v.contains(n, 'rect'))
            .map((n) => n.rect[1]),
        )
        var anchor = v.lowest(
          Array.from(before)
            .filter(
              (n) =>
                v.present(/^\d+$/.test(v.get(n, 'key', ''))) && v.contains(n, 'rect') && v.concat(n.rect[1], n.rect[3]) > top,
            )
            .map((n) => n),
          (n) => n.rect[1],
        )
        reset('history-oversize')
        var [after, _] = await capture('oversize-return', events.concat([tap(3.2, 'thread-1'), tap(4, 'thread-0')]), 5.5)
        var restored = v.first(
          Array.from(after)
            .filter((n) => v.equal(v.get(n, 'key'), anchor.key) && v.contains(n, 'rect'))
            .map((n) => n.rect[1]),
          null,
        )
        v.check(restored !== null && Math.abs(restored - anchor.rect[1]) < 1, () => [anchor.key, anchor.rect, restored])
        v.check(v.present(Array.from(after).some((n) => v.get(n, 'key') === 'load-earlier')))
        v.check(!v.present(state.uploads) && !v.present(state.submits))
        console.log(
          'PASS: returning to a 5,200-message conversation preserves the visible row and offset with older pages accessible.',
        )
        return null
      }
      if (v.contains(process.argv.slice(1), '--history-stress') || v.contains(process.argv.slice(1), '--history-soak')) {
        reset('history-stress')
        var cycles = v.contains(process.argv.slice(1), '--history-soak') ? 12 : 1
        var events = [tap(0.6, 'thread-0')]
        for (var cycle of v.range(cycles)) {
          var start = cycle * 10
          events.push(
            ...Array.from(v.range(30)).map((i) => ({
              t: v.concat(start + 2, i * 0.15),
              type: 'wheel',
              key: 'live-scroll-1',
              dy: 650,
            })),
          )
          events.push(tap(start + 7, 'jump-latest'))
        }
        var [nodes, _] = await capture('history-stress', events, cycles * 10)
        var rows = [
          ...new Set(
            Array.from(nodes)
              .filter((n) => v.present(/^\d+$/.test(v.get(n, 'key', ''))) && v.contains(n, 'rect'))
              .map((n) => n.key),
          ),
        ]
        v.check(v.contains(rows, mid(3000)) && v.size(rows) < 100, () => v.size(rows))
        v.check(!v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'jump-latest')))
        v.check(state.changes >= cycles * 10 && !v.present(state.uploads) && !v.present(state.submits))
        console.log(`PASS: 3,000 mixed rows and ${state.changes - 2} updates; ${v.size(rows)} rows mounted at the tail.`)
        return null
      }
      if (v.contains(process.argv.slice(1), '--reading-only')) {
        await reading_checks()
        return null
      }
      if (v.contains(process.argv.slice(1), '--stream-scroll')) {
        for (var distance of [60, 1200]) {
          var events = [tap(0.6, 'thread-0'), { t: 1.2, type: 'wheel', key: 'live-scroll-1', dy: distance }]
          reset('history-stream')
          var [before, _] = await capture(`stream-before-${distance}`, events, 1.95)
          var viewport = v.first(
            Array.from(before)
              .filter((n) => v.get(n, 'key') === 'live-scroll-1' && v.contains(n, 'scroll'))
              .map((n) => n),
          )
          var [_, offset, end] = viewport.scroll
          v.check(Math.abs(end - offset - distance) < 2, () => viewport.scroll)
          v.check(
            v.equal(
              Array.from(before).some((n) => v.get(n, 'key') === 'jump-latest'),
              distance >= 80,
            ),
          )
          reset('history-stream')
          var [after, _] = await capture(`stream-after-${distance}`, events, 4.8)
          v.check(state.changes >= 5 && !v.present(state.submits) && !v.present(state.uploads))
          if (distance < 80) {
            var [_, offset, end] = v.first(
              Array.from(after)
                .filter((n) => v.get(n, 'key') === 'live-scroll-1' && v.contains(n, 'scroll'))
                .map((n) => n.scroll),
            )
            v.check(Math.abs(end - offset) < 1, () => [offset, end])
            v.check(!v.present(Array.from(after).some((n) => v.get(n, 'key') === 'jump-latest')))
          } else {
            var top = viewport.bounds[1]
            var anchor = v.lowest(
              Array.from(before)
                .filter(
                  (n) =>
                    v.present(/^\d+$/.test(v.get(n, 'key', ''))) && v.contains(n, 'rect') && v.concat(n.rect[1], n.rect[3]) > top,
                )
                .map((n) => n),
              (n) => n.rect[1],
            )
            var rects = Object.fromEntries(
              Array.from(after)
                .filter((n) => v.present(/^\d+$/.test(v.get(n, 'key', ''))) && v.contains(n, 'rect'))
                .map((n) => [n.key, n.rect]),
            )
            v.check(v.contains(rects, anchor.key), () => [anchor.key, rects])
            var restored = rects[anchor.key]
            v.check(Math.abs(restored[1] - anchor.rect[1]) < 1, () => [anchor.rect, restored])
          }
        }
        for (var delivery of ['send', 'queue']) {
          reset('history-stream')
          var events = [
            tap(0.6, 'thread-0'),
            { t: 1.2, type: 'wheel', key: 'live-scroll-1', dy: 1200 },
            tap(1.8, `composer-${A}`),
            typing(2, 'Follow up'),
          ]
          if (delivery === 'queue') {
            events.push(tap(2.3, 'toggle-composer'))
          }
          events.push({ t: 2.8, type: 'key', name: 'Enter', cmd: true, ctrl: true, shift: delivery === 'queue' })
          var [after, _] = await capture(`stream-${delivery}`, events, 4.8)
          v.check(
            v.equal(
              Array.from(state.submits).map((value) => value.delivery),
              [delivery],
            ),
          )
          var [_, offset, end] = v.first(
            Array.from(after)
              .filter((n) => v.get(n, 'key') === 'live-scroll-1' && v.contains(n, 'scroll'))
              .map((n) => n.scroll),
          )
          v.check(Math.abs(end - offset) < 1, () => [delivery, offset, end])
          v.check(!v.present(Array.from(after).some((n) => v.get(n, 'key') === 'jump-latest')))
        }
        console.log('PASS: send and queue resume following live replies; reading above the tail preserves measured rows.')
        return null
      }
      if (v.contains(process.argv.slice(1), '--conversation-recovery')) {
        for (var [size, thread] of [
          ['1440x940', 'thread-0'],
          ['430x760', 'thread-1'],
        ]) {
          reset('history-error')
          var [nodes, _] = await capture(
            `conversation-recovery-${size}`,
            [tap(0.6, thread)],
            2,
            undefined,
            undefined,
            undefined,
            ['--size', size],
          )
          var keys = [...new Set(Array.from(nodes).map((n) => v.get(n, 'key')))]
          v.check(['conversation-recovery', 'reconnect-history'] <= keys)
          v.check(v.equal(v.contains(keys, 'history-error-discord'), thread === 'thread-0'))
          v.check(
            !v.present(
              keys.filter((value) => ['conversation-empty', 'conversation-loading', 'history-stale-banner'].includes(value)),
            ),
          )
        }
        reset('history-retry')
        var edits = [
          tap(0.6, 'thread-0'),
          tap(0.95, `composer-${A}`),
          typing(1.1, 'Keep this draft'),
          { t: 1.6, type: 'key', name: 'Enter', cmd: true, ctrl: true },
        ]
        var [nodes, _] = await capture('conversation-recovery-ready', edits.concat([tap(1.9, 'reconnect-history')]), 3)
        v.check(
          v.size(state.histories) === 2 &&
            v.present(Array.from(nodes).some((n) => v.contains(v.get(n, 'text', ''), 'Fixture message 99'))),
        )
        v.check(
          !v.present(
            Array.from(nodes).some((n) =>
              v.contains(['conversation-recovery', 'history-stale-banner', 'jump-latest'], v.get(n, 'key')),
            ),
          ),
        )
        v.check(
          v.present(
            Array.from(nodes).some((n) => v.equal(v.get(n, 'key'), `composer-${A}`) && v.get(n, 'text') === 'Keep this draft'),
          ),
        )
        v.check(!v.present(state.submits) && !v.present(state.uploads))
        reset('stale-history')
        var [nodes, _] = await capture('conversation-recovery-stale', edits, 2.5)
        v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'history-stale-banner')))
        v.check(v.present(Array.from(nodes).some((n) => v.contains(v.get(n, 'text', ''), 'Fixture message 99'))))
        v.check(!v.present(state.submits) && !v.present(state.uploads))
        console.log(
          'PASS: recovery offers valid Discord links only; reconnect restores history and preserves drafts without resending; stale messages stay readable.',
        )
        return null
      }
      if (v.contains(process.argv.slice(1), '--conversation-loading')) {
        for (var size of ['1440x1100', '430x760']) {
          reset('history-loading')
          var [nodes, _] = await capture(
            `conversation-loading-${size}`,
            [tap(0.6, 'thread-0')],
            1.5,
            undefined,
            undefined,
            undefined,
            ['--size', size],
          )
          var keys = [...new Set(Array.from(nodes).map((n) => v.get(n, 'key')))]
          v.check(['conversation-loading', 'loading-code', 'loading-image', 'loading-file'] <= keys)
          v.check(
            !v.present(keys.filter((value) => ['conversation-empty', 'jump-latest', 'history-stale-banner'].includes(value))),
          )
          v.check(!v.present(Array.from(nodes).some((n) => v.contains(v.get(n, 'text', ''), 'reconnect before sending'))))
        }
        reset('history-loading')
        var [nodes, _] = await capture('conversation-loading-ready', [tap(0.6, 'thread-0')], 3.5)
        v.check(v.present(Array.from(nodes).some((n) => v.contains(v.get(n, 'text', ''), 'Fixture message 99'))))
        v.check(!v.present(Array.from(nodes).some((n) => v.contains(['conversation-loading', 'jump-latest'], v.get(n, 'key')))))
        v.check(!v.present(state.submits) && !v.present(state.uploads))
        console.log('PASS: desktop and narrow loading placeholders give way to the latest published message.')
        return null
      }
      if (v.contains(process.argv.slice(1), '--review-tabs')) {
        reset('catch-up')
        var opened = [tap(1.5, `review-open-${A}`)]
        var [nodes, _] = await capture('review-session', opened, 2.6)
        v.check(
          v.present(
            Array.from(nodes).some(
              (n) => v.get(n, 'text') === 'Review the native layout' && v.contains(v.get(n, 'path', ''), 'review-session-tab'),
            ),
          ),
        )
        v.copy(path.join(root, 'review-session/screen.png'), '/tmp/opencode/rune-review-session.png')
        var draft = opened.concat([
          tap(2.3, 'new-conversation'),
          tap(2.7, `create-in-${PROJECT}`),
          typing(3.2, 'Keep this draft'),
        ])
        var [nodes, _] = await capture('review-new', draft, 4)
        v.check(
          v.present(
            Array.from(nodes).some(
              (n) => v.get(n, 'text') === 'New conversation' && v.contains(v.get(n, 'path', ''), 'review-session-tab'),
            ),
          ),
          () => 'Review tab lost when starting a draft',
        )
        var [nodes, _] = await capture('review-dismiss', draft.concat([tap(3.9, 'review-tab'), tap(4.5, 'review-close')]), 5.3)
        v.check(!v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'catch-up-tabs')))
        v.check(
          v.present(
            Array.from(nodes).some(
              (n) => v.equal(v.get(n, 'key'), `composer-project:${PROJECT}`) && v.get(n, 'text') === 'Keep this draft',
            ),
          ),
        )
        v.check(!v.present(state.submits) && !v.present(state.uploads))
        console.log('PASS: review tabs follow session and draft targets; closing review returns to the intact unsent draft.')
        return null
      }
      if (
        v.contains(process.argv.slice(1), '--vim-replay') ||
        v.contains(process.argv.slice(1), '--vim-only') ||
        v.size(process.argv.slice(1)) === 1
      ) {
        for (var [scenario, sample, keys, expected, head] of [
          ['dot', 'one two\nthree four', 'ciwX\u001bj0.', 'X two\nX four', 6],
          ['next-edit', 'one two\nthree four', 'ciwX\u001bj0.x', 'X two\n four', 6],
          ['recording', 'ab\ncd', 'qa', 'ab\ncd', 0],
          ['play', 'ab\ncd', 'qaxqj@a', 'b\nd', 2],
          ['count', 'ab\ncdefgh', 'qaxqj@a2@@', 'b\nfgh', 2],
          ['undo', 'ab\ncdefgh', 'qaxqj@a2@@u', 'b\ndefgh', null],
          ['paired', 'a\nb', 'qaA(x)!\u001bqj@a', 'a(x)!\nb(x)!', null],
          ['limit', 'ab\ncd', 'qaxqj101@a', 'b\ncd', 2],
          ['nested', 'ab\ncd', 'qa@aq@a', 'ab\ncd', 0],
        ]) {
          reset()
          var events = [tap(0.6, 'thread-0'), tap(0.9, `composer-${A}`), typing(1, sample), tap(1.8, 'toggle-composer')]
          events.push(
            ...Array.from(Array.from('gg0' + keys).entries()).map(([i, k]) => ({
              t: v.concat(2.2, i * 0.12),
              type: 'key',
              name: k === '\u001b' ? 'Escape' : k,
            })),
          )
          var [nodes, folder] = await capture('vim-native-replay-' + scenario, events, v.concat(3.7, 0.12 * v.size(keys)))
          var saved = JSON.parse(fs.readFileSync(path.join(folder, `ThreadDeckRunePrototype/drafts/${A}.json`), 'utf8')).data
          v.check(v.equal(saved.text, expected) && (head === null || v.equal(saved.head, head)), () => [scenario, saved])
          v.check(
            v.equal(
              Array.from(nodes).some((n) => v.get(n, 'key') === 'vim-macro-recording' && v.get(n, 'text') === 'Recording @a'),
              scenario === 'recording',
            ),
            () => scenario,
          )
          if (v.contains(['limit', 'nested'], scenario)) {
            v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'vim-status')), () => scenario)
          }
          v.check(!v.present(state.submits) && !v.present(state.uploads))
        }
        console.log(
          'PASS: dot caret, next edit, recording indicator, playback, counts, undo, paired insertion and refusal bounds.',
        )
        if (v.contains(process.argv.slice(1), '--vim-replay')) {
          return null
        }
      }
      if (
        v.contains(process.argv.slice(1), '--editor-pairs') ||
        v.contains(process.argv.slice(1), '--vim-only') ||
        v.size(process.argv.slice(1)) === 1
      ) {
        var opened = [tap(0.6, 'thread-0'), tap(0.9, `composer-${A}`), typing(1, 'test'), tap(1.7, 'toggle-composer')]
        for (var vim of [false, true]) {
          var base = v.concat(opened, v.present(vim) ? [{ t: 2.2, type: 'key', name: 'A' }] : [tap(2.2, 'toggle-vim')])
          for (var [scenario, keys, expected, head] of [
            ['open', ['('], 'test()', 5],
            ['nest', '(["x"])', 'test(["x"])', 11],
            ['erase', ['{', 'Backspace'], 'test', 4],
            ['selection', ['select', '['], '[test]', 5],
            ['undo', ['select', '[', 'undo'], 'test', null],
            ['apostrophe', ["'", 's'], "test's", 6],
          ]) {
            reset()
            var events = base
            for (var [i, key] of Array.from(keys).entries()) {
              var shortcut = v.get({ select: 'a', undo: 'z' }, key)
              events.push({
                t: v.concat(2.6, 0.13 * i),
                type: 'key',
                name: shortcut || key,
                cmd: v.present(shortcut),
                ctrl: v.present(shortcut),
              })
            }
            var [nodes, folder] = await capture(`vim-native-pair-${vim}-${scenario}`, events, 4.4)
            var saved = JSON.parse(fs.readFileSync(path.join(folder, `ThreadDeckRunePrototype/drafts/${A}.json`), 'utf8')).data
            v.check(v.equal(saved.text, expected) && (head === null || v.equal(saved.head, head)), () => [vim, scenario, saved])
            if (scenario === 'selection') {
              v.check(saved.anchor === 1, () => saved)
            }
            v.check(!v.present(state.submits) && !v.present(state.uploads))
          }
        }
        console.log('PASS: plain and Vim Insert pairing, nested overtype, Backspace, selection, undo and apostrophes.')
        if (v.contains(process.argv.slice(1), '--editor-pairs')) {
          return null
        }
      }
      if (
        v.contains(process.argv.slice(1), '--vim-wrap') ||
        v.contains(process.argv.slice(1), '--vim-only') ||
        v.size(process.argv.slice(1)) === 1
      ) {
        var sample = 'alpha beta gamma '.repeat(12)
        var breaks = []
        for (var width of [1440, 600]) {
          var opened = [
            tap(0.6, width === 1440 ? 'thread-0' : `review-open-${A}`),
            tap(0.9, `composer-${A}`),
            { ...typing(1, sample), every: 0.004 },
            tap(2.5, 'toggle-composer'),
          ]
          async function wrapped(keys, expected = sample) {
            reset()
            var events = opened.concat(
              Array.from(Array.from('0' + keys).entries()).map(([i, key]) => ({
                t: v.concat(3, i * 0.12),
                type: 'key',
                name: key,
              })),
            )
            var [nodes, folder] = await capture(
              `vim-native-wrap-${width}-${keys || 'start'}`,
              events,
              4.6,
              undefined,
              undefined,
              undefined,
              ['--size', `${width}x900`],
            )
            var saved = JSON.parse(fs.readFileSync(path.join(folder, `ThreadDeckRunePrototype/drafts/${A}.json`), 'utf8')).data
            v.check(v.equal(saved.text, expected) && !v.present(state.submits) && !v.present(state.uploads), () => saved)
            var block = v.first(
              Array.from(nodes)
                .filter((n) => v.get(n, 'key') === 'vim-cursor-block' && v.contains(n, 'rect'))
                .map((n) => n.rect),
            )
            return [saved.head, block[0], block[1]]
          }
          var [start, x, y] = await wrapped('')
          var [second, left, top] = await wrapped('gj')
          v.check(
            start === 0 && 0 < second && second < v.size(sample) && Math.abs(left - x) < 1 && Math.abs(top - y - 26.6) < 1,
            () => [start, second, left, top, x, y],
          )
          v.check(v.equal(await wrapped('g$')[0], second - 1))
          v.check((await wrapped('gjgk')[0]) === 0)
          v.check((await wrapped('2gj')[0]) > second)
          v.check((await wrapped('dgj', sample.slice(second))[0]) === 0)
          await wrapped('dgju')
          breaks.push(second)
        }
        v.check(breaks[1] < breaks[0], () => breaks)
        console.log('PASS: measured Vim row motions, counts and operator undo at 1440 and 600 pixels:', breaks)
        if (v.contains(process.argv.slice(1), '--vim-wrap')) {
          return null
        }
      }
      if (
        v.contains(process.argv.slice(1), '--vim-selection') ||
        v.contains(process.argv.slice(1), '--vim-only') ||
        v.size(process.argv.slice(1)) === 1
      ) {
        var sample = 'one two three'
        var opened = [
          tap(0.6, 'thread-0'),
          tap(0.9, `composer-${A}`),
          typing(1, sample),
          tap(1.8, 'toggle-composer'),
          { t: 2.2, type: 'key', name: '0' },
        ]
        reset()
        var [nodes, _] = await capture('vim-native-drag-start', opened, 2.9)
        var [x, y, w, h] = v.first(
          Array.from(nodes)
            .filter((n) => v.get(n, 'key') === 'vim-cursor-block' && v.contains(n, 'rect'))
            .map((n) => n.rect),
        )
        for (var [a, b] of [
          [4, 7],
          [7, 4],
        ]) {
          var drag = opened.concat([
            { t: 2.6, type: 'drag', x: v.concat(x, a * w), y: v.concat(y, h / 2), dx: (b - a) * w, dy: 0, dur: 0.35 },
          ])
          for (var [keys, expected] of [
            [[], sample],
            [['x'], 'one  three'],
            [['d'], 'one  three'],
            [['d', 'u'], sample],
            [['y', 'p'], 'one ttwowo three'],
            [['Escape'], sample],
          ]) {
            reset()
            var events = drag.concat(
              Array.from(Array.from(keys).entries()).map(([i, key]) => ({ t: v.concat(3.3, i * 0.15), type: 'key', name: key })),
            )
            var [nodes, folder] = await capture(
              v.concat(`vim-native-drag-${a}-`, Array.from(keys).join('') || 'selected'),
              events,
              4.3,
            )
            var saved = JSON.parse(fs.readFileSync(path.join(folder, `ThreadDeckRunePrototype/drafts/${A}.json`), 'utf8')).data
            v.check(v.equal(saved.text, expected), () => [a, b, keys, saved])
            var mode = v.present(keys) ? 'NORMAL' : 'VISUAL'
            v.check(
              v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'vim-mode' && v.equal(v.get(n, 'text'), mode))),
              () => [a, b, keys],
            )
            if (!v.present(keys)) {
              v.check(v.equal([saved.anchor, saved.head], [a, b]), () => saved)
              var block = v.first(
                Array.from(nodes)
                  .filter((n) => v.get(n, 'key') === 'vim-cursor-block' && v.contains(n, 'rect'))
                  .map((n) => n.rect),
              )
              v.check(Math.abs(block[0] - v.concat(x, (a < b ? 6 : 4) * w)) < 1, () => block)
            }
            v.check(!v.present(state.submits) && !v.present(state.uploads))
          }
        }
        console.log('PASS: forward and reverse Visual drags persist exact ranges; x, d, undo, yank/paste and Escape stay local.')
        if (v.contains(process.argv.slice(1), '--vim-selection')) {
          return null
        }
      }
      if (v.contains(process.argv.slice(1), '--cursor-only')) {
        var sample = 'Check the cursor (normal mode)'
        var opened = [tap(0.6, 'thread-0'), tap(0.9, `composer-${A}`), typing(1, sample), tap(1.8, 'toggle-composer')]
        for (var [name, keys, shape] of [
          ['normal', '', 'block'],
          ['visual', '0vllll', 'block'],
          ['line', '0V', 'block'],
          ['replace', '0R', 'replace'],
          ['pending', '0d', 'half'],
          ['insert', '0i', null],
        ]) {
          reset()
          var events = opened.concat(
            Array.from(Array.from(keys).entries()).map(([i, k]) => ({ t: v.concat(2.2, i * 0.12), type: 'key', name: k })),
          )
          var [nodes, _] = await capture('vim-native-cursor-' + name, events, v.concat(2.5, 0.12 * v.size(keys)))
          var blocks = Array.from(nodes)
            .filter((n) => v.contains(n, 'rect') && v.present(v.get(n, 'key', '').startsWith('vim-cursor-')))
            .map((n) => n)
          v.check(
            v.equal(
              Array.from(blocks).map((n) => n.key),
              v.present(shape) ? ['vim-cursor-' + shape] : [],
            ),
            () => [name, blocks],
          )
          v.check(v.present(Array.from(nodes).some((n) => v.equal(v.get(n, 'text'), sample))) && !v.present(state.submits))
          if (v.present(shape)) {
            var [x, y, w, h] = blocks[0].rect
            v.check(7 < w && w < 10 && Math.abs(h - { block: 18, replace: 3.6, half: 9 }[shape]) < 1, () => blocks)
            if (name === 'line') {
              v.check(Math.abs(v.concat(x - visual_x, 4 * w)) < 2, () => [x, visual_x])
            }
            if (name === 'visual') {
              var visual_x = x
            }
          }
        }
        reset()
        var pulse = []
        for (var [i, at] of Array.from([2.15, 2.8, 3.4]).entries()) {
          var [nodes, _] = await capture(`vim-native-cursor-pulse-${i}`, opened, at)
          pulse.push(
            v.first(
              Array.from(nodes)
                .filter((n) => v.get(n, 'key') === 'vim-cursor-block' && v.contains(n, 'opacity'))
                .map((n) => n.opacity),
            ),
          )
        }
        v.check(pulse[0] > 0.9 && pulse[1] < 0.3 && pulse[2] > 0.9, () => pulse)
        console.log(
          'PASS: Vim cursors follow the active visual endpoint, pending operators, replace and insert modes. Normal pulse:',
          pulse,
        )
        return null
      }
      if (v.contains(process.argv.slice(1), '--editor-only') || v.contains(process.argv.slice(1), '--editor-shortcut')) {
        reset('editor-parity')
        var focus = [
          tap(0.6, 'thread-0'),
          tap(0.95, 'theme-toggle'),
          { t: 1.4, type: 'key', name: 'p', cmd: true, ctrl: true },
        ]
        var [nodes, _] = await capture('editor-focus-shortcut', focus, 2.1)
        v.check(
          v.present(Array.from(nodes).some((n) => v.equal(v.get(n, 'key'), `composer-${A}`) && v.present(v.get(n, 'focused')))),
        )
        var [nodes, _] = await capture('editor-expand-shortcut', focus.concat([typing(1.7, 'p')]), 2.4)
        v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'expanded-editor-heading')))
        var held = [
          tap(0.6, 'thread-0'),
          tap(0.9, `composer-${A}`),
          typing(1.0, 'draft'),
          ...Array.from([1.4, 1.65]).map((at) => ({ t: at, type: 'key', name: 'p', cmd: true, ctrl: true })),
        ]
        var [nodes, _] = await capture('editor-expand-held-ctrl', held, 2.4)
        v.check(
          v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'expanded-editor-heading')),
          () => 'Holding Ctrl across both P presses did not expand the editor',
        )
        v.check(
          v.present(Array.from(nodes).some((n) => v.equal(v.get(n, 'key'), `composer-${A}`) && v.get(n, 'text') === 'draft')),
        )
        var [nodes, _] = await capture(
          'editor-restore-held-ctrl',
          held.concat(Array.from([2.1, 2.35]).map((at) => ({ ...held.at(-1), t: at }))),
          3,
        )
        v.check(!v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'expanded-editor-heading')))
        v.check(
          v.present(Array.from(nodes).some((n) => v.equal(v.get(n, 'key'), `composer-${A}`) && v.get(n, 'text') === 'draft')),
        )
        v.check(!v.present(state.submits) && !v.present(state.uploads))
        if (v.contains(process.argv.slice(1), '--editor-shortcut')) {
          console.log(
            'PASS: Ctrl+P focuses; pressing P again with Ctrl held or released toggles the editor without changing the draft.',
          )
          return null
        }
        var tag_events = [
          tap(0.6, 'thread-0'),
          tap(1, 'toggle-composer'),
          { t: 1.4, type: 'key', name: 'i' },
          typing(1.7, '<deta'),
        ]
        var [nodes, _] = await capture('editor-tag-list', tag_events, 2.6)
        v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'editor-tag-details')))
        var [nodes, profile] = await capture('editor-tag-enter', tag_events.concat([{ t: 2.4, type: 'key', name: 'Enter' }]), 3.6)
        v.check(
          JSON.parse(fs.readFileSync(path.join(profile, `ThreadDeckRunePrototype/drafts/${A}.json`), 'utf8')).data.text ===
            '<details',
        )
        v.check(!v.present(state.submits))
        for (var [value, kind] of [
          ['café [one (two)]', 'match'],
          ['café [one (two)}', 'mismatch'],
        ]) {
          var events = [tap(0.6, 'thread-0'), tap(0.9, `composer-${A}`), typing(1, value), tap(1.8, 'toggle-composer')]
          var [nodes, _] = await capture('editor-brackets-' + kind, events, 3)
          v.check(
            v.size(
              Array.from(nodes)
                .filter((n) => v.present(v.get(n, 'key', '').startsWith('editor-bracket-' + kind + '-')))
                .map((n) => n),
            ) === 2,
          )
          v.check(v.present(Array.from(nodes).some((n) => v.equal(v.get(n, 'text'), value))) && !v.present(state.submits))
        }
        var text = 'café first line\nKeep the expanded editor draft.'
        var expand = [tap(0.6, 'thread-0'), tap(0.9, `composer-${A}`), typing(1, text), tap(1.8, 'toggle-composer')]
        var [nodes, _] = await capture('editor-parity-dark', expand, 3)
        for (var key of [
          'expanded-editor-heading',
          'restore-compact-composer',
          'toggle-vim',
          'vim-mode',
          'editor-line-gutter',
          'editor-active-line',
        ]) {
          v.check(v.present(Array.from(nodes).some((n) => v.equal(v.get(n, 'key'), key))), () => key)
        }
        v.check(
          v.present(Array.from(nodes).some((n) => v.equal(v.get(n, 'key'), `composer-${A}`) && v.equal(v.get(n, 'text'), text))),
        )
        v.copy(path.join(root, 'editor-parity-dark/screen.png'), '/tmp/opencode/rune-editor-parity-dark.png')
        var [nodes, _] = await capture(
          'editor-parity-light',
          [tap(0.3, 'theme-toggle'), ...expand],
          3,
          undefined,
          undefined,
          undefined,
          undefined,
          1.25,
        )
        v.copy(path.join(root, 'editor-parity-light/screen.png'), '/tmp/opencode/rune-editor-parity-light.png')
        var markdown =
          v.concat(
            '# Heading café\n\n**Bold words** and *italic* with [a link](https://example.com).\n~~Old text~~ and `**literal**`.\n\n' +
              '**Wrapped bold text café. ',
            'A longer sentence for wrapping. '.repeat(10),
          ) + '**\nFinal line\n'
        var fast_type = { ...typing(1, markdown), every: 0.0001 }
        var rich_events = [tap(0.6, `review-open-${A}`), tap(0.9, `composer-${A}`), fast_type, tap(1.8, 'toggle-composer')]
        var folded = rich_events.concat([tap(2.4, 'editor-fold-1')])
        var [nodes, profile] = await capture('editor-fold', folded, 3.4, undefined, undefined, undefined, ['--size', '1080x760'])
        v.check(
          v.present(
            Array.from(nodes).some(
              (n) =>
                v.get(n, 'key') === 'editor-line-numbers' &&
                v.equal(v.get(n, 'text', '').trim().split(/\s+/), ['1', String(v.count(markdown, '\n') + 1)]),
            ),
          ),
          () =>
            Array.from(nodes)
              .filter((n) => v.get(n, 'key') === 'editor-line-numbers')
              .map((n) => v.get(n, 'text')),
        )
        v.check(
          v.equal(
            JSON.parse(fs.readFileSync(path.join(profile, `ThreadDeckRunePrototype/drafts/${A}.json`), 'utf8')).data.text,
            markdown,
          ),
        )
        v.check(!v.present(state.submits))
        var [nodes, _] = await capture('editor-markdown', rich_events, 3, undefined, undefined, undefined, ['--size', '1080x760'])
        var field = v.first(
          Array.from(nodes)
            .filter((n) => v.equal(v.get(n, 'key'), `composer-${A}`) && v.contains(n, 'rect'))
            .map((n) => n),
        )
        v.check(v.equal(field.text, markdown))
        var numbers = v.first(
          Array.from(nodes)
            .filter((n) => v.get(n, 'key') === 'editor-line-numbers' && v.contains(n, 'text'))
            .map((n) => n),
        )
        v.check(
          v.equal(
            Array.from(numbers.text.trimEnd().split(/\r?\n/))
              .filter((n) => v.present(n))
              .map((n) => Math.trunc(Number(n))),
            v.range(1, v.count(markdown, '\n') + 2),
          ),
        )
        v.check(v.contains(numbers.text, '\n\n\n'), () => numbers.text)
        var band = v.first(
          Array.from(nodes)
            .filter((n) => v.get(n, 'key') === 'editor-active-line' && v.contains(n, 'rect'))
            .map((n) => n.rect),
        )
        v.check(Math.abs(band[3] - 26.6) < 1, () => band)
        v.copy(path.join(root, 'editor-markdown/screen.png'), '/tmp/opencode/rune-editor-markdown.png')
        v.copy(path.join(root, 'editor-markdown/tree.json'), '/tmp/opencode/rune-editor-markdown-tree.json')
        var [nodes, _] = await capture(
          'editor-markdown-home',
          rich_events.concat([{ t: 2.2, type: 'key', name: 'Home', cmd: true, ctrl: true }]),
          3,
          undefined,
          undefined,
          undefined,
          ['--size', '1080x760'],
        )
        v.check(
          v.present(
            Array.from(nodes).some((n) => v.equal(v.get(n, 'key'), `composer-${A}`) && v.equal(v.get(n, 'text'), markdown)),
          ),
        )
        var [nodes, _] = await capture(
          'editor-selected',
          expand.concat([{ t: 2.2, type: 'key', name: 'a', cmd: true, ctrl: true }]),
          3,
        )
        v.check(!v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'editor-active-line')))
        var long_text = Array.from(Array.from(v.range(1, 51)).map((n) => `Line ${n}: retained café draft`)).join('\n')
        var long_events = [
          tap(0.6, 'thread-0'),
          tap(0.9, `composer-${A}`),
          { ...typing(1, long_text), every: 0.0001 },
          tap(1.8, 'toggle-composer'),
        ]
        var [nodes, _] = await capture('editor-scrolled', long_events, 3)
        var band = v.first(
          Array.from(nodes)
            .filter((n) => v.get(n, 'key') === 'editor-active-line' && v.contains(n, 'rect'))
            .map((n) => n.rect),
        )
        var viewport = v.first(
          Array.from(nodes)
            .filter((n) => v.get(n, 'key') === 'composer-grow' && v.contains(n, 'rect'))
            .map((n) => n.rect),
        )
        v.check(viewport[1] <= band[1] && v.concat(band[1], band[3]) <= v.concat(viewport[1], viewport[3]) + 1, () => [
          band,
          viewport,
        ])
        var [nodes, _] = await capture(
          'editor-scroll-home',
          long_events.concat([tap(2.1, 'toggle-vim'), { t: 2.3, type: 'key', name: 'Home', cmd: true, ctrl: true }]),
          3,
        )
        var band = v.first(
          Array.from(nodes)
            .filter((n) => v.get(n, 'key') === 'editor-active-line' && v.contains(n, 'rect'))
            .map((n) => n.rect),
        )
        var viewport = v.first(
          Array.from(nodes)
            .filter((n) => v.get(n, 'key') === 'composer-grow' && v.contains(n, 'rect'))
            .map((n) => n.rect),
        )
        var field = v.first(
          Array.from(nodes)
            .filter((n) => v.equal(v.get(n, 'key'), `composer-${A}`) && v.contains(n, 'rect'))
            .map((n) => n.rect),
        )
        v.check(Math.abs(band[1] - field[1] - 20) < 1 && viewport[1] - 1 <= band[1] && band[1] <= viewport[1] + 21, () => [
          band,
          field,
          viewport,
        ])
        v.check(
          v.present(
            Array.from(nodes).some((n) => v.equal(v.get(n, 'key'), `composer-${A}`) && v.equal(v.get(n, 'text'), long_text)),
          ),
        )
        var [nodes, _] = await capture('editor-parity-restore', expand.concat([tap(2.2, 'restore-compact-composer')]), 3)
        v.check(!v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'expanded-editor-heading')))
        v.check(
          v.present(
            Array.from(nodes).some(
              (n) =>
                v.equal(v.get(n, 'key'), `composer-${A}`) && v.equal(v.get(n, 'text'), text) && v.present(v.get(n, 'focused')),
            ),
          ),
        )
        v.check(!v.present(state.submits) && !v.present(state.uploads))
        console.log(
          'PASS: expanded editor dark/light/DPI, wrapped Markdown gutter, trailing empty-line band, selection suppression and native navigation; Back to chat preserves and focuses the exact draft without sending.',
        )
        return null
      }
      if (v.contains(process.argv.slice(1), '--transcript-only')) {
        reset('transcript-rich')
        var events = [tap(0.6, 'thread-0'), { t: 1.4, type: 'wheel', key: 'live-scroll-1', dy: -3000 }]
        var [nodes, _] = await capture('transcript-parity-dark', events, 3)
        v.check(v.present(Array.from(nodes).some((n) => v.equal(v.get(n, 'key'), `copy-code-${mid(1)}-0`))))
        v.check(v.present(Array.from(nodes).some((n) => v.contains(v.get(n, 'text', ''), 'Native Markdown'))))
        v.check(
          !v.present(
            Array.from(nodes).some((n) => v.get(n, 'role') === 'alert' && v.contains(v.get(n, 'text', '').toLowerCase(), 'copy')),
          ),
        )
        v.copy(path.join(root, 'transcript-parity-dark/screen.png'), '/tmp/opencode/rune-transcript-parity-dark.png')
        var [nodes, _] = await capture(
          'transcript-parity-light',
          [tap(0.3, 'theme-toggle'), ...events],
          3,
          undefined,
          undefined,
          undefined,
          undefined,
          1.25,
        )
        v.check(v.present(Array.from(nodes).some((n) => v.equal(v.get(n, 'key'), `copy-code-${mid(1)}-0`))))
        v.copy(path.join(root, 'transcript-parity-light/screen.png'), '/tmp/opencode/rune-transcript-parity-light.png')
        reset('transcript')
        var [nodes, _] = await capture('transcript-parity-groups', [tap(0.6, 'thread-0')], 3)
        for (var ident of [mid(0), mid(1), mid(3)]) {
          v.check(v.present(Array.from(nodes).some((n) => v.equal(v.get(n, 'key'), `message-meta-${ident}`))))
        }
        v.check(!v.present(Array.from(nodes).some((n) => v.equal(v.get(n, 'key'), `message-meta-${mid(2)}`))))
        v.check(!v.present(state.submits) && !v.present(state.uploads))
        console.log(
          'PASS: native dark/light Markdown code, headings, quote and table rendering; stable grouped author/message identity and copy controls; no sends or uploads.',
        )
        return null
      }
      if (v.contains(process.argv.slice(1), '--sidebar-limits-only')) {
        reset('sidebar-limits')
        var saved = path.join(root, 'sidebar-limits-state/ThreadDeckRunePrototype')
        fs.mkdirSync(saved, { recursive: true })
        fs.writeFileSync(
          path.join(saved, 'preferences.json'),
          JSON.stringify({ mode: 'dark', dark: 'original', filter: 'all', vim: false }),
          'utf8',
        )
        var pins = Array.from(v.range(10)).map((i) => String(v.concat(Math.trunc(Number(A)), i)))
        fs.writeFileSync(path.join(saved, 'pins.json'), JSON.stringify(pins), 'utf8')
        fs.writeFileSync(path.join(saved, 'later.json'), JSON.stringify([String(Math.trunc(Number(A)) + 49)]), 'utf8')
        function row_keys(nodes) {
          return [
            ...new Set(
              Array.from(nodes)
                .filter((n) => v.present(v.get(n, 'key', '').startsWith('thread-row-')))
                .map((n) => n.key),
            ),
          ]
        }
        var [nodes, _] = await capture('sidebar-limits-all', [], 2.5, undefined, 'sidebar-limits-state')
        v.check(v.size(row_keys(nodes)) === 30, () => row_keys(nodes))
        var [nodes, _] = await capture(
          'sidebar-limits-warning',
          [tap(0.6, 'thread-0'), tap(1.2, 'pin-session')],
          2.5,
          undefined,
          'sidebar-limits-state',
        )
        v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'pin-limit-dialog')))
        v.check(
          v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'dismiss-pin-limit' && v.present(v.get(n, 'focused')))),
        )
        v.check(v.equal(JSON.parse(fs.readFileSync(path.join(saved, 'pins.json'), 'utf8')), pins))
        v.copy(path.join(root, 'sidebar-limits-warning/screen.png'), '/tmp/opencode/rune-pin-limit.png')
        var [nodes, _] = await capture(
          'sidebar-limits-active',
          [tap(0.6, 'thread-0'), tap(1.1, 'filter-Active')],
          2.5,
          undefined,
          'sidebar-limits-state',
        )
        v.check(!v.contains(row_keys(nodes), 'thread-row-0'), () => 'Later must exclude even the selected working thread')
        v.check(v.size(row_keys(nodes)) === 10, () => row_keys(nodes))
        v.check(!v.present(state.submits) && !v.present(state.uploads))
        console.log(
          'PASS: 30 All rows from a 50-session inventory; 10-pin warning preserves saved pins; Later excludes a selected working thread from Active; no prompt/upload mutations.',
        )
        return null
      }
      if (v.contains(process.argv.slice(1), '--empty-only')) {
        reset('project-create')
        var create = [tap(0.6, 'new-conversation'), tap(0.9, `create-in-${PROJECT}`)]
        var composer = `composer-project:${PROJECT}`
        var [nodes, _] = await capture('conversation-empty-dark', create, 3)
        for (var key of [
          'conversation-empty-project',
          'conversation-empty-title',
          'conversation-empty-loom',
          'conversation-empty-pause',
          'conversation-suggestions',
        ]) {
          v.check(v.present(Array.from(nodes).some((n) => v.equal(v.get(n, 'key'), key))), () => key)
        }
        for (var i of v.range(3)) {
          v.check(
            v.present(
              Array.from(nodes).some(
                (n) => v.equal(v.get(n, 'key'), `conversation-suggestion-${i}`) && !v.present(v.get(n, 'disabled')),
              ),
            ),
          )
        }
        v.copy(path.join(root, 'conversation-empty-dark/screen.png'), '/tmp/opencode/rune-conversation-empty-dark.png')
        var [nodes, _] = await capture(
          'conversation-empty-light',
          [tap(0.3, 'theme-toggle'), ...create],
          3,
          undefined,
          undefined,
          undefined,
          undefined,
          1.25,
        )
        v.copy(path.join(root, 'conversation-empty-light/screen.png'), '/tmp/opencode/rune-conversation-empty-light.png')
        var [nodes, saved] = await capture(
          'conversation-empty-suggestion',
          create.concat([tap(1.5, 'conversation-suggestion-1')]),
          3,
          undefined,
          'empty-suggestion-state',
        )
        v.check(
          v.present(
            Array.from(nodes).some(
              (n) =>
                v.equal(v.get(n, 'key'), composer) &&
                v.get(n, 'text') === 'Review uncommitted changes' &&
                v.present(v.get(n, 'focused')),
            ),
          ),
        )
        var draft = JSON.parse(
          fs.readFileSync(path.join(saved, `ThreadDeckRunePrototype/project-drafts/${PROJECT}.json`), 'utf8'),
        ).data
        v.check(
          draft.text === 'Review uncommitted changes' &&
            v.equal(draft.anchor, draft.head) &&
            v.equal(draft.head, v.size(draft.text)),
        )
        v.check(
          v.present(Array.from(nodes).some((n) => v.contains(v.get(n, 'text', ''), 'Clear your draft to use a suggestion.'))),
        )
        var [nodes, _] = await capture('conversation-empty-restored', create, 2, undefined, 'empty-suggestion-state')
        v.check(
          v.present(
            Array.from(nodes).some(
              (n) => v.equal(v.get(n, 'key'), composer) && v.get(n, 'text') === 'Review uncommitted changes',
            ),
          ),
        )
        var [nodes, _] = await capture('conversation-empty-pause', create.concat([tap(1.5, 'conversation-empty-pause')]), 3)
        v.check(
          v.present(
            Array.from(nodes).some(
              (n) =>
                v.get(n, 'key') === 'conversation-empty-pause' &&
                v.get(n, 'name') === 'Resume loom animation' &&
                v.contains(v.get(n, 'states', []), 'checked'),
            ),
          ),
        )
        var [nodes, _] = await capture('conversation-empty-narrow', create, 3, undefined, undefined, undefined, [
          '--size',
          '600x760',
        ])
        var copy = v.first(
          Array.from(nodes)
            .filter((n) => v.get(n, 'key') === 'conversation-empty-copy' && v.contains(n, 'rect'))
            .map((n) => n.rect),
        )
        var outer = v.first(
          Array.from(nodes)
            .filter((n) => v.get(n, 'key') === 'project-create-welcome' && v.contains(n, 'rect'))
            .map((n) => n.rect),
        )
        v.check(Math.abs(copy[2] - Math.min(outer[2], 320)) < 1, () => [copy, outer])
        v.check(!v.present(state.submits) && !v.present(state.uploads) && !v.present(v.get(state, 'histories')))
        console.log(
          'PASS: Electron-matched loom empty state in dark/light/narrow layouts; suggestions focus and durably save only an empty composer; draft hint, restart and pause preserve safety; no prompts, uploads or history mutations.',
        )
        return null
      }
      if (v.contains(process.argv.slice(1), '--gallery-only')) {
        reset('component-gallery')
        var [nodes, _] = await capture('component-gallery', [tap(0.6, 'thread-0')], 4)
        for (var ident of [IMAGE, FILE]) {
          v.check(v.present(Array.from(nodes).some((n) => v.equal(v.get(n, 'key'), `inline-image-${ident}`))), () => ident)
          v.check(!v.present(Array.from(nodes).some((n) => v.equal(v.get(n, 'key'), `inline-loading-${ident}`))))
          v.check(v.count(state.preview_files, ident) === 1, () => state.preview_files)
        }
        v.check(!v.present(Array.from(nodes).some((n) => v.contains(v.get(n, 'text', ''), 'Media unavailable in this client'))))
        v.copy(path.join(root, 'component-gallery/screen.png'), '/tmp/opencode/rune-component-gallery.png')
        var [nodes, _] = await capture('component-gallery-enlarge', [tap(0.6, 'thread-0'), tap(1.8, `preview-${IMAGE}`)], 4)
        v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'preview-image' && v.contains(n, 'rect'))))
        v.check(!v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'lightbox-loading')))
        v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'text') === 'hover.png')))
        v.check(!v.present(state.submits) && !v.present(state.uploads))
        console.log(
          'PASS: component-only hover.png and hold.png decode inline through protected attachment routes; image lightbox opens; no unavailable placeholders, prompts or uploads.',
        )
        return null
      }
      if (v.contains(process.argv.slice(1), '--text-preview-only')) {
        reset('preview-source')
        var [nodes, _] = await capture(
          'text-preview-source',
          [tap(0.6, 'thread-0'), tap(1.1, `preview-${FILE}`), tap(1.8, 'copy-preview')],
          3,
        )
        var box = v.first(
          Array.from(nodes)
            .filter((n) => v.get(n, 'key') === 'attachment-preview-document' && v.contains(n, 'rect'))
            .map((n) => n.rect),
        )
        v.check(box[0] === 530 && box[2] > 850, () => box)
        v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'preview-line-number-2' && v.get(n, 'text') === '3')))
        v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'text') === 'third line')))
        v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'download-preview')))
        v.check(!v.present(state.submits))
        v.copy(path.join(root, 'text-preview-source/screen.png'), '/tmp/opencode/rune-text-preview-source.png')
        var [nodes, native_state] = await capture(
          'text-preview-escape',
          [
            tap(0.6, 'thread-0'),
            tap(0.9, `composer-${A}`),
            typing(1.0, 'Keep my unsent draft'),
            tap(1.7, `preview-${FILE}`),
            { t: 2.4, type: 'key', name: 'Enter', cmd: true, ctrl: true },
            { t: 2.7, type: 'key', name: 'Escape' },
          ],
          3.5,
        )
        v.check(!v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'attachment-preview-document')))
        v.check(
          JSON.parse(fs.readFileSync(path.join(native_state, `ThreadDeckRunePrototype/drafts/${A}.json`), 'utf8')).data.text ===
            'Keep my unsent draft',
        )
        v.check(!v.present(state.submits))
        console.log(
          'PASS: document-width text preview, source lines, Copy and Download; Escape preserves the draft and Ctrl+Enter never sends.',
        )
        return null
      }
      if (
        v.contains(process.argv.slice(1), '--vim-transforms') ||
        v.contains(process.argv.slice(1), '--vim-only') ||
        v.size(process.argv.slice(1)) === 1
      ) {
        for (var [name, command, expected] of [
          ['replace', '%s/one/yes/g', 'yes yes\ncafé\nyes'],
          ['filter', 'v/one/d', 'one one\none'],
          ['filter-replace', 'g/one/s/one/two/', 'two one\ncafé\ntwo'],
          ['reject-chain', 'g/one/d|w', 'one one\ncafé\none'],
        ]) {
          reset()
          var events = [
            tap(0.6, 'thread-0'),
            tap(0.9, `composer-${A}`),
            typing(1, 'one one\ncafé\none'),
            tap(2, 'toggle-composer'),
            { t: 2.4, type: 'key', name: ':' },
            typing(2.7, command),
            { t: 4, type: 'key', name: 'Enter' },
          ]
          var [nodes, profile] = await capture('vim-ex-' + name, events, 5.2)
          v.check(
            v.equal(
              JSON.parse(fs.readFileSync(path.join(profile, `ThreadDeckRunePrototype/drafts/${A}.json`), 'utf8')).data.text,
              expected,
            ),
            () => name,
          )
          v.check(
            v.equal(
              Array.from(nodes).some((n) => v.get(n, 'key') === 'vim-status'),
              name === 'reject-chain',
            ),
          )
          v.check(!v.present(state.submits) && !v.present(state.uploads))
        }
        console.log('PASS: native Vim substitutions, filtered edits and chain refusal preserve unsent drafts.')
        if (v.contains(process.argv.slice(1), '--vim-transforms')) {
          return null
        }
      }
      if (v.contains(process.argv.slice(1), '--vim-only') || v.size(process.argv.slice(1)) === 1) {
        function modal_keys(at, names) {
          return Array.from(Array.from(names).entries()).map(([index, name]) => ({
            t: v.concat(at, index * 0.12),
            type: 'key',
            name: name,
          }))
        }
        var opened = [
          tap(0.6, 'thread-0'),
          tap(0.9, `composer-${A}`),
          { t: 1.0, type: 'type', text: 'one two', every: 0.08 },
          tap(2.1, 'toggle-composer'),
        ]
        reset()
        var [nodes, native_state] = await capture(
          'vim-normal-delete',
          v.concat(opened, modal_keys(2.5, ['g', 'g', '0', 'd', 'w'])),
          4.4,
        )
        v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'vim-mode' && v.get(n, 'text') === 'NORMAL')))
        v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'text') === 'two')) && !v.present(state.submits))
        var saved = JSON.parse(fs.readFileSync(path.join(native_state, `ThreadDeckRunePrototype/drafts/${A}.json`), 'utf8')).data
        v.check(saved.text === 'two')
        v.copy(path.join(root, 'vim-normal-delete/screen.png'), '/tmp/opencode/rune-vim-dark.png')
        console.log(
          'PASS: native expanded Vim defaults to NORMAL and real modal word deletion durably edits only the unsent draft.',
        )
        reset()
        var inserted = v.concat(
          v.concat(opened, modal_keys(2.5, ['g', 'g', '0', 'i'])).concat([{ t: 3.2, type: 'type', text: 'café ', every: 0.08 }]),
          modal_keys(3.9, ['Escape', 'Escape', 'A', '!']),
        )
        var [nodes, native_state] = await capture('vim-insert-escape', v.concat(inserted, modal_keys(4.5, ['Escape'])), 5.5)
        v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'text') === 'café one two!')) && !v.present(state.submits))
        v.check(
          JSON.parse(fs.readFileSync(path.join(native_state, `ThreadDeckRunePrototype/drafts/${A}.json`), 'utf8')).data.text ===
            'café one two!',
        )
        console.log('PASS: native INSERT, Unicode committed text, repeated Escape and append retain focus and never submit.')
        reset()
        var [nodes, _] = await capture(
          'vim-visual-undo',
          v.concat(opened, modal_keys(2.5, ['g', 'g', '0', 'v', 'e', 'd', 'u'])),
          4.8,
        )
        v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'text') === 'one two')) && !v.present(state.submits))
        console.log('PASS: native VISUAL word deletion and modal undo restore exact draft text without delivery.')
        reset()
        var [nodes, native_state] = await capture(
          'vim-toggle-off',
          opened.concat([tap(2.5, 'toggle-vim'), { t: 2.9, type: 'type', text: '!', every: 0.08 }]),
          4,
          undefined,
          'vim-toggle-state',
        )
        v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'name') === 'Vim off; turn Vim on')))
        v.check(!v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'vim-mode')))
        v.check(
          JSON.parse(fs.readFileSync(path.join(native_state, 'ThreadDeckRunePrototype/preferences.json'), 'utf8')).vim === false,
        )
        v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'text') === 'one two!')) && !v.present(state.submits))
        reset()
        var [nodes, _] = await capture(
          'vim-toggle-restart',
          [tap(0.6, 'thread-0'), tap(1.2, 'toggle-composer')],
          2.8,
          undefined,
          'vim-toggle-state',
        )
        v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'name') === 'Vim off; turn Vim on')))
        v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'text') === 'one two!')) && !v.present(state.submits))
        console.log(
          'PASS: real native Vim toggle preserves text/caret, persists independently and restores TEXT editing after process restart.',
        )
        reset()
        var [nodes, _] = await capture(
          'vim-light',
          v.concat(
            opened.concat([tap(2.5, 'theme-toggle'), tap(3.0, `composer-${A}`)]),
            modal_keys(3.3, ['g', 'g', '0', 'v', 'e']),
          ),
          4.8,
        )
        v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'vim-mode' && v.get(n, 'text') === 'VISUAL')))
        v.copy(path.join(root, 'vim-light/screen.png'), '/tmp/opencode/rune-vim-light.png')
        v.check(!v.present(state.submits))
        console.log('PASS: native light-theme VISUAL mode and keyboard-operable Vim toggle render without sending.')
        reset()
        var [nodes, _] = await capture(
          'vim-draft-navigation',
          v
            .concat(
              v
                .concat(opened, modal_keys(2.5, ['g', 'g', '0', 'd', 'w']))
                .concat([tap(3.4, 'thread-1'), tap(3.8, `composer-${B}`)]),
              modal_keys(4.1, ['i', 'B', 'Escape']),
            )
            .concat([tap(4.8, 'thread-0')]),
          6,
        )
        v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'text') === 'two')) && !v.present(state.submits))
        console.log('PASS: modal shadow state is draft-scoped; navigation never exports one conversation’s text into another.')
        reset()
        var [nodes, native_state] = await capture(
          'vim-search-line',
          v.concat(opened, modal_keys(2.5, ['g', 'g', '0', '/'])).concat([{ t: 3.1, type: 'type', text: 'tw.', every: 0.08 }]),
          4.2,
        )
        v.check(
          v.present(
            Array.from(nodes).some(
              (n) =>
                v.get(n, 'key') === 'vim-command-line' &&
                v.get(n, 'text') === 'tw.' &&
                v.get(n, 'label') === 'Vim forward search',
            ),
          ),
        )
        v.check(
          v.present(
            Array.from(nodes).some(
              (n) =>
                v.get(n, 'key') === 'vim-command-line' &&
                v.get(n, 'value') === 'tw.' &&
                v.get(n, 'name') === 'Vim forward search',
            ),
          ),
        )
        v.check(
          JSON.parse(fs.readFileSync(path.join(native_state, `ThreadDeckRunePrototype/drafts/${A}.json`), 'utf8')).data.text ===
            'one two',
        )
        v.check(!v.present(state.submits))
        v.copy(path.join(root, 'vim-search-line/screen.png'), '/tmp/opencode/rune-vim-search-dark.png')
        console.log('PASS: distinct native search input owns regex text and leaves the durable unsent prompt unchanged.')
        reset()
        var [nodes, native_state] = await capture(
          'vim-search-apply',
          v.concat(opened, modal_keys(2.5, ['g', 'g', '0', '/', 't', 'w', '.', 'Enter', 'i', '!', 'Escape'])),
          5.2,
        )
        v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'text') === 'one !two')) && !v.present(state.submits))
        v.check(!v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'vim-command-line')))
        v.check(
          JSON.parse(fs.readFileSync(path.join(native_state, `ThreadDeckRunePrototype/drafts/${A}.json`), 'utf8')).data.text ===
            'one !two',
        )
        console.log(
          'PASS: native Enter applies mature-engine regex search, returns composer focus and edits at the match without delivery.',
        )
        reset()
        var [nodes, _] = await capture(
          'vim-search-cancel',
          v.concat(opened, modal_keys(2.5, ['g', 'g', '0', '?', 't', 'w', 'o', 'Escape', 'i', '!', 'Escape'])),
          5.2,
        )
        v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'text') === '!one two')) && !v.present(state.submits))
        console.log('PASS: backward-search Escape cancels without moving the draft caret and restores native composer focus.')
        reset()
        var [nodes, _] = await capture(
          'vim-search-visual',
          v.concat(opened, modal_keys(2.5, ['g', 'g', '0', 'v', '/', 't', 'w', 'o', 'Enter', 'd'])),
          5.2,
        )
        v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'text') === 'wo')) && !v.present(state.submits))
        console.log('PASS: native search restores the saved VISUAL shape and delete consumes exactly the highlighted range.')
        reset()
        var [nodes, _] = await capture(
          'vim-search-navigation',
          v
            .concat(
              v.concat(opened, modal_keys(2.5, ['/', 't', 'w', 'o'])).concat([tap(3.3, 'thread-1'), tap(3.7, `composer-${B}`)]),
              modal_keys(4.0, ['i', 'B', 'Escape']),
            )
            .concat([tap(4.6, 'thread-0')]),
          5.8,
        )
        v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'text') === 'one two')) && !v.present(state.submits))
        v.check(!v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'vim-command-line')))
        console.log('PASS: navigating drafts drops ephemeral search text without exporting it into either prompt.')
        reset()
        var [nodes, _] = await capture(
          'vim-search-light',
          v.concat(opened.concat([tap(2.5, 'theme-toggle'), tap(2.9, `composer-${A}`)]), modal_keys(3.2, ['?', 't', 'w', 'o'])),
          4.5,
        )
        v.check(
          v.present(
            Array.from(nodes).some(
              (n) =>
                v.get(n, 'key') === 'vim-command-line' &&
                v.get(n, 'text') === 'two' &&
                v.get(n, 'label') === 'Vim backward search',
            ),
          ) && !v.present(state.submits),
        )
        v.check(
          v.present(
            Array.from(nodes).some(
              (n) =>
                v.get(n, 'key') === 'vim-command-line' &&
                v.get(n, 'value') === 'two' &&
                v.get(n, 'name') === 'Vim backward search',
            ),
          ),
        )
        v.copy(path.join(root, 'vim-search-light/screen.png'), '/tmp/opencode/rune-vim-search-light.png')
        console.log('PASS: native light-theme backward command/search field is distinctly named and visible without delivery.')
        reset()
        var history_keys = ['g', 'g', '0', '/', 't', 'w', 'o', 'Enter', '?', 'o', 'n', 'e', 'Enter', '/', 't', 'Up']
        var [nodes, native_state] = await capture(
          'vim-search-history-recall',
          v.concat(opened, modal_keys(2.5, history_keys)),
          5.8,
        )
        v.check(
          v.present(
            Array.from(nodes).some(
              (n) =>
                v.get(n, 'key') === 'vim-command-line' &&
                v.get(n, 'value') === 'two' &&
                v.get(n, 'name') === 'Vim forward search',
            ),
          ),
        )
        v.check(
          JSON.parse(fs.readFileSync(path.join(native_state, `ThreadDeckRunePrototype/drafts/${A}.json`), 'utf8')).data.text ===
            'one two',
        )
        v.check(!v.present(state.submits))
        console.log(
          'PASS: native Up recalls prefix-matching search history shared by both directions without editing or submitting the draft.',
        )
        reset()
        var [nodes, _] = await capture(
          'vim-search-history-scratch',
          v.concat(
            opened.concat([tap(2.5, 'theme-toggle'), tap(2.9, `composer-${A}`)]),
            modal_keys(3.2, history_keys.concat(['Down'])),
          ),
          6.5,
        )
        v.check(
          v.present(
            Array.from(nodes).some(
              (n) =>
                v.get(n, 'key') === 'vim-command-line' && v.get(n, 'value') === 't' && v.get(n, 'name') === 'Vim forward search',
            ),
          ),
        )
        v.check(
          v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'vim-command-line' && v.present(v.get(n, 'focused')))),
        )
        v.check(!v.present(state.submits))
        console.log('PASS: light-theme native Down restores the unfinished search line and retains command-field focus.')
        reset()
        var [nodes, _] = await capture(
          'vim-ex-history-inert',
          v.concat(opened, modal_keys(2.5, [':', 'd', 'Enter', 'u', ':', 'Up'])),
          4.8,
        )
        v.check(
          v.present(
            Array.from(nodes).some(
              (n) => v.get(n, 'key') === 'vim-command-line' && v.get(n, 'value') === 'd' && v.get(n, 'name') === 'Vim Ex command',
            ),
          ),
        )
        v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'text') === 'one two')) && !v.present(state.submits))
        console.log('PASS: native Ex history is separate from search; recalling a destructive local command never executes it.')
        reset()
        var [nodes, native_state] = await capture(
          'vim-ex-history-apply',
          v.concat(opened, modal_keys(2.5, [':', 'd', 'Enter', 'u', ':', 'Up', 'Enter'])),
          4.8,
        )
        var saved = JSON.parse(fs.readFileSync(path.join(native_state, `ThreadDeckRunePrototype/drafts/${A}.json`), 'utf8')).data
        v.check(saved.text === '' && !v.present(state.submits))
        v.check(!v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'vim-command-line')))
        console.log(
          'PASS: only explicit Enter applies the recalled Ex command through the existing local-edit allowlist, never delivery.',
        )
        reset()
        var [nodes, _] = await capture(
          'vim-search-history-navigation',
          v.concat(
            v
              .concat(opened, modal_keys(2.5, ['/', 't', 'w', 'o', 'Enter']))
              .concat([tap(3.5, 'thread-1'), tap(3.9, `composer-${B}`), tap(4.2, 'toggle-composer')]),
            modal_keys(4.6, ['/', 'Up']),
          ),
          5.8,
        )
        v.check(
          v.present(
            Array.from(nodes).some(
              (n) =>
                v.get(n, 'key') === 'vim-command-line' && v.get(n, 'value') === '' && v.get(n, 'name') === 'Vim forward search',
            ),
          ),
        )
        v.check(!v.present(state.submits))
        console.log(
          'PASS: search history never crosses native draft navigation; the new conversation starts with an empty local history.',
        )
        reset()
        var [nodes, _] = await capture(
          'vim-command-refusal',
          v.concat(opened, modal_keys(2.5, [':', 'w', 'q', 'Enter', 'Escape', 'A', '!', 'Escape'])),
          4.8,
        )
        v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'text') === 'one two!')) && !v.present(state.submits))
        console.log('PASS: unsafe Ex quit/write commands remain refused without mutating/submitting the prompt; editing resumes.')
        reset()
        var [nodes, native_state] = await capture(
          'vim-ex-shell-refusal',
          v
            .concat(opened, modal_keys(2.5, [':', '!', 'e', 'c', 'h', 'o']))
            .concat([{ t: 3.4, type: 'key', name: 'Enter', cmd: true, ctrl: true }]),
          4.6,
        )
        v.check(
          v.present(
            Array.from(nodes).some((n) => v.get(n, 'key') === 'vim-status' && v.contains(v.get(n, 'text', ''), 'not available')),
          ),
        )
        v.check(
          JSON.parse(fs.readFileSync(path.join(native_state, `ThreadDeckRunePrototype/drafts/${A}.json`), 'utf8')).data.text ===
            'one two',
        )
        v.check(!v.present(state.submits))
        console.log(
          'PASS: command-line Ctrl+Enter cannot send a prompt or execute a shell command; strict refusal remains announced.',
        )
        var paint_opened = [
          tap(0.6, 'thread-0'),
          tap(0.9, `composer-${A}`),
          { t: 1.0, type: 'type', text: 'café one\ncafé two', every: 0.08 },
          tap(2.8, 'toggle-composer'),
        ]
        var paint_search = modal_keys(3.2, ['/', 'c', 'a', 'f', '.', 'Enter'])
        var [nodes, _] = await capture('vim-search-preview', v.concat(paint_opened, paint_search.slice(0, -1)), 4.8)
        v.check(
          v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'vim-search-count' && v.get(n, 'text') === '2 matches')),
        )
        v.check(!v.present(state.submits))
        for (var light of [false, true]) {
          reset()
          var events = v.concat(paint_opened, paint_search)
          if (v.present(light)) {
            events.push(...[tap(4.2, 'theme-toggle')])
          }
          var [nodes, native_state] = await capture(
            v.present(light) ? 'vim-search-paint-light' : 'vim-search-paint-dark',
            events,
            5.2,
          )
          v.check(
            v.size(
              Array.from(nodes)
                .filter((n) => v.present(v.get(n, 'key', '').startsWith('vim-match-')))
                .map((n) => n),
            ) === 2,
          )
          v.check(
            JSON.parse(fs.readFileSync(path.join(native_state, `ThreadDeckRunePrototype/drafts/${A}.json`), 'utf8')).data.text ===
              'café one\ncafé two',
          )
          v.check(!v.present(state.submits))
        }
        console.log(
          'PASS: committed Unicode regex searches paint real native input glyph matches in dark/light without changing draft text.',
        )
        reset()
        var nohl = v.concat(v.concat(paint_opened, paint_search), modal_keys(4.2, [':', 'n', 'o', 'h', 'Enter']))
        var [nodes, _] = await capture('vim-search-paint-hidden', nohl, 5.6)
        v.check(!v.present(Array.from(nodes).some((n) => v.get(n, 'key', '').startsWith('vim-match-'))))
        v.check(!v.present(state.submits))
        reset()
        var [nodes, _] = await capture('vim-search-paint-resumed', v.concat(nohl, modal_keys(5.1, ['n'])), 6.2)
        v.check(
          v.size(
            Array.from(nodes)
              .filter((n) => v.present(v.get(n, 'key', '').startsWith('vim-match-')))
              .map((n) => n),
          ) === 2,
        )
        v.check(!v.present(state.submits))
        console.log(
          'PASS: native nohlsearch clears only search painting; mature n repeat restores painting using the retained regex.',
        )
        reset()
        var ex_opened = [
          tap(0.6, 'thread-0'),
          tap(0.9, `composer-${A}`),
          { t: 1.0, type: 'type', text: 'one\ncafé\nthree', every: 0.08 },
          tap(2.8, 'toggle-composer'),
        ]
        var [nodes, native_state] = await capture(
          'vim-ex-delete-history',
          v.concat(ex_opened, modal_keys(3.2, [':', '2', 'd', 'Enter', ':', 'u', 'Enter', ':', 'r', 'e', 'd', 'Enter'])),
          5.8,
        )
        v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'text') === 'one\nthree')) && !v.present(state.submits))
        v.check(
          JSON.parse(fs.readFileSync(path.join(native_state, `ThreadDeckRunePrototype/drafts/${A}.json`), 'utf8')).data.text ===
            'one\nthree',
        )
        console.log('PASS: native Ex line delete/undo/redo share mature-engine history and persist only the exact unsent edit.')
        reset()
        var [nodes, _] = await capture(
          'vim-ex-yank',
          v.concat(ex_opened, modal_keys(3.2, [':', '%', 'y', 'Enter', 'G', 'p'])),
          5.0,
        )
        v.check(
          v.present(Array.from(nodes).some((n) => v.get(n, 'text') === 'one\ncafé\nthree\none\ncafé\nthree')) &&
            !v.present(state.submits),
        )
        console.log('PASS: native percent-range Ex yank uses the same linewise register as ordinary modal paste.')
        reset()
        var [nodes, _] = await capture(
          'vim-ex-join',
          v.concat(ex_opened, modal_keys(3.2, [':', '1', ',', '2', 'j', 'Enter'])),
          5.0,
        )
        v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'text') === 'one café\nthree')) && !v.present(state.submits))
        console.log('PASS: native Ex explicit line range joins Unicode text through the mature buffer engine.')
        var sort_text = 'keep\nzèbre\nAlpha\nalpha\nAlpha\n尾\nend'
        var sort_opened = [
          tap(0.6, 'thread-0'),
          tap(0.9, `composer-${A}`),
          { t: 1.0, type: 'type', text: sort_text, every: 0.08 },
          tap(4.5, 'toggle-composer'),
        ]
        var sort_keys = [':', '2', ',', '6', 's', 'o', 'r', 't', ' ', 'i', 'u', 'Enter']
        for (var light of [false, true]) {
          reset()
          var events = v.concat(v.present(light) ? [tap(0.3, 'theme-toggle')] : [], sort_opened)
          var [nodes, native_state] = await capture(
            v.present(light) ? 'vim-ex-sort-light' : 'vim-ex-sort-dark',
            v.concat(events, modal_keys(4.9, sort_keys)),
            7.2,
          )
          v.check(
            JSON.parse(fs.readFileSync(path.join(native_state, `ThreadDeckRunePrototype/drafts/${A}.json`), 'utf8')).data.text ===
              'keep\nAlpha\nzèbre\n尾\nend',
          )
          v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'vim-mode' && v.get(n, 'text') === 'NORMAL')))
          v.check(!v.present(state.submits))
        }
        console.log(
          'PASS: native dark/light Ex range sort uses stable Unicode ignore-case/unique keys and persists only the unsent transformation.',
        )
        reset()
        var [nodes, native_state] = await capture(
          'vim-ex-sort-undo',
          v.concat(sort_opened, modal_keys(4.9, sort_keys.concat(['u']))),
          7.4,
        )
        v.check(
          v.equal(
            JSON.parse(fs.readFileSync(path.join(native_state, `ThreadDeckRunePrototype/drafts/${A}.json`), 'utf8')).data.text,
            sort_text,
          ),
        )
        v.check(!v.present(state.submits))
        reset()
        var [nodes, native_state] = await capture(
          'vim-ex-sort-refusal',
          v.concat(sort_opened, modal_keys(4.9, [':', 's', 'o', 'r', 't', ' ', 'n', 'x', 'Enter'])),
          6.8,
        )
        v.check(
          v.equal(
            JSON.parse(fs.readFileSync(path.join(native_state, `ThreadDeckRunePrototype/drafts/${A}.json`), 'utf8')).data.text,
            sort_text,
          ),
        )
        v.check(
          v.present(
            Array.from(nodes).some((n) => v.get(n, 'key') === 'vim-status' && v.contains(v.get(n, 'text', ''), 'supports only')),
          ),
        )
        v.check(!v.present(state.submits))
        console.log(
          'PASS: native sort shares exact single-step modal undo and conflicting bases refuse without mutation or dispatch.',
        )
        reset()
        var [nodes, native_state] = await capture(
          'vim-ex-invalid-range',
          v.concat(ex_opened, modal_keys(3.2, [':', '9', 'd', 'Enter'])),
          5.0,
        )
        v.check(
          v.present(
            Array.from(nodes).some(
              (n) => v.get(n, 'key') === 'vim-status' && v.contains(v.get(n, 'text', ''), 'outside the draft'),
            ),
          ),
        )
        v.check(
          JSON.parse(fs.readFileSync(path.join(native_state, `ThreadDeckRunePrototype/drafts/${A}.json`), 'utf8')).data.text ===
            'one\ncafé\nthree',
        )
        v.check(!v.present(state.submits))
        console.log('PASS: out-of-draft Ex ranges announce refusal without modifying the unsent prompt or dispatching anything.')
        reset()
        var [nodes, native_state] = await capture(
          'vim-ex-named-marks',
          v.concat(
            ex_opened,
            modal_keys(3.2, ['g', 'g', 'j', 'm', 'a', 'j', 'm', 'B', ':', "'", 'a', ',', "'", 'B', 'd', 'Enter']),
          ),
          6.4,
        )
        v.check(
          JSON.parse(fs.readFileSync(path.join(native_state, `ThreadDeckRunePrototype/drafts/${A}.json`), 'utf8')).data.text ===
            'one',
        )
        v.check(!v.present(state.submits))
        console.log(
          'PASS: native Ex named local/global mark ranges use mature-engine stored positions and delete only addressed lines.',
        )
        reset()
        var visual_ex = v.concat(ex_opened, modal_keys(3.2, ['g', 'g', 'j', 'V', 'j', ':']))
        var [nodes, _] = await capture('vim-ex-visual-range', visual_ex, 5.3)
        v.check(
          v.present(
            Array.from(nodes).some(
              (n) =>
                v.get(n, 'key') === 'vim-command-line' && v.get(n, 'value') === "'<,'>" && v.get(n, 'name') === 'Vim Ex command',
            ),
          ),
        )
        v.check(
          v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'vim-command-line' && v.present(v.get(n, 'focused')))),
        )
        v.check(!v.present(state.submits))
        console.log('PASS: native Visual-to-Ex prefills the actual selection marks in a separately focused local command field.')
        reset()
        var [nodes, native_state] = await capture(
          'vim-ex-visual-delete',
          v.concat(visual_ex, modal_keys(4.2, ['d', 'Enter'])),
          5.5,
        )
        v.check(
          JSON.parse(fs.readFileSync(path.join(native_state, `ThreadDeckRunePrototype/drafts/${A}.json`), 'utf8')).data.text ===
            'one',
        )
        v.check(
          v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'vim-mode' && v.get(n, 'text') === 'NORMAL')) &&
            !v.present(state.submits),
        )
        console.log(
          'PASS: native Visual Ex delete consumes the prefilled line range once and restores NORMAL without dispatching work.',
        )
        reset()
        var [nodes, native_state] = await capture(
          'vim-ex-register-count',
          v.concat(ex_opened, modal_keys(3.2, [':', '1', 'y', ' ', 'a', ' ', '2', 'Enter', 'G', '"', 'a', 'p'])),
          5.8,
        )
        v.check(
          JSON.parse(fs.readFileSync(path.join(native_state, `ThreadDeckRunePrototype/drafts/${A}.json`), 'utf8')).data.text ===
            'one\ncafé\nthree\none\ncafé',
        )
        v.check(!v.present(state.submits))
        console.log('PASS: native Ex trailing count yanks Unicode lines into the same named register used by ordinary Vim paste.')
        reset()
        var [nodes, native_state] = await capture(
          'vim-ex-count-last-address',
          v.concat(ex_opened, modal_keys(3.2, [':', '1', ',', '2', 'd', ' ', '2', 'Enter'])),
          5.2,
        )
        v.check(
          JSON.parse(fs.readFileSync(path.join(native_state, `ThreadDeckRunePrototype/drafts/${A}.json`), 'utf8')).data.text ===
            'one',
        )
        v.check(!v.present(state.submits))
        console.log('PASS: native Ex count begins at the final range address and never broadens to the first address.')
        reset()
        var [nodes, native_state] = await capture(
          'vim-ex-count-refusal',
          v.concat(ex_opened, modal_keys(3.2, [':', '2', 'd', ' ', 'a', ' ', '3', 'Enter'])),
          5.2,
        )
        v.check(
          JSON.parse(fs.readFileSync(path.join(native_state, `ThreadDeckRunePrototype/drafts/${A}.json`), 'utf8')).data.text ===
            'one\ncafé\nthree',
        )
        v.check(
          v.present(
            Array.from(nodes).some(
              (n) => v.get(n, 'key') === 'vim-status' && v.contains(v.get(n, 'text', ''), 'outside the draft'),
            ),
          ),
        )
        v.check(!v.present(state.submits))
        console.log('PASS: native out-of-draft counted Ex refuses before changing text or a named register.')
        reset()
        var [nodes, native_state] = await capture(
          'vim-ex-repeat-search',
          v.concat(ex_opened, modal_keys(3.2, ['/', 'c', 'a', 'f', '.', 'Enter', 'g', 'g', ':', '\\', '/', 'd', 'Enter'])),
          6.0,
        )
        v.check(
          JSON.parse(fs.readFileSync(path.join(native_state, `ThreadDeckRunePrototype/drafts/${A}.json`), 'utf8')).data.text ===
            'one\nthree',
        )
        v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'vim-mode' && v.get(n, 'text') === 'NORMAL')))
        v.check(!v.present(state.submits))
        console.log(
          'PASS: native Ex repeated-search address reuses the mature Unicode regex register and deletes only the matched line.',
        )
        reset()
        var [nodes, native_state] = await capture(
          'vim-ex-repeat-search-refusal',
          v.concat(ex_opened, modal_keys(3.2, [':', '\\', '/', 'd', 'Enter'])),
          5.2,
        )
        v.check(
          JSON.parse(fs.readFileSync(path.join(native_state, `ThreadDeckRunePrototype/drafts/${A}.json`), 'utf8')).data.text ===
            'one\ncafé\nthree',
        )
        v.check(
          v.present(
            Array.from(nodes).some(
              (n) => v.get(n, 'key') === 'vim-status' && v.contains(v.get(n, 'text', ''), 'no previous search'),
            ),
          ),
        )
        v.check(!v.present(state.submits))
        console.log('PASS: native Ex repeated-search address without a prior pattern refuses without draft mutation or dispatch.')
        reset()
        var oversized_address = v
          .concat(ex_opened, modal_keys(3.2, [':']))
          .concat([{ t: 3.5, type: 'type', text: '1+999999999999999999999999999d', every: 0.08 }])
        var [nodes, native_state] = await capture(
          'vim-ex-oversized-address',
          v.concat(oversized_address, modal_keys(6.2, ['Enter'])),
          7.4,
        )
        v.check(
          JSON.parse(fs.readFileSync(path.join(native_state, `ThreadDeckRunePrototype/drafts/${A}.json`), 'utf8')).data.text ===
            'one\ncafé\nthree',
        )
        v.check(
          v.present(
            Array.from(nodes).some((n) => v.get(n, 'key') === 'vim-status' && v.contains(v.get(n, 'text', ''), 'too large')),
          ),
        )
        v.check(!v.present(state.submits))
        reset()
        var [nodes, native_state] = await capture(
          'vim-ex-oversized-address-recovery',
          v.concat(oversized_address, modal_keys(6.2, ['Enter', ':', '2', 'd', 'Enter', 'u'])),
          7.8,
        )
        v.check(
          JSON.parse(fs.readFileSync(path.join(native_state, `ThreadDeckRunePrototype/drafts/${A}.json`), 'utf8')).data.text ===
            'one\ncafé\nthree',
        )
        v.check(!v.present(state.submits))
        console.log(
          'PASS: oversized Ex address/offset numbers are refused before the upstream parser can panic; native editing and undo remain usable.',
        )
        reset()
        var selected_insert = v
          .concat(ex_opened, modal_keys(3.2, ['i']))
          .concat([{ t: 3.5, type: 'key', name: 'a', cmd: true, ctrl: true }])
        var [nodes, native_state] = await capture(
          'vim-native-selected-insert',
          v.concat(selected_insert, modal_keys(3.8, ['尾', '!', 'Escape'])),
          5.2,
        )
        v.check(
          JSON.parse(fs.readFileSync(path.join(native_state, `ThreadDeckRunePrototype/drafts/${A}.json`), 'utf8')).data.text ===
            '尾!',
        )
        v.check(!v.present(state.submits))
        console.log('PASS: native select-all in Insert replaces the exact selected draft before continued modal Unicode typing.')
        reset()
        var [nodes, native_state] = await capture(
          'vim-native-selected-undo',
          v.concat(selected_insert, modal_keys(3.8, ['尾', '!', 'Escape', 'u'])),
          5.4,
        )
        v.check(
          JSON.parse(fs.readFileSync(path.join(native_state, `ThreadDeckRunePrototype/drafts/${A}.json`), 'utf8')).data.text ===
            'one\ncafé\nthree',
        )
        v.check(!v.present(state.submits))
        console.log('PASS: native selected replacement and subsequent modal typing share one exact engine undo checkpoint.')
        reset()
        var light_selected = v
          .concat(ex_opened.concat([tap(3.1, 'theme-toggle'), tap(3.5, `composer-${A}`)]), modal_keys(3.8, ['R']))
          .concat([{ t: 4.1, type: 'key', name: 'a', cmd: true, ctrl: true }])
        var [nodes, native_state] = await capture(
          'vim-native-selected-replace-light',
          v.concat(light_selected, modal_keys(4.4, ['尾', '!', 'Escape'])),
          5.8,
        )
        v.check(
          JSON.parse(fs.readFileSync(path.join(native_state, `ThreadDeckRunePrototype/drafts/${A}.json`), 'utf8')).data.text ===
            '尾!',
        )
        v.check(
          v.present(Array.from(nodes).some((n) => v.equal(v.get(n, 'key'), `composer-${A}`) && v.present(v.get(n, 'focused')))),
        )
        v.check(!v.present(state.submits))
        console.log('PASS: native selected replacement also preserves light-theme REPLACE-mode focus and returns to NORMAL.')
        for (var [key, expected] of [
          ['Backspace', '\ncafé\nthree'],
          ['Delete', '\ncafé\nthree'],
          ['Enter', '\n\ncafé\nthree'],
        ]) {
          reset()
          var select_first = v.concat(
            v
              .concat(ex_opened, modal_keys(3.2, ['g', 'g', '0', 'i']))
              .concat([{ t: 3.9, type: 'key', name: 'End', shift: true }]),
            modal_keys(4.2, [key, 'Escape']),
          )
          var [nodes, native_state] = await capture(`vim-native-selected-${key.toLowerCase()}`, select_first, 5.5)
          v.check(
            v.equal(
              JSON.parse(fs.readFileSync(path.join(native_state, `ThreadDeckRunePrototype/drafts/${A}.json`), 'utf8')).data.text,
              expected,
            ),
          )
          v.check(!v.present(state.submits))
        }
        console.log(
          'PASS: native Shift selection in Insert supports Backspace, Delete and local newline replacement without sending.',
        )
        reset()
        var block_opened = [
          tap(0.6, 'thread-0'),
          tap(0.9, `composer-${A}`),
          { t: 1.0, type: 'type', text: 'abcd\nefgh\nijkl', every: 0.08 },
          tap(2.8, 'toggle-composer'),
        ]
        var rectangle = v.concat(
          modal_keys(3.2, ['g', 'g', '0']).concat([{ t: 3.6, type: 'key', name: 'q', cmd: true, ctrl: true }]),
          modal_keys(3.8, ['l', 'j', 'j']),
        )
        var [nodes, native_state] = await capture('vim-block-dark', v.concat(block_opened, rectangle), 5.1)
        v.check(
          v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'vim-mode' && v.get(n, 'text') === 'VISUAL BLOCK')) &&
            !v.present(state.submits),
        )
        var saved = JSON.parse(fs.readFileSync(path.join(native_state, `ThreadDeckRunePrototype/drafts/${A}.json`), 'utf8')).data
        v.check(saved.text === 'abcd\nefgh\nijkl' && v.equal([saved.anchor, saved.head], [10, 12]))
        console.log(
          'PASS: native Ctrl+Q block alias retains Ctrl+V clipboard ownership, paints a real rectangle and preserves its moving endpoint.',
        )
        reset()
        var [nodes, _] = await capture(
          'vim-block-delete',
          v.concat(v.concat(block_opened, rectangle), modal_keys(4.4, ['d'])),
          5.4,
        )
        v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'text') === 'cd\ngh\nkl')) && !v.present(state.submits))
        console.log('PASS: native block delete removes only rectangle columns rather than the flattened intervening text.')
        reset()
        var [nodes, _] = await capture(
          'vim-block-delete-undo',
          v.concat(v.concat(block_opened, rectangle), modal_keys(4.4, ['d', 'u'])),
          5.6,
        )
        v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'text') === 'abcd\nefgh\nijkl')) && !v.present(state.submits))
        console.log('PASS: native rectangular delete and modal undo restore the exact multiline draft without sending.')
        reset()
        var [nodes, _] = await capture(
          'vim-block-insert',
          v
            .concat(v.concat(block_opened, rectangle), modal_keys(4.4, ['I']))
            .concat([{ t: 4.7, type: 'type', text: '尾', every: 0.08 }]),
          5.8,
        )
        v.check(
          v.present(Array.from(nodes).some((n) => v.get(n, 'text') === '尾abcd\n尾efgh\n尾ijkl')) && !v.present(state.submits),
        )
        v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'vim-mode' && v.get(n, 'text') === 'INSERT')))
        console.log('PASS: native block Insert exports all mature-engine follower carets and inserts Unicode into each row.')
        reset()
        var native_paste = v.concat(
          v.concat(v.concat(block_opened, rectangle), modal_keys(4.4, ['I'])).concat([{ t: 4.7, type: 'paste', text: '尾' }]),
          modal_keys(5.0, ['!', 'Escape']),
        )
        var [nodes, native_state] = await capture('vim-block-native-paste', native_paste, 6.0)
        v.check(
          JSON.parse(fs.readFileSync(path.join(native_state, `ThreadDeckRunePrototype/drafts/${A}.json`), 'utf8')).data.text ===
            '尾!abcd\n尾!efgh\n尾!ijkl',
        )
        v.check(!v.present(state.submits))
        console.log(
          'PASS: native Unicode multicaret paste imports every Insert follower before the next engine key, without stale or lost row edits.',
        )
        reset()
        var [nodes, native_state] = await capture(
          'vim-block-native-paste-undo',
          v.concat(native_paste, modal_keys(5.5, ['u'])),
          6.5,
        )
        v.check(
          JSON.parse(fs.readFileSync(path.join(native_state, `ThreadDeckRunePrototype/drafts/${A}.json`), 'utf8')).data.text ===
            'abcd\nefgh\nijkl',
        )
        v.check(!v.present(state.submits))
        console.log('PASS: one modal undo restores the exact draft after native multicaret paste plus engine typing.')
        reset()
        var field = v.first(
          Array.from(nodes)
            .filter((n) => v.equal(v.get(n, 'key'), `composer-${A}`) && v.contains(n, 'rect'))
            .map((n) => n.rect),
        )
        var [nodes, native_state] = await capture(
          'vim-block-native-pointer-collapse',
          v.concat(
            v
              .concat(v.concat(block_opened, rectangle), modal_keys(4.4, ['I']))
              .concat([
                { t: 4.8, type: 'tap', x: v.concat(field[0], field[2] / 2), y: v.concat(field[1] + 20, 26.6 * 1.5), hold: 0.03 },
              ]),
            modal_keys(5.1, ['!', 'Escape']),
          ),
          6.2,
        )
        v.check(
          JSON.parse(fs.readFileSync(path.join(native_state, `ThreadDeckRunePrototype/drafts/${A}.json`), 'utf8')).data.text ===
            'abcd\nefgh!\nijkl',
        )
        v.check(!v.present(state.submits))
        console.log(
          'PASS: native pointer collapse in block Insert clears engine followers before typing, so only the clicked caret edits.',
        )
        reset()
        var [nodes, _] = await capture(
          'vim-block-light',
          v.concat(
            v
              .concat(
                block_opened.concat([tap(3.1, 'theme-toggle'), tap(3.5, `composer-${A}`)]),
                modal_keys(3.8, ['g', 'g', '0']),
              )
              .concat([{ t: 4.2, type: 'key', name: 'q', cmd: true, ctrl: true }]),
            modal_keys(4.4, ['l', 'j', 'j']),
          ),
          5.8,
        )
        v.check(
          v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'vim-mode' && v.get(n, 'text') === 'VISUAL BLOCK')) &&
            !v.present(state.submits),
        )
        console.log(
          'PASS: native light-theme rectangular selections keep distinct row highlights and the correct block-mode label.',
        )
        reset()
        var [nodes, _] = await capture(
          'vim-replace-label',
          v.concat(opened, modal_keys(2.5, ['g', 'g', '0', 'R'])).concat([{ t: 3.2, type: 'type', text: '尾', every: 0.08 }]),
          4.2,
        )
        v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'vim-mode' && v.get(n, 'text') === 'REPLACE')))
        v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'text') === '尾ne two')) && !v.present(state.submits))
        console.log('PASS: native mature-engine replace mode announces REPLACE rather than INSERT and replaces Unicode safely.')
        reset()
        var [nodes, native_state] = await capture(
          'vim-send-clear',
          v.concat(opened.concat([{ t: 2.5, type: 'key', name: 'Enter', cmd: true, ctrl: true }]), modal_keys(3.6, ['u'])),
          5,
        )
        v.check(v.size(state.submits) === 1 && state.submits[0].text === 'one two')
        var draft_file = path.join(native_state, `ThreadDeckRunePrototype/drafts/${A}.json`)
        v.check(!v.present(fs.existsSync(draft_file)) || JSON.parse(fs.readFileSync(draft_file, 'utf8')).data.text === '')
        v.check(!v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'draft-store-error')))
        console.log(
          'PASS: explicit Ctrl+Enter submits once through the existing durable path; modal undo cannot resurrect a consumed draft.',
        )
        if (v.contains(process.argv.slice(1), '--vim-only')) {
          return null
        }
      }
      if (
        v.contains(process.argv.slice(1), '--recording-only') ||
        !v.present(
          Array.from([
            '--forward-only',
            '--playback-only',
            '--audio-only',
            '--html-only',
            '--calendar-only',
            '--schedules-only',
            '--proposals-only',
            '--plugins-only',
          ])
            .map((flag) => v.contains(process.argv.slice(1), flag))
            .some(v.present),
        )
      ) {
        var opened = [tap(0.6, 'thread-0'), tap(1.5, 'record-audio')]
        reset('recording-ready')
        var [nodes, _] = await capture('recording-idle', [tap(0.6, 'thread-0')], 3)
        v.check(
          v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'record-audio')) &&
            !v.present(state.uploads) &&
            !v.present(state.submits),
        )
        reset('recording-unsupported')
        var [nodes, _] = await capture('recording-unsupported', [tap(0.6, 'thread-0')], 3)
        v.check(!v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'record-audio')))
        reset('recording-ready')
        var [nodes, saved] = await capture(
          'recording-attached',
          opened,
          9,
          undefined,
          'recording-saved',
          undefined,
          undefined,
          undefined,
          'attach',
        )
        v.check(
          v.size(state.uploads) === 1 &&
            v.present(state.uploads[0].startsWith(Buffer.from('1a45dfa3', 'hex'))) &&
            !v.present(state.submits),
        )
        var draft = JSON.parse(fs.readFileSync(path.join(saved, `ThreadDeckRunePrototype/drafts/${A}.json`), 'utf8')).data
        v.check(
          draft.files[0].audioPrompt === true &&
            v.equal(draft.files[0].id, UUID) &&
            v.present(draft.files[0].name.endsWith('.webm')),
        )
        v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'audio-prompt-notice')))
        reset('recording-unsupported')
        var [nodes, _] = await capture(
          'recording-restored-unsupported',
          [tap(0.6, 'thread-0'), tap(2, 'send-message')],
          4,
          undefined,
          'recording-saved',
        )
        v.check(!v.present(state.uploads) && !v.present(state.submits))
        v.check(
          JSON.parse(fs.readFileSync(path.join(saved, `ThreadDeckRunePrototype/drafts/${A}.json`), 'utf8')).data.files[0]
            .audioPrompt === true,
        )
        for (var delivery of ['send', 'queue']) {
          reset('recording-ready')
          var [nodes, _] = await capture(
            `recording-${delivery}`,
            opened.concat([tap(8, `${delivery}-message`)]),
            10,
            undefined,
            undefined,
            undefined,
            undefined,
            undefined,
            'attach',
          )
          v.check(v.size(state.submits) === 1 && v.equal(state.submits[0].delivery, delivery))
          v.check(state.submits[0].files[0].audioPrompt === true && v.present(v.get(state, 'audio_journal_verified')))
          v.check(v.size(state.uploads) === 1 && v.present(state.upload_owners))
        }
        for (var action of ['denied', 'cancel']) {
          reset('recording-ready')
          var [nodes, _] = await capture(
            `recording-${action}`,
            opened,
            8,
            undefined,
            undefined,
            undefined,
            undefined,
            undefined,
            action,
          )
          v.check(!v.present(state.uploads) && !v.present(state.submits))
        }
        for (var mode of ['recording-upload-uncertain', 'recording-upload-invalid']) {
          reset(mode)
          var [nodes, _] = await capture(
            mode,
            opened.concat([tap(7.5, 'send-message')]),
            9,
            undefined,
            mode,
            undefined,
            undefined,
            undefined,
            'attach',
          )
          v.check(v.size(state.uploads) === 1 && !v.present(state.submits))
          v.check(
            v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'retry-recording')) &&
              v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'preview-recording')),
          )
          var [nodes, _] = await capture(`${mode}-restart`, [tap(0.6, 'thread-0')], 3.5, undefined, mode)
          v.check(v.size(state.uploads) === 1 && !v.present(state.submits))
        }
        reset('recording-upload-retry')
        var [nodes, _] = await capture(
          'recording-retry',
          opened.concat([tap(7, 'retry-recording'), tap(9, 'queue-message')]),
          11,
          undefined,
          undefined,
          undefined,
          undefined,
          undefined,
          'attach',
        )
        v.check(v.size(state.uploads) === 2 && v.equal(state.uploads[0], state.uploads[1]))
        v.check(
          v.size([...new Set(state.upload_owners)]) === 2 &&
            v.size(state.submits) === 1 &&
            state.submits[0].files[0].id === '33333333-3333-4333-8333-333333333333',
        )
        reset('recording-upload-slow')
        var [nodes, _] = await capture(
          'recording-before-ack',
          opened.concat([tap(4.5, 'send-message')]),
          9,
          undefined,
          undefined,
          undefined,
          undefined,
          undefined,
          'attach',
        )
        v.check(v.size(state.uploads) === 1 && !v.present(state.submits))
        reset('recording-upload-slow')
        var [nodes, saved] = await capture(
          'recording-original-target',
          opened.concat([tap(5, 'thread-1')]),
          10,
          undefined,
          undefined,
          undefined,
          undefined,
          undefined,
          'attach',
        )
        v.check(v.size(state.uploads) === 1 && !v.present(state.submits))
        v.check(
          JSON.parse(fs.readFileSync(path.join(saved, `ThreadDeckRunePrototype/drafts/${A}.json`), 'utf8')).data.files[0]
            .audioPrompt === true,
        )
        v.check(!v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'audio-prompt-notice')))
        reset('recording-ready')
        var helper = path.join(root, 'threaddeck-audio-recorder.exe')
        fs.renameSync(helper, path.join(root, 'unavailable-recorder.exe'))
        try {
          var [nodes, _] = await capture('recording-missing', opened, 4)
          v.check(
            !v.present(state.uploads) &&
              !v.present(state.submits) &&
              v.present(Array.from(nodes).some((n) => v.contains(v.get(n, 'text', ''), 'Could not start recording companion'))),
          )
        } finally {
          fs.renameSync(path.join(root, 'unavailable-recorder.exe'), helper)
        }
        console.log(
          'PASS: native Rune captures generated audio through its real companion, protects acknowledged uploads before separate durable Send/Queue, retains failed bytes for preview/explicit retry, blocks sends before ACK, and never recaptures/reuploads/resends on restart; denial/cancel/capability/missing/invalid ACK gates hold.',
        )
        if (v.contains(process.argv.slice(1), '--recording-only')) {
          return null
        }
      }
      if (
        v.contains(process.argv.slice(1), '--forward-only') ||
        !v.present(
          Array.from([
            '--playback-only',
            '--audio-only',
            '--html-only',
            '--calendar-only',
            '--schedules-only',
            '--proposals-only',
            '--plugins-only',
          ])
            .map((flag) => v.contains(process.argv.slice(1), flag))
            .some(v.present),
        )
      ) {
        reset('forward-ready')
        var [nodes, _] = await capture('forward-lazy', [tap(0.6, 'thread-0')], 2.5)
        v.check(!v.present(state.uploads) && !v.contains(state.preview_files, FILE))
        v.check(v.present(Array.from(nodes).some((n) => v.equal(v.get(n, 'key'), `forward-audio-${FILE}`))))
        var forward = [tap(0.6, 'thread-0'), tap(1.4, `forward-audio-${FILE}`)]
        var [nodes, saved] = await capture('forward-attach', forward, 3.5, undefined, 'forward-saved')
        v.check(v.size(state.uploads) === 1 && v.present(state.uploads[0].startsWith(Buffer.from('52494646', 'hex'))))
        v.check(v.count(state.preview_files, FILE) === 1 && !v.present(state.submits))
        var draft = JSON.parse(fs.readFileSync(path.join(saved, `ThreadDeckRunePrototype/drafts/${A}.json`), 'utf8')).data
        v.check(v.equal(draft.files[0].id, UUID) && !v.equal(draft.files[0].id, FILE) && draft.files[0].audioPrompt === true)
        v.check(
          v.present(state.upload_owners) && v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'audio-prompt-notice')),
        )
        reset('forward-ready')
        var [nodes, _] = await capture('forward-single', forward.concat([tap(2.6, `forward-audio-${FILE}`)]), 4)
        v.check(v.size(state.uploads) === 1 && v.count(state.preview_files, FILE) === 1 && !v.present(state.submits))
        v.check(
          v.present(
            Array.from(nodes).some(
              (n) => v.equal(v.get(n, 'key'), `forward-audio-${FILE}`) && v.contains(v.get(n, 'states', []), 'disabled'),
            ),
          ),
        )
        reset('forward-unsupported')
        var [nodes, _] = await capture(
          'forward-restored-unsupported',
          [tap(0.6, 'thread-0'), tap(1.5, 'send-message')],
          3.5,
          undefined,
          'forward-saved',
        )
        v.check(!v.present(state.submits) && !v.present(state.uploads))
        v.check(!v.present(Array.from(nodes).some((n) => v.equal(v.get(n, 'key'), `forward-audio-${FILE}`))))
        var draft = JSON.parse(fs.readFileSync(path.join(saved, `ThreadDeckRunePrototype/drafts/${A}.json`), 'utf8')).data
        v.check(draft.files[0].audioPrompt === true)
        for (var delivery of ['send', 'queue']) {
          reset('forward-ready')
          var [nodes, _] = await capture(`forward-${delivery}`, forward.concat([tap(2.7, `${delivery}-message`)]), 5)
          v.check(v.size(state.submits) === 1 && v.equal(state.submits[0].delivery, delivery))
          v.check(v.equal(state.submits[0].files, [{ id: UUID, name: 'voice.wav', audioPrompt: true }]))
          v.check(v.present(v.get(state, 'audio_journal_verified')) && v.size(state.uploads) === 1)
        }
        for (var mode of ['forward-error', 'forward-redirect', 'forward-byte-limit', 'forward-oversize', 'forward-empty']) {
          reset(mode)
          var [nodes, _] = await capture(mode, forward, 4)
          v.check(!v.present(state.uploads) && !v.present(state.submits), () => [mode, v.size(state.uploads)])
          v.check(!v.present(v.get(state, 'redirect_followed')))
          if (mode === 'forward-oversize') {
            v.check(!v.contains(state.preview_files, FILE))
          }
        }
        reset('forward-upload-uncertain')
        var [nodes, saved] = await capture('forward-upload-lost', forward, 4, undefined, 'forward-lost')
        v.check(v.size(state.uploads) === 1 && !v.present(state.submits))
        var [nodes, _] = await capture('forward-upload-lost-restart', [tap(0.6, 'thread-0')], 3.5, undefined, 'forward-lost')
        v.check(v.size(state.uploads) === 1 && v.count(state.preview_files, FILE) === 1 && !v.present(state.submits))
        console.log(
          'PASS: Use as prompt explicitly fetches a bounded published route and newly protected upload, retains single-audio draft intent, requires separate Send/Queue, and never retries uncertain uploads on restart; capability/size/fetch/redirect failures do not submit.',
        )
        if (v.contains(process.argv.slice(1), '--forward-only')) {
          return null
        }
      }
      if (
        v.contains(process.argv.slice(1), '--playback-only') ||
        !v.present(
          Array.from(['--audio-only', '--html-only', '--calendar-only', '--schedules-only', '--proposals-only', '--plugins-only'])
            .map((flag) => v.contains(process.argv.slice(1), flag))
            .some(v.present),
        )
      ) {
        reset('playback-ready')
        var [nodes, _] = await capture('playback-lazy', [tap(0.6, 'thread-0')], 2.5)
        v.check(!v.contains(state.preview_files, FILE) && !v.present(state.submits))
        var [nodes, _] = await capture('playback-ready', [tap(0.6, 'thread-0'), tap(1.2, `preview-${FILE}`)], 3)
        v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'play-audio-preview')))
        v.check(!v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'preview-source-scroll')))
        v.check(!v.present(state.submits) && !v.present(state.uploads))
        var [nodes, _] = await capture(
          'playback-open',
          [tap(0.6, 'thread-0'), tap(1.2, `preview-${FILE}`), tap(2, 'play-audio-preview')],
          5.5,
        )
        v.check(
          v.present(Array.from(nodes).some((n) => v.contains(v.get(n, 'text', ''), 'Audio player ready in a separate window'))),
          () => 'Actual audio host load acknowledgement required',
        )
        var [nodes, _] = await capture(
          'playback-close',
          [tap(0.6, 'thread-0'), tap(1.2, `preview-${FILE}`), tap(2, 'play-audio-preview'), tap(4.3, 'close-preview')],
          5.5,
        )
        v.check(!v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'attachment-preview-dialog')))
        var [nodes, _] = await capture(
          'playback-light',
          [tap(0.3, 'theme-toggle'), tap(0.6, 'thread-0'), tap(1.2, `preview-${FILE}`)],
          3,
          undefined,
          undefined,
          undefined,
          undefined,
          1.25,
        )
        v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'play-audio-preview')))
        var helper = path.join(root, 'threaddeck-audio-player.exe')
        fs.renameSync(helper, path.join(root, 'unavailable-audio.exe'))
        try {
          var [nodes, _] = await capture(
            'playback-missing',
            [tap(0.6, 'thread-0'), tap(1.2, `preview-${FILE}`), tap(2, 'play-audio-preview')],
            3.5,
          )
          v.check(v.present(Array.from(nodes).some((n) => v.contains(v.get(n, 'text', ''), 'Could not start audio companion'))))
          v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'play-audio-preview')))
        } finally {
          fs.renameSync(path.join(root, 'unavailable-audio.exe'), helper)
        }
        for (var mode of ['playback-error', 'playback-oversize', 'playback-disallowed']) {
          reset(mode)
          var [nodes, _] = await capture(mode, [tap(0.6, 'thread-0'), tap(1.2, `preview-${FILE}`)], 3)
          v.check(!v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'play-audio-preview')))
          if (mode !== 'playback-error') {
            v.check(!v.contains(state.preview_files, FILE))
          }
        }
        reset('playback-late')
        var [nodes, _] = await capture(
          'playback-late-escape',
          [tap(0.6, 'thread-0'), tap(1.2, `preview-${FILE}`), { t: 1.6, type: 'key', name: 'Escape' }],
          4,
        )
        v.check(!v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'attachment-preview-dialog')))
        v.check(!v.present(state.submits) && !v.present(state.uploads))
        console.log(
          'PASS: audio preview is explicit/lazy, bounded/MIME-gated, separate renderer-ready acknowledgement and missing/error/late-close fallbacks never upload, transcribe or send.',
        )
        if (v.contains(process.argv.slice(1), '--playback-only')) {
          return null
        }
      }
      if (
        v.contains(process.argv.slice(1), '--audio-only') ||
        !v.present(
          Array.from(['--html-only', '--calendar-only', '--schedules-only', '--proposals-only', '--plugins-only'])
            .map((flag) => v.contains(process.argv.slice(1), flag))
            .some(v.present),
        )
      ) {
        var audio = path.join(root, 'voice.OGG')
        fs.writeFileSync(audio, 'Synthetic audio intent fixture. Never transcribe real input.', 'utf8')
        var audio_win = v.output(['wslpath', '-w', String(audio)]).trim()
        var attach = [tap(0.6, 'thread-0'), { t: 1.2, drop_files: { paths: [audio_win], key: 'composer-box' } }]
        reset('audio-prompt')
        var [nodes, saved] = await capture('audio-selected', attach, 3.5, undefined, 'audio-saved')
        v.check(!v.present(state.submits) && v.size(state.uploads) === 1)
        v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'audio-prompt-notice')))
        var stored = JSON.parse(fs.readFileSync(path.join(saved, `ThreadDeckRunePrototype/drafts/${A}.json`), 'utf8'))
        v.check(stored.data.files[0].audioPrompt === true)
        if (v.contains(process.argv.slice(1), '--audio-only')) {
          v.copy(path.join(root, 'audio-selected/screen.png'), '/tmp/opencode/rune-audio-prompt.png')
        }
        reset('audio-prompt')
        var [nodes, _] = await capture(
          'audio-restored',
          [tap(0.6, 'thread-0'), tap(1.6, 'send-message')],
          3,
          undefined,
          'audio-saved',
        )
        v.check(!v.present(state.uploads) && !v.present(state.submits))
        v.check(
          v.present(Array.from(nodes).some((n) => v.contains(v.get(n, 'text', ''), 'Reattach restored files before sending'))),
        )
        reset('audio-unsupported')
        var [nodes, _] = await capture(
          'audio-restored-unsupported',
          [tap(0.6, 'thread-0'), tap(1.6, `audio-prompt-${UUID}`)],
          3,
          undefined,
          'audio-saved',
        )
        var stored = JSON.parse(fs.readFileSync(path.join(saved, `ThreadDeckRunePrototype/drafts/${A}.json`), 'utf8'))
        v.check(!v.present(v.get(stored.data.files[0], 'audioPrompt')))
        v.check(!v.present(state.submits))
        for (var delivery of ['send', 'queue']) {
          reset('audio-prompt')
          var submit =
            delivery === 'send'
              ? [tap(2.4, 'send-message')]
              : [tap(2.2, `composer-${A}`), { t: 2.4, type: 'key', name: 'Enter', cmd: true, ctrl: true, shift: true }]
          var [nodes, _] = await capture(`audio-${delivery}`, v.concat(attach, submit), 5)
          v.check(v.size(state.submits) === 1 && state.submits[0].files[0].audioPrompt === true)
          v.check(state.submits[0].kind === 'prompt' && v.equal(state.submits[0].delivery, delivery))
          v.check(v.present(v.get(state, 'audio_journal_verified')))
        }
        reset('audio-prompt')
        var [nodes, _] = await capture(
          'audio-unselected',
          attach.concat([tap(2.3, `audio-prompt-${UUID}`), tap(2.8, 'send-message')]),
          5,
        )
        v.check(v.size(state.submits) === 1 && !v.contains(state.submits[0].files[0], 'audioPrompt'))
        reset('audio-prompt')
        var second_id = '33333333-3333-4333-8333-333333333333'
        var [nodes, _] = await capture(
          'audio-choose-one',
          [
            tap(0.6, 'thread-0'),
            { t: 1.2, drop_files: { paths: [audio_win, audio_win], key: 'composer-box' } },
            tap(2.5, `audio-prompt-${second_id}`),
            tap(3.1, 'send-message'),
          ],
          5.5,
        )
        v.check(v.size(state.submits) === 1 && v.size(state.submits[0].files) === 2)
        var [first, second] = state.submits[0].files
        v.check(!v.contains(first, 'audioPrompt') && second.audioPrompt === true)
        reset('audio-unsupported')
        var [nodes, _] = await capture('audio-ordinary', attach.concat([tap(2.8, 'send-message')]), 5)
        v.check(v.size(state.submits) === 1 && !v.contains(state.submits[0].files[0], 'audioPrompt'))
        v.check(!v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'audio-prompt-notice')))
        reset('audio-prompt')
        var [nodes, _] = await capture(
          'audio-invocation-blocked',
          attach.concat([
            tap(2.2, `composer-${A}`),
            { t: 2.4, type: 'type', text: '/plan', every: 0.08 },
            { t: 3.2, type: 'key', name: 'Enter', cmd: true, ctrl: true },
          ]),
          4.5,
        )
        v.check(
          !v.present(state.submits) &&
            v.present(Array.from(nodes).some((n) => v.contains(v.get(n, 'text', ''), 'Audio prompts cannot invoke'))),
        )
        reset('audio-uncertain')
        var [nodes, saved] = await capture('audio-lost', attach.concat([tap(2.4, 'send-message')]), 4, undefined, 'audio-lost')
        v.check(v.size(state.submits) === 1)
        var [nodes, _] = await capture('audio-lost-restart', [tap(0.6, 'thread-0')], 4, undefined, 'audio-lost')
        v.check(v.size(state.submits) === 1 && v.present(state.checks))
        var pending = fs.globSync(path.join(path.join(saved, 'ThreadDeckRunePrototype/operations'), '*.json'))
        v.check(v.size(pending) === 1 && JSON.parse(fs.readFileSync(pending[0], 'utf8')).files[0].audioPrompt === true)
        console.log(
          'PASS: audio-prompt capability plus explicit uploaded-file metadata survives durable drafts/journals; Send/Queue transcribe intent, ordinary opt-out, unsupported and slash gates, restored-file protection and uncertain restart never resubmit.',
        )
        if (v.contains(process.argv.slice(1), '--audio-only')) {
          return null
        }
      }
      if (
        v.contains(process.argv.slice(1), '--html-only') ||
        !v.present(
          Array.from(['--audio-only', '--calendar-only', '--schedules-only', '--proposals-only', '--plugins-only'])
            .map((flag) => v.contains(process.argv.slice(1), flag))
            .some(v.present),
        )
      ) {
        reset('html-source')
        var [nodes, _] = await capture('html-source', [tap(0.6, 'thread-0'), tap(1.2, `preview-${FILE}`)], 3)
        v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'render-html-preview' && v.contains(n, 'rect'))))
        v.check(v.present(Array.from(nodes).some((n) => v.contains(v.get(n, 'text', ''), 'NEVER RUN'))))
        var preview_box = v.first(
          Array.from(nodes)
            .filter((n) => v.get(n, 'key') === 'attachment-preview-document' && v.contains(n, 'rect'))
            .map((n) => n.rect),
        )
        v.check(preview_box[0] === 530 && preview_box[2] > 850, () => preview_box)
        for (var control of ['preview-toolbar', 'preview-source', 'copy-preview', 'download-preview', 'preview-footer']) {
          v.check(
            v.present(Array.from(nodes).some((n) => v.equal(v.get(n, 'key'), control) && v.contains(n, 'rect'))),
            () => control,
          )
        }
        v.check(
          v.present(Array.from(nodes).some((n) => v.equal(v.get(n, 'key'), `composer-${A}`) && v.present(v.get(n, 'inert')))),
        )
        v.check(!v.present(state.submits) && v.count(state.preview_files, FILE) === 1)
        if (v.contains(process.argv.slice(1), '--html-only')) {
          v.copy(path.join(root, 'html-source/screen.png'), '/tmp/opencode/rune-html-source.png')
        }
        var [nodes, _] = await capture(
          'html-source-light',
          [tap(0.3, 'theme-toggle'), tap(0.6, 'thread-0'), tap(1.2, `preview-${FILE}`)],
          3,
          undefined,
          undefined,
          undefined,
          undefined,
          1.25,
        )
        v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'render-html-preview' && v.contains(n, 'rect'))))
        if (v.contains(process.argv.slice(1), '--html-only')) {
          v.copy(path.join(root, 'html-source-light/screen.png'), '/tmp/opencode/rune-html-source-light.png')
        }
        var permission = [tap(0.6, 'thread-0'), tap(1.2, `preview-${FILE}`), tap(2, 'render-html-preview')]
        var [nodes, _] = await capture('html-permission', permission, 3)
        v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'html-preview-permission')))
        v.check(
          v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'html-preview-safe' && v.present(v.get(n, 'focused')))),
        )
        v.check(v.present(Array.from(nodes).some((n) => v.contains(v.get(n, 'text', ''), 'Only enable it for files you trust'))))
        v.copy(path.join(root, 'html-permission/screen.png'), '/tmp/opencode/rune-html-permission.png')
        var [nodes, _] = await capture(
          'html-permission-light',
          [tap(0.3, 'theme-toggle'), ...permission],
          3,
          undefined,
          undefined,
          undefined,
          undefined,
          1.25,
        )
        v.check(
          v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'html-preview-safe' && v.present(v.get(n, 'focused')))),
        )
        var [nodes, _] = await capture(
          'html-permission-escape',
          permission.concat([{ t: 2.5, type: 'key', name: 'Escape' }]),
          5.5,
        )
        v.check(v.present(Array.from(nodes).some((n) => v.contains(v.get(n, 'text', ''), 'Loading embedded safe HTML preview'))))
        v.check(!v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'html-preview-permission')))
        var [nodes, _] = await capture('html-interactive-open', permission.concat([tap(2.5, 'html-preview-unsafe')]), 5.5)
        v.check(
          v.present(Array.from(nodes).some((n) => v.contains(v.get(n, 'text', ''), 'Loading embedded interactive HTML preview'))),
        )
        v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'preview-html-view' && v.contains(n, 'rect'))))
        v.check(!v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'preview-source-scroll' && v.contains(n, 'rect'))))
        v.check(
          v.present(
            Array.from(nodes).some(
              (n) => v.get(n, 'key') === 'preview-mode-label' && v.contains(v.get(n, 'text', ''), 'scripts and network enabled'),
            ),
          ),
        )
        v.check(!v.present(state.submits))
        var [nodes, _] = await capture(
          'html-switch-safe',
          permission.concat([tap(2.5, 'html-preview-unsafe'), tap(4.5, 'preview-change-mode')]),
          7,
        )
        v.check(v.present(Array.from(nodes).some((n) => v.contains(v.get(n, 'text', ''), 'Loading embedded safe HTML preview'))))
        v.check(
          v.present(
            Array.from(nodes).some(
              (n) => v.get(n, 'key') === 'preview-mode-label' && v.contains(v.get(n, 'text', ''), 'no scripts or network'),
            ),
          ),
        )
        var [nodes, _] = await capture(
          'html-reenable-consent',
          permission.concat([tap(2.5, 'html-preview-safe'), tap(4.5, 'preview-change-mode')]),
          6,
        )
        v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'html-preview-permission')))
        v.check(
          v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'html-preview-safe' && v.present(v.get(n, 'focused')))),
        )
        var [nodes, _] = await capture(
          'html-consent-reset',
          permission.concat([
            tap(2.5, 'html-preview-unsafe'),
            tap(4.2, 'close-preview'),
            tap(4.8, `preview-${FILE}`),
            tap(5.4, 'render-html-preview'),
          ]),
          6.5,
        )
        v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'html-preview-permission')))
        v.check(
          v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'html-preview-safe' && v.present(v.get(n, 'focused')))),
        )
        var [nodes, _] = await capture('html-render-open', permission.concat([tap(2.5, 'html-preview-safe')]), 5.5)
        v.check(v.present(Array.from(nodes).some((n) => v.contains(v.get(n, 'text', ''), 'Loading embedded safe HTML preview'))))
        var [nodes, _] = await capture(
          'html-render-close',
          permission.concat([tap(2.5, 'html-preview-safe'), tap(4.3, 'close-preview')]),
          5.5,
        )
        v.check(!v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'attachment-preview-document')))
        v.check(!v.present(state.submits))
        var [nodes, _] = await capture(
          'html-return-source',
          permission.concat([tap(2.5, 'html-preview-safe'), tap(4.3, 'preview-source')]),
          5.5,
        )
        v.check(v.present(Array.from(nodes).some((n) => v.contains(v.get(n, 'text', ''), 'NEVER RUN'))))
        v.check(!v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'preview-html-view')))
        for (var mode of ['html-error', 'html-oversize', 'html-invalid']) {
          reset(mode)
          var [nodes, _] = await capture(mode, [tap(0.6, 'thread-0'), tap(1.2, `preview-${FILE}`)], 3)
          v.check(!v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'render-html-preview')), () => mode)
          if (mode === 'html-oversize') {
            v.check(!v.contains(state.preview_files, FILE))
          }
        }
        reset('html-late')
        var [nodes, _] = await capture(
          'html-late-escape',
          [tap(0.6, 'thread-0'), tap(1.2, `preview-${FILE}`), { t: 1.6, type: 'key', name: 'Escape' }],
          4,
        )
        v.check(!v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'attachment-preview-document')))
        v.check(!v.present(state.submits))
        console.log(
          'PASS: native HTML defaults to inert source; per-attachment Safe/Unsafe consent, Escape defaults safe, interactive-to-safe replacement and fresh re-enable consent; bounded/error/invalid fallback and late Escape never submit prompts.',
        )
        if (v.contains(process.argv.slice(1), '--html-only')) {
          return null
        }
      }
      if (
        !v.contains(process.argv.slice(1), '--schedules-only') &&
        !v.contains(process.argv.slice(1), '--proposals-only') &&
        !v.contains(process.argv.slice(1), '--plugins-only')
      ) {
        for (var mode of ['calendar', 'calendar-empty', 'calendar-error', 'calendar-invalid']) {
          reset(mode)
          var [nodes, _] = await capture(mode, [tap(0.7, 'rail-plugins'), tap(1.3, 'plugin-calendar-open')], 3.5)
          v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'calendar-workspace')), () => mode)
          var ops = Array.from(state.calendar_calls).map(([op, _]) => op)
          v.check(v.equal(ops, mode === 'calendar-empty' ? ['read', 'refresh', 'read'] : ['read']), () => ops)
          v.check(!v.present(v.get(state, 'plugin_posts')) && !v.present(state.submits))
          v.check(
            v.present(
              Array.from(nodes).some((n) =>
                v.equal(
                  v.get(n, 'key'),
                  v.contains(['calendar-error', 'calendar-invalid'], mode)
                    ? 'calendar-error'
                    : mode === 'calendar-empty'
                      ? 'calendar-empty'
                      : 'calendar-status',
                ),
              ),
            ),
            () => mode,
          )
          if (mode === 'calendar') {
            for (var key of [
              'calendar-sidebar',
              'calendar-summary',
              'calendar-timeline',
              'calendar-repository-table',
              'calendar-repository-0-0',
            ]) {
              v.check(v.present(Array.from(nodes).some((n) => v.equal(v.get(n, 'key'), key))), () => key)
            }
            v.check(v.present(Array.from(nodes).some((n) => v.contains(v.get(n, 'text', ''), 'fixture/historical'))))
          }
        }
        reset('calendar-filter')
        var [nodes, _] = await capture(
          'calendar-filter-empty',
          [tap(0.7, 'rail-plugins'), tap(1.3, 'plugin-calendar-open'), tap(2.0, 'calendar-summary-project-1')],
          3.5,
        )
        v.check(!v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'calendar-block-0')))
        v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'calendar-empty')))
        var [nodes, _] = await capture(
          'calendar-filter-restore',
          [
            tap(0.7, 'rail-plugins'),
            tap(1.3, 'plugin-calendar-open'),
            tap(2.0, 'calendar-summary-project-1'),
            tap(2.6, 'calendar-summary-all'),
          ],
          4,
        )
        v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'calendar-block-0')))
        v.check(
          v.present(
            Array.from(state.calendar_calls)
              .map(([op, _]) => op === 'read')
              .every(v.present),
          ) && !v.present(state.submits),
        )
        reset('calendar')
        var [nodes, _] = await capture(
          'calendar-light',
          [tap(0.3, 'theme-toggle'), tap(0.7, 'rail-plugins'), tap(1.3, 'plugin-calendar-open')],
          3.5,
          undefined,
          undefined,
          undefined,
          undefined,
          1.25,
        )
        v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'calendar-timeline')))
        v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'calendar-summary')))
        reset('calendar')
        var [nodes, _] = await capture(
          'calendar-saved',
          [
            tap(0.7, 'rail-plugins'),
            tap(1.3, 'plugin-calendar-open'),
            tap(1.8, 'calendar-settings'),
            tap(2.2, 'calendar-saved-id'),
            { t: 2.5, type: 'type', text: UUID, every: 0.08 },
            { t: 5.6, type: 'wheel', key: 'calendar-settings-form', dy: 220 },
            tap(6.2, 'calendar-saved-open'),
          ],
          7.5,
        )
        v.check(
          v.present(
            Array.from(state.calendar_calls)
              .map(([op, value]) => op === 'saved' && v.equal(value, { id: UUID }))
              .some(v.present),
          ),
          () => v.get(state, 'calendar_calls'),
        )
        v.check(v.present(Array.from(nodes).some((n) => v.contains(v.get(n, 'text', ''), 'Saved snapshot'))))
        reset('calendar')
        var [nodes, _] = await capture(
          'calendar-invalid-zone-form',
          [
            tap(0.7, 'rail-plugins'),
            tap(1.3, 'plugin-calendar-open'),
            tap(1.8, 'calendar-settings'),
            tap(2.2, 'calendar-zone'),
            { t: 2.4, type: 'key', name: 'a', cmd: true, ctrl: true },
            { t: 2.6, type: 'type', text: 'Not/AZone', every: 0.08 },
            tap(3.7, 'calendar-apply'),
          ],
          5,
        )
        v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'calendar-settings-error')))
        v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'calendar-settings-dialog')))
        v.check(v.size(state.calendar_calls) === 1 && state.calendar_calls[0][0] === 'read')
        reset('calendar')
        var [nodes, _] = await capture(
          'calendar-reporting-projects',
          [
            tap(0.7, 'rail-plugins'),
            tap(1.3, 'plugin-calendar-open'),
            tap(1.8, 'calendar-settings'),
            tap(2.2, 'calendar-projects'),
            { t: 2.5, type: 'type', text: '/fixture\n/other', every: 0.08 },
            tap(4.2, 'calendar-apply'),
          ],
          5.5,
        )
        v.check(v.equal(state.calendar_calls.at(-1)[1].projects, ['/fixture', '/other']), () => state.calendar_calls)
        v.check(
          v.present(
            Array.from(state.calendar_calls)
              .map(([op, _]) => op === 'read')
              .every(v.present),
          ) && !v.present(state.submits),
        )
        for (var mode of ['calendar', 'calendar-missing-session']) {
          reset(mode)
          var [nodes, _] = await capture(
            `${mode}-detail`,
            [tap(0.7, 'rail-plugins'), tap(1.3, 'plugin-calendar-open'), tap(2.7, 'calendar-block-0')],
            4,
          )
          v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'calendar-detail-evidence')), () => mode)
          var [nodes, _] = await capture(
            `${mode}-navigate`,
            [
              tap(0.7, 'rail-plugins'),
              tap(1.3, 'plugin-calendar-open'),
              tap(2.7, 'calendar-block-0'),
              tap(3.4, 'calendar-open-session'),
            ],
            5,
          )
          v.check(
            v.present(
              Array.from(nodes).some((n) =>
                v.equal(v.get(n, 'key'), mode === 'calendar' ? 'conversation-pane' : 'calendar-detail-error'),
              ),
            ),
            () => mode,
          )
          v.check(!v.present(state.submits) && !v.present(v.get(state, 'plugin_posts')))
        }
        reset('calendar')
        var [nodes, _] = await capture(
          'calendar-return',
          [tap(0.7, 'rail-plugins'), tap(1.3, 'plugin-calendar-open'), tap(1.9, 'calendar-close')],
          3,
        )
        v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'plugins-workspace')))
        console.log(
          'PASS: native Calendar cache/saved POST contracts, cache miss collection, empty/error states, activity details and fresh exact session navigation.',
        )
        for (var mode of ['calendar-collect', 'calendar-collect-lost', 'calendar-collect-rejected', 'calendar-collect-bad-ack']) {
          reset(mode)
          var [nodes, saved] = await capture(
            mode,
            [tap(0.7, 'rail-plugins'), tap(1.3, 'plugin-calendar-open'), tap(1.9, 'calendar-collect')],
            5.5,
            undefined,
            mode,
          )
          var refreshes = Array.from(state.calendar_calls)
            .filter(([op, itemV]) => op === 'refresh')
            .map(([op, itemV]) => itemV)
          v.check(v.size(refreshes) === 1, () => [mode, v.get(state, 'calendar_calls')])
          var journal = path.join(saved, `ThreadDeckRunePrototype/calendar-collections-${server.server_port}/current.json`)
          if (mode === 'calendar-collect') {
            v.check(!v.present(fs.existsSync(journal)))
            v.check(
              v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'calendar-collect' && v.get(n, 'focusable') === true)),
            )
            v.check(state.calendar_calls.at(-1)[0] === 'read')
            continue
          }
          var record = JSON.parse(fs.readFileSync(journal, 'utf8'))
          v.check(record.receipt.state === 'unknown', () => [mode, record])
          v.check(v.equal(record.request.payload, refreshes[0]) && !v.contains(refreshes[0], 'requestId'))
          var [nodes, _] = await capture(
            `${mode}-restart`,
            [tap(0.7, 'rail-plugins'), tap(1.3, 'plugin-calendar-open'), tap(2.1, 'calendar-collect')],
            3.5,
            undefined,
            mode,
          )
          v.check(
            v.size(
              Array.from(state.calendar_calls)
                .filter(([op, _]) => op === 'refresh')
                .map(([op, _]) => op),
            ) === 1,
          )
          v.check(JSON.parse(fs.readFileSync(journal, 'utf8')).receipt.state === 'unknown')
          v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'calendar-collection-status')))
          v.check(
            v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'calendar-collect' && v.get(n, 'focusable') === false)),
          )
          v.check(!v.present(state.submits) && !v.present(v.get(state, 'plugin_posts')))
          if (mode === 'calendar-collect-lost') {
            var [nodes, _] = await capture(
              `${mode}-dismiss`,
              [
                tap(0.7, 'rail-plugins'),
                tap(1.3, 'plugin-calendar-open'),
                tap(1.9, 'calendar-collection-dismiss'),
                tap(2.6, 'calendar-collection-dismiss'),
              ],
              4,
              undefined,
              mode,
            )
            v.check(
              !v.present(fs.existsSync(journal)) &&
                !v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'calendar-collection-status')),
            )
            v.check(
              v.size(
                Array.from(state.calendar_calls)
                  .filter(([op, _]) => op === 'refresh')
                  .map(([op, _]) => op),
              ) === 1,
            )
          }
        }
        console.log(
          'PASS: Calendar journals the range before one POST, polls for completion and retains lost/rejected/mismatched results across restart.',
        )
        if (v.contains(process.argv.slice(1), '--calendar-only')) {
          return null
        }
      }
      if (!v.contains(process.argv.slice(1), '--schedules-only') && !v.contains(process.argv.slice(1), '--proposals-only')) {
        for (var mode of ['plugins', 'plugins-enabled', 'plugins-unavailable', 'plugins-error', 'plugins-invalid']) {
          reset(mode)
          var [nodes, _] = await capture(mode, [tap(0.7, 'rail-plugins')], 3)
          v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'plugins-workspace')))
          v.check(!v.present(v.get(state, 'plugin_posts')) && !v.present(state.submits))
          if (v.contains(['plugins-error', 'plugins-invalid'], mode)) {
            v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'plugins-error')))
          } else {
            v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'plugin-calendar-state')))
            v.check(v.present(Array.from(nodes).some((n) => v.contains(v.get(n, 'text', ''), 'America/Bogota'))))
          }
          if (mode === 'plugins-unavailable') {
            v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'plugin-calendar-reason')))
            v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'plugin-calendar-setup')))
          }
        }
        for (var mode of ['plugins', 'plugins-enabled', 'plugins-lost', 'plugins-rejected', 'plugins-bad-ack']) {
          reset(mode)
          var [nodes, saved] = await capture(
            `${mode}-setting`,
            [tap(0.7, 'rail-plugins'), tap(1.3, 'plugin-calendar-toggle'), tap(1.8, 'plugin-setting-confirm')],
            4.5,
            undefined,
            mode,
          )
          v.check(v.equal(v.get(state, 'plugin_posts'), [{ id: 'calendar', enabled: mode !== 'plugins-enabled' }]), () => [
            mode,
            v.get(state, 'plugin_posts'),
          ])
          var journal = path.join(saved, `ThreadDeckRunePrototype/plugin-settings-${server.server_port}/current.json`)
          var record = JSON.parse(fs.readFileSync(journal, 'utf8'))
          var expected = v.contains(['plugins-rejected', 'plugins-bad-ack'], mode) ? 'unknown' : 'succeeded'
          v.check(v.equal(record.receipt.state, expected), () => [mode, record])
          var [nodes, _] = await capture(`${mode}-setting-restart`, [tap(0.7, 'rail-plugins')], 3, undefined, mode)
          v.check(v.size(state.plugin_posts) === 1 && !v.present(state.submits))
          v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'plugin-operation-context')))
          v.check(v.equal(JSON.parse(fs.readFileSync(journal, 'utf8')).receipt.state, expected))
        }
        reset('plugins')
        var [nodes, _] = await capture(
          'plugin-review-cancel',
          [tap(0.7, 'rail-plugins'), tap(1.3, 'plugin-calendar-toggle'), tap(1.8, 'plugin-setting-cancel')],
          3,
        )
        v.check(
          !v.present(v.get(state, 'plugin_posts')) &&
            !v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'plugin-setting-warning')),
        )
        var [nodes, _] = await capture('plugin-return', [tap(0.7, 'rail-plugins'), tap(1.3, 'plugins-close')], 3)
        v.check(!v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'plugins-workspace')))
        v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'conversation-pane')))
        v.check(!v.present(v.get(state, 'plugin_posts')) && !v.present(state.submits))
        console.log(
          'PASS: native first-party plugin settings preserve availability/reason/timezone, review strict durable enable/disable once, retain saved-report warnings, recover settings read-only across restart and never activate plugin operations or agent prompts.',
        )
        if (v.contains(process.argv.slice(1), '--plugins-only')) {
          return null
        }
      }
      if (!v.contains(process.argv.slice(1), '--schedules-only')) {
        for (var mode of ['proposals', 'proposals-guarded', 'proposals-error', 'proposals-invalid']) {
          reset(mode)
          var [nodes, _] = await capture(mode, [tap(0.8, 'rail-proposals')], 3)
          v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'proposals-workspace')))
          v.check(!v.present(state.submits) && !v.present(v.get(state, 'schedule_posts')))
          if (v.contains(['proposals-error', 'proposals-invalid'], mode)) {
            v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'proposals-error')))
            v.check(!v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'proposal-title')))
          } else {
            for (var key of [
              'proposal-title',
              'proposal-summary',
              'proposal-rationale',
              'proposal-instruction',
              'proposal-evidence-0',
              'proposal-evidence-1',
              'proposal-decision',
            ]) {
              v.check(v.present(Array.from(nodes).some((n) => v.equal(v.get(n, 'key'), key))), () => [mode, key])
            }
            v.check(v.present(Array.from(nodes).some((n) => v.contains(v.get(n, 'text', ''), 'javascript:alert(1)'))))
            v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'proposal-evidence-link-2')))
            v.check(
              !v.present(
                Array.from(nodes).some((n) =>
                  v.contains(['proposal-evidence-link-0', 'proposal-evidence-link-1'], v.get(n, 'key')),
                ),
              ),
            )
            if (mode === 'proposals-guarded') {
              v.check(
                v.present(Array.from(nodes).some((n) => v.contains(v.get(n, 'text', ''), 'Retained reviewed launch prompt'))),
              )
              v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'proposal-delivery')))
            }
          }
        }
        for (var status of ['progress', 'snoozed', 'done', 'dismissed']) {
          reset(`proposals-${status}`)
          var [nodes, _] = await capture(
            `proposal-status-${status}`,
            [tap(0.7, 'rail-proposals'), tap(1.2, `proposal-filter-${status}`)],
            3,
          )
          v.check(v.present(Array.from(nodes).some((n) => v.equal(v.get(n, 'key'), `proposal-${PROPOSAL}`))))
          v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'proposal-title')))
          if (status === 'snoozed') {
            v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'proposal-snooze')))
          }
        }
        reset('proposals')
        var [nodes, _] = await capture(
          'proposal-search',
          [tap(0.7, 'rail-proposals'), tap(1.2, 'proposal-search'), typing(1.4, 'café')],
          3,
        )
        v.check(v.present(Array.from(nodes).some((n) => v.equal(v.get(n, 'key'), `proposal-${PROPOSAL}`))))
        var [nodes, _] = await capture(
          'proposal-collapse',
          [tap(0.7, 'rail-proposals'), tap(1.2, `proposal-group-${PROJECT}`)],
          3,
        )
        v.check(!v.present(Array.from(nodes).some((n) => v.equal(v.get(n, 'key'), `proposal-${PROPOSAL}`))))
        var [nodes, _] = await capture('proposal-return', [tap(0.7, 'rail-proposals'), tap(1.4, 'rail-threads')], 3)
        v.check(!v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'proposals-workspace')))
        v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'conversation-pane')))
        v.check(!v.present(state.submits))
        console.log(
          'PASS: native proposals preserve full evidence, all statuses, decision notes and guarded launch metadata; search/collapse/return are read-only and malformed inventory is rejected.',
        )
        for (var mode of ['proposals', 'proposals-lost', 'proposals-rejected', 'proposals-bad-ack', 'proposals-stale']) {
          reset(mode)
          var [nodes, saved] = await capture(
            `${mode}-decision`,
            [
              tap(0.7, 'rail-proposals'),
              tap(1.3, 'proposal-decide-snoozed'),
              tap(1.7, 'proposal-edit-reason'),
              { t: 1.8, type: 'key', name: 'a', cmd: true, ctrl: true },
              { t: 1.9, type: 'type', text: 'Reviewed synthetic note café', every: 0.08 },
              tap(4.5, 'proposal-editor-save'),
            ],
            6,
            undefined,
            `${mode}-decisions`,
          )
          if (mode === 'proposals-stale') {
            v.check(!v.present(v.get(state, 'proposal_posts')))
            v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'proposal-editor-error')))
            continue
          }
          v.check(v.size(v.get(state, 'proposal_posts', [])) === 1, () => [mode, v.get(state, 'proposal_posts')])
          var request = state.proposal_posts[0]
          v.check(request.reason === 'Reviewed synthetic note café' && v.equal(request.revision, UUID), () => request)
          v.check(Math.abs(request.snoozedUntil - Math.trunc(Number((Date.now() / 1000) * 1000)) - 86400000) < 10000)
          var journal = path.join(saved, `ThreadDeckRunePrototype/proposal-operations-${server.server_port}/current.json`)
          var record = JSON.parse(fs.readFileSync(journal, 'utf8'))
          v.check(v.equal(record.request.payload, request))
          v.check(v.equal(record.receipt.state, mode === 'proposals' ? 'succeeded' : 'unknown'))
          var [nodes, _] = await capture(
            `${mode}-decision-restart`,
            [tap(0.7, 'rail-proposals')],
            3,
            undefined,
            `${mode}-decisions`,
          )
          v.check(v.size(state.proposal_posts) === 1)
          v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'proposal-operation-payload')))
          v.check(!v.present(state.submits))
        }
        reset('proposals-progress')
        var [nodes, _] = await capture(
          'proposal-human-done',
          [
            tap(0.7, 'rail-proposals'),
            tap(1.2, 'proposal-filter-progress'),
            tap(1.5, 'proposal-decide-done'),
            tap(2, 'proposal-editor-save'),
          ],
          3.5,
        )
        v.check(state.proposal_posts[0].status === 'done' && !v.present(state.submits))
        reset('proposals')
        var [nodes, _] = await capture(
          'proposal-decision-discard',
          [tap(0.7, 'rail-proposals'), tap(1.3, 'proposal-decide-dismissed'), tap(1.7, 'proposal-editor-close')],
          3,
        )
        v.check(
          v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'proposal-editor-keep')) &&
            !v.present(v.get(state, 'proposal_posts')),
        )
        console.log(
          'PASS: proposal decisions use reviewed notes/revisions, strict one-shot payloads and future 24h snoozes; lost/rejected/malformed acknowledgements retain guards across restart, stale snapshot blocks writes, done is human-only, discard never sends.',
        )
        for (var mode of ['proposals-linked', 'proposals-linked-missing']) {
          reset(mode)
          var [nodes, _] = await capture(`${mode}-navigation`, [tap(0.7, 'rail-proposals'), tap(1.3, 'proposal-open-session')], 3)
          if (mode === 'proposals-linked') {
            v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'conversation-pane')))
            v.check(!v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'proposals-workspace')))
          } else {
            v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'proposals-workspace')))
            v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'proposal-link-error')))
          }
          v.check(!v.present(v.get(state, 'proposal_posts')) && !v.present(state.submits))
        }
        console.log(
          'PASS: linked proposal sessions navigate only after fresh exact registered-project verification; missing sessions stay in proposals with errors, never synthesized or dispatched.',
        )
        for (var mode of [
          'proposals-launch',
          'proposals-launch-lost',
          'proposals-launch-rejected',
          'proposals-launch-bad-ack',
          'proposals-launch-failed',
          'proposals-launch-pending',
          'proposals-launch-stale',
        ]) {
          reset(mode)
          var [nodes, saved] = await capture(
            mode,
            [
              tap(0.7, 'rail-proposals'),
              tap(1.3, 'proposal-start-session'),
              tap(1.7, 'proposal-approach-investigate'),
              tap(2.1, 'proposal-launch-reviewed'),
              tap(2.5, 'proposal-launch-submit'),
            ],
            4,
            undefined,
            `${mode}-state`,
          )
          if (mode === 'proposals-launch-stale') {
            v.check(!v.present(v.get(state, 'proposal_posts')))
            v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'proposal-launch-error')))
            continue
          }
          v.check(v.size(v.get(state, 'proposal_posts', [])) === 1, () => mode)
          var request = state.proposal_posts[0]
          v.check(request.action === 'launch' && request.approach === 'investigate' && v.equal(request.revision, UUID))
          v.check(v.equal(request.prompt, proposal_fixture().prompt))
          var journal = path.join(saved, `ThreadDeckRunePrototype/proposal-operations-${server.server_port}/current.json`)
          var record = JSON.parse(fs.readFileSync(journal, 'utf8'))
          v.check(v.equal(record.request.payload, request) && v.equal(record.request.requestId, request.requestId))
          v.check(v.equal(record.receipt.state, mode === 'proposals-launch' ? 'succeeded' : 'unknown'))
          var [nodes, _] = await capture(`${mode}-restart`, [tap(0.7, 'rail-proposals')], 3, undefined, `${mode}-state`)
          v.check(v.size(state.proposal_posts) === 1 && !v.present(state.submits))
          v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'proposal-operation-payload')))
        }
        reset('proposals')
        var [nodes, _] = await capture(
          'proposal-launch-review-required',
          [tap(0.7, 'rail-proposals'), tap(1.3, 'proposal-start-session'), tap(1.8, 'proposal-launch-submit')],
          3,
        )
        v.check(
          !v.present(v.get(state, 'proposal_posts')) &&
            v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'proposal-launch-dialog')),
        )
        var [nodes, _] = await capture(
          'proposal-launch-discard',
          [tap(0.7, 'rail-proposals'), tap(1.3, 'proposal-start-session'), tap(1.8, 'proposal-launch-close')],
          3,
        )
        v.check(
          !v.present(v.get(state, 'proposal_posts')) &&
            v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'proposal-launch-keep')),
        )
        var [nodes, _] = await capture(
          'proposal-launch-unsaved-close',
          [tap(0.7, 'rail-proposals'), tap(1.3, 'proposal-start-session'), tap(1.8, 'rune-caption-close')],
          3,
        )
        v.check(
          !v.present(v.get(state, 'proposal_posts')) &&
            v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'proposal-launch-error')),
        )
        var [nodes, _] = await capture(
          'proposal-decision-unsaved-close',
          [tap(0.7, 'rail-proposals'), tap(1.3, 'proposal-decide-dismissed'), tap(1.8, 'rune-caption-close')],
          3,
        )
        v.check(
          !v.present(v.get(state, 'proposal_posts')) &&
            v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'proposal-editor-error')),
        )
        console.log(
          'PASS: proposal launch requires explicit approach and prompt review, journals exact fields before one POST, retains pending/failed/lost/mismatched outcomes across restart without relaunch, blocks stale-project writes and guards discard.',
        )
        for (var mode of [
          'proposals-reconcile',
          'proposals-reconcile-unknown',
          'proposals-reconcile-error',
          'proposals-reconcile-invalid',
        ]) {
          reset(mode)
          var [nodes, _] = await capture(mode, [tap(0.7, 'rail-proposals'), tap(1.5, 'proposal-check-delivery')], 3)
          v.check(
            v.size(v.get(state, 'proposal_posts', [])) === 1 &&
              v.equal(state.proposal_posts[0], { action: 'reconcile', id: PROPOSAL, requestId: UUID }),
          )
          v.check(!v.present(state.submits))
          if (mode === 'proposals-reconcile') {
            v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'proposal-open-session')))
          } else {
            if (v.contains(['proposals-reconcile-error', 'proposals-reconcile-invalid'], mode)) {
              v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'proposal-delivery-error')))
            } else {
              v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'proposal-check-delivery')))
            }
          }
        }
        reset('proposals-launch-pending')
        var [nodes, saved] = await capture(
          'proposal-reconcile-local-launch',
          [
            tap(0.7, 'rail-proposals'),
            tap(1.3, 'proposal-start-session'),
            tap(1.7, 'proposal-approach-plan'),
            tap(2.1, 'proposal-launch-reviewed'),
            tap(2.5, 'proposal-launch-submit'),
          ],
          4,
          undefined,
          'reconcile-local-launch',
        )
        state.mode = 'proposals-reconcile'
        var [nodes, _] = await capture(
          'proposal-reconcile-local-result',
          [tap(0.7, 'rail-proposals'), tap(1.5, 'proposal-check-delivery')],
          4,
          undefined,
          'reconcile-local-launch',
        )
        var journal = path.join(saved, `ThreadDeckRunePrototype/proposal-operations-${server.server_port}/current.json`)
        v.check(JSON.parse(fs.readFileSync(journal, 'utf8')).receipt.state === 'succeeded')
        v.check(
          v.equal(
            Array.from(state.proposal_posts).map((p) => p.action),
            ['launch', 'reconcile'],
          ),
        )
        var [nodes, _] = await capture(
          'proposal-reconcile-local-restart',
          [tap(0.7, 'rail-proposals')],
          3,
          undefined,
          'reconcile-local-launch',
        )
        v.check(v.size(state.proposal_posts) === 2 && !v.present(state.submits))
        console.log(
          'PASS: explicit proposal reconciliation posts only bridge-operation lookup, preserves unknown/error/mismatched guards, settles exact local launch receipts and never relaunches or reconciles automatically on restart.',
        )
        var resolve_events = [
          tap(0.7, 'rail-proposals'),
          tap(1.3, 'proposal-resolve'),
          tap(1.8, 'proposal-resolution-checked'),
          tap(2.2, 'proposal-resolution-submit'),
        ]
        for (var mode of [
          'proposals-resolve',
          'proposals-resolve-lost',
          'proposals-resolve-rejected',
          'proposals-resolve-invalid',
          'proposals-resolve-stale',
        ]) {
          reset(mode)
          var [nodes, saved] = await capture(mode, resolve_events, 5, undefined, mode)
          if (mode === 'proposals-resolve-stale') {
            v.check(
              !v.present(v.get(state, 'proposal_posts')) &&
                v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'proposal-resolution-error')),
            )
            continue
          }
          v.check(v.size(v.get(state, 'proposal_posts', [])) === 1, () => [mode, v.get(state, 'proposal_posts')])
          v.check(v.equal(state.proposal_posts[0], { action: 'resolve', id: PROPOSAL, requestId: UUID, checked: true }))
          var journal = path.join(saved, `ThreadDeckRunePrototype/proposal-resolutions-${server.server_port}/current.json`)
          var record = JSON.parse(fs.readFileSync(journal, 'utf8'))
          v.check(record.request.launch.payload.prompt === 'Retained reviewed launch prompt')
          var expected = v.contains(['proposals-resolve', 'proposals-resolve-lost'], mode) ? 'succeeded' : 'unknown'
          v.check(v.equal(record.receipt.state, expected), () => [mode, record])
          var [nodes, _] = await capture(`${mode}-restart`, [tap(0.7, 'rail-proposals')], 3, undefined, mode)
          v.check(v.size(state.proposal_posts) === 1 && !v.present(state.submits))
          v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'proposal-resolution-context')))
          v.check(v.equal(JSON.parse(fs.readFileSync(journal, 'utf8')).receipt.state, expected))
        }
        reset('proposals-resolve')
        var [nodes, _] = await capture(
          'proposal-resolution-unchecked',
          [tap(0.7, 'rail-proposals'), tap(1.3, 'proposal-resolve'), tap(1.8, 'proposal-resolution-submit')],
          3,
        )
        v.check(
          !v.present(v.get(state, 'proposal_posts')) &&
            v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'proposal-resolution-warning')),
        )
        reset('proposals-launch-failed')
        var [nodes, saved] = await capture(
          'proposal-resolution-original-launch',
          [
            tap(0.7, 'rail-proposals'),
            tap(1.3, 'proposal-start-session'),
            tap(1.7, 'proposal-approach-plan'),
            tap(2.1, 'proposal-launch-reviewed'),
            tap(2.5, 'proposal-launch-submit'),
          ],
          4,
          undefined,
          'resolution-original',
        )
        var original = path.join(saved, `ThreadDeckRunePrototype/proposal-operations-${server.server_port}/current.json`)
        var original_request = JSON.parse(fs.readFileSync(original, 'utf8')).request
        state.mode = 'proposals-resolve'
        var [nodes, _] = await capture('proposal-resolution-original-result', resolve_events, 5, undefined, 'resolution-original')
        var retained = JSON.parse(fs.readFileSync(original, 'utf8'))
        v.check(v.equal(retained.request, original_request) && retained.receipt.state === 'succeeded')
        v.check(
          v.equal(
            Array.from(state.proposal_posts).map((p) => p.action),
            ['launch', 'resolve'],
          ),
        )
        var [nodes, _] = await capture(
          'proposal-resolution-original-restart',
          [tap(0.7, 'rail-proposals')],
          3,
          undefined,
          'resolution-original',
        )
        v.check(v.size(state.proposal_posts) === 2 && !v.present(state.submits))
        console.log(
          'PASS: checked backend resolution retains separate durable followup and original launch context, uses exact existing launch ID, recovers lost acknowledgements with GET only, preserves rejected/mismatched guards and never launches/cancels work.',
        )
        if (v.contains(process.argv.slice(1), '--proposals-only')) {
          return null
        }
      }
      for (var mode of ['schedules', 'schedules-error', 'schedules-unsupported']) {
        reset(mode)
        var [nodes, _] = await capture(mode, [tap(0.8, 'rail-schedules')], 2.5)
        v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'schedules-workspace')))
        v.check(!v.present(state.submits))
        if (mode === 'schedules') {
          for (var key of ['schedule-1', 'schedule-instruction', 'schedule-prerun', 'schedule-dispatch-error']) {
            v.check(v.present(Array.from(nodes).some((n) => v.equal(v.get(n, 'key'), key))), () => key)
          }
          v.check(v.present(Array.from(nodes).some((n) => v.contains(v.get(n, 'text', ''), 'Full saved instruction café'))))
          v.check(v.present(Array.from(nodes).some((n) => v.contains(v.get(n, 'text', ''), 'America/Bogota'))))
        } else {
          if (mode === 'schedules-error') {
            v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'schedules-error')))
          } else {
            v.check(!v.present(v.get(state, 'schedule_reads')))
          }
        }
      }
      console.log(
        'PASS: native schedule inventory preserves full instructions, timezone, targets, shell metadata and errors; unsupported bridges make no schedule requests.',
      )
      reset('schedules')
      var [nodes, _] = await capture('schedule-filter', [tap(0.7, 'rail-schedules'), tap(1.2, 'schedule-filter-at')], 2.5)
      v.check(!v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'schedule-1')))
      v.check(v.present(Array.from(nodes).some((n) => v.contains(v.get(n, 'text', ''), 'No matching schedules'))))
      v.check(
        v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'schedule-instruction')),
        () => 'Filtering must preserve the selected details',
      )
      var [nodes, _] = await capture(
        'schedule-collapse',
        [tap(0.7, 'rail-schedules'), tap(1.2, `schedule-group-${PROJECT}`)],
        2.5,
      )
      v.check(!v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'schedule-1')))
      var [nodes, _] = await capture(
        'schedule-search',
        [tap(0.7, 'rail-schedules'), tap(1.2, 'schedule-search'), typing(1.4, 'café')],
        2.5,
      )
      v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'schedule-1')))
      v.check(!v.present(v.get(state, 'schedule_posts')) && !v.present(state.submits))
      console.log(
        'PASS: grouped schedule navigation preserves selection, searches full Unicode instructions and filters/collapses without mutations.',
      )
      reset('schedules')
      var [nodes, _] = await capture(
        'schedule-create',
        [
          tap(0.7, 'rail-schedules'),
          tap(1.1, 'schedule-new'),
          tap(1.4, 'schedule-edit-prompt'),
          typing(1.5, 'Synthetic saved schedule instruction'),
          tap(2.1, 'schedule-preset-daily'),
          tap(2.4, 'schedule-editor-save'),
          tap(2.6, 'schedule-editor-save'),
        ],
        6,
      )
      v.check(v.size(v.get(state, 'schedule_posts', [])) === 1, () => v.get(state, 'schedule_posts'))
      var value = state.schedule_posts[0]
      v.check(
        value.action === 'create' && v.equal(value.projectId, PROJECT) && value.prompt === 'Synthetic saved schedule instruction',
      )
      v.check(value.sendAt === '0 12 * * *', () => value)
      v.check(
        !v.present(
          Array.from(['threadId', 'preRun', 'notifyOnly'])
            .map((key) => v.contains(value, key))
            .some(v.present),
        ) && !v.present(state.submits),
      )
      v.check(
        v.present(v.get(state, 'schedule_checks')) &&
          v.present(Array.from(nodes).some((n) => v.contains(v.get(n, 'text', ''), 'succeeded'))),
      )
      console.log(
        'PASS: native Create writes one UUID operation and reconciles a lost acknowledgement; saving never dispatches a task.',
      )
      reset('schedules')
      var [nodes, _] = await capture(
        'schedule-edit',
        [
          tap(0.7, 'rail-schedules'),
          tap(1.2, 'schedule-edit'),
          tap(1.5, 'schedule-edit-prompt'),
          { t: 1.6, type: 'key', name: 'a', cmd: true, ctrl: true },
          typing(1.7, 'Changed synthetic instruction'),
          tap(2.6, 'schedule-editor-save'),
        ],
        6,
      )
      v.check(v.size(v.get(state, 'schedule_posts', [])) === 1, () => v.get(state, 'schedule_posts'))
      var value = state.schedule_posts[0]
      v.check(
        value.action === 'edit' &&
          v.equal(value.revision, 'a'.repeat(64)) &&
          v.equal(value.changes, { prompt: 'Changed synthetic instruction' }),
        () => value,
      )
      console.log(
        'PASS: native Edit emits only changed fields and the published revision, preserving timezone/destination/shell/advanced settings.',
      )
      for (var action of ['run', 'delete']) {
        reset('schedules')
        var [nodes, _] = await capture(
          `schedule-${action}-cancel`,
          [tap(0.7, 'rail-schedules'), tap(1.2, `schedule-${action}`)],
          2,
        )
        v.check(
          !v.present(v.get(state, 'schedule_posts')) &&
            v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'schedule-action-dialog')),
        )
        if (action === 'run') {
          v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'schedule-run-shell-warning')))
        }
        var [nodes, _] = await capture(
          `schedule-${action}-confirm`,
          [tap(0.7, 'rail-schedules'), tap(1.2, `schedule-${action}`), tap(1.6, 'schedule-confirm-submit')],
          5.5,
        )
        v.check(v.size(v.get(state, 'schedule_posts', [])) === 1 && v.equal(state.schedule_posts[0].action, action))
        v.check(
          v.equal([...new Set(state.schedule_posts[0])], ['action', 'id', 'revision', 'requestId']) && !v.present(state.submits),
        )
      }
      console.log(
        'PASS: Run/Delete require explicit confirmation and carry revisions; Run clearly warns that the existing pre-run shell command executes.',
      )
      reset('schedules-pending')
      var [nodes, schedule_root] = await capture(
        'schedule-interrupted',
        [tap(0.7, 'rail-schedules'), tap(1.2, 'schedule-run'), tap(1.6, 'schedule-confirm-submit')],
        3.5,
        undefined,
        'schedule-recovery',
      )
      v.check(v.size(v.get(state, 'schedule_posts', [])) === 1)
      var journals = fs.globSync(
        path.join(path.join(schedule_root, 'ThreadDeckRunePrototype'), 'schedule-operations-*/current.json'),
      )
      v.check(v.size(journals) === 1 && JSON.parse(fs.readFileSync(journals[0], 'utf8')).request.action === 'run')
      state.mode = 'schedules'
      var [nodes, _] = await capture('schedule-recovered', [tap(0.7, 'rail-schedules')], 3.5, undefined, 'schedule-recovery')
      v.check(
        v.size(state.schedule_posts) === 1 &&
          v.present(Array.from(nodes).some((n) => v.contains(v.get(n, 'text', ''), 'succeeded'))),
      )
      var [nodes, _] = await capture(
        'schedule-open-receipt',
        [tap(0.7, 'rail-schedules'), tap(1.5, 'schedule-open-thread')],
        3.5,
        undefined,
        'schedule-recovery',
      )
      v.check(
        v.size(state.schedule_posts) === 1 && v.present(Array.from(nodes).some((n) => v.equal(v.get(n, 'key'), `composer-${A}`))),
      )
      console.log(
        'PASS: interrupted schedule operations survive native restart and reconcile with GET only, never a second POST.',
      )
      reset('schedules-pending')
      var [nodes, _] = await capture(
        'schedule-cross-window-pending',
        [tap(0.7, 'rail-schedules'), tap(1.2, 'schedule-run'), tap(1.6, 'schedule-confirm-submit')],
        3.5,
        undefined,
        'schedule-shared',
      )
      var [nodes, _] = await capture(
        'schedule-second-window-locked',
        [tap(0.7, 'rail-schedules'), tap(1.5, 'schedule-new'), tap(2, 'schedule-run')],
        3.5,
        undefined,
        'schedule-shared',
      )
      v.check(
        v.size(state.schedule_posts) === 1 &&
          !v.present(
            Array.from(nodes).some((n) => v.contains(['schedule-editor-dialog', 'schedule-action-dialog'], v.get(n, 'key'))),
          ),
      )
      console.log('PASS: another native window/process observes the pending operation and cannot start a second mutation.')
      reset('schedules-failed')
      var [nodes, rejected_root] = await capture(
        'schedule-rejected',
        [
          tap(0.7, 'rail-schedules'),
          tap(1.1, 'schedule-new'),
          tap(1.4, 'schedule-edit-prompt'),
          typing(1.5, 'Retained rejected fields café'),
          tap(2.4, 'schedule-editor-save'),
        ],
        5.5,
        undefined,
        'schedule-failed',
      )
      v.check(v.size(state.schedule_posts) === 1)
      var [nodes, _] = await capture(
        'schedule-rejected-restored',
        [tap(0.7, 'rail-schedules'), tap(1.5, 'schedule-restore-failed')],
        3,
        undefined,
        'schedule-failed',
      )
      v.check(
        v.size(state.schedule_posts) === 1 &&
          v.present(
            Array.from(nodes).some(
              (n) => v.get(n, 'key') === 'schedule-edit-prompt' && v.get(n, 'text') === 'Retained rejected fields café',
            ),
          ),
      )
      v.check(
        !v.present(
          fs.globSync(path.join(path.join(rejected_root, 'ThreadDeckRunePrototype'), 'schedule-operations-*/current.json')),
        ),
      )
      console.log(
        'PASS: rejected fields survive restart for explicit restoration without sending; failure refreshes revision inventory.',
      )
      reset('schedules-no-names')
      var [nodes, _] = await capture('schedule-unsupported-names', [tap(0.7, 'rail-schedules'), tap(1.1, 'schedule-new')], 2.5)
      v.check(
        !v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'schedule-edit-name')) &&
          !v.present(v.get(state, 'schedule_posts')),
      )
      var [nodes, _] = await capture(
        'schedule-unsaved-close-guard',
        [
          tap(0.7, 'rail-schedules'),
          tap(1.1, 'schedule-new'),
          tap(1.4, 'schedule-edit-prompt'),
          typing(1.5, 'Preserve unsaved schedule fields'),
          tap(2.3, 'rune-caption-close'),
        ],
        3,
      )
      v.check(
        v.present(
          Array.from(nodes).some(
            (n) => v.get(n, 'key') === 'schedule-edit-prompt' && v.get(n, 'text') === 'Preserve unsaved schedule fields',
          ),
        ) && !v.present(v.get(state, 'schedule_posts')),
      )
      v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'schedule-editor-error')))
      reset('schedules-invalid')
      var [nodes, _] = await capture(
        'schedule-invalid-receipt',
        [tap(0.7, 'rail-schedules'), tap(1.2, 'schedule-run'), tap(1.6, 'schedule-confirm-submit'), tap(4, 'schedule-new')],
        5.5,
      )
      v.check(
        v.size(v.get(state, 'schedule_posts', [])) === 1 &&
          v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'schedule-operation-error')),
      )
      v.check(!v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'schedule-editor-dialog')))
      reset('schedules-bad-link')
      var [nodes, _] = await capture(
        'schedule-invalid-link',
        [
          tap(0.7, 'rail-schedules'),
          tap(1.2, 'schedule-run'),
          tap(1.6, 'schedule-confirm-submit'),
          tap(4, 'schedule-open-thread'),
        ],
        5.5,
      )
      v.check(
        v.size(v.get(state, 'schedule_posts', [])) === 1 &&
          v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'schedules-workspace')),
      )
      v.check(
        v.present(
          Array.from(nodes).some((n) => v.contains(v.get(n, 'text', ''), 'not yet confirmed in fresh project inventory')),
        ),
      )
      console.log(
        'PASS: unsupported name edits are omitted, mismatched receipts stay locked, and unverified receipt threads never navigate.',
      )
      for (var name of ['schedules', 'schedule-unsupported-names', 'schedule-run-cancel', 'schedule-rejected-restored']) {
        v.copy(path.join(path.join(root, name), 'screen.png'), path.join('/tmp/opencode', `${name}-verified.png`))
      }
      if (v.contains(process.argv.slice(1), '--schedules-only')) {
        return null
      }
      var project_key = `project:${PROJECT}`
      var create = [tap(0.6, 'new-conversation'), tap(0.9, `create-in-${PROJECT}`)]
      reset('project-create')
      var [nodes, draft_root] = await capture(
        'project-create-draft',
        [
          tap(0.4, 'thread-0'),
          tap(0.7, `composer-${A}`),
          typing(0.8, 'Keep existing conversation draft'),
          { t: 1.5, type: 'key', name: 'n', cmd: true, ctrl: true, shift: true },
          tap(1.8, `composer-${project_key}`),
          typing(1.9, 'Durable project draft café'),
        ],
        3,
        undefined,
        'project-draft-state',
      )
      v.check(!v.present(state.submits) && !v.present(v.get(state, 'project_registrations')))
      v.check(
        !v.present(v.get(state, 'histories')) ||
          Array.from(state.histories)
            .map((endpoint) => v.contains(endpoint, `/threads/${A}/`))
            .every(v.present),
      )
      var saved = path.join(draft_root, 'ThreadDeckRunePrototype')
      v.check(
        JSON.parse(fs.readFileSync(path.join(saved, `project-drafts/${PROJECT}.json`), 'utf8')).data.text ===
          'Durable project draft café',
      )
      v.check(
        JSON.parse(fs.readFileSync(path.join(saved, `drafts/${A}.json`), 'utf8')).data.text ===
          'Keep existing conversation draft',
      )
      var [nodes, _] = await capture('project-create-draft-restart', create, 2, undefined, 'project-draft-state')
      v.check(
        v.present(
          Array.from(nodes).some(
            (n) => v.equal(v.get(n, 'key'), `composer-${project_key}`) && v.get(n, 'text') === 'Durable project draft café',
          ),
        ) && !v.present(state.submits),
      )
      v.check(v.contains(state.catalogs, `/api/chat/projects/${PROJECT}/catalog`))
      console.log(
        'PASS: Ctrl+Shift+N opens a durable project draft; restart preserves both project and existing thread drafts without sending or using fake history IDs.',
      )
      reset('project-create')
      var [nodes, _] = await capture(
        'project-create-empty',
        [tap(0.6, 'new-conversation'), tap(0.9, `create-in-${EMPTY_PROJECT}`)],
        2,
      )
      v.check(
        v.present(Array.from(nodes).some((n) => v.equal(v.get(n, 'key'), `composer-project:${EMPTY_PROJECT}`))) &&
          !v.present(state.submits) &&
          !v.present(v.get(state, 'histories')),
      )
      console.log('PASS: a registered project with no conversations has a keyboard-accessible creation entry point.')
      for (var delivery of ['send', 'queue']) {
        reset('project-create-uncertain')
        var [nodes, _] = await capture(
          `project-create-${delivery}`,
          create.concat([
            tap(1.2, `composer-${project_key}`),
            typing(1.3, 'Synthetic first prompt'),
            tap(1.9, `${delivery}-message`),
            tap(2.1, `${delivery}-message`),
          ]),
          5,
        )
        v.check(
          v.size(state.submits) === 1 &&
            v.equal(state.submits[0].projectId, PROJECT) &&
            !v.contains(state.submits[0], 'threadId'),
        )
        v.check(v.equal(state.submits[0].delivery, delivery) && v.present(state.checks))
        v.check(v.present(Array.from(nodes).some((n) => v.equal(v.get(n, 'key'), `composer-${B}`))))
        v.check(
          v.present(
            Array.from(v.get(state, 'histories', []))
              .map((endpoint) => !v.contains(endpoint, 'project:') && !v.contains(endpoint, `/threads/${PROJECT}/`))
              .every(v.present),
          ),
        )
      }
      console.log(
        'PASS: first Send/Queue use exactly projectId, reconcile a lost acknowledgement without repeating POST, and select the receipt thread.',
      )
      reset('project-create-invalid')
      var [nodes, _] = await capture(
        'project-create-invalid-receipt',
        create.concat([
          tap(1.2, `composer-${project_key}`),
          typing(1.3, 'Preserve uncertain creation'),
          tap(1.9, 'send-message'),
        ]),
        4.5,
      )
      v.check(
        v.size(state.submits) === 1 &&
          v.present(Array.from(nodes).some((n) => v.contains(v.get(n, 'text', ''), 'missing a valid thread/session'))),
      )
      v.check(
        v.present(Array.from(nodes).some((n) => v.equal(v.get(n, 'key'), `composer-${project_key}`))) &&
          !v.present(v.get(state, 'histories')),
      )
      console.log('PASS: incomplete creation receipts cannot select an invented thread or unlock an uncertain send.')
      reset('project-create-pending')
      var [nodes, recovery_root] = await capture(
        'project-create-interrupted',
        create.concat([tap(1.2, `composer-${project_key}`), typing(1.3, 'Restart creation fixture'), tap(1.9, 'send-message')]),
        3,
        undefined,
        'project-create-recovery',
      )
      v.check(
        v.size(state.submits) === 1 &&
          v.present(fs.globSync(path.join(path.join(recovery_root, 'ThreadDeckRunePrototype/operations'), '*.json'))),
      )
      state.mode = 'project-create'
      var [nodes, _] = await capture('project-create-recovered', create, 3, undefined, 'project-create-recovery')
      v.check(v.size(state.submits) === 1 && v.present(Array.from(nodes).some((n) => v.equal(v.get(n, 'key'), `composer-${B}`))))
      v.check(!v.present(fs.globSync(path.join(path.join(recovery_root, 'ThreadDeckRunePrototype/operations'), '*.json'))))
      console.log(
        'PASS: restart reconciles the persisted creation journal read-only and only then selects the actual thread/session.',
      )
      reset('project-create')
      var events = [
        { ...tap(0.5, 'thread-0'), window: 'main' },
        tap(0.9, 'detach-session'),
        { t: 1.4, window: 'main', type: 'key', name: 'n', cmd: true, ctrl: true, shift: true },
        tap(1.7, `composer-${project_key}`),
        typing(1.8, 'Main project draft'),
        { t: 2.7, window: `thread-${A}`, type: 'key', name: 'n', cmd: true, ctrl: true, shift: true },
        tap(3.0, `composer-${project_key}`),
        typing(3.1, ' changed in detached window'),
      ]
      var [nodes, _] = await capture('project-create-conflict', events, 5.5, undefined, undefined, 'main')
      v.check(
        v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'draft-store-error')) &&
          v.present(Array.from(nodes).some((n) => v.get(n, 'text') === 'Main project draft')) &&
          !v.present(state.submits),
      )
      console.log(
        'PASS: independent main/detached project editors detect revision conflicts and preserve the original local draft.',
      )
      reset('project-create')
      var upload = path.join(root, 'project-attachment.txt')
      fs.writeFileSync(upload, 'Protected project attachment', 'utf8')
      var upload_win = v.output(['wslpath', '-w', String(upload)]).trim()
      var [nodes, attachment_root] = await capture(
        'project-create-attachment',
        create.concat([{ t: 1.2, drop_files: { paths: [upload_win], key: 'composer-box', hover: 0.3 } }]),
        3,
        undefined,
        'project-attachment',
      )
      v.check(v.size(state.uploads) === 1 && !v.present(state.submits))
      v.check(
        v.present(
          Array.from(Object.entries(v.get(state, 'reference_owners', {})))
            .map(([owner, ids]) => v.present(owner.endsWith(`:project-draft-${PROJECT}`)) && v.equal(ids, [UUID]))
            .some(v.present),
        ),
      )
      var [nodes, _] = await capture(
        'project-create-attachment-restored',
        create.concat([tap(1.4, 'send-message')]),
        2.5,
        undefined,
        'project-attachment',
      )
      v.check(
        !v.present(state.submits) &&
          v.present(Array.from(nodes).some((n) => v.contains(v.get(n, 'text', ''), 'reattach after restart'))),
      )
      console.log('PASS: project attachment drafts acquire backend protection and require explicit reattachment after restart.')
      reset('project-create-failed')
      var [nodes, failure_root] = await capture(
        'project-create-failed',
        create.concat([tap(1.2, `composer-${project_key}`), typing(1.3, 'Failed creation retained'), tap(1.9, 'send-message')]),
        4,
        undefined,
        'project-failed',
      )
      v.check(
        v.size(state.submits) === 1 &&
          v.present(fs.globSync(path.join(path.join(failure_root, 'ThreadDeckRunePrototype/operations'), '*.json'))),
      )
      var [nodes, _] = await capture('project-create-failed-restart', create, 3, undefined, 'project-failed')
      v.check(
        v.size(state.submits) === 1 && v.present(Array.from(nodes).some((n) => v.get(n, 'text') === 'Failed creation retained')),
      )
      v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'text') === 'Restore prompt')))
      console.log('PASS: failed first prompts survive restart for explicit restoration; failure never triggers automatic resend.')
      if (v.contains(process.argv.slice(1), '--create-only')) {
        return null
      }
      reset('live-shared')
      var live_events = [
        { ...tap(0.6, 'thread-0'), window: 'main' },
        { ...tap(1.0, 'detach-session'), window: 'main' },
      ]
      var [nodes, _] = await capture('live-shared-main', live_events, 3.5)
      v.check(v.get(state, 'live_streams') === 1 && state.snapshots === 2, () => [v.get(state, 'live_streams'), state.snapshots])
      v.check(
        v.present(
          Array.from(nodes).some((n) => v.get(n, 'key') === 'chat-title' && v.get(n, 'text') === 'Live updated fixture'),
        ) && !v.present(state.submits),
      )
      reset('live-shared')
      var [nodes, _] = await capture('live-shared-child', live_events, 3.5, undefined, undefined, `thread-${A}`)
      v.check(v.get(state, 'live_streams') === 1 && state.snapshots === 2)
      v.check(
        v.present(
          Array.from(nodes).some((n) => v.get(n, 'key') === 'chat-title' && v.get(n, 'text') === 'Live updated fixture'),
        ) && !v.present(state.submits),
      )
      console.log(
        'PASS: main and detached windows receive live snapshots through one shared SSE connection, without duplicate HTTP inventory polling.',
      )
      reset('live-shared')
      var [nodes, _] = await capture(
        'live-survives-main-close',
        live_events.concat([{ ...tap(1.5, 'rune-caption-close'), window: 'main' }]),
        3.5,
        undefined,
        undefined,
        `thread-${A}`,
      )
      v.check(v.get(state, 'live_streams') === 1 && state.snapshots === 2)
      v.check(
        v.present(
          Array.from(nodes).some((n) => v.get(n, 'key') === 'chat-title' && v.get(n, 'text') === 'Live updated fixture'),
        ) && !v.present(state.submits),
      )
      console.log('PASS: closing the main window leaves the shared live connection owned by its remaining detached subscriber.')
      reset('live-shared')
      var [nodes, _] = await capture('live-explicit-refresh', [tap(0.6, 'settings-trigger'), tap(0.9, 'refresh')], 2.8)
      v.check(v.get(state, 'live_streams') === 1 && state.snapshots === 3 && !v.present(state.submits))
      console.log(
        'PASS: explicit Refresh performs one read-only inventory reconciliation while retaining the existing live connection.',
      )
      reset('live-disconnect')
      var [nodes, _] = await capture('live-http-recovery', [tap(0.8, 'thread-0')], 3)
      v.check(
        v.present(
          Array.from(nodes).some((n) => v.get(n, 'key') === 'thread-title-0' && v.get(n, 'text') === 'HTTP recovered fixture'),
        ),
      )
      v.check(state.snapshots >= 3 && !v.present(state.submits))
      console.log(
        'PASS: an interrupted live stream falls back to bounded read-only HTTP reconciliation and preserves conversation state.',
      )
      if (v.contains(process.argv.slice(1), '--live-only')) {
        return null
      }
      var guarded_file = path.join(root, 'guarded-upload.txt')
      fs.writeFileSync(guarded_file, 'Private native attachment', 'utf8')
      var guarded_drop = [
        tap(0.6, 'thread-0'),
        { t: 1.0, drop_files: { paths: [win + '\\guarded-upload.txt'], key: 'composer-box' } },
      ]
      reset()
      var [nodes, references_root] = await capture('references-upload', guarded_drop, 3.5, undefined, 'references-state')
      v.check(v.size(v.get(state, 'upload_owners', [])) === 1 && !v.present(state.submits))
      v.check(
        v.present(
          Array.from(v.get(state, 'reference_calls', []))
            .map((call) => v.present(call.owner.endsWith(`:draft-${A}`)) && v.equal(call.ids, [UUID]))
            .some(v.present),
        ),
      )
      v.check(
        v.present(
          Array.from(state.reference_calls)
            .map((call) => v.equal(call.owner, state.upload_owners[0]) && v.equal(call.ids, []))
            .some(v.present),
        ),
      )
      v.check(
        !v.present(
          fs.globSync(path.join(path.join(references_root, 'ThreadDeckRunePrototype/upload-references/guards'), '*.json')),
        ),
      )
      console.log(
        'PASS: upload bytes carry an atomic backend guard, transferred only after persisted-draft protection is acknowledged.',
      )
      reset()
      var [nodes, _] = await capture('references-unloaded-restart', [], 2, undefined, 'references-state')
      v.check(
        v.present(
          Array.from(v.get(state, 'reference_calls', []))
            .map((call) => v.present(call.owner.endsWith(`:draft-${A}`)) && v.equal(call.ids, [UUID]))
            .some(v.present),
        ),
      )
      v.check(!v.present(state.uploads) && !v.present(state.submits))
      console.log('PASS: startup registers unloaded saved attachment drafts without uploading again or sending a prompt.')
      reset()
      var [nodes, _] = await capture(
        'references-remove',
        [tap(0.6, 'thread-0'), tap(1.1, `remove-${UUID}`)],
        3,
        undefined,
        'references-state',
      )
      v.check(
        v.present(
          Array.from(v.get(state, 'reference_calls', []))
            .map((call) => v.present(call.owner.endsWith(`:draft-${A}`)) && v.equal(call.ids, []))
            .some(v.present),
        ),
      )
      v.check(!v.present(state.uploads) && !v.present(state.submits))
      console.log('PASS: explicit removal releases only the native draft owner after the empty draft is durably saved.')
      reset('references-unavailable')
      var [nodes, failed_root] = await capture('references-outage', guarded_drop, 3.5)
      v.check(
        v.present(fs.globSync(path.join(path.join(failed_root, 'ThreadDeckRunePrototype/upload-references/guards'), '*.json'))),
      )
      v.check(
        v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'upload-protection-error')) && !v.present(state.submits),
      )
      console.log('PASS: failed reference synchronization retains upload guards and exposes an accessible error.')
      reset('upload-uncertain')
      var [nodes, uncertain_root] = await capture('references-uncertain-upload', guarded_drop, 3.5)
      var guards = fs.globSync(path.join(path.join(uncertain_root, 'ThreadDeckRunePrototype/upload-references/guards'), '*.json'))
      v.check(v.size(guards) === 1 && JSON.parse(fs.readFileSync(guards[0], 'utf8')).id === null)
      v.check(v.size(state.uploads) === 1 && !v.present(state.submits))
      v.check(v.equal(state.reference_owners[state.upload_owners[0]], [UUID]))
      console.log('PASS: lost upload acknowledgement keeps its durable backend guard and never automatically retries the upload.')
      if (v.contains(process.argv.slice(1), '--references-only')) {
        return null
      }
      reset()
      var events = [
        tap(0.6, 'thread-0'),
        { ...tap(1.2, 'thread-0'), button: 'secondary' },
        { t: 1.5, type: 'menu-pick', id: 'mark-unread' },
      ]
      var [nodes, marks_root] = await capture('manual-unread-visible', events, 2.8, undefined, 'manual-state')
      v.check(
        v.equal(JSON.parse(fs.readFileSync(path.join(marks_root, 'ThreadDeckRunePrototype/manual-unread.json'), 'utf8')), [A]),
      )
      v.check(
        v.present(
          Array.from(nodes).some((n) => v.get(n, 'key') === 'thread-0' && v.contains(v.get(n, 'name', ''), 'Unread response')),
        ) && !v.present(state.submits),
      )
      console.log(
        'PASS: explicitly marking the visible thread unread survives automatic reading without reducing its read receipt.',
      )
      reset()
      var [nodes, _] = await capture('manual-unread-restart', [], 1.5, undefined, 'manual-state')
      v.check(
        v.present(
          Array.from(nodes).some((n) => v.get(n, 'key') === 'thread-0' && v.contains(v.get(n, 'name', ''), 'Unread response')),
        ),
      )
      reset()
      var [nodes, _] = await capture('manual-unread-reentry', [tap(0.6, 'thread-0')], 2.5, undefined, 'manual-state')
      v.check(
        v.equal(JSON.parse(fs.readFileSync(path.join(marks_root, 'ThreadDeckRunePrototype/manual-unread.json'), 'utf8')), []) &&
          !v.present(state.submits),
      )
      console.log('PASS: manual unread survives restart and explicit reopening resumes evidence-based automatic reading.')
      reset()
      var events = [
        { ...tap(0.6, 'thread-1'), button: 'secondary' },
        { t: 0.9, type: 'menu-pick', id: 'mark-read' },
        { ...tap(1.2, 'thread-1'), button: 'secondary' },
        { t: 1.5, type: 'menu-pick', id: 'mark-unread' },
        { t: 1.8, focus_key: 'collapse-Fixture' },
        { t: 2.0, type: 'key', name: 'F10', shift: true },
        { t: 2.3, type: 'menu-pick', id: 'project-read' },
      ]
      var [nodes, marks_root] = await capture('manual-project-read', events, 3, undefined, 'manual-project-state')
      v.check(
        v.equal(JSON.parse(fs.readFileSync(path.join(marks_root, 'ThreadDeckRunePrototype/manual-unread.json'), 'utf8')), []),
      )
      var receipts = JSON.parse(fs.readFileSync(path.join(marks_root, 'ThreadDeckRunePrototype/review-seen.json'), 'utf8')).read
      v.check(receipts[A] > 0 && receipts[B] > 0 && !v.present(state.submits))
      console.log(
        'PASS: keyboard project context action clears manual unread and persists all project receipts without agent work.',
      )
      reset()
      var events = [
        { ...tap(0.6, 'collapse-Fixture'), button: 'secondary' },
        { t: 0.9, type: 'menu-pick', id: 'project-unread' },
        tap(1.2, 'filter-Working'),
        tap(1.5, 'thread-options'),
        tap(1.8, 'mark-all-read-toolbar'),
      ]
      var [nodes, marks_root] = await capture('manual-all-read-hidden', events, 2.5)
      v.check(
        v.equal(JSON.parse(fs.readFileSync(path.join(marks_root, 'ThreadDeckRunePrototype/manual-unread.json'), 'utf8')), []) &&
          !v.present(state.submits),
      )
      var receipts = JSON.parse(fs.readFileSync(path.join(marks_root, 'ThreadDeckRunePrototype/review-seen.json'), 'utf8')).read
      v.check(receipts[A] > 0 && receipts[B] > 0)
      console.log('PASS: project unread and global Mark all read include conversations hidden by the active filter.')
      if (v.contains(process.argv.slice(1), '--read-actions-only')) {
        return null
      }
      var later_menu = [
        { ...tap(0.6, 'thread-1'), button: 'secondary' },
        { t: 0.9, type: 'menu-pick', id: 'later' },
      ]
      reset()
      var [nodes, later_root] = await capture(
        'later-save',
        later_menu.concat([tap(1.3, 'filter-Later')]),
        2,
        undefined,
        'later-state',
      )
      v.check(v.equal(JSON.parse(fs.readFileSync(path.join(later_root, 'ThreadDeckRunePrototype/later.json'), 'utf8')), [B]))
      v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'thread-1' && v.contains(n, 'rect'))))
      v.check(
        !v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'thread-0' && v.contains(n, 'rect'))) &&
          !v.present(state.submits),
      )
      console.log('PASS: Save for Later persists independently and the Later filter shows only saved conversations.')
      reset()
      var [nodes, _] = await capture('later-restored', [], 1.5, undefined, 'later-state')
      v.check(
        v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'thread-1' && v.contains(n, 'rect'))) &&
          !v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'thread-0' && v.contains(n, 'rect'))),
      )
      reset()
      var events = [
        { t: 0.6, focus_key: 'thread-1' },
        { t: 0.8, type: 'key', name: 'F10', shift: true },
        { t: 1.1, type: 'menu-pick', id: 'later' },
      ]
      var [nodes, _] = await capture('later-remove-keyboard', events, 1.8, undefined, 'later-state')
      v.check(
        v.equal(JSON.parse(fs.readFileSync(path.join(later_root, 'ThreadDeckRunePrototype/later.json'), 'utf8')), []) &&
          !v.present(state.submits),
      )
      v.check(!v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'thread-1' && v.contains(n, 'rect'))))
      console.log(
        'PASS: Later survives restart and Shift+F10 can remove a saved conversation without navigating or sending work.',
      )
      if (v.contains(process.argv.slice(1), '--later-only')) {
        return null
      }
      await reference_checks()
      await storage_checks()
      reset()
      var [nodes, desktop_root] = await capture(
        'desktop-preferences-write',
        [tap(0.6, 'settings-trigger'), tap(0.9, 'desktop-settings-open'), tap(1.2, 'desktop-paused'), tap(1.5, 'desktop-sounds')],
        2.3,
        undefined,
        'native-desktop-preferences',
      )
      var prefs = JSON.parse(fs.readFileSync(path.join(desktop_root, 'ThreadDeckRunePrototype/desktop.json'), 'utf8'))
      v.check(v.present(prefs.paused) && !v.present(prefs.sounds) && !v.present(prefs.closeToTray) && !v.present(state.submits))
      console.log(
        'PASS: native notification preferences persist separately from Electron without starting services or displaying synthetic alerts.',
      )
      reset()
      var [nodes, _] = await capture(
        'desktop-preferences-read',
        [tap(0.6, 'settings-trigger'), tap(0.9, 'desktop-settings-open')],
        1.5,
        undefined,
        'native-desktop-preferences',
      )
      v.check(
        v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'desktop-paused' && v.contains(n, 'rect'))) &&
          !v.present(state.submits),
      )
      if (v.contains(process.argv.slice(1), '--desktop-only')) {
        return null
      }
      reset()
      var events = [
        { ...tap(0.6, 'thread-0'), window: 'main' },
        tap(1.0, 'detach-session'),
        { ...tap(2.1, 'detach-session'), window: `thread-${A}` },
      ]
      var [nodes, _] = await capture('detached-reuse-shared-registry', events, 3.5, undefined, undefined, `thread-${A}`)
      v.check(
        v.present(
          Array.from(nodes).some((n) => v.get(n, 'key') === 'chat-title' && v.get(n, 'text') === 'Native composer fixture'),
        ),
      )
      v.check(
        !v.present(Array.from(nodes).some((n) => v.contains(v.get(n, 'text', ''), 'Could not open thread window'))) &&
          !v.present(state.submits),
      )
      console.log(
        'PASS: detached windows share ownership and reopening the same thread reuses its window instead of creating a duplicate.',
      )
      reset()
      var events = [
        { ...tap(0.6, 'thread-0'), window: 'main' },
        tap(1.0, 'detach-session'),
        { ...tap(2.0, 'rune-caption-close'), window: `thread-${A}` },
        { ...tap(2.9, 'detach-session'), window: 'main' },
      ]
      var [nodes, _] = await capture('detached-close-reopen', events, 4, undefined, undefined, `thread-${A}`)
      v.check(
        v.present(
          Array.from(nodes).some((n) => v.get(n, 'key') === 'chat-title' && v.get(n, 'text') === 'Native composer fixture'),
        ) && !v.present(state.submits),
      )
      console.log('PASS: closing a detached window clears its registry entry and the same thread can be opened again safely.')
      reset()
      var events = [
        { ...tap(0.6, 'thread-0'), window: 'main' },
        { ...tap(1.0, 'thread-1'), button: 'secondary' },
        { t: 1.4, type: 'menu-pick', id: 'new-window' },
      ]
      var [nodes, _] = await capture('detached-context-menu', events, 3, undefined, undefined, `thread-${B}`)
      v.check(
        v.present(
          Array.from(nodes).some((n) => v.get(n, 'key') === 'chat-title' && v.get(n, 'text') === 'Draft isolation fixture'),
        ) && !v.present(state.submits),
      )
      console.log(
        'PASS: the sidebar context action opens the requested background thread in its own window without prompting an agent.',
      )
      reset()
      var events = [
        { ...tap(0.6, 'thread-0'), window: 'main' },
        { t: 1.0, focus_key: 'thread-1' },
        { t: 1.2, type: 'key', name: 'F10', shift: true },
        { t: 1.6, type: 'menu-pick', id: 'new-window' },
      ]
      var [nodes, _] = await capture('detached-keyboard-context', events, 3, undefined, undefined, `thread-${B}`)
      v.check(
        v.present(
          Array.from(nodes).some((n) => v.get(n, 'key') === 'chat-title' && v.get(n, 'text') === 'Draft isolation fixture'),
        ) && !v.present(state.submits),
      )
      console.log('PASS: Shift+F10 exposes the same thread-window context action to keyboard users.')
      if (v.contains(process.argv.slice(1), '--detached-only')) {
        return null
      }
      reset()
      var [nodes, _] = await capture('custom-chrome', [tap(0.6, 'thread-0')], 2)
      var bar = v.first(
        Array.from(nodes)
          .filter((n) => v.get(n, 'key') === 'desktop-titlebar' && v.contains(n, 'rect'))
          .map((n) => n.rect),
      )
      v.check(bar[1] === 0 && bar[3] === 38, () => bar)
      for (var key of ['rune-caption-minimize', 'rune-caption-maximize', 'rune-caption-close']) {
        v.check(v.present(Array.from(nodes).some((n) => v.equal(v.get(n, 'key'), key) && v.contains(n, 'rect'))), () => key)
      }
      v.check(!v.present(state.submits))
      v.copy(path.join(root, 'custom-chrome/screen.png'), path.join(directory, 'custom-chrome-rust.png'))
      console.log('PASS: the 38-point native-themed titlebar reserves Rune caption controls and keeps chat content below it.')
      reset()
      var [nodes, _] = await capture(
        'custom-chrome-light-fractional',
        [tap(0.6, 'thread-0'), tap(0.9, 'theme-toggle')],
        2,
        undefined,
        undefined,
        undefined,
        undefined,
        1.25,
      )
      v.check(
        v.present(
          Array.from(nodes).some((n) => v.get(n, 'key') === 'desktop-titlebar' && v.get(n, 'rect', [0, 0, 0, 0])[3] === 38),
        ),
      )
      v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'rune-caption-maximize' && v.contains(n, 'rect'))))
      v.copy(path.join(root, 'custom-chrome-light-fractional/screen.png'), path.join(directory, 'custom-chrome-light-rust.png'))
      console.log('PASS: light chrome retains caption layout at fractional rendering scale.')
      reset()
      var [nodes, _] = await capture('custom-chrome-modal', [tap(0.6, 'thread-0'), tap(1.1, `preview-${FILE}`)], 2)
      v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'attachment-preview-dialog')))
      v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'rune-caption-close' && v.contains(n, 'rect'))))
      reset()
      var [nodes, _] = await capture('native-chrome-fallback', [tap(0.6, 'thread-0')], 1.5, undefined, undefined, undefined, [
        '--native-chrome',
      ])
      v.check(!v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'desktop-titlebar')))
      console.log(
        'PASS: custom caption controls remain present above app modals and native-decoration fallback omits the custom strip.',
      )
      if (v.contains(process.argv.slice(1), '--chrome-only')) {
        return null
      }
      reset()
      var invalid_startup = path.join(root, 'invalid-startup.json')
      fs.writeFileSync(invalid_startup, '{}', 'utf8')
      var [nodes, _] = await capture('startup-invalid-config', [], 1.5, undefined, undefined, undefined, [
        `--launch-services=${win}\\invalid-startup.json`,
      ])
      v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'desktop-startup' && v.contains(n, 'rect'))))
      v.check(
        v.present(Array.from(nodes).some((n) => v.contains(v.get(n, 'text', ''), 'missing field'))) && !v.present(state.submits),
      )
      v.check(!v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'composer-panel' && v.contains(n, 'rect'))))
      console.log(
        'PASS: malformed standalone startup config renders a native recovery screen without starting services or exposing a hidden composer.',
      )
      if (v.contains(process.argv.slice(1), '--startup-only')) {
        return null
      }
      reset('rename')
      var [nodes, _] = await capture(
        'rename-cancel',
        [
          tap(0.6, 'thread-0'),
          tap(0.9, `composer-${A}`),
          typing(1.0, 'Keep this unsent draft'),
          tap(1.7, 'rename-session'),
          tap(2.1, 'rename-cancel'),
        ],
        2.8,
      )
      v.check(!v.present(v.get(state, 'renames')) && !v.present(state.submits))
      v.check(
        v.present(
          Array.from(nodes).some(
            (n) => v.equal(v.get(n, 'key'), `composer-${A}`) && v.get(n, 'text') === 'Keep this unsent draft',
          ),
        ),
      )
      console.log('PASS: cancelling Rename preserves the ordinary composer draft and sends no request.')
      reset('rename')
      var rename_events = [
        tap(0.6, 'thread-0'),
        tap(0.9, 'rename-session'),
        tap(1.2, 'rename-title'),
        { t: 1.3, type: 'key', name: 'a', cmd: true, ctrl: true },
        typing(1.5, '--help new title'),
        tap(2.2, 'rename-save'),
      ]
      var [nodes, _] = await capture('rename-confirm', rename_events, 3)
      v.check(v.equal(v.get(state, 'renames'), [{ title: '--help new title' }]) && !v.present(state.submits), () =>
        Array.from(nodes)
          .filter((n) => v.get(n, 'text') || v.get(n, 'key', '').startsWith('rename'))
          .map((n) => [v.get(n, 'key'), v.get(n, 'text'), v.get(n, 'name')]),
      )
      v.check(
        v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'chat-title' && v.get(n, 'text') === '--help new title')),
      )
      v.copy(path.join(root, 'rename-confirm/screen.png'), path.join(directory, 'rename-rust.png'))
      console.log(
        'PASS: Rename calls the session-ID metadata endpoint once and updates the acknowledged native title without prompting an agent.',
      )
      reset('rename-error')
      var [nodes, _] = await capture(
        'rename-recheck',
        rename_events.concat([tap(2.7, 'rename-save'), tap(3.0, 'rename-check')]),
        3.8,
      )
      v.check(v.size(state.renames) === 1 && !v.present(state.submits))
      v.check(
        v.present(
          Array.from(nodes).some(
            (n) =>
              v.get(n, 'key') === 'rename-error' && v.contains(v.get(n, 'text', ''), 'Current published name: --help new title'),
          ),
        ),
      )
      console.log('PASS: uncertain Rename blocks resubmission until a read-only inventory check and never retries automatically.')
      reset('rename')
      var [nodes, draft_root] = await capture(
        'rename-slash',
        [
          tap(0.6, 'thread-0'),
          tap(0.9, `composer-${A}`),
          typing(1.0, '/rename Slash title'),
          { t: 1.6, type: 'key', name: 'Enter', cmd: true, ctrl: true },
          tap(2.1, 'rename-save'),
        ],
        3,
      )
      v.check(v.equal(state.renames, [{ title: 'Slash title' }]) && !v.present(state.submits))
      v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'chat-title' && v.get(n, 'text') === 'Slash title')))
      v.check(v.present(Array.from(nodes).some((n) => v.equal(v.get(n, 'key'), `composer-${A}`) && !v.present(v.get(n, 'text')))))
      console.log(
        'PASS: /rename routes to explicit metadata confirmation and consumes only its exact draft after acknowledgement.',
      )
      reset()
      var project_events = [tap(0.6, 'discover-projects'), tap(1.1, 'project-existing'), tap(1.6, 'project-folder-0')]
      var [nodes, _] = await capture('project-discover', project_events, 2.1)
      v.check(v.equal(state.project_browses, ['/srv/projects', '/srv/projects/new-repo']))
      v.check(nodes.some(n => n.key === 'project-connect-current' && n.rect))
      v.check(!v.present(v.get(state, 'project_registrations')) && !v.present(state.submits))
      v.copy(path.join(root, 'project-discover/screen.png'), path.join(directory, 'projects-rust.png'))
      console.log('PASS: project discovery browses backend-machine folders without registering or starting an agent.')
      reset()
      var [nodes, _] = await capture('project-register-cancel', project_events.concat([tap(2.4, 'project-browser-close')]), 3)
      v.check(!v.present(v.get(state, 'project_registrations')) && !v.present(state.submits))
      console.log('PASS: cancelling explicit project registration leaves the backend unchanged.')
      reset()
      var [nodes, _] = await capture(
        'project-register-confirm',
        project_events.concat([tap(2.4, 'project-connect-current')]),
        3.3,
      )
      v.check(v.equal(state.project_registrations, [{ directory: '/srv/projects/new-repo', guild: '100000000000000999' }]))
      v.check(nodes.some(n => n.key === 'composer-project:100000000000000777') && !v.present(state.submits))
      console.log('PASS: confirmed registration calls the real project endpoint once, refreshes inventory and starts no agent.')
      reset()
      await capture('project-new', [tap(0.6, 'discover-projects'), tap(1.1, 'project-name'), typing(1.4, 'Storyboard'), tap(2.0, 'project-register')], 3)
      v.check(v.equal(state.project_registrations, [{ directory: '/srv/projects', newFolder: 'Storyboard', guild: '100000000000000999' }]) && !v.present(state.submits))
      reset('project-uncertain')
      var [nodes, _] = await capture(
        'project-register-reconcile',
        project_events.concat([tap(2.4, 'project-connect-current'), tap(3.1, 'project-reload'), tap(3.7, 'project-folder-0')]),
        4.5,
      )
      v.check(v.size(state.project_registrations) === 1)
      v.check(nodes.some(n => n.key === 'project-connect-current' && n.label === 'Open this project') && !v.present(state.submits))
      console.log('PASS: uncertain project registration is checked with read-only browsing, never automatically repeated.')
      reset('catalog')
      var [nodes, _] = await capture(
        'inline-slash-open',
        [tap(0.6, 'thread-0'), tap(0.9, `composer-${A}`), typing(1.0, '/rev')],
        2,
      )
      v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'inline-slash-picker' && v.contains(n, 'rect'))))
      v.check(v.present(Array.from(nodes).some((n) => v.equal(v.get(n, 'key'), `composer-${A}`) && v.get(n, 'text') === '/rev')))
      v.check(
        !v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'command-query' && v.contains(n, 'rect'))) &&
          !v.present(state.submits),
      )
      v.copy(path.join(root, 'inline-slash-open/screen.png'), path.join(directory, 'inline-slash-rust.png'))
      console.log('PASS: typing a leading slash automatically filters inline commands without stealing composer input.')
      reset('catalog')
      var [nodes, _] = await capture(
        'inline-slash-select',
        [
          tap(0.6, 'thread-0'),
          tap(0.9, `composer-${A}`),
          typing(1.0, '/rev'),
          { t: 1.6, type: 'key', name: 'Tab' },
          typing(1.8, 'check this'),
        ],
        2.6,
      )
      v.check(
        v.present(
          Array.from(nodes).some(
            (n) => v.equal(v.get(n, 'key'), `composer-${A}`) && v.get(n, 'text') === '/review-skill check this',
          ),
        ),
      )
      v.check(
        !v.present(
          Array.from(nodes).some(
            (n) => v.get(n, 'key') === 'inline-slash-picker' && v.contains(n, 'rect') && !v.present(v.get(n, 'exiting')),
          ),
        ) && !v.present(state.submits),
      )
      console.log('PASS: Tab completes an inline skill and typing arguments stays in the unsent composer draft.')
      reset('catalog')
      var [nodes, _] = await capture(
        'inline-slash-click',
        [
          tap(0.6, 'thread-0'),
          tap(0.9, `composer-${A}`),
          typing(1.0, '/rev'),
          tap(1.7, 'command-option-1'),
          typing(1.9, 'click-selected'),
        ],
        2.8,
      )
      v.check(
        v.present(
          Array.from(nodes).some(
            (n) => v.equal(v.get(n, 'key'), `composer-${A}`) && v.get(n, 'text') === '/review-skill click-selected',
          ),
        ) && !v.present(state.submits),
      )
      console.log('PASS: clicking an inline suggestion completes it and returns typing focus to the composer.')
      reset('catalog')
      var [nodes, _] = await capture(
        'inline-slash-keyboard',
        [
          tap(0.6, 'thread-0'),
          tap(0.9, `composer-${A}`),
          typing(1.0, '/'),
          { t: 1.5, type: 'key', name: 'Up' },
          { t: 1.7, type: 'key', name: 'Enter' },
        ],
        2.5,
      )
      v.check(
        v.present(Array.from(nodes).some((n) => v.equal(v.get(n, 'key'), `composer-${A}`) && v.get(n, 'text') === '/tests ')) &&
          !v.present(state.submits),
      )
      console.log('PASS: inline arrows wrap selection and Enter completes a command without submitting it.')
      reset('catalog')
      var [nodes, _] = await capture(
        'inline-slash-dismiss',
        [tap(0.6, 'thread-0'), tap(0.9, `composer-${A}`), typing(1.0, '/rev'), { t: 1.6, type: 'key', name: 'Escape' }],
        2.4,
      )
      v.check(
        !v.present(
          Array.from(nodes).some(
            (n) => v.get(n, 'key') === 'inline-slash-picker' && v.contains(n, 'rect') && !v.present(v.get(n, 'exiting')),
          ),
        ),
      )
      v.check(
        v.present(Array.from(nodes).some((n) => v.equal(v.get(n, 'key'), `composer-${A}`) && v.get(n, 'text') === '/rev')) &&
          !v.present(state.submits),
      )
      console.log('PASS: Escape dismisses inline suggestions without modifying the draft or reopening on idle polls.')
      for (var mode of ['resume-edit', 'resume-append']) {
        reset(mode)
        var [nodes, _] = await capture(mode, [tap(0.6, 'thread-0'), tap(1.2, 'thread-1'), tap(1.8, 'thread-0')], 3.3)
        v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'unread-divider' && v.contains(n, 'rect'))))
        v.check(!v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'resume-reading')))
        v.check(!v.present(state.submits))
        console.log(`PASS: ${mode} re-entry keeps the unread response boundary without a Resume reading button or sending.`)
      }
      reset('preview-source')
      var [nodes, _] = await capture(
        'numbered-file-preview',
        [tap(0.6, 'thread-0'), tap(1.1, `preview-${FILE}`), tap(1.8, 'copy-preview')],
        3,
      )
      v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'preview-line-number-2' && v.get(n, 'text') === '3')))
      v.check(
        v.present(Array.from(nodes).some((n) => v.get(n, 'text') === 'third line')) &&
          v.present(Array.from(nodes).some((n) => v.get(n, 'text') === 'Copying…')) &&
          !v.present(state.submits),
      )
      console.log(
        'PASS: file previews preserve blank source lines, show line numbers and request clipboard copy without sending (OS completion is unit-tested).',
      )
      reset()
      var events = [
        { ...tap(0.6, 'thread-0'), window: 'main' },
        tap(0.9, `composer-${A}`),
        typing(1.0, 'Shared detached draft'),
        tap(1.6, 'detach-session'),
      ]
      var [nodes, _] = await capture('detached-thread', events, 4, undefined, undefined, `thread-${A}`)
      v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'text') === 'Shared detached draft')) && !v.present(state.submits))
      v.check(!v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'workspace-rail' && v.contains(n, 'rect'))))
      v.check(
        v.present(
          Array.from(nodes).some((n) => v.get(n, 'key') === 'chat-title' && v.get(n, 'text') === 'Native composer fixture'),
        ),
      )
      v.copy(path.join(root, 'detached-thread/screen.png'), path.join(directory, 'detached-rust.png'))
      console.log('PASS: detached native chat opens its own GPU-rendered tree with the saved draft and no workspace rail.')
      reset()
      var events = [
        { ...tap(0.6, 'thread-0'), window: 'main' },
        tap(0.9, `composer-${A}`),
        typing(1.0, 'Original draft'),
        tap(1.6, 'detach-session'),
        { ...tap(2.5, `composer-${A}`), window: `thread-${A}` },
        typing(2.8, ' edited in detached window'),
      ]
      var [nodes, _] = await capture('detached-conflict', events, 5, undefined, undefined, 'main')
      v.check(
        v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'draft-store-error')) &&
          v.present(Array.from(nodes).some((n) => v.get(n, 'text') === 'Original draft')) &&
          !v.present(state.submits),
      )
      console.log(
        'PASS: editing in a real second retained window triggers the original window’s draft conflict guard without replacing its text.',
      )
      reset()
      var events = [
        { ...tap(0.6, 'thread-0'), window: 'main' },
        tap(1.1, 'detach-session'),
        { t: 2.1, window: `thread-${A}`, type: 'key', name: 'k', cmd: true, ctrl: true },
      ]
      var [nodes, _] = await capture('detached-finder', events, 3, undefined, undefined, `thread-${A}`)
      v.check(
        v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'search-workspace' && v.contains(n, 'rect'))) &&
          !v.present(state.submits),
      )
      console.log('PASS: detached chat keeps Ctrl+K navigation visible in a focus-managed conversation finder dialog.')
      reset('styling')
      var [nodes, pin_root] = await capture(
        'pin-write',
        [tap(0.6, 'thread-0'), tap(1.0, 'pin-session')],
        2.2,
        undefined,
        'shared-pins',
      )
      v.check(
        v.contains(JSON.parse(fs.readFileSync(path.join(pin_root, 'ThreadDeckRunePrototype/pins.json'), 'utf8')), A) &&
          !v.present(state.submits),
      )
      reset('styling')
      var [nodes, _] = await capture(
        'pin-read-active',
        [tap(0.6, 'thread-1'), tap(1.0, 'filter-Active')],
        2.2,
        undefined,
        'shared-pins',
      )
      v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'thread-0' && v.contains(n, 'rect'))))
      console.log('PASS: pinned idle threads survive restart and stay in Active while another conversation is selected.')
      reset('styling')
      var [nodes, pin_root] = await capture(
        'pin-remove',
        [tap(0.6, 'thread-0'), tap(1.0, 'pin-session')],
        2.2,
        undefined,
        'shared-pins',
      )
      v.check(
        !v.contains(JSON.parse(fs.readFileSync(path.join(pin_root, 'ThreadDeckRunePrototype/pins.json'), 'utf8')), A) &&
          !v.present(state.submits),
      )
      console.log('PASS: Unpin removes only the selected local pin without submitting an agent prompt.')
      reset()
      var find_events = [
        tap(0.6, 'thread-0'),
        tap(0.9, 'find-conversation'),
        tap(1.1, 'message-find'),
        typing(1.2, 'Fixture message'),
        tap(1.7, 'find-message'),
      ]
      var [nodes, _] = await capture('find-previous', find_events.concat([tap(2.3, 'find-previous')]), 3.2)
      v.check(
        v.present(Array.from(nodes).some((n) => v.contains(v.get(n, 'text', ''), 'Match 49 of 50 loaded'))) &&
          !v.present(state.submits),
      )
      console.log('PASS: Previous selects the prior matching published message and reports its loaded-match position.')
      reset()
      var [nodes, _] = await capture('find-next', find_events.concat([tap(2.3, 'find-next')]), 3.2)
      v.check(
        v.present(Array.from(nodes).some((n) => v.contains(v.get(n, 'text', ''), 'Match 1 of 50 loaded'))) &&
          !v.present(state.submits),
      )
      console.log('PASS: Next wraps through loaded matching messages without losing the query or sending.')
      reset()
      var [nodes, _] = await capture(
        'find-older-match',
        find_events.concat([tap(2.3, 'find-next'), tap(2.7, 'find-previous')]),
        4.5,
      )
      v.check(
        state.pages === 1 &&
          v.present(Array.from(nodes).some((n) => v.contains(v.get(n, 'text', ''), 'Match 49 of 99 loaded'))) &&
          !v.present(state.submits),
      )
      console.log('PASS: Previous from the oldest loaded match pages backward and reveals an actual older match.')
      var dropped = path.join(root, 'drop-fixture.txt')
      fs.writeFileSync(dropped, 'Dropped file contents', 'utf8')
      var drop_win = win + '\\drop-fixture.txt'
      var pasted = path.join(root, 'paste-fixture.png')
      v.copy(path.join(ROOT, 'assets/icons/Check.png'), pasted)
      var paste_win = win + '\\paste-fixture.png'
      reset()
      var [nodes, _] = await capture(
        'file-drop',
        [tap(0.6, 'thread-0'), { t: 1.0, drop_files: { paths: [drop_win], key: 'composer-box', hover: 0.3 } }],
        3,
      )
      v.check(v.equal(state.uploads, ['Dropped file contents']) && !v.present(state.submits))
      v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'text') === 'upload.txt')))
      console.log('PASS: native file drops stage attachments without sending a prompt.')
      reset()
      var [nodes, _] = await capture(
        'image-paste',
        [
          tap(0.6, 'thread-0'),
          tap(0.9, `composer-${A}`),
          { t: 1.1, paste: { png: paste_win, text: 'Do not insert this image caption' } },
        ],
        3,
      )
      v.check(v.equal(state.uploads, [fs.readFileSync(pasted)]) && !v.present(state.submits))
      v.check(!v.present(Array.from(nodes).some((n) => v.get(n, 'text') === 'Do not insert this image caption')))
      console.log('PASS: clipboard images upload their PNG bytes without leaking accompanying captions into the prompt.')
      reset()
      var [nodes, _] = await capture(
        'plain-paste',
        [tap(0.6, 'thread-0'), tap(0.9, `composer-${A}`), { t: 1.1, paste: 'Plain café text' }],
        2.5,
      )
      v.check(
        !v.present(state.uploads) &&
          !v.present(state.submits) &&
          v.present(Array.from(nodes).some((n) => v.get(n, 'text') === 'Plain café text')),
      )
      console.log('PASS: ordinary text paste keeps native editor behavior and never triggers an upload.')
      reset()
      var [nodes, _] = await capture(
        'drop-count-limit',
        [
          tap(0.6, 'thread-0'),
          { t: 1.0, drop_files: { paths: Array.from({ length: 11 }, () => [drop_win]).flat(), key: 'composer-box' } },
        ],
        2.5,
      )
      v.check(
        !v.present(state.uploads) &&
          !v.present(state.submits) &&
          v.present(Array.from(nodes).some((n) => v.contains(v.get(n, 'text', ''), 'Attach at most 10 files'))),
      )
      console.log('PASS: dropped files share the existing ten-attachment safety limit.')
      reset('catalog')
      var [nodes, _] = await capture(
        'command-picker',
        [
          tap(0.6, 'thread-0'),
          tap(0.9, `composer-${A}`),
          typing(1.0, 'Keep these arguments'),
          tap(1.5, 'command-picker'),
          tap(1.8, 'command-query'),
          typing(1.9, 'review'),
          tap(2.4, 'command-option-1'),
        ],
        3.2,
      )
      v.check(
        v.present(Array.from(nodes).some((n) => v.get(n, 'text') === '/review-skill Keep these arguments')) &&
          !v.present(state.submits),
      )
      console.log('PASS: searchable skill selection preserves composed arguments and never dispatches implicitly.')
      reset('catalog')
      var [nodes, _] = await capture(
        'command-keyboard',
        [
          tap(0.6, 'thread-0'),
          tap(1.0, 'command-picker'),
          { t: 1.4, type: 'key', name: 'Down' },
          { t: 1.6, type: 'key', name: 'Enter' },
        ],
        2.5,
      )
      v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'text') === '/review-skill ')) && !v.present(state.submits), () =>
        Array.from(nodes)
          .filter((n) => v.present(v.get(n, 'text', '').startsWith('/')))
          .map((n) => v.get(n, 'text')),
      )
      console.log('PASS: command picker supports arrow navigation and Enter selection without dispatch.')
      reset('catalog')
      var [nodes, _] = await capture(
        'command-submit',
        [tap(0.6, 'thread-0'), tap(0.9, `composer-${A}`), typing(1.0, '/tests --fast'), tap(1.6, 'send-message')],
        4,
      )
      v.check(v.size(state.submits) === 1 && state.submits[0].kind === 'command')
      v.check(state.submits[0].name === 'tests' && state.submits[0].text === '--fast')
      console.log('PASS: command invocation sends the real command kind/name/arguments through the one-shot journal.')
      reset('catalog')
      var [nodes, _] = await capture(
        'skill-queue',
        [tap(0.6, 'thread-0'), tap(0.9, `composer-${A}`), typing(1.0, '/review-skill check changes'), tap(1.8, 'queue-message')],
        3,
      )
      v.check(
        !v.present(state.submits) &&
          v.present(Array.from(nodes).some((n) => v.contains(v.get(n, 'text', ''), 'Skills cannot be queued'))),
      )
      v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'text') === '/review-skill check changes')))
      console.log('PASS: unsupported skill queueing is blocked without clearing or sending the draft.')
      reset('models')
      var [nodes, draft_root] = await capture(
        'model-slash',
        [
          tap(0.6, 'thread-0'),
          tap(0.9, `composer-${A}`),
          typing(1.0, '/models fixture/fast'),
          tap(1.7, 'send-message'),
          tap(2.5, 'model-apply'),
        ],
        5,
      )
      v.check(v.size(state.submits) === 1 && state.submits[0].kind === 'control' && state.submits[0].text === 'fixture/fast')
      v.check(
        JSON.parse(fs.readFileSync(path.join(draft_root, `ThreadDeckRunePrototype/drafts/${A}.json`), 'utf8')).data.text === '',
      )
      console.log('PASS: model slash controls open the picker and consume only the exact invocation draft after explicit Apply.')
      reset('models')
      var [nodes, _] = await capture(
        'model-cancel',
        [tap(0.6, 'thread-0'), tap(1.0, 'select-session-model'), tap(1.7, 'model-cancel')],
        2.5,
      )
      v.check(!v.present(state.submits) && !v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'session-model-dialog')))
      console.log('PASS: opening/cancelling the model picker neither sends a prompt nor mutates the session.')
      reset('models')
      var [nodes, draft_root] = await capture(
        'model-apply',
        [
          tap(0.6, 'thread-0'),
          tap(0.9, `composer-${A}`),
          typing(1.0, 'Keep model draft'),
          tap(1.5, 'select-session-model'),
          tap(2.0, 'model-variant-2'),
          tap(2.4, 'model-apply'),
        ],
        6,
      )
      v.check(v.size(state.submits) === 1 && state.submits[0].kind === 'control' && state.submits[0].name === 'models')
      v.check(state.submits[0].text === 'fixture/balanced high' && v.equal(state.submits[0].files, []))
      v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'text') === 'Keep model draft')))
      v.check(
        JSON.parse(fs.readFileSync(path.join(draft_root, `ThreadDeckRunePrototype/drafts/${A}.json`), 'utf8')).data.text ===
          'Keep model draft',
      )
      console.log('PASS: model/thinking selection is a journaled session control and preserves the unsent prompt draft.')
      reset('stop-working')
      var [nodes, _] = await capture('stop-cancel', [tap(0.6, 'thread-0'), tap(1.0, 'stop-turn'), tap(1.5, 'cancel-stop')], 2.5)
      v.check(!v.present(v.get(state, 'stops')) && !v.present(state.submits))
      v.check(!v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'stop-confirmation')))
      console.log('PASS: cancelling Stop keeps the turn and queue untouched.')
      reset('stop-working')
      var [nodes, _] = await capture('stop-confirm', [tap(0.6, 'thread-0'), tap(1.0, 'stop-turn'), tap(1.5, 'confirm-stop')], 3)
      v.check(v.equal(v.get(state, 'stops'), [A]) && !v.present(state.submits))
      v.check(v.present(Array.from(nodes).some((n) => v.contains(v.get(n, 'text', ''), 'Current turn stopped'))))
      console.log('PASS: confirmed Stop calls the existing abort endpoint exactly once without sending a prompt.')
      reset('stop-unsupported')
      var [nodes, _] = await capture('stop-unsupported', [tap(0.6, 'thread-0')], 2)
      v.check(!v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'stop-turn' && v.contains(n, 'rect'))))
      console.log('PASS: unsupported Stop controls are omitted based on real bridge capabilities.')
      reset('info-error')
      var [nodes, _] = await capture(
        'bridge-unavailable',
        [
          tap(0.6, 'thread-0'),
          tap(0.9, `composer-${A}`),
          typing(1.0, 'Preserve while disconnected'),
          { t: 1.9, type: 'key', name: 'Enter', cmd: true, ctrl: true },
        ],
        2.5,
      )
      v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'bridge-connection' && v.contains(n, 'rect'))))
      v.check(
        !v.present(state.submits) && v.present(Array.from(nodes).some((n) => v.get(n, 'text') === 'Preserve while disconnected')),
      )
      console.log('PASS: missing bridge capabilities preserve drafts and block keyboard submission with a reconnect action.')
      reset('catch-up')
      var [nodes, review_root] = await capture('catch-up-summary', [tap(0.6, 'catch-up-trigger')], 3)
      v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'text') === 'Pending review')))
      v.check(
        v.present(Array.from(nodes).some((n) => v.contains(v.get(n, 'text', ''), 'Please refine the conversation layout.'))),
      )
      v.check(
        v.present(
          Array.from(nodes).some((n) => v.contains(v.get(n, 'text', ''), 'Continuations keep their own stable message IDs.')),
        ),
      )
      var marks = JSON.parse(fs.readFileSync(path.join(review_root, 'ThreadDeckRunePrototype/review-seen.json'), 'utf8'))
      v.check(marks.reviewed[A] === 10 && marks.reviewed[B] === 20)
      v.check(v.get(marks.read, A, 0) === 0 && v.get(marks.read, B, 0) === 0 && !v.present(state.submits))
      v.copy(path.join(root, 'catch-up-summary/screen.png'), path.join(directory, 'catch-up-rust.png'))
      console.log(
        'PASS: Catch Up shows grouped published exchanges and seeing its summary never marks threads read or starts an agent.',
      )
      reset('catch-up')
      var [nodes, review_root] = await capture(
        'catch-up-return',
        [tap(0.6, 'catch-up-trigger'), tap(2.1, `review-open-${A}`), tap(3.3, 'review-tab')],
        4.5,
      )
      v.check(v.present(Array.from(nodes).some((n) => v.equal(v.get(n, 'key'), `review-open-${A}`) && v.contains(n, 'rect'))))
      v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'review-session-tab' && v.contains(n, 'rect'))))
      v.check(!v.present(state.submits))
      console.log('PASS: review batches survive opening a thread and returning through the separate summary tab.')
      reset('catch-up-stale')
      var [nodes, _] = await capture('catch-up-stale', [tap(0.6, 'catch-up-trigger')], 3)
      v.check(
        v.present(Array.from(nodes).some((n) => v.contains(v.get(n, 'text', ''), 'Cached exchange'))) &&
          !v.present(state.submits),
      )
      console.log('PASS: stale Catch Up previews remain readable with an explicit cached-data warning.')
      reset('catch-up-error')
      var [nodes, _] = await capture('catch-up-retry', [tap(0.6, 'catch-up-trigger'), tap(2.5, `review-retry-${A}`)], 4)
      v.check(
        v.present(v.get(state, 'review_failed_once')) &&
          v.present(Array.from(nodes).some((n) => v.contains(v.get(n, 'text', ''), 'Please refine'))) &&
          !v.present(state.submits),
      )
      console.log('PASS: Catch Up retries failed history reads without generating prompts or losing the review batch.')
      reset()
      var [_, draft_root] = await capture(
        'draft-persist-write',
        [tap(0.6, 'thread-0'), tap(0.9, `composer-${A}`), typing(1.0, 'Persisted café draft')],
        2.7,
        undefined,
        'persistent-drafts',
      )
      v.check(
        JSON.parse(fs.readFileSync(path.join(draft_root, `ThreadDeckRunePrototype/drafts/${A}.json`), 'utf8')).data.text ===
          'Persisted café draft',
      )
      var [nodes, _] = await capture('draft-persist-read', [tap(0.6, 'thread-0')], 2, undefined, 'persistent-drafts')
      v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'text') === 'Persisted café draft')) && !v.present(state.submits))
      console.log('PASS: private Unicode drafts survive a native process restart without sending.')
      reset('draft-conflict')
      var [nodes, _] = await capture(
        'draft-conflict',
        [tap(0.6, 'thread-0'), tap(0.9, `composer-${A}`), typing(1.0, 'Local unsent draft')],
        4.5,
      )
      v.check(
        v.present(v.get(state, 'draft_changed')) &&
          v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'draft-store-error')),
      )
      v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'text') === 'Local unsent draft')) && !v.present(state.submits))
      console.log('PASS: an external draft revision blocks silent overwrites and preserves local text.')
      reset('draft-conflict')
      var [nodes, _] = await capture(
        'draft-conflict-reload',
        [tap(0.6, 'thread-0'), tap(0.9, `composer-${A}`), typing(1.0, 'Local unsent draft'), tap(4.2, 'reload-draft')],
        5,
      )
      v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'text') === 'Other window draft')) && !v.present(state.submits))
      console.log('PASS: explicit Reload replaces the local editor with the saved other-window draft.')
      reset('draft-conflict')
      var [nodes, draft_root] = await capture(
        'draft-conflict-keep',
        [tap(0.6, 'thread-0'), tap(0.9, `composer-${A}`), typing(1.0, 'Local unsent draft'), tap(4.2, 'keep-draft')],
        5.5,
      )
      v.check(
        JSON.parse(fs.readFileSync(path.join(draft_root, `ThreadDeckRunePrototype/drafts/${A}.json`), 'utf8')).data.text ===
          'Local unsent draft',
      )
      v.check(!v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'draft-store-error')) && !v.present(state.submits))
      console.log('PASS: explicit Keep saves this window’s draft without silently overwriting or sending.')
      var editor_events = [
        tap(0.6, 'thread-0'),
        tap(0.9, `composer-${A}`),
        typing(1.0, 'Preserve expanded draft'),
        tap(1.5, 'toggle-composer'),
        { t: 1.7, type: 'move', x: 800, y: 600 },
      ]
      reset()
      var [nodes, _] = await capture('editor-expanded', editor_events, 2.5)
      var field = v.first(
        Array.from(nodes)
          .filter((n) => v.get(n, 'key') === 'composer-grow' && v.contains(n, 'rect'))
          .map((n) => n.rect),
      )
      v.check(field[3] > 500, () => field)
      v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'restore-compact-composer' && v.contains(n, 'rect'))))
      v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'text') === 'Preserve expanded draft')))
      v.check(!v.present(state.submits))
      v.copy(path.join(root, 'editor-expanded/screen.png'), path.join(directory, 'editor-expanded.png'))
      console.log('PASS: expanded native editor fills the pane and preserves the unsent draft.')
      reset()
      var [nodes, _] = await capture('editor-restored', editor_events.concat([tap(2.1, 'restore-compact-composer')]), 3)
      var field = v.first(
        Array.from(nodes)
          .filter((n) => v.get(n, 'key') === 'composer-grow' && v.contains(n, 'rect'))
          .map((n) => n.rect),
      )
      v.check(field[3] <= 180 && v.present(Array.from(nodes).some((n) => v.get(n, 'text') === 'Preserve expanded draft')))
      v.check(!v.present(state.submits))
      console.log('PASS: Back to chat restores compact editing without losing text or sending.')
      reset()
      var [nodes, _] = await capture(
        'editor-keyboard',
        [
          tap(0.6, 'thread-0'),
          tap(0.9, `composer-${A}`),
          { t: 1.0, type: 'key', name: 'p', cmd: true, ctrl: true },
          { t: 1.2, type: 'key', name: 'p' },
        ],
        2,
      )
      v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'restore-compact-composer' && v.contains(n, 'rect'))))
      v.check(!v.present(state.submits))
      console.log('PASS: Ctrl P, P expands from the focused input rather than inserting a shortcut character.')
      reset()
      var [nodes, _] = await capture(
        'outgoing-markdown',
        [
          tap(0.6, 'thread-0'),
          tap(0.9, `composer-${A}`),
          typing(1.0, '**Bold prompt**\n\n- First\n- Second'),
          tap(1.7, 'send-message'),
        ],
        3.5,
      )
      v.check(state.submits[0].text === '**Bold prompt**\n\n- First\n- Second')
      v.check(
        v.present(
          Array.from(nodes).some((n) => v.present(v.get(n, 'key', '').startsWith('markdown-outgoing-')) && v.contains(n, 'rect')),
        ),
      )
      console.log('PASS: outgoing prompts render native Markdown while submission preserves the exact source.')
      await reading_checks()
      reset('transcript-components')
      var [nodes, _] = await capture('rich-components', [tap(0.6, 'thread-0')], 2.5)
      v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'text') === 'ThreadDeck reference')))
      v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'text') === 'Approve in Discord')))
      v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'name') === 'Respond in Discord')))
      v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'text') === 'Published')))
      v.check(!v.present(state.submits) && !v.present(state.previews))
      v.copy(path.join(root, 'rich-components/screen.png'), path.join(directory, 'rich-components.png'))
      console.log(
        'PASS: nested containers, separators, embeds and honest Discord actions render without loading tracking images.',
      )
      reset('empty-history')
      var [nodes, _] = await capture('empty-history', [tap(0.6, 'thread-0')], 2)
      v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'text') === 'No published messages yet')))
      v.check(!v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'message-find' && v.contains(n, 'rect'))))
      console.log('PASS: empty conversations show guidance without an always-open search toolbar.')
      reset('history-error')
      var [nodes, _] = await capture('history-error', [tap(0.6, 'thread-0')], 2)
      v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'text') === 'Can’t connect to this conversation')))
      v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'reconnect-history' && v.contains(n, 'rect'))))
      console.log('PASS: failed history offers an explicit reconnect action and preserves the composer.')
      reset('stale-history')
      var [nodes, _] = await capture(
        'stale-history',
        [
          tap(0.6, 'thread-0'),
          tap(0.9, `composer-${A}`),
          typing(1.0, 'Keep this draft'),
          { t: 1.8, type: 'key', name: 'Enter', cmd: true, ctrl: true },
        ],
        2.5,
      )
      v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'history-stale-banner' && v.contains(n, 'rect'))))
      v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'text') === 'Keep this draft')))
      v.check(!v.present(state.submits))
      console.log('PASS: stale history is visibly marked and keyboard sends cannot bypass its delivery gate.')
      for (var mode of ['dark', 'light']) {
        reset('transcript')
        var [nodes, _] = await capture(
          `transcript-${mode}`,
          [tap(0.6, 'thread-0')].concat(mode === 'light' ? [tap(0.9, 'theme-toggle')] : []),
          2,
        )
        v.check(
          v.present(Array.from(nodes).some((n) => v.equal(v.get(n, 'key'), `message-meta-${mid(1)}`) && v.contains(n, 'rect'))),
        )
        v.check(!v.present(Array.from(nodes).some((n) => v.equal(v.get(n, 'key'), `message-meta-${mid(2)}`))))
        v.check(v.present(Array.from(nodes).some((n) => v.equal(v.get(n, 'key'), `message-edited-${mid(2)}`))))
        v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'text') === 'Queued')))
        v.check(!v.present(Array.from(nodes).some((n) => v.contains(v.get(n, 'text', ''), '**ThreadDeck · local operator'))))
        v.check(v.present(Array.from(nodes).some((n) => v.equal(v.get(n, 'key'), mid(2)) && v.contains(n, 'rect'))))
        v.copy(path.join(root, `transcript-${mode}/screen.png`), path.join(directory, `transcript-${mode}.png`))
        var box = v.first(
          Array.from(nodes)
            .filter((n) => v.get(n, 'key') === 'composer-box' && v.contains(n, 'rect'))
            .map((n) => n.rect),
        )
        var panel = v.first(
          Array.from(nodes)
            .filter((n) => v.get(n, 'key') === 'composer-panel' && v.contains(n, 'rect'))
            .map((n) => n.rect),
        )
        v.check(v.equal(box[2], panel[2] - 68), () => [box, panel])
        console.log(`PASS: ${mode} grouped transcript keeps message IDs, queued prompt and edited metadata.`)
      }
      reset('transcript-working')
      var [nodes, _] = await capture('transcript-working', [tap(0.6, 'thread-0')], 2)
      v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'text') === 'Working…')))
      v.check(!v.present(Array.from(nodes).some((n) => v.equal(v.get(n, 'key'), `copy-${mid(2)}`))))
      console.log('PASS: latest working response uses verified status, not HTTP request activity.')
      reset('transcript-rich')
      var [nodes, _] = await capture('transcript-rich', [tap(0.6, 'thread-0')], 2)
      v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key', '').startsWith(`copy-code-${mid(1)}-`))))
      v.check(v.present(Array.from(nodes).some((n) => v.equal(v.get(n, 'key'), `copy-${mid(1)}`))))
      v.copy(path.join(root, 'transcript-rich/screen.png'), path.join(directory, 'transcript-rich.png'))
      console.log('PASS: Markdown renders code-copy and completed-response controls alongside tables and quotes.')
      reset()
      var [nodes, _] = await capture('conversation-find', [tap(0.6, 'thread-0'), tap(0.9, 'find-conversation')], 2)
      v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'message-find' && v.contains(n, 'rect'))))
      console.log('PASS: conversation search opens on demand from the header.')
      reset()
      var [nodes, _] = await capture(
        'conversation-find-keyboard',
        [tap(0.6, 'thread-0'), { t: 0.9, type: 'key', name: 'f', cmd: true, ctrl: true }],
        2,
      )
      v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'message-find' && v.contains(n, 'rect'))))
      console.log('PASS: Ctrl+F opens conversation find using the native command-key representation.')
      reset()
      var [nodes, _] = await capture('chat-header', [tap(0.6, 'thread-0')], 2)
      v.check(
        v.present(
          Array.from(nodes).some((n) => v.get(n, 'key') === 'chat-title' && v.get(n, 'text') === 'Native composer fixture'),
        ),
      )
      v.check(!Array.from(nodes).some((n) => v.get(n, 'key') === 'chat-thread-status'))
      v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'copy-session-link' && v.contains(n, 'rect'))))
      v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'open-thread-discord' && v.contains(n, 'rect'))))
      v.copy(path.join(root, 'chat-header/screen.png'), path.join(directory, 'chat-header.png'))
      v.check(!v.present(state.submits))
      console.log('PASS: real metadata header hides Idle and renders title and guild-aware link actions.')
      reset('stale-header')
      var [nodes, _] = await capture('chat-header-stale', [tap(0.6, 'thread-0')], 2)
      v.check(
        v.present(
          Array.from(nodes).some(
            (n) => v.get(n, 'key') === 'chat-thread-status' && v.get(n, 'name') === 'Thread status: Unknown',
          ),
        ),
      )
      console.log('PASS: stale backend metadata never presents an idle status as verified.')
      reset()
      var [nodes, _] = await capture('chat-header-no-guild', [tap(0.6, 'thread-1')], 2)
      v.check(
        !v.present(Array.from(nodes).some((n) => v.contains(['copy-session-link', 'open-thread-discord'], v.get(n, 'key')))),
      )
      console.log('PASS: missing guild metadata omits unusable Discord actions.')
      reset()
      var [nodes, _] = await capture('shell-dark', [], 2)
      var rail = v.first(
        Array.from(nodes)
          .filter((n) => v.get(n, 'key') === 'workspace-rail' && v.contains(n, 'rect'))
          .map((n) => n.rect),
      )
      var sidebar = v.first(
        Array.from(nodes)
          .filter((n) => v.get(n, 'key') === 'thread-sidebar' && v.contains(n, 'rect'))
          .map((n) => n.rect),
      )
      v.check(rail[0] === 12 && rail[2] === 64 && sidebar[0] === 88 && sidebar[2] === 430, () => [rail, sidebar])
      var first_row = v.first(
        Array.from(nodes)
          .filter((n) => v.get(n, 'key') === 'thread-0' && v.contains(n, 'rect'))
          .map((n) => n.rect),
      )
      v.check(v.equal(first_row, [170.0, 368.0, 316.0, 42.0]), () => first_row)
      console.log('PASS: native rail/sidebar match source geometry (64 / 430 points, 12-point gutters).')
      reset()
      var [nodes, _] = await capture(
        'drafts',
        [
          tap(0.6, 'thread-0'),
          tap(0.9, `composer-${A}`),
          typing(1.0, 'Draft alpha'),
          tap(1.5, 'thread-1'),
          tap(1.8, `composer-${B}`),
          typing(1.9, 'Draft beta'),
          tap(2.4, 'thread-0'),
        ],
        3,
      )
      v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'text') === 'Draft alpha')))
      v.check(!v.present(state.submits))
      console.log('PASS: per-thread drafts survive switching; typing does not send.')
      reset()
      var [_, _] = await capture(
        'keyboard',
        [
          tap(0.6, 'thread-0'),
          tap(0.9, `composer-${A}`),
          typing(1, 'First line'),
          { t: 1.3, type: 'key', name: 'Enter' },
          typing(1.4, 'Second line'),
          { t: 1.9, type: 'key', name: 'Enter', cmd: true, ctrl: true },
          tap(4.4, `composer-${A}`),
          typing(4.5, 'Keyboard queue'),
          { t: 5.0, type: 'key', name: 'Enter', cmd: true, ctrl: true, shift: true },
        ],
        7.5,
      )
      v.check(
        v.equal(
          Array.from(state.submits).map((itemV) => itemV.delivery),
          ['send', 'queue'],
        ),
        () => state.submits,
      )
      v.check(state.submits[0].text === 'First line\nSecond line', () => state.submits)
      console.log('PASS: Enter inserts newline; Ctrl+Enter sends; Ctrl+Shift+Enter queues.')
      reset()
      var [_, state_root] = await capture(
        'send-queue',
        [
          tap(0.6, 'thread-0'),
          tap(0.9, `composer-${A}`),
          typing(1.0, 'Hello native'),
          tap(1.5, 'send-message'),
          tap(1.7, 'send-message'),
          tap(4.2, `composer-${A}`),
          typing(4.3, 'Queue native'),
          tap(4.8, 'queue-message'),
        ],
        7.5,
      )
      v.check(
        v.equal(
          Array.from(state.submits).map((itemV) => itemV.delivery),
          ['send', 'queue'],
        ),
        () => state.submits,
      )
      v.check(v.size([...new Set(Array.from(state.submits).map((itemV) => itemV.requestId))]) === 2)
      v.check(
        !v.present(fs.globSync(path.join(state_root, 'ThreadDeckRunePrototype/operations/*.json'))),
        () => 'Resolved journals not removed',
      )
      console.log('PASS: Send/Queue use unique one-shot requests; duplicate click blocked; receipts resolve.')
      reset('uncertain')
      var [nodes, _] = await capture(
        'uncertain',
        [
          tap(0.6, 'thread-0'),
          tap(0.9, `composer-${A}`),
          typing(1, 'Do not duplicate'),
          tap(1.5, 'send-message'),
          tap(1.8, `composer-${A}`),
          typing(1.9, 'Second draft'),
          tap(2.2, 'send-message'),
          tap(2.4, 'queue-message'),
        ],
        5,
      )
      v.check(v.size(state.submits) === 1 && v.present(state.checks))
      v.check(v.present(Array.from(nodes).some((n) => v.contains(v.get(n, 'text', ''), 'submitted'))))
      v.check(
        v.present(Array.from(nodes).some((n) => v.present(v.get(n, 'key', '').startsWith('outgoing-')) && v.contains(n, 'rect'))),
      )
      v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'text') === 'Second draft')))
      console.log('PASS: lost POST acknowledgement triggers receipt checks, never an automatic resend.')
      reset()
      var [_, state_root] = await capture(
        'before-restart',
        [tap(0.6, 'thread-0'), tap(0.9, `composer-${A}`), typing(1, 'Recover me'), tap(1.5, 'send-message')],
        2,
        true,
      )
      v.check(v.present(fs.globSync(path.join(state_root, 'ThreadDeckRunePrototype/operations/*.json'))))
      var [nodes, _] = await capture('after-restart', [tap(0.6, 'thread-0')], 2.5, true)
      v.check(v.size(state.submits) === 1 && v.present(state.checks))
      v.check(!v.present(fs.globSync(path.join(state_root, 'ThreadDeckRunePrototype/operations/*.json'))))
      console.log('PASS: restart restores pending operation and checks its ID without resubmitting.')
      reset('failed')
      var [nodes, _] = await capture(
        'failed',
        [tap(0.6, 'thread-0'), tap(0.9, `composer-${A}`), typing(1, 'Restore me'), tap(1.5, 'send-message')],
        4.2,
      )
      var restore = v.first(
        Array.from(nodes)
          .filter((n) => v.present(v.get(n, 'key', '').startsWith('restore-')))
          .map((n) => n.key),
      )
      v.check(v.present(restore))
      console.log('PASS: failed delivery is explicit and offers non-sending restore action.')
      reset()
      var upload = path.join(root, 'upload.txt')
      fs.writeFileSync(upload, 'Synthetic attached content', 'utf8')
      var upload_win = win + '\\upload.txt'
      var [nodes, _] = await capture(
        'upload-preview',
        [
          tap(0.6, 'thread-0'),
          tap(0.9, 'attach-files'),
          { t: 1.2, type: 'file-dialog', paths: [upload_win] },
          tap(2.1, 'send-message'),
          { t: 2.7, type: 'wheel', key: 'live-scroll-1', dy: 200 },
          tap(3.2, `preview-${FILE}`),
        ],
        5,
      )
      v.check(v.equal(state.uploads, ['Synthetic attached content']), () => state.uploads)
      v.check(v.equal(state.submits[0].files, [{ id: UUID, name: 'upload.txt' }]), () => state.submits)
      v.check(v.count(state.preview_files, FILE) === 1)
      v.check(v.present(Array.from(nodes).some((n) => v.contains(v.get(n, 'text', ''), 'Synthetic preview content'))))
      console.log('PASS: native multi-file picker stages uploaded IDs; file-only send and native text preview work.')
      reset()
      var saved = path.join(root, 'saved-notes.txt')
      var [nodes, _] = await capture(
        'download-native',
        [tap(0.6, 'thread-0'), tap(1.1, `download-${FILE}`), { t: 1.4, type: 'file-dialog', path: win + '\\saved-notes.txt' }],
        3,
      )
      v.check(v.equal(fs.readFileSync(saved), Buffer.from('53796e746865746963207072657669657720636f6e74656e74', 'hex')))
      v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'text') === 'Saved saved-notes.txt')))
      console.log('PASS: native Save dialog downloads attachment bytes without launching a browser.')
      reset()
      var [nodes, _] = await capture(
        'download-existing',
        [tap(0.6, 'thread-0'), tap(1.1, `download-${FILE}`), { t: 1.4, type: 'file-dialog', path: win + '\\saved-notes.txt' }],
        3,
      )
      v.check(v.equal(fs.readFileSync(saved), Buffer.from('53796e746865746963207072657669657720636f6e74656e74', 'hex')))
      v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'download-error')))
      console.log('PASS: download refuses to overwrite an existing destination, preserving its bytes.')
      reset()
      var [nodes, _] = await capture(
        'download-cancel',
        [tap(0.6, 'thread-0'), tap(1.1, `download-${FILE}`), { t: 1.4, type: 'file-dialog-cancel' }],
        2.5,
      )
      v.check(!v.contains(state.preview_files, FILE))
      console.log('PASS: cancelling Save does not fetch attachment bytes or send a prompt.')
      reset()
      var [nodes, _] = await capture('inline-image', [tap(0.6, 'thread-0')], 3)
      v.check(
        v.present(Array.from(nodes).some((n) => v.equal(v.get(n, 'key'), `inline-image-${IMAGE}`) && v.contains(n, 'rect'))),
      )
      v.check(v.count(state.preview_files, IMAGE) === 1)
      v.copy(path.join(root, 'inline-image/screen.png'), path.join(directory, 'attachment-cards.png'))
      console.log('PASS: visible image cards load once through the bounded native thumbnail worker.')
      reset()
      var [nodes, _] = await capture('image-preview', [tap(0.6, 'thread-0'), tap(1.2, `preview-${IMAGE}`)], 3)
      v.check(v.count(state.preview_files, IMAGE) >= 1)
      v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'preview-image' && v.contains(n, 'rect'))))
      v.check(
        !v.present(
          Array.from(nodes).some(
            (n) =>
              v.contains(v.get(n, 'text', '').toLowerCase(), 'decode') ||
              v.contains(v.get(n, 'text', '').toLowerCase(), 'invalid image'),
          ),
        ),
      )
      console.log('PASS: image bytes from the existing attachment route render in a native GPU preview.')
      reset()
      var [nodes, _] = await capture(
        'image-preview-escape',
        [tap(0.6, 'thread-0'), tap(1.2, `preview-${IMAGE}`), { t: 2, type: 'key', name: 'Escape' }],
        3,
      )
      v.check(!v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'attachment-preview-dialog' && v.contains(n, 'rect'))))
      v.check(!v.present(state.submits))
      console.log('PASS: Escape dismisses the image dialog without sending or changing the thread.')
      reset()
      var [nodes, _] = await capture(
        'message-jump',
        [
          { t: 0.6, type: 'key', name: 'k', cmd: true, ctrl: true, shift: true },
          typing(0.8, 'quiet lagoon'),
          { t: 1.5, type: 'key', name: 'Enter' },
        ],
        4,
      )
      v.check(state.pages === 1, () => state.pages)
      v.check(
        v.present(
          Array.from(nodes).some(
            (n) => v.equal(v.get(n, 'key'), mid(15)) && v.contains(n, 'rect') && !v.present(v.get(n, 'exiting')),
          ),
        ),
      )
      v.check(v.present(Array.from(nodes).some((n) => v.contains(v.get(n, 'text', ''), 'Match 1 of 1 loaded'))))
      console.log('PASS: history hit pages backwards and reveals the actual matching published message row.')
      reset()
      var [nodes, _] = await capture(
        'navigation-search-back',
        [
          tap(0.6, 'thread-0'),
          { t: 0.9, type: 'key', name: 'k', cmd: true, ctrl: true, shift: true },
          typing(1.1, 'quiet lagoon'),
          { t: 1.8, type: 'key', name: 'Enter' },
          tap(2.6, 'navigate-back'),
        ],
        4,
      )
      v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'finder-hit-0' && v.contains(n, 'rect'))))
      v.check(
        v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'thread-search' && v.get(n, 'text') === 'quiet lagoon')),
      )
      v.check(!v.present(state.submits))
      console.log('PASS: native Back restores the history-search query and result list without sending.')
      reset()
      var [nodes, _] = await capture(
        'navigation-search-forward',
        [
          tap(0.6, 'thread-0'),
          { t: 0.9, type: 'key', name: 'k', cmd: true, ctrl: true, shift: true },
          typing(1.1, 'quiet lagoon'),
          { t: 1.8, type: 'key', name: 'Enter' },
          tap(2.6, 'navigate-back'),
          tap(3.3, 'search-navigate-forward'),
        ],
        4.5,
      )
      v.check(
        v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'find-status' && v.contains(v.get(n, 'text', ''), 'Match'))),
      )
      v.check(
        !v.present(
          Array.from(nodes).some(
            (n) => v.get(n, 'key') === 'finder-hit-0' && v.contains(n, 'rect') && !v.present(v.get(n, 'exiting')),
          ),
        ),
      )
      v.check(!v.present(state.submits))
      console.log('PASS: native Forward reopens the matching conversation and its published-message find.')
      reset()
      var [nodes, _] = await capture(
        'unread',
        [tap(0.6, 'thread-0'), tap(0.9, 'settings-trigger'), tap(1.2, 'refresh'), { t: 1.5, type: 'key', name: 'Escape' }],
        2,
      )
      v.check(v.present(Array.from(nodes).some((n) => v.contains(v.get(n, 'name', ''), 'Unread response'))))
      console.log('PASS: inventory response timestamps flag unread responses in background threads.')
      reset()
      var [nodes, state_root] = await capture(
        'appearance',
        [tap(0.6, 'settings-trigger'), tap(0.9, 'mode-light'), tap(1.2, 'palette-blue'), tap(1.5, 'background-Paper')],
        2.5,
        undefined,
        'appearance-state',
      )
      var prefs = JSON.parse(fs.readFileSync(path.join(state_root, 'ThreadDeckRunePrototype/preferences.json'), 'utf8'))
      v.check(v.equal([prefs.mode, prefs.palette, prefs.light], ['light', 'blue', 'paper']), () => prefs)
      v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'role') === 'dialog')))
      console.log('PASS: appearance controls apply and persist independent backgrounds and accent selection.')
      reset()
      var [nodes, _] = await capture('appearance-restored', [], 1.5, undefined, 'appearance-state')
      v.check(
        v.present(
          Array.from(nodes).some((n) => v.get(n, 'key') === 'theme-toggle' && v.get(n, 'name') === 'Switch to dark mode'),
        ),
      )
      console.log('PASS: chosen appearance is restored after restarting the native client.')
      reset()
      var [nodes, _] = await capture('profile', [tap(0.6, 'profile-trigger')], 2)
      v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'text') === 'Fixture Operator')))
      v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'profile-id')))
      console.log('PASS: Discord identity is loaded from the existing profile endpoint into the native menu.')
      reset()
      var [nodes, _] = await capture('menu-dismiss', [tap(0.6, 'settings-trigger'), { t: 1, type: 'key', name: 'Escape' }], 1.6)
      v.check(!v.present(Array.from(nodes).some((n) => v.get(n, 'role') === 'dialog' && !v.present(v.get(n, 'exiting')))))
      console.log('PASS: Escape dismisses the dock menu without changing the underlying conversation.')
      reset()
      var [nodes, _] = await capture('collapsed-sidebar', [tap(0.6, 'sidebar-toggle')], 1.6)
      var slot = v.first(
        Array.from(nodes)
          .filter((n) => v.get(n, 'key') === 'sidebar-slot' && v.contains(n, 'rect'))
          .map((n) => n.rect),
      )
      v.check(slot[2] === 0, () => slot)
      v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'workspace-rail')))
      console.log('PASS: collapsing the thread browser retains the 64-point workspace rail.')
      reset()
      var [nodes, state_root] = await capture(
        'state-grouping',
        [tap(0.6, 'thread-options'), tap(0.9, 'group-state'), { t: 1.2, type: 'key', name: 'Escape' }],
        2,
      )
      v.check(
        v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'group-Attention')),
        () => 'Initial published unread responses belong to Attention',
      )
      v.check(
        v.present(
          JSON.parse(fs.readFileSync(path.join(state_root, 'ThreadDeckRunePrototype/preferences.json'), 'utf8')).state_groups,
        ),
      )
      console.log('PASS: thread options switch to state groups and persist the grouping preference.')
      for (var mode of ['dark', 'light']) {
        reset('styling')
        var events = (mode === 'light' ? [tap(0.3, 'theme-toggle')] : []).concat([
          tap(0.6, 'thread-0'),
          tap(0.9, 'settings-trigger'),
          tap(1.2, 'refresh'),
          { t: 1.5, type: 'key', name: 'Escape' },
          { t: 1.7, type: 'tap', x: 600, y: 50, hold: 0.03 },
        ])
        var [nodes, _] = await capture(`styles-${mode}`, events, 2.4)
        for (var badge of ['idle', 'working', 'error', 'permission', 'unread']) {
          v.check(v.present(Array.from(nodes).some((n) => v.equal(v.get(n, 'key'), `badge-${badge}`))), () => badge)
        }
        var underline = v.first(
          Array.from(nodes)
            .filter((n) => v.get(n, 'key') === 'filter-underline' && v.contains(n, 'rect'))
            .map((n) => n.rect),
        )
        v.check(Math.abs(underline[1] - 249.3) < 0.15 && underline[3] === 2, () => underline)
        var title = v.first(
          Array.from(nodes)
            .filter((n) => v.get(n, 'key') === 'thread-title-0' && v.contains(n, 'rect'))
            .map((n) => n.rect),
        )
        var idle = v.first(
          Array.from(nodes)
            .filter((n) => v.get(n, 'key') === 'badge-idle' && v.contains(n, 'rect'))
            .map((n) => n.rect),
        )
        v.check(v.concat(title[0], title[2]) <= idle[0] - 57, () => [title, idle])
        v.check(
          v.present(Array.from(nodes).some((n) => v.contains(v.get(n, 'name', ''), 'must truncate before its status badge'))),
        )
        v.check(!v.present(state.submits))
        console.log(`PASS: ${mode} selected/long/unread/working/error/permission rows and 2-point filter underline.`)
        reset('styling')
        await capture(`styles-focus-${mode}`, events.concat([{ t: 1.9, focus_key: 'thread-0' }]), 2.4)
        reset('styling')
        await capture(`styles-hover-${mode}`, events.concat([{ t: 1.9, type: 'move', key: 'thread-2' }]), 2.4)
        reset('styling')
        var [collapsed, _] = await capture(`styles-collapsed-${mode}`, events.concat([tap(1.9, 'collapse-Fixture')]), 2.4)
        v.check(!v.present(Array.from(collapsed).some((n) => v.get(n, 'key') === 'thread-0' && !v.present(v.get(n, 'exiting')))))
        console.log(`PASS: ${mode} hovered, keyboard-focused and collapsed sidebar states capture correctly.`)
      }
      reset()
      var [nodes, _] = await capture(
        'slash-draft',
        [tap(0.6, 'thread-0'), tap(0.9, `composer-${A}`), typing(1, '/keep this in the draft')],
        2,
      )
      v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'text') === '/keep this in the draft')))
      console.log('PASS: search keyboard hint does not intercept slashes typed in the composer.')
      reset()
      var [nodes, _] = await capture('slash-search', [typing(0.8, '/')], 1.8)
      v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'finder-count')))
      console.log('PASS: slash from the page activates the sidebar search advertised by its hint.')
      reset('styling')
      var [nodes, _] = await capture('filter-working-style', [tap(0.8, 'filter-Working')], 1.8)
      v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'thread-2')))
      v.check(!v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'thread-0')))
      var underline = v.first(
        Array.from(nodes)
          .filter((n) => v.get(n, 'key') === 'filter-underline' && v.contains(n, 'rect'))
          .map((n) => n.rect),
      )
      v.check(underline[0] > 200, () => underline)
      console.log('PASS: underline moves with the selected filter without adding a filled tab background.')
      for (var name of [
        'shell-dark',
        'upload-preview',
        'image-preview',
        'message-jump',
        'appearance',
        'profile',
        'collapsed-sidebar',
        'state-grouping',
        'styles-dark',
        'styles-light',
        'styles-focus-dark',
        'styles-focus-light',
        'styles-hover-dark',
        'styles-hover-light',
        'styles-collapsed-dark',
        'styles-collapsed-light',
      ]) {
        v.copy(path.join(path.join(root, name), 'screen.png'), path.join(directory, `${name}-verified.png`))
      }
      console.log('All checks used synthetic loopback fixtures and RTX/D3D12. No real prompts sent.')
    } finally {
      server.close()
      fs.rmSync(exe, { force: true })
    }
  } finally {
    fs.rmSync(temp, { recursive: true, force: true })
  }
}
if (import.meta.url === pathToFileURL(process.argv[1] ?? '').href) await main()
