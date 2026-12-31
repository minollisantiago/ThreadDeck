import type { ReactNode } from 'react'
import { ChevronRight, type LucideIcon } from 'lucide-react'
import './document-header.css'

type DocumentHeaderProps = {
  navigation: ReactNode
  project?: string
  icon: LucideIcon
  label: string
  status?: { value: string; label: string }
}

export function DocumentHeader({ navigation, project, icon: Icon, label, status }: DocumentHeaderProps) {
  return <header className="chat-pane-header document-header">
    {navigation}
    {project && <>
      <span className="document-project" title={project}><span className="channel-hash" aria-hidden="true">#</span>{project}</span>
      <ChevronRight size={13} aria-hidden="true" />
    </>}
    <Icon className="document-icon" size={15} aria-hidden="true" />
    <strong title={label}>{label}</strong>
    {status && <span role="status" className="document-status" data-status={status.value}>{status.label}</span>}
  </header>
}
