import { CloudOff } from 'lucide-react'
import { Link } from 'react-router'
import { Message } from '../components/message'
import { useI18n } from '../i18n'

export function NotFound() {
  const t = useI18n()
  return (
    <div className="page">
      <Message icon={<CloudOff />} title={t.notFound}>
        <Link to="/" className="button main">
          {t.toHome}
        </Link>
      </Message>
    </div>
  )
}
