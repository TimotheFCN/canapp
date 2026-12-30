import { useState, type FormEvent } from 'react'
import { type AccountCard, api, guarded, type Source } from '../../api'
import { useSession } from '../../app/session'
import { Choices } from '../../components/choices'
import { SwitchLine } from '../../components/settings-list'
import { PickField } from '../../components/sheet'
import { useI18n } from '../../i18n'

type Text = 'name' | 'url' | 'username' | 'password'

/** Adds a subscription, or changes `source`. Its login is never shown again: left
    blank, it stays the same. */
export function SourceForm({
  source,
  accounts,
  done,
}: {
  source?: Source
  accounts?: AccountCard[]
  done: () => void
}) {
  const t = useI18n()
  const { profile } = useSession()
  const [value, setValue] = useState({
    name: source?.name ?? '',
    url: '',
    username: '',
    password: '',
    streams: source?.streams ?? 1,
    accounts: source?.accounts ?? null,
  })
  const [problem, setProblem] = useState('')
  const [asking, setAsking] = useState(false)
  const change = (c: Partial<typeof value>) => setValue((old) => ({ ...old, ...c }))
  const login = [value.url, value.username, value.password].some((part) => part !== '')
  const save = async (e: FormEvent) => {
    e.preventDefault()
    setProblem('')
    setAsking(true)
    const address = value.url.trim()
    const body = {
      ...value,
      url: !address || /^https?:\/\//.test(address) ? address : `http://${address}`,
      market: source ? source.market : profile.market,
    }
    const answer = await guarded(() =>
      source
        ? api.PUT('/api/sources/{id}', { params: { path: { id: source.id } }, body })
        : api.POST('/api/sources', { body }),
    ).catch(() => 'failed' as const)
    setAsking(false)
    if (!answer) return
    const status = answer === 'failed' ? 0 : answer.response.status
    if (status === 202) done()
    else
      setProblem(
        status === 409 ? t.subscriptionNameTaken : status === 422 ? t.addressRefused : `${t.wrong}. ${t.wrongHint}`,
      )
  }
  const text = (key: Text, label: string, hint?: string) => (
    <div className="field">
      <label htmlFor={`source-${key}`}>{label}</label>
      <input
        id={`source-${key}`}
        className="input"
        required={key === 'name' || !source || login}
        type={key === 'password' ? 'password' : 'text'}
        inputMode={key === 'url' ? 'url' : undefined}
        autoComplete="off"
        autoCapitalize="none"
        spellCheck={false}
        value={value[key]}
        onChange={(e) => change({ [key]: e.target.value })}
      />
      {hint && <span className="hint">{hint}</span>}
    </div>
  )
  return (
    <form className="form" onSubmit={(e) => void save(e)}>
      {!source && <p className="quiet">{t.addSubscriptionHint}</p>}
      {text('name', t.subscriptionName)}
      {text('url', t.address, source && t.loginKept)}
      <div className="two">
        {text('username', t.username)}
        {text('password', t.password)}
      </div>
      <div className="field">
        <span className="label" aria-hidden="true">
          {t.screens}
        </span>
        <Choices
          className="switch numbers"
          of={['1', '2', '3', '4', '5', '6'].map((id) => ({ id, text: id }))}
          value={String(value.streams)}
          choose={(n) => change({ streams: Number(n) })}
          label={t.screens}
        />
        <span className="hint">{t.screensHint}</span>
      </div>
      {accounts && (accounts.length > 1 || value.accounts) && (
        <>
          <PickField
            label={t.availableTo}
            of={[
              { id: 'everyone', text: t.everyone },
              { id: 'some', text: t.someAccounts },
            ]}
            value={value.accounts ? 'some' : 'everyone'}
            choose={(id) => change({ accounts: id === 'some' ? (value.accounts ?? []) : null })}
          />
          {value.accounts && (
            <ul className="lines">
              {accounts.map((a) => (
                <SwitchLine
                  key={a.id}
                  name={a.name}
                  on={value.accounts!.includes(a.id)}
                  change={(on) =>
                    change({
                      accounts: on ? [...value.accounts!, a.id] : value.accounts!.filter((id) => id !== a.id),
                    })
                  }
                />
              ))}
            </ul>
          )}
        </>
      )}
      {problem && (
        <p role="alert" className="alert">
          {problem}
        </p>
      )}
      <div className="sheet-end">
        <button className="button main" disabled={asking || value.accounts?.length === 0}>
          {source ? t.save : t.addSubscription}
        </button>
      </div>
    </form>
  )
}
