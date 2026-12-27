import { Lock, Plus } from 'lucide-react'
import { useState } from 'react'
import type { Account, Profile } from '../api'
import { useAmbientLight } from '../components/ambient-background'
import { Avatar, colourOf } from '../components/avatar'
import { EntryLayout } from '../components/entry-layout'
import { Sheet } from '../components/sheet'
import { EnterPin } from '../features/account/pin'
import { ProfileForm } from '../features/profiles/profile-form'
import { useI18n } from '../i18n'

/** "Who is watching?", among the profiles of the account. */
export function WhoIsWatching({
  account,
  profiles,
  choose,
}: {
  account: Account
  profiles: Profile[]
  choose: (p: Profile) => void
}) {
  const t = useI18n()
  const [adding, setAdding] = useState(false)
  const [entering, setEntering] = useState<Profile>()
  // The room takes the colour of who comes near.
  const [near, setNear] = useState<Profile>()
  useAmbientLight(near && colourOf(near))
  return (
    <main className="who">
      <h1>{t.who}</h1>
      <ul>
        {profiles.map((p, i) => (
          <li key={p.id} style={{ animationDelay: `${i * 50}ms` }}>
            <button
              onPointerEnter={() => setNear(p)}
              onFocus={() => setNear(p)}
              onClick={() => (p.locked ? setEntering(p) : choose(p))}
            >
              <Avatar profile={p} large />
              <span className="who-name">
                {p.name}
                {p.locked && <Lock aria-label={t.pin} />}
              </span>
            </button>
          </li>
        ))}
        <li>
          <button className="quiet" onClick={() => setAdding(true)}>
            <span className="avatar new" data-large>
              <Plus />
            </span>
            {t.newProfile}
          </button>
        </li>
      </ul>
      {entering && <EnterPin profile={entering} enter={() => choose(entering)} close={() => setEntering(undefined)} />}
      {adding && (
        <Sheet title={t.newProfile} close={() => setAdding(false)}>
          <ProfileForm account={account} like={profiles[0]} done={choose} button={t.save} />
        </Sheet>
      )}
    </main>
  )
}

/** The first profile of an account, made as it opens. */
export function FirstProfile({ account, done }: { account: Account; done: (p: Profile) => void }) {
  const t = useI18n()
  return (
    <EntryLayout title={t.hello(account.name)} hint={account.kind === 'shared' ? t.firstOfProfiles : t.firstProfile}>
      <ProfileForm account={account} done={done} button={t.continueSetup} />
    </EntryLayout>
  )
}
