// THROWAWAY: isolated, fixture-only generative pattern study; no app/backend access.
import { createServer } from 'node:http'
import { readFile } from 'node:fs/promises'
const html = await readFile(new URL('../src/chat/generative-patterns.prototype.html', import.meta.url))
const port = Number(process.env.PORT || 4317)
createServer((request, response) => {
  if (request.url === '/favicon.ico') { response.writeHead(204); response.end(); return }
  response.writeHead(200, { 'Content-Type': 'text/html; charset=utf-8' })
  response.end(html)
}).listen(port, '0.0.0.0', () => console.log(`Local: http://localhost:${port}`))
