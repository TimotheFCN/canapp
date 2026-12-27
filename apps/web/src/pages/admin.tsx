import { useQuery } from '@tanstack/react-query'
import {
  ExternalLink,
  Images,
  KeyRound,
  MonitorSmartphone,
  Pencil,
  Plus,
  RefreshCw,
  Trash2,
  Tv,
  UserRound,
  UserRoundCog,
  UsersRound,
} from 'lucide-react'
import { useEffect, useRef, useState, type FormEvent } from 'react'
import { type AccountCard, api, guarded, need, type NewSource, queries, queryClient, type Source } from '../api'
import { useSession } from '../app/session'
import { BackButton } from '../components/back-button'
import { Choices } from '../components/choices'
import { Failed } from '../components/message'
import { PasswordField } from '../components/password-field'
import { Group, Line } from '../components/settings-list'
import { Confirm, Options, PickField, Sheet } from '../components/sheet'
import { ConnectDevice } from '../features/account/connect-device'
import { NewPassword } from '../features/account/password'
import { languageChoices } from '../features/profiles/profile-form'
import { type I18n, useI18n } from '../i18n'
import { NotFound } from './not-found'

export function Administration() {
  const { account } = useSession()
  return account.kind === 'admin' ? <Space /> : <NotFound />
}

function Space() {
  const t = useI18n()
  const { profile } = useSession()
  const sources = useQuery(queries.sources())
  const accounts = useQuery(queries.accounts())
  const metadata = useQuery(queries.metadata())
  const [managed, setManaged] = useState<Source | 'metadata'>()
  const [doing, setDoing] = useState<'add' | 'connect' | 'remove'>()
  const finish = () => {
    setManaged(undefined)
    setDoing(undefined)
  }

  // New channels, films and posters appear as soon as they are there.
  const reading = (sources.data?.some((s) => s.refreshing) ?? false) || (metadata.data?.left ?? 0) > 0
  const before = useRef(reading)
  useEffect(() => {
    if (before.current && !reading)
      void queryClient.invalidateQueries({
        predicate: (q) => q.queryKey[0] !== 'sources' && q.queryKey[0] !== 'metadata',
      })
    before.current = reading
  }, [reading])

  const again = () => queryClient.invalidateQueries({ queryKey: ['sources'] })
  const refresh = async (name: string) => {
    finish()
    await need(api.POST('/api/sources/{name}/refresh', { params: { path: { name } } }))
    await again()
  }
  const remove = async () => {
    const answer = await guarded(async () =>
      managed === 'metadata'
        ? api.DELETE('/api/metadata')
        : api.DELETE('/api/sources/{name}', { params: { path: { name: managed!.name } } }),
    )
    if (!answer) return
    if (!answer.response.ok) throw new Error(`${answer.response.status}`)
    finish()
    await queryClient.invalidateQueries()
  }
  const name = managed === 'metadata' ? 'TMDB' : managed?.name

  return (
    <div className="page settings">
      <BackButton to="/settings" />
      <h1>{t.administration}</h1>
      {sources.isError ? (
        <Failed retry={() => void sources.refetch()} />
      ) : (
        <Group title={t.subscriptions}>
          {sources.data?.map((s) => (
            <Line
              key={s.name}
              icon={s.refreshing ? <RefreshCw className="turning" /> : <Tv />}
              name={s.name}
              act={() => setManaged(s)}
              more={[
                s.refreshing ? t.reading : !s.playable ? t.fileOnly : s.refreshed ? t.upToDate(t.ago(s.refreshed)) : '',
                s.account != null && t.onlyFor(accounts.data?.find((a) => a.id === s.account)?.name ?? ''),
              ]
                .filter(Boolean)
                .join('. ')}
              alert={s.error && !s.refreshing && t.failed}
            />
          ))}
          <Line icon={<Plus />} name={t.addSubscription} act={() => setDoing('add')} />
        </Group>
      )}
      {metadata.data && (
        <Group title={t.descriptions} hint={metadata.data.language ? undefined : t.descriptionsHint}>
          {metadata.data.language ? (
            <Line
              icon={<Images />}
              name="TMDB"
              act={() => setManaged('metadata')}
              alert={metadata.data.failing && t.descriptionsFailing}
              more={
                !metadata.data.failing &&
                (metadata.data.left > 0 ? t.titlesLeft(t.number(metadata.data.left)) : t.titlesDone)
              }
            />
          ) : (
            <Line icon={<Plus />} name={t.connectDescriptions} act={() => setDoing('connect')} />
          )}
        </Group>
      )}
      <Accounts />
      {managed && !doing && (
        <Sheet title={name!} close={finish}>
          <ul className="lines">
            {managed === 'metadata' && <Line icon={<Pencil />} name={t.change} act={() => setDoing('connect')} />}
            {managed !== 'metadata' && managed.playable && !managed.refreshing && (
              <Line icon={<RefreshCw />} name={t.refresh} act={() => void refresh(managed.name)} />
            )}
            <Line icon={<Trash2 />} name={t.remove} danger act={() => setDoing('remove')} />
          </ul>
        </Sheet>
      )}
      {doing === 'connect' && (
        <Sheet title={t.descriptions} close={finish}>
          <MetadataForm
            known={!!metadata.data?.language}
            language={metadata.data?.language ?? profile.language}
            done={() => {
              finish()
              void queryClient.invalidateQueries({ queryKey: ['metadata'] })
            }}
          />
        </Sheet>
      )}
      {doing === 'add' && (
        <Sheet title={t.addSubscription} close={finish}>
          <SourceForm
            market={profile.market}
            accounts={accounts.data ?? []}
            done={() => {
              finish()
              void again()
            }}
          />
        </Sheet>
      )}
      {doing === 'remove' && (
        <Confirm
          title={`${t.remove} ${name}`}
          hint={managed === 'metadata' ? t.removeDescriptionsSure : t.removeSubscriptionSure}
          button={t.remove}
          yes={remove}
          close={finish}
        />
      )}
    </div>
  )
}

/** "Shared: Ana, Bo". */
function describe(t: I18n, a: AccountCard): string {
  const kind = { admin: t.administrator, personal: t.personalAccount, shared: t.sharedAccount }[a.kind]
  const people = a.kind === 'shared' && a.people.length > 0 ? ` (${a.people.join(', ')})` : ''
  return `${kind}${people}, ${t.deviceCount(a.devices)}`
}

function Accounts() {
  const t = useI18n()
  const accounts = useQuery(queries.accounts())
  const [adding, setAdding] = useState(false)
  const [managed, setManaged] = useState<AccountCard>()
  const [doing, setDoing] = useState<'connect' | 'password' | 'remove'>()
  const again = () => queryClient.invalidateQueries({ queryKey: ['accounts'] })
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
    <>
      {accounts.isError ? (
        <Failed retry={() => void accounts.refetch()} />
      ) : (
        <Group title={t.accounts}>
          {accounts.data?.map((a) => (
            <Line
              key={a.id}
              icon={KINDS[a.kind]}
              name={a.name}
              more={describe(t, a)}
              act={a.kind === 'admin' ? undefined : () => setManaged(a)}
            />
          ))}
          <Line icon={<Plus />} name={t.addAccount} act={() => setAdding(true)} />
        </Group>
      )}
      {adding && (
        <Sheet title={t.addAccount} close={() => setAdding(false)}>
          <AccountForm
            done={() => {
              setAdding(false)
              void again()
            }}
          />
        </Sheet>
      )}
      {managed && !doing && (
        <Sheet title={managed.name} close={() => setManaged(undefined)}>
          <ul className="lines">
            <Line icon={<MonitorSmartphone />} name={t.connectDevice} act={() => setDoing('connect')} />
            {managed.kind === 'personal' && <Line icon={<UsersRound />} name={t.letShare} act={() => void share()} />}
            <Line icon={<KeyRound />} name={t.resetPassword} act={() => setDoing('password')} />
            <Line icon={<Trash2 />} name={t.removeAccount} danger act={() => setDoing('remove')} />
          </ul>
        </Sheet>
      )}
      {managed && doing === 'connect' && <ConnectDevice account={managed} close={finish} />}
      {managed && doing === 'password' && (
        <NewPassword
          title={t.resetPassword}
          hint={t.resetPasswordHint}
          close={finish}
          save={(password) => api.PUT('/api/accounts/{id}/password', { params: { path: { id } }, body: { password } })}
        />
      )}
      {managed && doing === 'remove' && (
        <Confirm
          title={`${t.remove} ${managed.name}`}
          hint={t.removeAccountSure}
          button={t.removeAccount}
          yes={remove}
          close={finish}
        />
      )}
    </>
  )
}

const KINDS = { admin: <UserRoundCog />, personal: <UserRound />, shared: <UsersRound /> }

function AccountForm({ done }: { done: () => void }) {
  const t = useI18n()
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
        <label htmlFor="account-name">{t.username}</label>
        <input
          id="account-name"
          className="input"
          required
          maxLength={30}
          autoComplete="off"
          value={value.name}
          onChange={(e) => setValue({ ...value, name: e.target.value })}
        />
      </div>
      <fieldset className="field framed">
        <legend>{t.accountType}</legend>
        <Options
          of={[
            { id: false, text: t.personalAccount },
            { id: true, text: t.sharedAccountLong },
          ]}
          chosen={value.shared}
          choose={(shared) => setValue({ ...value, shared })}
        />
      </fieldset>
      <PasswordField
        label={t.password}
        hint={t.passwordHint}
        fresh
        value={value.password}
        change={(password) => setValue({ ...value, password })}
      />
      {problem && (
        <p role="alert" className="alert">
          {problem}
        </p>
      )}
      <div className="sheet-end">
        <button className="button main" disabled={asking}>
          {t.addAccount}
        </button>
      </div>
    </form>
  )
}

function SourceForm({ market, accounts, done }: { market: string; accounts: AccountCard[]; done: () => void }) {
  const t = useI18n()
  const [value, setValue] = useState<NewSource>({ name: '', url: '', username: '', password: '', market, streams: 1 })
  const [failed, setFailed] = useState(false)
  const change = (c: Partial<NewSource>) => setValue((old) => ({ ...old, ...c }))
  const save = async (e: FormEvent) => {
    e.preventDefault()
    setFailed(false)
    const url = /^https?:\/\//.test(value.url.trim()) ? value.url.trim() : `http://${value.url.trim()}`
    const answer = await guarded(() => api.POST('/api/sources', { body: { ...value, url } })).catch(
      () => 'failed' as const,
    )
    if (answer === 'failed' || (answer && !answer.response.ok)) setFailed(true)
    else if (answer) done()
  }
  const text = (key: 'name' | 'url' | 'username' | 'password', label: string, hint?: string) => (
    <div className="field">
      <label htmlFor={`source-${key}`}>{label}</label>
      <input
        id={`source-${key}`}
        className="input"
        required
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
      <p className="quiet">{t.addSubscriptionHint}</p>
      {text('name', t.subscriptionName)}
      {text('url', t.address)}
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
      {accounts.length > 1 && (
        <PickField
          label={t.availableTo}
          of={[{ id: '', text: t.everyone }, ...accounts.map((a) => ({ id: String(a.id), text: a.name }))]}
          value={String(value.account ?? '')}
          choose={(id) => change({ account: Number(id) || null })}
        />
      )}
      {failed && (
        <p role="alert" className="alert">
          {t.wrong}. {t.wrongHint}
        </p>
      )}
      <div className="sheet-end">
        <button className="button main">{t.addSubscription}</button>
      </div>
    </form>
  )
}

function MetadataForm({ language, known, done }: { language: string; known: boolean; done: () => void }) {
  const t = useI18n()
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
      <ol className="steps">
        {t.descriptionsSteps.map((step) => (
          <li key={step}>{step}</li>
        ))}
      </ol>
      <a className="button" href="https://www.themoviedb.org/settings/api" target="_blank" rel="noreferrer">
        <ExternalLink />
        {t.openTmdb}
      </a>
      <div className="field">
        <label htmlFor="metadata-token">{t.key}</label>
        <input
          id="metadata-token"
          className="input"
          required={!known}
          type="password"
          autoComplete="off"
          value={value.token}
          onChange={(e) => {
            setValue({ ...value, token: e.target.value })
            setState('ready')
          }}
        />
        {known && <span className="hint">{t.keyKept}</span>}
      </div>
      <PickField
        label={t.languageLabel}
        of={languageChoices()}
        value={value.language}
        choose={(language) => setValue({ ...value, language })}
      />
      {state === 'refused' && (
        <p role="alert" className="alert">
          {t.keyRefused}
        </p>
      )}
      {state === 'failed' && (
        <p role="alert" className="alert">
          {t.wrong}. {t.wrongHint}
        </p>
      )}
      <div className="sheet-end">
        <button className="button main" disabled={state === 'asking'}>
          {t.save}
        </button>
      </div>
    </form>
  )
}
