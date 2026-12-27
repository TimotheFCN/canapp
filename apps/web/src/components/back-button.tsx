import { ArrowLeft } from 'lucide-react'
import { useNavigate } from 'react-router'
import { useI18n } from '../i18n'

/** To where one comes from, or to `to` when the page was opened directly. */
export function BackButton({ to }: { to: string }) {
  const t = useI18n()
  const go = useNavigate()
  return (
    <button className="button clear way-back" onClick={() => (history.state?.idx > 0 ? go(-1) : go(to))}>
      <ArrowLeft />
      {t.back}
    </button>
  )
}
