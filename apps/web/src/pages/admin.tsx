import { useQuery } from '@tanstack/react-query'
import {
  ExternalLink,
  Images,
  KeyRound,
  MonitorPlay,
  MonitorSmartphone,
  Pencil,
  Plus,
  Trash2,
  Tv,
  UserRound,
  UserRoundCog,
  UsersRound,
} from 'lucide-react'
import { useState, type FormEvent } from 'react'
import { type AccountCard, api, guarded, queries, queryClient, type Rights } from '../api'
import { useSession } from '../app/session'
import { BackButton } from '../components/back-button'
import { Failed } from '../components/message'
import { PasswordField } from '../components/password-field'
import { Group, Line, SwitchLine } from '../components/settings-list'
import { Confirm, Menu, Options, PickField, Sheet } from '../components/sheet'
import { ConnectDevice } from '../features/account/connect-device'
import { NewPassword } from '../features/account/password'
import { languageChoices } from '../features/profiles/profile-form'
import { Subscriptions, useNewContent } from '../features/subscriptions/subscriptions'
import { type I18n, useI18n } from '../i18n'
import { NotFound } from './not-found'

export function Administration() {
  const { account } = useSession()
  return account.kind === 'admin' ? <Space /> : <NotFound />
}

function Space() {
  const t = useI18n()
  const { profile } = useSession()
  const accounts = useQuery(queries.accounts())
  const metadata = useQuery(queries.metadata())
  const [doing, setDoing] = useState<'manage' | 'connect' | 'remove'>()
  const finish = () => setDoing(undefined)
  useNewContent((metadata.data?.left ?? 0) > 0)
  const remove = async () => {
    const answer = await guarded(() => api.DELETE('/api/metadata'))
    if (!answer) return
    if (!answer.response.ok) throw new Error(`${answer.response.status}`)
    finish()
    await queryClient.invalidateQueries()
  }

  return (
    <div className="page settings">
      <BackButton to="/settings" />
      <h1>{t.administration}</h1>
      <Subscriptions accounts={accounts.data ?? []} />
      {metadata.data && (
        <Group title={t.descriptions} hint={metadata.data.language ? undefined : t.descriptionsHint}>
          {metadata.data.language ? (
            <Line
              icon={<Images />}
              name="TMDB"
              act={() => setDoing('manage')}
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
      {doing === 'manage' && (
        <Sheet title="TMDB" close={finish}>
          <ul className="lines">
            <Line icon={<Pencil />} name={t.change} act={() => setDoing('connect')} />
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
      {doing === 'remove' && (
        <Confirm
          title={`${t.remove} TMDB`}
          hint={t.removeDescriptionsSure}
          button={t.remove}
          yes={remove}
          close={finish}
        />
      )}
    </div>
  )
}

/** "Shared, 3 profiles, 2 devices". */
function describe(t: I18n, a: AccountCard): string {
  return [
    { admin: t.administrator, personal: t.personalAccount, shared: t.sharedAccount }[a.kind],
    a.kind === 'shared' && t.profileCount(a.profiles),
    t.deviceCount(a.devices),
    a.kind !== 'admin' && a.sources > 0 && t.ownSubscriptionCount(a.sources),
  ]
    .filter(Boolean)
    .join(', ')
}

function Accounts() {
  const t = useI18n()
  const accounts = useQuery(queries.accounts())
  const [adding, setAdding] = useState(false)
  const [id, setId] = useState(0)
  const managed = accounts.data?.find((a) => a.id === id)
  const [doing, setDoing] = useState<'connect' | 'password' | 'remove'>()
  const [counting, setCounting] = useState<HTMLElement>()
  const again = () => queryClient.invalidateQueries({ queryKey: ['accounts'] })
  const finish = () => {
    setDoing(undefined)
    setId(0)
    void again()
  }
  const allow = async (change: Partial<Rights>) => {
    const { may_add_sources, screens } = managed!
    const body = { may_add_sources, screens, ...change }
    await guarded(() => api.PUT('/api/accounts/{id}/rights', { params: { path: { id } }, body })).catch(() => undefined)
    await again()
  }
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
              act={a.kind === 'admin' ? undefined : () => setId(a.id)}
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
        <Sheet title={managed.name} close={() => setId(0)}>
          <ul className="lines">
            <Line icon={<MonitorSmartphone />} name={t.connectDevice} act={() => setDoing('connect')} />
            {managed.kind === 'personal' && <Line icon={<UsersRound />} name={t.letShare} act={() => void share()} />}
            <SwitchLine
              icon={<Tv />}
              name={t.mayAddSubscriptions}
              on={managed.may_add_sources}
              change={(may_add_sources) => void allow({ may_add_sources })}
            />
            <Line
              icon={<MonitorPlay />}
              name={t.screens}
              value={managed.screens ? String(managed.screens) : t.noLimit}
              act={setCounting}
            />
            <Line icon={<KeyRound />} name={t.resetPassword} act={() => setDoing('password')} />
            <Line icon={<Trash2 />} name={t.removeAccount} danger act={() => setDoing('remove')} />
          </ul>
        </Sheet>
      )}
      {managed && counting && (
        <Menu
          title={t.screens}
          from={counting}
          close={() => setCounting(undefined)}
          of={[{ id: 0, text: t.noLimit }, ...[1, 2, 3, 4, 5, 6].map((id) => ({ id, text: String(id) }))]}
          chosen={managed.screens ?? 0}
          choose={(screens) => void allow({ screens: screens || null })}
        />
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
