import { Check, KeyRound, MonitorSmartphone } from 'lucide-react'
import { useEffect, useState, type FormEvent, type ReactNode } from 'react'
import { api, client, doorChanged, guarded, need, onPasswordNeeded, type Account, type Profile } from '../api'
import type { Speech } from '../i18n'
import { useSpeech } from '../me'
import { Mark, PasswordField } from '../parts'
import { Sheet, useLeave } from '../sheet'

/** Why a password was not accepted, in words. */
function refusal(t: Speech, response: Response | undefined, wrong: string): string {
  if (response?.status === 403) return wrong
  if (response?.status === 422) return t.tooShort
  if (response?.status === 429) return t.waitFor(Number(response.headers.get('retry-after')) || 5)
  return `${t.wrong}. ${t.wrongHint}`
}

export function Entry({ title, hint, children }: { title: string; hint?: string; children: ReactNode }) {
  return (
    <main className="welcome">
      <div className="brand">
        <Mark />
        <span>Canapp</span>
      </div>
      <div className="welcome-panel">
        <h1>{title}</h1>
        {hint && <p className="quiet">{hint}</p>}
        {children}
      </div>
    </main>
  )
}

function EntryForm({ fresh, button }: { fresh?: boolean; button: string }) {
  const t = useSpeech()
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
  const t = useSpeech()
  return (
    <Entry title={t.welcome} hint={t.setupHint}>
      <EntryForm fresh button={t.createMine} />
    </Entry>
  )
}

export function SignIn() {
  const t = useSpeech()
  const [byCode, setByCode] = useState(false)
  if (byCode) return <ByCode back={() => setByCode(false)} />
  return (
    <Entry title={t.signIn}>
      <EntryForm button={t.signIn} />
      <div className="other-way">
        <button className="button" onClick={() => setByCode(true)}>
          <MonitorSmartphone />
          {t.withCode}
        </button>
      </div>
    </Entry>
  )
}

const ASK_EVERY = 2000

/** Shows a code until someone types it on a device that is already in. */
function ByCode({ back }: { back: () => void }) {
  const t = useSpeech()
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
    <Entry title={t.signIn}>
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
    </Entry>
  )
}

/** Waits for a change that needs the password, and asks for it. */
export function PasswordAgain({ account }: { account: Account }) {
  const t = useSpeech()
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

/** Digits as the other device shows them: "123 456". */
const spaced = (typed: string) =>
  typed
    .replace(/\D/g, '')
    .slice(0, 6)
    .replace(/^(\d{3})(?=\d)/, '$1 ')

/** Four digits. Sent as soon as they are there. */
function PinField({ send }: { send: (pin: string) => Promise<string | undefined> }) {
  const t = useSpeech()
  const [pin, setPin] = useState('')
  const [asking, setAsking] = useState(false)
  const [problem, setProblem] = useState('')
  const change = async (typed: string) => {
    const digits = typed.replace(/\D/g, '').slice(0, 4)
    setPin(digits)
    if (digits.length < 4) return
    setAsking(true)
    setProblem('')
    const wrong = await send(digits)
    setAsking(false)
    setPin('')
    setProblem(wrong ?? '')
  }
  return (
    <>
      <div className={problem ? 'pin wrong' : 'pin'} key={problem}>
        {[0, 1, 2, 3].map((i) => (
          <span key={i} data-on={i < pin.length} />
        ))}
        <input
          className="pin-input"
          type="password"
          inputMode="numeric"
          autoComplete="off"
          autoFocus
          data-first
          aria-label={t.pin}
          readOnly={asking}
          value={pin}
          onChange={(e) => void change(e.target.value)}
        />
      </div>
      {problem && (
        <p role="alert" className="alert">
          {problem}
        </p>
      )}
    </>
  )
}

/** Before entering someone's profile. */
export function EnterPin({ profile, enter, close }: { profile: Profile; enter: () => void; close: () => void }) {
  const t = useSpeech()
  const path = { params: { path: { id: profile.id } } }
  const opened = async () => {
    // What was refused meanwhile is asked again.
    await client.invalidateQueries({ queryKey: ['profiles'] })
    void client.invalidateQueries()
    enter()
  }
  const send = async (pin: string) => {
    const answer = await api.POST('/api/profiles/{id}/open', { ...path, body: { pin } }).catch(() => undefined)
    if (!answer?.response.ok) return refusal(t, answer?.response, t.wrongPin)
    await opened()
  }
  const forgotten = async () => {
    const answer = await guarded(() => api.DELETE('/api/profiles/{id}/pin', path)).catch(() => undefined)
    if (answer?.response.ok) await opened()
  }
  return (
    <Sheet title={t.pinOf(profile.name)} close={close}>
      <PinField send={send} />
      <div className="sheet-end">
        <button className="button plain" onClick={() => void forgotten()}>
          {t.forgottenPin}
        </button>
      </div>
    </Sheet>
  )
}

export function NewPin({ profile, close }: { profile: Profile; close: () => void }) {
  const t = useSpeech()
  const send = async (pin: string) => {
    const answer = await guarded(() =>
      api.PUT('/api/profiles/{id}/pin', { params: { path: { id: profile.id } }, body: { pin } }),
    ).catch(() => 'failed' as const)
    if (answer === 'failed') return refusal(t, undefined, '')
    if (!answer) return
    if (!answer.response.ok) return refusal(t, answer.response, t.wrongPasswordOnly)
    await client.invalidateQueries({ queryKey: ['profiles'] })
    close()
  }
  return (
    <Sheet title={t.newPin} close={close}>
      <PinField send={send} />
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
  const t = useSpeech()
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

/** Types the code that another device shows. `account` is for the
    administrator, who can connect the devices of others. */
export function ConnectDevice({ account, close }: { account?: { id: number; name: string }; close: () => void }) {
  const t = useSpeech()
  const [code, setCode] = useState('')
  const [state, setState] = useState<'ready' | 'asking' | 'unknown' | 'failed'>('ready')
  const [connected, setConnected] = useState<string>()
  const connect = async (e: FormEvent) => {
    e.preventDefault()
    setState('asking')
    const body = { code, account: account?.id }
    const answer = await guarded(() => api.POST('/api/devices', { body })).catch(() => 'failed' as const)
    if (answer === 'failed') return setState('failed')
    if (!answer) return setState('ready')
    if (answer.data) setConnected(answer.data)
    else setState(answer.response.status === 404 ? 'unknown' : 'failed')
  }
  return (
    <Sheet title={connected ? t.deviceConnected : t.connectDevice} close={close}>
      {connected ? (
        <Connected name={connected} />
      ) : (
        <form className="form" onSubmit={(e) => void connect(e)}>
          <p className="quiet">{t.connectDeviceHint}</p>
          <div className="field">
            <label htmlFor="code">{t.code}</label>
            <input
              id="code"
              className="input code-input numbers"
              required
              inputMode="numeric"
              autoComplete="off"
              data-first
              maxLength={7}
              placeholder="000 000"
              value={code}
              onChange={(e) => {
                setCode(spaced(e.target.value))
                setState('ready')
              }}
            />
          </div>
          {state === 'unknown' && (
            <p role="alert" className="alert">
              {t.codeUnknown}
            </p>
          )}
          {state === 'failed' && (
            <p role="alert" className="alert">
              {t.wrong}. {t.wrongHint}
            </p>
          )}
          <div className="sheet-end">
            <button className="button main" disabled={state === 'asking' || code.length < 7}>
              {t.connect}
            </button>
          </div>
        </form>
      )}
    </Sheet>
  )
}

function Connected({ name }: { name: string }) {
  const t = useSpeech()
  const leave = useLeave()
  return (
    <div className="well-done">
      <Check aria-hidden="true" />
      <p>{name}</p>
      <button className="button main" data-first onClick={leave}>
        {t.done}
      </button>
    </div>
  )
}
