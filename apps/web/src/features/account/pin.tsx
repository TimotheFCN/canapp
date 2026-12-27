import { useState } from 'react'
import { api, guarded, queryClient, type Profile } from '../../api'
import { Sheet } from '../../components/sheet'
import { useI18n } from '../../i18n'
import { refusal } from './refusal'

/** Four digits. Sent as soon as they are there. */
function PinField({ send }: { send: (pin: string) => Promise<string | undefined> }) {
  const t = useI18n()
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
  const t = useI18n()
  const path = { params: { path: { id: profile.id } } }
  const opened = async () => {
    // What was refused meanwhile is asked again.
    await queryClient.invalidateQueries({ queryKey: ['profiles'] })
    void queryClient.invalidateQueries()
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
  const t = useI18n()
  const send = async (pin: string) => {
    const answer = await guarded(() =>
      api.PUT('/api/profiles/{id}/pin', { params: { path: { id: profile.id } }, body: { pin } }),
    ).catch(() => 'failed' as const)
    if (answer === 'failed') return refusal(t, undefined, '')
    if (!answer) return
    if (!answer.response.ok) return refusal(t, answer.response, t.wrongPasswordOnly)
    await queryClient.invalidateQueries({ queryKey: ['profiles'] })
    close()
  }
  return (
    <Sheet title={t.newPin} close={close}>
      <PinField send={send} />
    </Sheet>
  )
}
