import { useQuery } from '@tanstack/react-query'
import { Pencil, Plus, RefreshCw, Trash2, Tv } from 'lucide-react'
import { useEffect, useRef, useState } from 'react'
import { type AccountCard, api, guarded, need, queries, queryClient, type Source } from '../../api'
import { useSession } from '../../app/session'
import { Failed } from '../../components/message'
import { Group, Line } from '../../components/settings-list'
import { Confirm, Sheet } from '../../components/sheet'
import { type I18n, useI18n } from '../../i18n'
import { SourceForm } from './source-form'

/** New channels, films and posters appear as soon as they are there. */
export function useNewContent(reading: boolean) {
  const before = useRef(reading)
  useEffect(() => {
    if (before.current && !reading)
      void queryClient.invalidateQueries({
        predicate: (q) => q.queryKey[0] !== 'sources' && q.queryKey[0] !== 'metadata',
      })
    before.current = reading
  }, [reading])
}

/** Who may use it, unless it is everyone. */
function audience(t: I18n, source: Source, accounts?: AccountCard[]) {
  if (!source.accounts || !accounts) return ''
  const names = accounts.filter((a) => source.accounts!.includes(a.id)).map((a) => a.name)
  if (names.length === 0) return ''
  return names.length <= 3 ? t.onlyFor(new Intl.ListFormat(t.language).format(names)) : t.accountCount(names.length)
}

/** The subscriptions that this account takes care of: for the administrator,
    those of the server, with the `accounts` to choose from. */
export function Subscriptions({ accounts }: { accounts?: AccountCard[] }) {
  const t = useI18n()
  const { account } = useSession()
  const mayAdd = account.kind === 'admin' || account.may_add_sources
  const sources = useQuery(queries.sources())
  const [managed, setManaged] = useState<Source>()
  const [doing, setDoing] = useState<'add' | 'change' | 'remove'>()
  useNewContent(sources.data?.some((s) => s.refreshing) ?? false)
  const finish = () => {
    setManaged(undefined)
    setDoing(undefined)
  }
  const params = { params: { path: { id: managed?.id ?? 0 } } }
  const refresh = async () => {
    finish()
    await need(api.POST('/api/sources/{id}/refresh', params))
    await queryClient.invalidateQueries({ queryKey: ['sources'] })
  }
  const remove = async () => {
    const answer = await guarded(() => api.DELETE('/api/sources/{id}', params))
    if (!answer) return
    if (!answer.response.ok) throw new Error(`${answer.response.status}`)
    finish()
    await queryClient.invalidateQueries()
  }
  if (sources.isError) return <Failed retry={() => void sources.refetch()} />
  if (!mayAdd && !sources.data?.length) return null
  return (
    <>
      <Group title={t.subscriptions}>
        {sources.data?.map((s) => (
          <Line
            key={s.id}
            icon={s.refreshing ? <RefreshCw className="turning" /> : <Tv />}
            name={s.name}
            act={() => setManaged(s)}
            more={[
              s.refreshing ? t.reading : !s.playable ? t.fileOnly : s.refreshed ? t.upToDate(t.ago(s.refreshed)) : '',
              audience(t, s, accounts),
            ]
              .filter(Boolean)
              .join('. ')}
            alert={s.error && !s.refreshing && t.failed}
          />
        ))}
        {mayAdd && <Line icon={<Plus />} name={t.addSubscription} act={() => setDoing('add')} />}
      </Group>
      {managed && !doing && (
        <Sheet title={managed.name} close={finish}>
          <ul className="lines">
            {managed.playable && !managed.refreshing && (
              <Line icon={<RefreshCw />} name={t.refresh} act={() => void refresh()} />
            )}
            {mayAdd && <Line icon={<Pencil />} name={t.change} act={() => setDoing('change')} />}
            <Line icon={<Trash2 />} name={t.remove} danger act={() => setDoing('remove')} />
          </ul>
        </Sheet>
      )}
      {(doing === 'add' || (managed && doing === 'change')) && (
        <Sheet title={managed?.name ?? t.addSubscription} close={finish}>
          <SourceForm
            source={managed}
            accounts={accounts}
            done={() => {
              finish()
              void queryClient.invalidateQueries()
            }}
          />
        </Sheet>
      )}
      {managed && doing === 'remove' && (
        <Confirm
          title={`${t.remove} ${managed.name}`}
          hint={t.removeSubscriptionSure}
          button={t.remove}
          yes={remove}
          close={finish}
        />
      )}
    </>
  )
}
