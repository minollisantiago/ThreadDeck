// node scripts/ember-pixels.prototype.mjs [--serve]
import { execFileSync } from 'node:child_process'
import { mkdir, readFile, writeFile } from 'node:fs/promises'
import { createServer } from 'node:http'
import ffmpeg from 'ffmpeg-static'
import { frame } from '../src/assets/brand.prototype/ember-pixels.mjs'

const studio='src/assets/brand.prototype'
const output='artifacts/branding/Ember'
// The production paths now contain Ember. Keep the comparison tied to the original art.
const original=path=>execFileSync('git',['show',`1af8654^:${path}`])
const records=[
  ['src/chat/voice-ui/hush-working','Agent working','Hush types while the agent is busy. The hard hat carries the Ember star.','src/chat/composer.tsx · HushStatus',15],
  ['src/chat/voice-ui/hush-transcribing','Transcribing','Voice transcription takes priority over the working badge. The waveform turns into text.','src/chat/composer.tsx · HushStatus',16],
  ['public/assets/hush/lost-thread','Lost thread','Missing or unavailable session, no matches in the finder, or an empty conversation search.','src/chat/workspace.tsx · src/chat/conversation-empty.tsx · src/components/conversation-search.tsx',0],
  ['public/assets/hush/lost-signal','Lost signal','Conversation connection failure or a search error with no results. The loose plug bobs beside the CRT.','src/chat/pane.tsx → ChatState · src/components/conversation-search.tsx',0],
  ['electron/hush/sleep','Catnap','Hush dozes on the monitor, wakes briefly and nods off again.','sleep',0],
  ['electron/hush/watch','Moth watch','A moth circles the desk. Hush follows it with a sideways glance.','watch',0],
  ['electron/hush/lofi','Lo-fi session','Headphones on, Hush sways to the equalizer from a stack of books.','lofi',0],
  ['electron/hush/fishing','Fishing','The line goes taut and a little goldfish breaks the surface.','fishing',0],
]
const uri=(bytes,ext)=>`data:image/${ext};base64,${bytes.toString('base64')}`
const scenes=[]
for(const [path,title,description,caller,still] of records){
  const name=path.split('/').pop()
  const current=original(path+'.apng')
  const w=current.readUInt32BE(16),h=current.readUInt32BE(20)
  const count=current.readUInt32BE(current.indexOf('acTL')+4)
  const fc=current.indexOf('fcTL')+4
  const fps=current.readUInt16BE(fc+22)/current.readUInt16BE(fc+20)
  const frames=Array.from({length:count},(_,i)=>frame(name,i,count,w,h))
  const target=output+'/'+path
  await mkdir(target.slice(0,target.lastIndexOf('/')),{recursive:true})
  const encode=(bytes,args)=>execFileSync(ffmpeg,['-y','-loglevel','error','-f','rawvideo','-pix_fmt','rgba','-s',`${w}x${h}`,'-framerate',String(fps),'-i','pipe:0',...args],{input:bytes})
  encode(frames[still],['-frames:v','1','-update','1',target+'.png'])
  encode(Buffer.concat(frames),['-plays','0','-f','apng',target+'.apng'])
  const png=await readFile(target+'.png'), apng=await readFile(target+'.apng')
  scenes.push({name,title,path,description,caller,w,h,count,fps,original:[uri(original(path+'.png'),'png'),uri(current,'apng')],ember:[uri(png,'png'),uri(apng,'apng')]})
}
const template=await readFile(studio+'/pixels.html','utf8')
const html=template.replace('EMBEDDED_SCENES',()=>JSON.stringify(scenes))
  .replace('EMBER_MARK',uri(await readFile(studio+'/evenstar.svg'),'svg+xml'))
  .replace('MONO_FONT',await readFile('public/fonts/JetBrainsMono-Regular.woff2','base64'))
const sheet='artifacts/branding/Ember-Pixels.html'
await writeFile(sheet,html)
if(process.argv.includes('--serve')){
  createServer(async(req,res)=>{
    if(!['GET','HEAD'].includes(req.method)||req.url.split('?')[0]!=='/')return res.writeHead(404).end()
    res.writeHead(200,{'Content-Type':'text/html; charset=utf-8','Cache-Control':'no-store','Content-Security-Policy':"default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; img-src data:; font-src data:; frame-ancestors 'none'; base-uri 'none'"})
    res.end(await readFile(sheet))
  }).listen(4288,'127.0.0.1',()=>console.log('Local: http://127.0.0.1:4288'))
}
