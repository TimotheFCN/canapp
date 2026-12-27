import { Eye, EyeOff } from 'lucide-react'
import { useId, useState } from 'react'
import { useI18n } from '../i18n'

/** A password that can be read while typing it: mistakes are hard to see
    otherwise. */
export function PasswordField({
  label,
  hint,
  value,
  change,
  fresh,
  focus,
}: {
  label: string
  hint?: string
  value: string
  change: (v: string) => void
  fresh?: boolean
  focus?: boolean
}) {
  const t = useI18n()
  const id = useId()
  const [shown, setShown] = useState(false)
  return (
    <div className="field">
      <label htmlFor={id}>{label}</label>
      <div className="secret">
        <input
          id={id}
          className="input"
          required
          minLength={fresh ? 8 : undefined}
          type={shown ? 'text' : 'password'}
          autoComplete={fresh ? 'new-password' : 'current-password'}
          autoCapitalize="none"
          spellCheck={false}
          data-first={focus}
          value={value}
          onChange={(e) => change(e.target.value)}
        />
        <button
          type="button"
          onClick={() => setShown(!shown)}
          aria-label={shown ? t.hidePassword : t.showPassword}
          title={shown ? t.hidePassword : t.showPassword}
        >
          {shown ? <EyeOff /> : <Eye />}
        </button>
      </div>
      {hint && <span className="hint">{hint}</span>}
    </div>
  )
}
