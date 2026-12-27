import { Check } from 'lucide-react'
import { useState, type FormEvent } from 'react'
import { api, guarded } from '../../api'
import { Sheet, useCloseSheet } from '../../components/sheet'
import { useI18n } from '../../i18n'

/** Digits as the other device shows them: "123 456". */
const spaced = (typed: string) =>
  typed
    .replace(/\D/g, '')
    .slice(0, 6)
    .replace(/^(\d{3})(?=\d)/, '$1 ')

/** Types the code that another device shows. `account` is for the
    administrator, who can connect the devices of others. */
export function ConnectDevice({ account, close }: { account?: { id: number; name: string }; close: () => void }) {
  const t = useI18n()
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
  const t = useI18n()
  const leave = useCloseSheet()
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
