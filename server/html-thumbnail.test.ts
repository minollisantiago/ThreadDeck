import { expect, it } from 'vitest'
import { htmlThumbnail } from './html-thumbnail.ts'

it('extracts a bounded, inert document thumbnail without active content', () => {
  const html = `<title>Title</title><style>body{color:red}</style><h1>Revenue <em>&amp; costs</em></h1>
    <script>fetch('/secret')</script><div hidden>private</div><img src="https://example.com">
    <p>Quarterly overview</p><iframe>embedded</iframe>`
  expect(htmlThumbnail(Buffer.from(html))).toEqual({ title: 'Revenue & costs', excerpt: 'Quarterly overview' })
  expect(htmlThumbnail(Buffer.from('<title>Dashboard</title><script>app()</script>'))).toEqual({ title: 'Dashboard', excerpt: '' })
  expect(htmlThumbnail(Buffer.from(`<h1>Notes</h1>${'x'.repeat(100000)}`)).excerpt).toHaveLength(600)
})
