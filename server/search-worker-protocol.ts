import type { SearchResponse } from '../shared/search.ts'

export type SearchWorkerRequest =
  | { type: 'start' }
  | { type: 'search'; id: number; query: string }
  | { type: 'close' }

export type SearchWorkerReply =
  | { type: 'ready' }
  | { type: 'result'; id: number; value: SearchResponse }
  | { type: 'error'; id: number }
