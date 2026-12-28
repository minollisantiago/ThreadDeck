export type MediaUpdate = { ready?: boolean; ended?: boolean; error?: string; muted?: boolean; level?: number; speaking?: boolean; action?: string; thread?: string }
export function connectMedia(ticket: { port: number; token: string }, worklet: string, update: (event: MediaUpdate) => void): { stop(): void; mute(value: boolean): void; select(thread?: string): void }
