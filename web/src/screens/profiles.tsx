import { useQuery } from '@tanstack/react-query'
import { Check, Lock, Plus } from 'lucide-react'
import { motion } from 'motion/react'
import { useState, type CSSProperties, type FormEvent, type ReactNode } from 'react'
import { api, client, guarded, need, queries, type Account, type NewProfile, type Profile } from '../api'
import { deviceLanguage, languages } from '../i18n'
import { useSpeech } from '../me'
import { Avatar, Mark, PALETTE, Sheet } from '../parts'
import { EnterPin } from './door'

export function Who({ account, profiles, choose }: { account: Account; profiles: Profile[]; choose: (p: Profile) => void }) {
  const t = useSpeech()
  const [adding, setAdding] = useState(false)
  const [entering, setEntering] = useState<Profile>()
  return (
    <main className="who">
      <h1>{t.who}</h1>
      <ul>
        {profiles.map((p, i) => (
          <motion.li key={p.id} initial={{ opacity: 0, y: 12 }} animate={{ opacity: 1, y: 0 }} transition={{ delay: i * 0.05 }}>
            <button onClick={() => (p.locked ? setEntering(p) : choose(p))}><Avatar profile={p} large /><span className="who-name">{p.name}{p.locked && <Lock aria-label={t.pin} />}</span></button>
          </motion.li>
        ))}
        <li><button className="quiet" onClick={() => setAdding(true)}><span className="avatar new" data-large><Plus /></span>{t.newProfile}</button></li>
      </ul>
      {entering && <EnterPin profile={entering} enter={() => choose(entering)} close={() => setEntering(undefined)} />}
      {adding && <Sheet title={t.newProfile} close={() => setAdding(false)}><ProfileForm account={account} like={profiles[0]} done={choose} button={t.save} /></Sheet>}
    </main>
  )
}

export function Welcome({ account, done }: { account: Account; done: (p: Profile) => void }) {
  const t = useSpeech()
  return (
    <main className="welcome">
      <div className="brand"><Mark /><span>Canapp</span></div>
      <h1>{t.hello(account.name)}</h1>
      <p className="quiet">{account.kind === 'shared' ? t.welcomeShared : t.welcomeAlone}</p>
      <ProfileForm account={account} done={done} button={t.continueSetup} />
    </main>
  )
}

/** The region of the device, if it is a country we know. */
function deviceMarket(known: string[]): string {
  const region = navigator.languages.map((l) => new Intl.Locale(l).maximize().region?.toLowerCase()).find((r) => r && known.includes(r === 'gb' ? 'uk' : r))
  return region === 'gb' ? 'uk' : (region ?? 'fr')
}

export function ProfileForm({ account, profile, like, done, button, more }: { account: Account; profile?: Profile; /** Has the same language and country, most of the time. */ like?: Profile; done: (p: Profile) => void; button: ReactNode; more?: ReactNode }) {
  const t = useSpeech()
  const markets = useQuery(queries.markets())
  const [changes, setChanges] = useState<Partial<NewProfile>>({})
  const [saving, setSaving] = useState<'no' | 'yes' | 'failed'>('no')
  const start: NewProfile = profile ?? { name: account.kind === 'shared' ? '' : account.name, colour: Math.floor(Math.random() * PALETTE.length), language: like?.language ?? deviceLanguage(), market: like?.market ?? deviceMarket(markets.data?.map((m) => m.id) ?? []), original: false, child: false }
  const [first] = useState(start.colour)
  const value: NewProfile = { ...start, colour: first, ...changes }
  const change = (c: Partial<NewProfile>) => setChanges((old) => ({ ...old, ...c }))
  const save = async (e: FormEvent) => {
    e.preventDefault()
    setSaving('yes')
    try {
      const { name, colour, language, market, original, child } = value
      const body = { name: name.trim(), colour, language, market, original, child }
      const answer = await guarded(() => (profile ? api.PUT('/api/profiles/{id}', { params: { path: { id: profile.id } }, body }) : api.POST('/api/profiles', { body })))
      if (!answer) return setSaving('no')
      const saved = await need(Promise.resolve(answer))
      await client.invalidateQueries({ queryKey: ['profiles'] })
      // Another country, or a child: everything may be different.
      void client.invalidateQueries()
      setSaving('no')
      setChanges({})
      done(saved)
    } catch {
      setSaving('failed')
    }
  }
  const countries = markets.data?.map((m) => ({ id: m.id, name: t.market(m.id) })).sort((a, b) => a.name.localeCompare(b.name, t.language)) ?? []
  return (
    <form className="form" onSubmit={(e) => void save(e)}>
      <div className="field">
        <label htmlFor="name">{t.name}</label>
        <div className="with-avatar">
          <Avatar profile={value} />
          <input id="name" className="input" required maxLength={30} autoComplete="off" value={value.name} onChange={(e) => change({ name: e.target.value })} />
        </div>
      </div>
      <fieldset className="field">
        <legend>{t.colour}</legend>
        <div className="colours">
          {PALETTE.map((c, i) => (
            <label key={c} style={{ '--colour': c } as CSSProperties}>
              <input type="radio" name="colour" checked={value.colour === i} onChange={() => change({ colour: i })} aria-label={`${t.colour} ${i + 1}`} />
              {value.colour === i && <Check aria-hidden="true" />}
            </label>
          ))}
        </div>
      </fieldset>
      <div className="two">
        <div className="field">
          <label htmlFor="language">{t.languageLabel}</label>
          <select id="language" className="input" value={value.language} onChange={(e) => change({ language: e.target.value })}>
            {Object.keys(languages).map((l) => <option key={l} value={l}>{new Intl.DisplayNames(l, { type: 'language' }).of(l)}</option>)}
          </select>
        </div>
        <div className="field">
          <label htmlFor="market">{t.profileCountry}</label>
          <select id="market" className="input" value={value.market} onChange={(e) => change({ market: e.target.value })}>
            {countries.map((c) => <option key={c.id} value={c.id}>{c.name}</option>)}
          </select>
        </div>
      </div>
      <fieldset className="field">
        <legend>{t.soundPreference}</legend>
        <div className="radios">
          {[false, true].map((original) => (
            <label key={String(original)}>
              <input type="radio" name="sound" checked={value.original === original} onChange={() => change({ original })} />
              <span>{original ? t.original : t.dubbed}</span>
            </label>
          ))}
        </div>
      </fieldset>
      {account.kind !== 'admin' && (
        <label className="toggle">
          <span>{t.childProfile}</span>
          <input type="checkbox" role="switch" checked={value.child} onChange={(e) => change({ child: e.target.checked })} />
        </label>
      )}
      {saving === 'failed' && <p role="alert" className="alert">{t.wrong}. {t.wrongHint}</p>}
      <div className="form-end">
        {more}
        <button className="button main" disabled={saving === 'yes'}>{button}</button>
      </div>
    </form>
  )
}
