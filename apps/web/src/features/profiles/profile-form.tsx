import { useQuery } from '@tanstack/react-query'
import { Baby, Check } from 'lucide-react'
import { useState, type FormEvent } from 'react'
import { api, guarded, need, queries, queryClient, type Account, type NewProfile, type Profile } from '../../api'
import { Avatar, PALETTE } from '../../components/avatar'
import { SwitchLine } from '../../components/settings-list'
import { Options, PickField } from '../../components/sheet'
import { deviceLanguage, languages, useI18n, type I18n } from '../../i18n'

/** The region of the device, if it is a country we know. */
function deviceMarket(known: string[]): string {
  const region = navigator.languages
    .map((l) => new Intl.Locale(l).maximize().region?.toLowerCase())
    .find((r) => r && known.includes(r === 'gb' ? 'uk' : r))
  return region === 'gb' ? 'uk' : (region ?? 'fr')
}

/** Keeps what a person chose. Nothing if it needs the password and they prefer
    not to give it. */
export async function saveProfile(
  { name, colour, language, market, original, child }: NewProfile,
  id?: number,
): Promise<Profile | undefined> {
  const body = { name: name.trim(), colour, language, market, original, child }
  const answer = await guarded(() =>
    id ? api.PUT('/api/profiles/{id}', { params: { path: { id } }, body }) : api.POST('/api/profiles', { body }),
  )
  if (!answer) return
  const saved = await need(Promise.resolve(answer))
  await queryClient.invalidateQueries({ queryKey: ['profiles'] })
  // Another country, or a child: everything may be different.
  void queryClient.invalidateQueries()
  return saved
}

export const languageChoices = () =>
  Object.keys(languages).map((id) => {
    const name = new Intl.DisplayNames(id, { type: 'language' }).of(id)!
    return { id, text: name.charAt(0).toLocaleUpperCase(id) + name.slice(1) }
  })
export const soundChoices = (t: I18n) => [
  { id: false, text: t.dubbed },
  { id: true, text: t.original },
]
export function useCountryChoices() {
  const t = useI18n()
  const markets = useQuery(queries.markets())
  return (
    markets.data
      ?.filter((m) => m.id !== 'other')
      .map((m) => ({ id: m.id, text: t.market(m.id) }))
      .sort((a, b) => a.text.localeCompare(b.text, t.language)) ?? []
  )
}

/** Who it is, as the others will see them. */
export function NameAndColour({
  value,
  change,
}: {
  value: Pick<NewProfile, 'name' | 'colour'>
  change: (c: Partial<NewProfile>) => void
}) {
  const t = useI18n()
  return (
    <>
      <Avatar profile={value} large />
      <div className="field">
        <label htmlFor="name">{t.name}</label>
        <input
          id="name"
          className="input"
          required
          maxLength={30}
          autoComplete="off"
          value={value.name}
          onChange={(e) => change({ name: e.target.value })}
        />
      </div>
      <fieldset className="field">
        <legend>{t.colour}</legend>
        <div className="colours">
          {PALETTE.map((c, i) => (
            <label key={c} style={{ '--colour': c }}>
              <input
                type="radio"
                name="colour"
                checked={value.colour === i}
                onChange={() => change({ colour: i })}
                aria-label={`${t.colour} ${i + 1}`}
              />
              {value.colour === i && <Check aria-hidden="true" />}
            </label>
          ))}
        </div>
      </fieldset>
    </>
  )
}

/** A new person, with all there is to choose. */
export function ProfileForm({
  account,
  like,
  done,
  button,
}: {
  account: Account
  /** Has the same language and country, most of the time. */ like?: Profile
  done: (p: Profile) => void
  button: string
}) {
  const t = useI18n()
  const markets = useQuery(queries.markets())
  const countries = useCountryChoices()
  const [changes, setChanges] = useState<Partial<NewProfile>>({})
  const [saving, setSaving] = useState<'no' | 'yes' | 'failed'>('no')
  const [colour] = useState(() => Math.floor(Math.random() * PALETTE.length))
  const value: NewProfile = {
    name: account.kind === 'shared' ? '' : account.name,
    colour,
    language: like?.language ?? deviceLanguage(),
    market: like?.market ?? deviceMarket(markets.data?.map((m) => m.id) ?? []),
    original: false,
    child: false,
    ...changes,
  }
  const change = (c: Partial<NewProfile>) => setChanges((old) => ({ ...old, ...c }))
  const save = async (e: FormEvent) => {
    e.preventDefault()
    setSaving('yes')
    try {
      const saved = await saveProfile(value)
      setSaving('no')
      if (saved) done(saved)
    } catch {
      setSaving('failed')
    }
  }
  return (
    <form className="form" onSubmit={(e) => void save(e)}>
      <NameAndColour value={value} change={change} />
      <div className="two">
        <PickField
          label={t.languageLabel}
          of={languageChoices()}
          value={value.language}
          choose={(language) => change({ language })}
        />
        <PickField label={t.country} of={countries} value={value.market} choose={(market) => change({ market })} />
      </div>
      <fieldset className="field framed">
        <legend>{t.sound}</legend>
        <Options of={soundChoices(t)} chosen={!!value.original} choose={(original) => change({ original })} />
      </fieldset>
      {account.kind !== 'admin' && (
        <ul className="lines">
          <SwitchLine icon={<Baby />} name={t.childProfile} on={!!value.child} change={(child) => change({ child })} />
        </ul>
      )}
      {saving === 'failed' && (
        <p role="alert" className="alert">
          {t.wrong}. {t.wrongHint}
        </p>
      )}
      <div className="sheet-end">
        <button className="button main" disabled={saving === 'yes'}>
          {button}
        </button>
      </div>
    </form>
  )
}
