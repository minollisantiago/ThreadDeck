import type { ReactNode } from 'react'

// Keep the controlled region, but do not mount hidden session rows.
export function ProjectCollapse({ id, collapsed, children }: { id: string; collapsed: boolean; children: ReactNode }) {
  return <div id={id} className="project-collapse" data-collapsed={collapsed} inert={collapsed} aria-hidden={collapsed}>
    <div className="project-collapse-clip">{!collapsed && children}</div>
  </div>
}
