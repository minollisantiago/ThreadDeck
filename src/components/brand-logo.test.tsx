// @vitest-environment jsdom
import { readFileSync } from 'node:fs'
import { cleanup, render } from '@testing-library/react'
import { afterEach, expect, it } from 'vitest'
import { BrandLogo } from './brand-logo'
import mark from '../assets/favicon.svg'

afterEach(cleanup)

it('uses the Evenstar favicon in the UI and its desktop export in both local windows', () => {
  const { container } = render(<BrandLogo size={25} aria-label="ThreadDeck" />)
  const logo = container.querySelector('svg')!
  expect(logo.getAttribute('width')).toBe('25')
  expect(logo.querySelector('image')?.getAttribute('href')).toBe(mark)
  for (const file of ['../../electron/app-preview.html', '../../electron/startup.html']) {
    const source = readFileSync(new URL(file, import.meta.url), 'utf8')
    expect(source).toContain('"brand.png"')
  }
})
