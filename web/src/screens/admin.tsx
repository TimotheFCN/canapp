import { useQuery } from '@tanstack/react-query'
import { ExternalLink, KeyRound, MonitorSmartphone, Pencil, Plus, RefreshCw, Trash2, UsersRound } from 'lucide-react'
import { useEffect, useRef, useState, type FormEvent } from 'react'
import { api, client, guarded, need, queries, type AccountCard, type NewSource, type Source } from '../api'
import { languages, type Speech } from '../i18n'
import { useMe, useSpeech } from '../me'
import { Failed, NotFound, PasswordField, Sheet, Sure } from '../parts'
import { ConnectDevice, NewPassword } from './door'

export function Administration() {
  const { account } = useMe()
  return account.kind === 'admin' ? <Space /> : <NotFound />
}

function Space() {
  const t = useSpeech()
  const { profile } = useMe()
  const sources = useQuery(queries.sources())
  const accounts = useQuery(queries.accounts())
  const metadata = useQuery(queries.metadata())
  const [connecting, setConnecting] = useState(false)
  const [adding, setAdding] = useState(false)
  const [removing, setRemoving] = useState<Source | 'metadata'>()

  // New channels, films and posters appear as soon as they are there.
  const reading = (sources.data?.some((s) => s.refreshing) ?? false) || (metadata.data?.left ?? 0) > 0
  const before = useRef(reading)
  useEffect(() => {
    if (before.current && !reading) void client.invalidateQueries({ predicate: (q) => q.queryKey[0] !== 'sources' && q.queryKey[0] !== 'metadata' })
    before.current = reading
  }, [reading])

  const again = () => client.invalidateQueries({ queryKey: ['sources'] })
  const refresh = async (name: string) => {
    await need(api.POST('/api/sources/{name}/refresh', { params: { path: { name } } }))
    await again()
  }
  const remove = async () => {
    const answer = await guarded(async () => removing === 'metadata' ? api.DELETE('/api/metadata') : api.DELETE('/api/sources/{name}', { params: { path: { name: removing!.name } } }))
    if (!answer) return
    if (!answer.response.ok) throw new Error(`${answer.response.status}`)
    setRemoving(undefined)
    await client.invalidateQueries()
  }

  return (
    <div className="page settings">
      <div className="page-top"><h1>{t.administration}</h1></div>
      <section>
        <h2>{t.subscriptions}</h2>
        {sources.isError && <Failed retry={() => void sources.refetch()} />}
        <ul className="sources">
          {sources.data?.map((s) => (
            <li key={s.name}>
              <div>
                <h3>{s.name}</h3>
                <p className="quiet">{s.refreshing ? t.reading : !s.playable ? t.fileOnly : s.refreshed ? t.upToDate(t.ago(s.refreshed)) : ''}</p>
                {s.account != null && <p className="quiet">{t.onlyFor(accounts.data?.find((a) => a.id === s.account)?.name ?? '')}</p>}
                {s.error && !s.refreshing && <p className="alert">{t.failed}</p>}
              </div>
              {s.playable && <button className="button plain" disabled={s.refreshing} onClick={() => void refresh(s.name)}><RefreshCw className={s.refreshing ? 'turning' : ''} />{t.refresh}</button>}
              <button className="button plain round danger" onClick={() => setRemoving(s)} aria-label={`${t.remove} ${s.name}`} title={t.remove}><Trash2 /></button>
            </li>
          ))}
        </ul>
        <button className="button" onClick={() => setAdding(true)}><Plus />{t.addSubscription}</button>
      </section>
      <section>
        <h2>{t.descriptions}</h2>
        {metadata.data?.language ? (
          <ul className="sources">
            <li>
              <div>
                <h3>TMDB</h3>
                {metadata.data.failing
                  ? <p className="alert">{t.descriptionsFailing}</p>
                  : <p className="quiet">{metadata.data.left > 0 ? t.titlesLeft(t.number(metadata.data.left), metadata.data.left > 1) : t.titlesDone}</p>}
              </div>
              <button className="button plain" onClick={() => setConnecting(true)}><Pencil />{t.change}</button>
              <button className="button plain round danger" onClick={() => setRemoving('metadata')} aria-label={`${t.remove} TMDB`} title={t.remove}><Trash2 /></button>
            </li>
          </ul>
        ) : metadata.data && (
          <>
            <p className="quiet">{t.descriptionsHint}</p>
            <button className="button" onClick={() => setConnecting(true)}><Plus />{t.connectDescriptions}</button>
          </>
        )}
      </section>
      <Accounts />
      {connecting && (
        <Sheet title={t.descriptions} close={() => setConnecting(false)}>
          <MetadataForm known={!!metadata.data?.language} language={metadata.data?.language ?? profile.language} done={() => { setConnecting(false); void client.invalidateQueries({ queryKey: ['metadata'] }) }} />
        </Sheet>
      )}
      {adding && <Sheet title={t.addSubscription} close={() => setAdding(false)}><SourceForm market={profile.market} accounts={accounts.data ?? []} done={() => { setAdding(false); void again() }} /></Sheet>}
      {removing && (
        <Sure
          title={`${t.remove} ${removing === 'metadata' ? 'TMDB' : removing.name}`}
          hint={removing === 'metadata' ? t.removeDescriptionsSure : t.removeSubscriptionSure}
          button={t.remove}
          yes={remove}
          close={() => setRemoving(undefined)}
        />
      )}
    </div>
  )
}

/** "Shared: Ana, Bo". */
function describe(t: Speech, a: AccountCard): string {
  const kind = { admin: t.administrator, personal: t.personalAccount, shared: t.sharedAccount }[a.kind]
  const people = a.kind === 'shared' && a.people.length > 0 ? ` (${a.people.join(', ')})` : ''
  return `${kind}${people}, ${t.deviceCount(a.devices)}`
}

function Accounts() {
  const t = useSpeech()
  const accounts = useQuery(queries.accounts())
  const [adding, setAdding] = useState(false)
  const [managed, setManaged] = useState<AccountCard>()
  const [doing, setDoing] = useState<'connect' | 'password' | 'remove'>()
  const again = () => client.invalidateQueries({ queryKey: ['accounts'] })
  const finish = () => {
    setDoing(undefined)
    setManaged(undefined)
    void again()
  }
  const id = managed?.id ?? 0
  const share = async () => {
    const answer = await guarded(() => api.POST('/api/accounts/{id}/share', { params: { path: { id } } }))
    if (answer) finish()
  }
  const remove = async () => {
    const answer = await guarded(() => api.DELETE('/api/accounts/{id}', { params: { path: { id } } }))
    if (!answer) return
    if (!answer.response.ok) throw new Error(`${answer.response.status}`)
    finish()
  }
  return (
    <section>
      <h2>{t.accounts}</h2>
      <p className="quiet">{t.accountsHint}</p>
      {accounts.isError && <Failed retry={() => void accounts.refetch()} />}
      <ul className="sources">
        {accounts.data?.map((a) => (
          <li key={a.id}>
            <div>
              <h3>{a.name}</h3>
              <p className="quiet">{describe(t, a)}</p>
            </div>
            {a.kind !== 'admin' && <button className="button plain" onClick={() => setManaged(a)} aria-label={`${t.manage} ${a.name}`}><Pencil />{t.manage}</button>}
          </li>
        ))}
      </ul>
      <button className="button" onClick={() => setAdding(true)}><Plus />{t.addAccount}</button>
      {adding && <Sheet title={t.addAccount} close={() => setAdding(false)}><AccountForm done={() => { setAdding(false); void again() }} /></Sheet>}
      {managed && !doing && (
        <Sheet title={managed.name} close={() => setManaged(undefined)}>
          <div className="sheet-choices">
            <button className="button" onClick={() => setDoing('connect')}><MonitorSmartphone />{t.connectDevice}</button>
            {managed.kind === 'personal' && <button className="button" onClick={() => void share()}><UsersRound />{t.letShare}</button>}
            <button className="button" onClick={() => setDoing('password')}><KeyRound />{t.giveNewPassword}</button>
            <button className="button danger" onClick={() => setDoing('remove')}><Trash2 />{t.removeAccount}</button>
          </div>
        </Sheet>
      )}
      {managed && doing === 'connect' && <ConnectDevice account={managed} close={finish} />}
      {managed && doing === 'password' && (
        <NewPassword title={t.giveNewPassword} hint={t.giveNewPasswordHint} close={finish} save={(password) => api.PUT('/api/accounts/{id}/password', { params: { path: { id } }, body: { password } })} />
      )}
      {managed && doing === 'remove' && <Sure title={`${t.remove} ${managed.name}`} hint={t.removeAccountSure} button={t.removeAccount} yes={remove} close={finish} />}
    </section>
  )
}

function AccountForm({ done }: { done: () => void }) {
  const t = useSpeech()
  const [value, setValue] = useState({ name: '', password: '', shared: false })
  const [asking, setAsking] = useState(false)
  const [problem, setProblem] = useState('')
  const save = async (e: FormEvent) => {
    e.preventDefault()
    setAsking(true)
    setProblem('')
    const answer = await guarded(() => api.POST('/api/accounts', { body: value })).catch(() => 'failed' as const)
    setAsking(false)
    if (!answer) return
    const status = answer === 'failed' ? 0 : answer.response.status
    if (status === 200) done()
    else setProblem(status === 409 ? t.nameTaken : status === 422 ? t.tooShort : `${t.wrong}. ${t.wrongHint}`)
  }
  return (
    <form className="form" onSubmit={(e) => void save(e)}>
      <div className="field">
        <label htmlFor="account-name">{t.accountName}</label>
        <input id="account-name" className="input" required maxLength={30} autoComplete="off" value={value.name} onChange={(e) => setValue({ ...value, name: e.target.value })} />
      </div>
      <fieldset className="field">
        <legend>{t.whoUses}</legend>
        <div className="radios">
          {[false, true].map((shared) => (
            <label key={String(shared)}>
              <input type="radio" name="shared" checked={value.shared === shared} onChange={() => setValue({ ...value, shared })} />
              <span>{shared ? t.severalPeople : t.onePerson}</span>
            </label>
          ))}
        </div>
      </fieldset>
      <PasswordField label={t.password} hint={t.passwordHint} fresh value={value.password} change={(password) => setValue({ ...value, password })} />
      {problem && <p role="alert" className="alert">{problem}</p>}
      <div className="form-end"><button className="button main" disabled={asking}>{t.addAccount}</button></div>
    </form>
  )
}

function SourceForm({ market, accounts, done }: { market: string; accounts: AccountCard[]; done: () => void }) {
  const t = useSpeech()
  const [value, setValue] = useState<NewSource>({ name: '', url: '', username: '', password: '', market, streams: 1 })
  const [failed, setFailed] = useState(false)
  const change = (c: Partial<NewSource>) => setValue((old) => ({ ...old, ...c }))
  const save = async (e: FormEvent) => {
    e.preventDefault()
    setFailed(false)
    const url = /^https?:\/\//.test(value.url.trim()) ? value.url.trim() : `http://${value.url.trim()}`
    const answer = await guarded(() => api.POST('/api/sources', { body: { ...value, url } })).catch(() => 'failed' as const)
    if (answer === 'failed' || (answer && !answer.response.ok)) setFailed(true)
    else if (answer) done()
  }
  const text = (key: 'name' | 'url' | 'username' | 'password', label: string, hint?: string) => (
    <div className="field">
      <label htmlFor={`source-${key}`}>{label}</label>
      <input id={`source-${key}`} className="input" required type={key === 'password' ? 'password' : 'text'} inputMode={key === 'url' ? 'url' : undefined} autoComplete="off" autoCapitalize="none" spellCheck={false} value={value[key]} onChange={(e) => change({ [key]: e.target.value })} />
      {hint && <span className="hint">{hint}</span>}
    </div>
  )
  return (
    <form className="form" onSubmit={(e) => void save(e)}>
      <p className="quiet">{t.addSubscriptionHint}</p>
      {text('name', t.subscriptionName, t.subscriptionNameHint)}
      {text('url', t.address)}
      <div className="two">{text('username', t.username)}{text('password', t.password)}</div>
      <div className="field">
        <label htmlFor="streams">{t.screens}</label>
        <select id="streams" className="input" value={value.streams} onChange={(e) => change({ streams: Number(e.target.value) })}>
          {[1, 2, 3, 4, 5, 6].map((n) => <option key={n}>{n}</option>)}
        </select>
        <span className="hint">{t.screensHint}</span>
      </div>
      {accounts.length > 1 && (
        <div className="field">
          <label htmlFor="for-whom">{t.forWhom}</label>
          <select id="for-whom" className="input" value={value.account ?? ''} onChange={(e) => change({ account: Number(e.target.value) || null })}>
            <option value="">{t.everyone}</option>
            {accounts.map((a) => <option key={a.id} value={a.id}>{a.name}</option>)}
          </select>
        </div>
      )}
      {failed && <p role="alert" className="alert">{t.wrong}. {t.wrongHint}</p>}
      <div className="form-end"><button className="button main">{t.addSubscription}</button></div>
    </form>
  )
}

function MetadataForm({ language, known, done }: { language: string; known: boolean; done: () => void }) {
  const t = useSpeech()
  const [value, setValue] = useState({ token: '', language })
  const [state, setState] = useState<'ready' | 'asking' | 'refused' | 'failed'>('ready')
  const save = async (e: FormEvent) => {
    e.preventDefault()
    setState('asking')
    const answer = await guarded(() => api.PUT('/api/metadata', { body: value })).catch(() => 'failed' as const)
    if (answer === 'failed') setState('failed')
    else if (!answer) setState('ready')
    else if (answer.response.ok) done()
    else setState(answer.response.status === 422 ? 'refused' : 'failed')
  }
  return (
    <form className="form" onSubmit={(e) => void save(e)}>
      <ol className="steps">{t.descriptionsSteps.map((step) => <li key={step}>{step}</li>)}</ol>
      <a className="button" href="https://www.themoviedb.org/settings/api" target="_blank" rel="noreferrer"><ExternalLink />{t.openTmdb}</a>
      <div className="field">
        <label htmlFor="metadata-token">{t.key}</label>
        <input id="metadata-token" className="input" required={!known} type="password" autoComplete="off" value={value.token} onChange={(e) => { setValue({ ...value, token: e.target.value }); setState('ready') }} />
        {known && <span className="hint">{t.keyKept}</span>}
      </div>
      <div className="field">
        <label htmlFor="metadata-language">{t.descriptionsLanguage}</label>
        <select id="metadata-language" className="input" value={value.language} onChange={(e) => setValue({ ...value, language: e.target.value })}>
          {Object.keys(languages).map((l) => <option key={l} value={l}>{new Intl.DisplayNames(l, { type: 'language' }).of(l)}</option>)}
        </select>
      </div>
      {state === 'refused' && <p role="alert" className="alert">{t.keyRefused}</p>}
      {state === 'failed' && <p role="alert" className="alert">{t.wrong}. {t.wrongHint}</p>}
      <div className="form-end"><button className="button main" disabled={state === 'asking'}>{t.save}</button></div>
    </form>
  )
}
