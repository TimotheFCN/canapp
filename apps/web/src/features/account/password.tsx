import { useEffect, useState, type FormEvent } from 'react'
import { api, guarded, onPasswordNeeded, type Account } from '../../api'
import { PasswordField } from '../../components/password-field'
import { Sheet } from '../../components/sheet'
import { useI18n } from '../../i18n'
import { refusal } from './refusal'

/** Waits for a change that needs the password, and asks for it. */
export function PasswordPrompt({ account }: { account: Account }) {
  const t = useI18n()
  const [asked, setAsked] = useState<{ answer: (given: boolean) => void }>()
  const [password, setPassword] = useState('')
  const [asking, setAsking] = useState(false)
  const [problem, setProblem] = useState('')
  useEffect(() => {
    onPasswordNeeded(
      () =>
        new Promise((answer) => {
          setPassword('')
          setProblem('')
          setAsked({ answer })
        }),
    )
    return () => onPasswordNeeded(() => Promise.resolve(false))
  }, [])
  if (!asked) return null
  const finish = (given: boolean) => {
    setAsked(undefined)
    asked.answer(given)
  }
  const give = async (e: FormEvent) => {
    e.preventDefault()
    setAsking(true)
    setProblem('')
    const answer = await api.POST('/api/trust', { body: { password } }).catch(() => undefined)
    setAsking(false)
    if (answer?.response.ok) finish(true)
    else setProblem(refusal(t, answer?.response, t.wrongPasswordOnly))
  }
  return (
    <Sheet title={t.confirmPassword} close={() => finish(false)}>
      <form className="form" onSubmit={(e) => void give(e)}>
        {/* For password managers. */}
        <input hidden readOnly autoComplete="username" value={account.name} />
        <PasswordField label={t.password} focus value={password} change={setPassword} />
        {problem && (
          <p role="alert" className="alert">
            {problem}
          </p>
        )}
        <div className="sheet-end">
          <button className="button main" disabled={asking}>
            {t.continueSetup}
          </button>
        </div>
      </form>
    </Sheet>
  )
}

/** Chooses a password for an account that exists. */
export function NewPassword({
  title,
  hint,
  save,
  close,
}: {
  title: string
  hint?: string
  save: (password: string) => Promise<{ response: Response }>
  close: () => void
}) {
  const t = useI18n()
  const [password, setPassword] = useState('')
  const [asking, setAsking] = useState(false)
  const [problem, setProblem] = useState('')
  const submit = async (e: FormEvent) => {
    e.preventDefault()
    setAsking(true)
    setProblem('')
    const answer = await guarded(() => save(password)).catch(() => 'failed' as const)
    setAsking(false)
    if (answer === 'failed') setProblem(refusal(t, undefined, ''))
    else if (answer?.response.ok) close()
    else if (answer) setProblem(refusal(t, answer.response, t.wrongPasswordOnly))
  }
  return (
    <Sheet title={title} close={close}>
      <form className="form" onSubmit={(e) => void submit(e)}>
        {hint && <p className="quiet">{hint}</p>}
        <PasswordField label={t.newPassword} hint={t.passwordHint} fresh focus value={password} change={setPassword} />
        {problem && (
          <p role="alert" className="alert">
            {problem}
          </p>
        )}
        <div className="sheet-end">
          <button className="button main" disabled={asking}>
            {t.save}
          </button>
        </div>
      </form>
    </Sheet>
  )
}
