export const reconciliationIntervalMs = 30_000
// Live status still reconciles every 30s. Inventory is repaired less frequently;
// identified session events update the local metadata index directly.
export const inventoryReconciliationIntervalMs = 5 * 60_000

// A quiet event stream is healthy. Allow two reconciliation cycles plus request
// headroom before treating a silently frozen backend as stale. Explicit failures
// still surface immediately through snapshot health or transportError.
export const snapshotStaleAfterMs = 2 * reconciliationIntervalMs + 15_000
