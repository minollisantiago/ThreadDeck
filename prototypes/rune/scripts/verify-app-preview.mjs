// WSL: run the built Windows companion against a disposable Vite app.
import { createServer } from 'vite'
import { execFileSync, spawn } from 'node:child_process'
import { mkdtemp, writeFile, rm, copyFile } from 'node:fs/promises'
import { join } from 'node:path'
import { createServer as socket } from 'node:net'
import { tmpdir } from 'node:os'
import { once } from 'node:events'
import { createInterface } from 'node:readline'
import { randomUUID } from 'node:crypto'

const ps = '/mnt/c/Windows/System32/WindowsPowerShell/v1.0/powershell.exe'
const path = (flag, value) => execFileSync('wslpath', [flag, value], {encoding:'utf8'}).trim()
const local = path('-u', execFileSync(ps, ['-NoProfile','-Command','$env:LOCALAPPDATA'], {encoding:'utf8'}).trim())
const build = join(import.meta.dirname, '../target/x86_64-pc-windows-gnu/preview')
const host = await mkdtemp(join(local, 'preview-check-'))
const root = await mkdtemp(join(tmpdir(),'preview-vite-'))
const token = randomUUID()
let server, child, port, initialDocument, changed = false, navigate = false
const source = revision => `
  if (import.meta.hot) import.meta.hot.accept()
  window.documentId ??= crypto.randomUUID()
  document.title = 'Preview fixture ${revision}'
  const report = () => fetch('/${token}/' + [window.documentId, '${revision}', innerWidth, !!window.threaddeckDesktop].join('/'))
  window.onresize = report
  document.querySelector('input').onfocus = () => fetch('/${token}/focused')
  if (location.pathname === '/details') {
    document.title = 'Details page'
    // A different host on the same disposable server is a different origin.
    setTimeout(() => location.assign('http://localhost:' + location.port + '/outside'), 400)
  } else if ('${revision}' === 'after') {
    const timer = setInterval(async () => {
      if ((await fetch('/${token}/navigate').then(r => r.text()).catch(() => '')) === 'yes') {
        clearInterval(timer)
        location.assign('/details?private=discard#fragment')
      }
    }, 250)
  }
  report()`
async function start() {
  if (!port) {
    const probe = socket().listen(0, '127.0.0.1')
    await once(probe,'listening')
    port = probe.address().port
    await new Promise(resolve => probe.close(resolve))
  }
  server = await createServer({root, configFile:false, envFile:false, logLevel:'error',
    server:{host:'127.0.0.1', port, strictPort:true},
    plugins:[{name:'preview-check', configureServer(vite) {
      vite.middlewares.use('/'+token, (req, res) => {
        const [,id,revision,width,bridge] = req.url.split('/')
        if (id === 'navigate') return res.end(navigate ? 'yes' : 'no')
        res.end('ok')
        if (id === 'focused') { void writeFile(join(host,'focused'),''); return }
        if (bridge !== 'false') return
        initialDocument ??= id
        if (!changed && revision === 'before' && Number(width)>500) {
          changed = true
          void writeFile(join(root,'app.js'),source('after'))
        }
        if (revision === 'after') {
          const step = id !== initialDocument ? (Number(width)>500 && Number(width)<700 ? 'resized' : 'reloaded') : width === '390' ? 'phone' : 'hot'
          void writeFile(join(host,step),width)
        }
      })
    }}]})
  await server.listen()
}
try {
  for (const file of ['threaddeck-app-preview.exe','WebView2Loader.dll']) await copyFile(join(build,file),join(host,file))
  await copyFile(join(local,'ThreadDeckRunePrototype/libunwind.dll'),join(host,'libunwind.dll'))
  await copyFile(join(import.meta.dirname,'verify-app-preview.ps1'),join(host,'check.ps1'))
  await writeFile(join(root,'index.html'),'<title>Preview fixture</title><input value="keep"><script type="module" src="/app.js"></script>')
  await writeFile(join(root,'app.js'),source('before'))
  await start()
  child = spawn(ps, ['-NoProfile','-NonInteractive','-File',path('-w',join(host,'check.ps1')),String(port)],{stdio:['ignore','pipe','inherit']})
  const done = once(child,'exit')
  for await (const line of createInterface({input:child.stdout})) {
    if (line === 'STOP') { await server.close(); await writeFile(join(host,'stopped'),'') }
    else if (line === 'START') { await start(); await writeFile(join(host,'started'),'') }
    else if (line === 'NAVIGATE') navigate = true
    else console.log(line)
  }
  if ((await done)[0] !== 0) throw new Error('Preview verification failed')
} finally {
  await server?.close()
  await rm(root,{recursive:true,force:true})
  await rm(host,{recursive:true,force:true,maxRetries:10,retryDelay:200})
}
