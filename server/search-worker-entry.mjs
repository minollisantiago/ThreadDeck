// Explicit loader: works under tsx, its watch launcher, and the test runner without
// inheriting their inspector/loader flags into the database worker.
import { register } from 'tsx/esm/api'
register()
await import('./search-worker-runtime.ts')
