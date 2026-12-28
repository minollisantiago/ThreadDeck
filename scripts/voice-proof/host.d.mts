export function startProof(desktop?: boolean): Promise<{
  issue(origin?: string): { port: number; token: string } | null
  close(): void
}>
