import { KeyRound, MonitorSmartphone } from 'lucide-react'
import { useEffect, useState, type FormEvent } from 'react'
import { api, doorChanged, need } from '../api'
import { EntryLayout } from '../components/entry-layout'
import { PasswordField } from '../components/password-field'
import { refusal } from '../features/account/refusal'
import { useI18n } from '../i18n'

function EntryForm({ fresh, button }: { fresh?: boolean; button: string }) {
  const t = useI18n()
  const [who, setWho] = useState({ name: '', password: '' })
  const [asking, setAsking] = useState(false)
  const [problem, setProblem] = useState('')
  const enter = async (e: FormEvent) => {
    e.preventDefault()
    setAsking(true)
    setProblem('')
    const answer = await api.POST('/api/door', { body: who }).catch(() => undefined)
    if (answer?.response.ok) return doorChanged()
    setProblem(refusal(t, answer?.response, t.wrongPassword))
    setAsking(false)
  }
  return (
    <form className="form" onSubmit={(e) => void enter(e)}>
      <div className="field">
        <label htmlFor="account">{t.username}</label>
        <input
          id="account"
          className="input"
          required
          maxLength={30}
          autoComplete="username"
          autoCapitalize="words"
          spellCheck={false}
          autoFocus
          value={who.name}
          onChange={(e) => setWho({ ...who, name: e.target.value })}
        />
      </div>
      <PasswordField
        label={t.password}
        hint={fresh ? t.passwordHint : undefined}
        fresh={fresh}
        value={who.password}
        change={(password) => setWho({ ...who, password })}
      />
      {problem && (
        <p role="alert" className="alert">
          {problem}
        </p>
      )}
      <div className="sheet-end">
        <button className="button main" disabled={asking}>
          {button}
        </button>
      </div>
    </form>
  )
}

/** The first opening of a new server. */
export function Setup() {
  const t = useI18n()
  return (
    <EntryLayout title={t.welcome} hint={t.setupHint}>
      <EntryForm fresh button={t.createMine} />
    </EntryLayout>
  )
}

export function SignIn() {
  const t = useI18n()
  const [byCode, setByCode] = useState(false)
  if (byCode) return <ByCode back={() => setByCode(false)} />
  return (
    <EntryLayout title={t.signIn}>
      <EntryForm button={t.signIn} />
      <div className="other-way">
        <button className="button" onClick={() => setByCode(true)}>
          <MonitorSmartphone />
          {t.withCode}
        </button>
      </div>
    </EntryLayout>
  )
}

const ASK_EVERY = 2000

/** Shows a code until someone types it on a device that is already in. */
function ByCode({ back }: { back: () => void }) {
  const t = useI18n()
  const [code, setCode] = useState<string>()
  useEffect(() => {
    let over = false
    let wait: ReturnType<typeof setTimeout>
    let secret: string | undefined
    const step = async () => {
      try {
        if (!secret) {
          const asked = await need(api.POST('/api/door/code'))
          if (over) return
          secret = asked.secret
          setCode(asked.code)
        } else {
          const { response } = await api.POST('/api/door/code/{secret}', { params: { path: { secret } } })
          if (response.status === 204) return void doorChanged()
          // Too old: show another.
          if (response.status === 404) secret = undefined
        }
      } catch {
        // The server does not answer: ask again.
      }
      if (!over) wait = setTimeout(() => void step(), secret ? ASK_EVERY : 500)
    }
    void step()
    return () => {
      over = true
      clearTimeout(wait)
    }
  }, [])
  return (
    <EntryLayout title={t.signIn}>
      <p className="code numbers" aria-live="polite" aria-label={code?.split('').join(' ')}>
        {code ? `${code.slice(0, 3)} ${code.slice(3)}` : ' '}
      </p>
      <ol className="steps">
        {t.codeSteps.map((step) => (
          <li key={step}>{step}</li>
        ))}
      </ol>
      <div className="other-way">
        <button className="button" onClick={back}>
          <KeyRound />
          {t.withPassword}
        </button>
      </div>
    </EntryLayout>
  )
}
