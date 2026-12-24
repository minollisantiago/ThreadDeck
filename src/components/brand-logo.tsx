import type { SVGProps } from 'react'

import mark from '../assets/favicon.svg'

export function BrandLogo({ size = 24, ...props }: SVGProps<SVGSVGElement> & { size?: number }) {
  return <svg width={size} height={size} viewBox="0 0 128 128" {...props}><image href={mark} width="128" height="128" /></svg>
}
