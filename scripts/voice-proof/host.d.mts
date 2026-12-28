export type Workspace = (signal: AbortSignal, display: (update: { action: string; thread?: string; announce?: string }) => void) => (input: unknown, selection: string, turn: string) => Promise<unknown>
export function startProof(desktop?: boolean, workspace?: Workspace): Promise<{
  issue(origin?: string): { port: number; token: string } | null
  close(): void
}>
