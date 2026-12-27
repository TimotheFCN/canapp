import { CloudOff } from 'lucide-react'
import type { ReactNode } from 'react'
import { useI18n } from '../i18n'

/** In the middle of the page, instead of what could not be shown. */
export function Message({ icon, title, children }: { icon: ReactNode; title: string; children?: ReactNode }) {
  return (
    <div className="message" role="status">
      {icon}
      <h2>{title}</h2>
      {children}
    </div>
  )
}

/** What could not be loaded, and a button to try again. */
export function Failed({ retry, title }: { retry: () => void; title?: string }) {
  const t = useI18n()
  return (
    <Message icon={<CloudOff />} title={title ?? t.wrong}>
      <p className="quiet">{t.wrongHint}</p>
      <button className="button main" onClick={retry}>
        {t.retry}
      </button>
    </Message>
  )
}
