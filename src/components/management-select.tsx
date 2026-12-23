import type { ComponentProps } from 'react'
import { ChevronDown } from 'lucide-react'

export function ManagementSelect(props: ComponentProps<'select'>) {
  return <span className="management-select">
    <select {...props} />
    <ChevronDown size={14} aria-hidden="true" />
  </span>
}
